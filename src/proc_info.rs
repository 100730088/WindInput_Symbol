//! 异步获取前台目标进程名和图标，避免 UI 线程执行进程与 Shell 调用。
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use egui::{Color32, ColorImage};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

use crate::win;

pub struct ProcRequest {
    pub seq: u64,
    pub target: isize,
    pub want_icon: bool,
}

pub struct ProcResult {
    pub seq: u64,
    pub target: isize,
    pub want_icon: bool,
    pub name: String,
    pub icon: Option<ColorImage>,
}

struct Inbox {
    req: Option<ProcRequest>,
    closed: bool,
}

pub struct ProcService {
    shared: Arc<(Mutex<Inbox>, Condvar)>,
    rx: Receiver<ProcResult>,
    next_seq: u64,
}

impl ProcService {
    pub fn spawn(ctx: egui::Context) -> Self {
        let shared = Arc::new((
            Mutex::new(Inbox {
                req: None,
                closed: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = shared.clone();
        let (tx, rx) = mpsc::channel();
        crate::trace::mark("proc worker spawning");
        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            loop {
                let req = {
                    let (lock, cv) = &*worker_shared;
                    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if g.closed {
                            break None;
                        }
                        if let Some(req) = g.req.take() {
                            break Some(req);
                        }
                        g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                };
                let Some(req) = req else { break };
                let result = fetch(req);
                if tx.send(result).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            unsafe {
                CoUninitialize();
            }
        });
        Self {
            shared,
            rx,
            next_seq: 0,
        }
    }

    pub fn request(&mut self, target: isize, want_icon: bool) -> u64 {
        self.next_seq = self.next_seq.wrapping_add(1);
        let req = ProcRequest {
            seq: self.next_seq,
            target,
            want_icon,
        };
        let (lock, cv) = &*self.shared;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.req = Some(req);
        cv.notify_one();
        self.next_seq
    }

    pub fn try_recv(&self) -> Option<ProcResult> {
        self.rx.try_recv().ok()
    }
}

impl Drop for ProcService {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.closed = true;
        g.req = None;
        cv.notify_all();
    }
}

fn fetch(req: ProcRequest) -> ProcResult {
    if req.target == 0 {
        return ProcResult {
            seq: req.seq,
            target: req.target,
            want_icon: req.want_icon,
            name: String::new(),
            icon: None,
        };
    }
    let h = HWND(req.target as *mut _);
    let path = win::process_path(h);
    let name = win::process_name_from_path(&path);
    let icon = if req.want_icon {
        win::file_icon(&path).and_then(icon_image)
    } else {
        None
    };
    ProcResult {
        seq: req.seq,
        target: req.target,
        want_icon: req.want_icon,
        name,
        icon,
    }
}

fn icon_image((w, hh, px): (usize, usize, Vec<u8>)) -> Option<ColorImage> {
    if w == 0 || hh == 0 || px.len() < w * hh * 4 {
        return None;
    }
    // 给图标四周补 2px 透明边，避免圆形图标缩到小尺寸后右下出现硬切边。
    let pad = 2usize;
    let (pw, ph) = (w + pad * 2, hh + pad * 2);
    let mut pixels = vec![Color32::TRANSPARENT; pw * ph];
    for y in 0..hh {
        for x in 0..w {
            let i = (y * w + x) * 4;
            pixels[(y + pad) * pw + x + pad] =
                Color32::from_rgba_unmultiplied(px[i], px[i + 1], px[i + 2], px[i + 3]);
        }
    }
    Some(ColorImage::new([pw, ph], pixels))
}
