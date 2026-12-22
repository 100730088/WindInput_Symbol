//! 首屏字形预热：每个工作线程独占一个渲染器，并行生成位图后交回 UI 线程上传。
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

use egui::ColorImage;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use crate::glyph::{self, GlyphRenderer};

pub struct GlyphRequest {
    pub key: String,
    pub text: String,
    pub size_px: u32,
    pub ink: (f32, f32, f32),
}

pub enum GlyphOutcome {
    Ready { key: String, image: ColorImage },
    Failed { key: String },
}

struct WorkQueue {
    items: Mutex<VecDeque<GlyphRequest>>,
    ready: Condvar,
    closed: AtomicBool,
}

pub struct GlyphPrefetch {
    queue: Arc<WorkQueue>,
    rx: Receiver<GlyphOutcome>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl GlyphPrefetch {
    pub fn spawn() -> Self {
        let cores = thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        let workers = cores.saturating_sub(1).clamp(1, 8);
        let queue = Arc::new(WorkQueue {
            items: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
            closed: AtomicBool::new(false),
        });
        let (tx, rx) = mpsc::channel();
        let ctx: Arc<OnceLock<egui::Context>> = Arc::new(OnceLock::new());
        for i in 0..workers {
            let queue = queue.clone();
            let tx: Sender<GlyphOutcome> = tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let mut renderer = GlyphRenderer::new();
                crate::trace::mark(&format!("glyph worker {i} init ok={}", renderer.is_some()));
                while let Some(req) = next_request(&queue) {
                    let outcome = match renderer.as_mut() {
                        Some(r) => match r.render(&req.text, req.size_px, req.ink) {
                            Some(bmp) => GlyphOutcome::Ready {
                                key: req.key,
                                image: glyph::to_color_image(&bmp),
                            },
                            None => GlyphOutcome::Failed { key: req.key },
                        },
                        None => GlyphOutcome::Failed { key: req.key },
                    };
                    if tx.send(outcome).is_err() {
                        break;
                    }
                    if let Some(c) = ctx.get() {
                        c.request_repaint();
                    }
                }
                drop(renderer);
                crate::trace::mark(&format!("glyph worker {i} exit"));
                unsafe {
                    CoUninitialize();
                }
            });
        }
        crate::trace::mark(&format!("glyph prefetch spawned workers={workers}"));
        Self { queue, rx, ctx }
    }

    pub fn attach_ctx(&self, ctx: egui::Context) {
        let _ = self.ctx.set(ctx);
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }

    pub fn submit_many(&self, requests: Vec<GlyphRequest>) {
        if requests.is_empty() {
            return;
        }
        let mut q = self
            .queue
            .items
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        q.extend(requests);
        self.queue.ready.notify_all();
    }

    pub fn try_recv(&self) -> Option<GlyphOutcome> {
        self.rx.try_recv().ok()
    }
}

impl Drop for GlyphPrefetch {
    fn drop(&mut self) {
        self.queue.closed.store(true, Ordering::Release);
        self.queue.ready.notify_all();
    }
}

fn next_request(queue: &Arc<WorkQueue>) -> Option<GlyphRequest> {
    let mut q = queue.items.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(req) = q.pop_front() {
            return Some(req);
        }
        if queue.closed.load(Ordering::Acquire) {
            return None;
        }
        q = queue.ready.wait(q).unwrap_or_else(|e| e.into_inner());
    }
}
