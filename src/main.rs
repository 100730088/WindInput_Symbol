//! WindInput_Symbol —— 符影符号面板（配置驱动，Rust + egui）
//!
//! 界面层级/顺序完全来自 symbols.json：一级分类 → 二级分类 → 符号，
//! 程序不依赖任何分类 id，也不写死分类名。
#![windows_subsystem = "windows"] // 不弹黑色控制台窗口
mod config;
mod glyph;
mod glyph_prefetch;
mod icon_data;
mod proc_info;
mod trace;
mod win;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use config::{Config, Entry, Settings};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Id, Rect, Sense, Stroke, TextureId,
};
use windows::Win32::Foundation::HWND;

// 0.38 把 Rounding 改名为 CornerRadius
struct Rounding;
impl Rounding {
    fn same(r: f32) -> egui::CornerRadius { egui::CornerRadius::same(r.round() as u8) }
}

// ---------- 配色：浅色（照原程序：白卡片、蓝色选中）/ 深色 ----------
use std::sync::atomic::{AtomicBool, Ordering};
static DARK: AtomicBool = AtomicBool::new(false);

fn dark() -> bool {
    DARK.load(Ordering::Relaxed)
}
fn set_dark(on: bool) {
    DARK.store(on, Ordering::Relaxed);
}

macro_rules! theme {
    ($l:expr, $d:expr) => {
        if dark() {
            Color32::from_rgb($d .0, $d .1, $d .2)
        } else {
            Color32::from_rgb($l .0, $l .1, $l .2)
        }
    };
}

fn bg() -> Color32 {
    theme!((0xF5, 0xF6, 0xF8), (0x1F, 0x23, 0x29))
}
fn card() -> Color32 {
    theme!((0xFF, 0xFF, 0xFF), (0x2A, 0x2F, 0x37))
}
/// egui 原生浮层（悬停提示框、帮助/配置错误窗口）的背景：
/// 浅色比卡片略沉、深色比卡片更亮，和背后的符号格拉开层次
fn popup_bg() -> Color32 {
    theme!((0xF7, 0xF9, 0xFC), (0x36, 0x3E, 0x49))
}
/// 浮层边框：比普通 border 更明确，勾出浮层轮廓
fn popup_border() -> Color32 {
    theme!((0xC3, 0xCE, 0xDA), (0x5A, 0x66, 0x75))
}
fn border() -> Color32 {
    theme!((0xE2, 0xE6, 0xEB), (0x3B, 0x42, 0x4B))
}
fn text_c() -> Color32 {
    theme!((0x25, 0x2A, 0x31), (0xE8, 0xEB, 0xEF))
}
fn dim_c() -> Color32 {
    theme!((0x8B, 0x92, 0x9B), (0x8D, 0x96, 0xA1))
}
fn blue() -> Color32 {
    theme!((0x2E, 0x7C, 0xF6), (0x5C, 0xA0, 0xFF))
}
fn blue_bg() -> Color32 {
    theme!((0xED, 0xF4, 0xFF), (0x25, 0x3A, 0x59))
}
fn red() -> Color32 {
    theme!((0xF0, 0x45, 0x45), (0xFF, 0x5C, 0x5C))
}
fn hover_bg() -> Color32 {
    theme!((0xF2, 0xF7, 0xFF), (0x35, 0x3D, 0x47))
}
/// 下拉菜单底色：比卡片深一档，才能和背后的符号网格区分开
fn menu_bg() -> Color32 {
    theme!((0xE7, 0xEC, 0xF3), (0x36, 0x3D, 0x48))
}
/// 下拉菜单边框
fn menu_border() -> Color32 {
    theme!((0xB9, 0xC4, 0xD2), (0x55, 0x5F, 0x6C))
}
/// 下拉菜单里的鼠标悬停行
fn menu_hover() -> Color32 {
    theme!((0xD6, 0xDF, 0xEB), (0x45, 0x4E, 0x5A))
}
/// 下拉菜单里的已选中行
fn menu_active_bg() -> Color32 {
    theme!((0xC9, 0xDC, 0xFB), (0x2B, 0x45, 0x6D))
}
/// 页签 / 胶囊的常态字色
fn idle_c() -> Color32 {
    theme!((0x44, 0x4A, 0x52), (0xB6, 0xBF, 0xCA))
}
/// 单色字符（非彩色 emoji）的字形墨水色，深色模式下要提亮，否则看不见
fn ink() -> (f32, f32, f32) {
    if dark() {
        (0.92, 0.94, 0.96)
    } else {
        (0.0, 0.0, 0.0)
    }
}

// ---------- 尺寸 ----------
/// 窗口宽度的下限：顶栏压到最紧（搜索框 48、一级 40、二级 46）还能排下的宽度
/// （含左右各 6.5px 的描边/内边距）。再窄就没法放了。
const MIN_W: f32 = 402.0;
const H_COLLAPSED: f32 = 41.0;
/// 面板贴满窗口，只留 0.5px 让 1px 描边不被裁掉
const EDGE: f32 = 0.5;
const PAD: f32 = 6.0;
const HEADER_H: f32 = 26.0;
const FOOTER_H: f32 = 18.0;
/// 标题栏与网格、网格与页脚之间的间隙
const HEAD_GAP: f32 = 5.0;
const FOOT_GAP: f32 = 3.0;
const CELL: f32 = 40.0;
const GAP: f32 = 4.0;
/// 上下的固定开销：描边余量 2×EDGE + 内边距 2×PAD + 标题栏 + 间隙 + 页脚
const FRAME_V: f32 = 2.0 * (EDGE + PAD) + HEADER_H + HEAD_GAP + FOOTER_H + FOOT_GAP;
/// 左右的固定开销同 EDGE/PAD，另留 6 的余量
const FRAME_H: f32 = 2.0 * (EDGE + PAD) + 6.0;

/// 主页菜单里带二级菜单的两行的下标（二级菜单以这两行为锚点向右展开）
const MODE_ROW: usize = 5;
const SCHEME_ROW: usize = 6;

/// 列数 → 窗口宽度（格子刚好铺满，13 列时等于原来的 620）
fn win_w(cols: usize) -> f32 {
    (FRAME_H + cols as f32 * CELL + (cols as f32 - 1.0) * GAP).max(MIN_W)
}
/// 行数 → 窗口高度（6 行时约 365）
fn win_h(rows: usize) -> f32 {
    FRAME_V + rows as f32 * CELL + (rows as f32 - 1.0) * GAP
}

fn panel_size(cols: usize, rows: usize, collapsed: bool) -> egui::Vec2 {
    vec2(
        win_w(cols.clamp(4, 20)),
        if collapsed {
            H_COLLAPSED
        } else {
            win_h(rows.clamp(1, 16))
        },
    )
}

/// 一级分类名 → 下标（精确优先，包含兜底）
fn find_cat(cfg: &Config, name: &str) -> Option<usize> {
    let n = name.trim();
    cfg.cats
        .iter()
        .position(|c| c.name == n)
        .or_else(|| cfg.cats.iter().position(|c| c.name.contains(n)))
}

/// 某个一级分类下的二级分类名 → 下标
fn find_sub(cat: &config::Cat, name: &str) -> Option<usize> {
    let n = name.trim();
    cat.subs
        .iter()
        .position(|s| s.name == n)
        .or_else(|| cat.subs.iter().position(|s| s.name.contains(n)))
}

/// 在所有一级分类里找第一个含该二级名的 (一级下标, 二级下标)
fn find_sub_any(cfg: &Config, name: &str) -> Option<(usize, usize)> {
    for (ci, c) in cfg.cats.iter().enumerate() {
        if let Some(si) = find_sub(c, name) {
            return Some((ci, si));
        }
    }
    None
}

/// 解析启动参数并覆盖本次会话的初始分类。
/// 参数：[一级分类名] [二级分类名]；单参数 ALL/FAV/USED = 全部/收藏夹/常用。
fn apply_launch_args(set: &mut Settings, cfg: &Config, args: &[String]) {
    if args.is_empty() {
        return;
    }
    let a0 = args[0].trim();

    // 单参数特殊视图
    if args.len() == 1 {
        match a0.to_ascii_uppercase().as_str() {
            "ALL" => {
                set.home = false;
                set.fav = false;
                set.cat = 0;
                set.sub_all = 0;
                return;
            }
            "FAV" => {
                set.fav = true;
                set.home = false;
                return;
            }
            "USED" => {
                set.home = true;
                set.fav = false;
                return;
            }
            _ => {}
        }
    }

    // 先把第一个参数当一级分类名
    if let Some(ci) = find_cat(cfg, a0) {
        set.home = false;
        set.fav = false;
        set.cat = ci + 1;
        if args.len() >= 2 {
            // 双参数：在该一级下定位二级；匹配不到就落到「二级：全部」
            let si = find_sub(&cfg.cats[ci], &args[1]).map(|x| x + 1).unwrap_or(0);
            set.set_sub(ci, si);
        } else {
            // 只传一级 → 二级默认全部
            set.set_sub(ci, 0);
        }
        return;
    }

    // 第一个参数没匹配到一级：
    // 双参数时尝试把第二个参数当二级名定位到第一个含它的一级；
    // 单参数时把这一个参数当二级名（「只传第二个参数」的情形）。
    let sub_arg = if args.len() >= 2 { &args[1] } else { &args[0] };
    if let Some((ci, si)) = find_sub_any(cfg, sub_arg) {
        set.home = false;
        set.fav = false;
        set.cat = ci + 1;
        set.set_sub(ci, si + 1);
    }
}

struct StartupPreload {
    cjk_font: Option<Arc<glyph::MappedFont>>,
    scheme: String,
    schemes: Vec<String>,
    cfg_path: PathBuf,
    cfg: Result<Config, String>,
    idx: config::SchemeIndex,
}

static CJK_FONT: std::sync::OnceLock<Option<Arc<glyph::MappedFont>>> = std::sync::OnceLock::new();

fn load_cjk_font() -> Option<Arc<glyph::MappedFont>> {
    for path in [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyhl.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/simsun.ttc",
    ] {
        if let Some(font) = glyph::map_font(std::path::Path::new(path)) {
            return Some(font);
        }
    }
    None
}

fn load_startup_preload(set_scheme: &str) -> StartupPreload {
    let started = Instant::now();
    let cjk_font = load_cjk_font();
    let font_ms = started.elapsed().as_secs_f64() * 1000.0;
    let schemes = config::list_schemes();
    let mut scheme = set_scheme.trim().to_string();
    if scheme.is_empty() {
        scheme = config::DEFAULT_SCHEME.to_string();
    }
    if !schemes.is_empty() && !schemes.iter().any(|s| s == &scheme) {
        scheme = schemes[0].clone();
    }
    let (cfg_path, cfg) = config::load_scheme(&scheme);
    let idx = match &cfg {
        Ok(c) => config::SchemeIndex::from_config(c),
        Err(_) => config::SchemeIndex::default(),
    };
    trace::mark(&format!(
        "startup preload done font={:.1}ms total={:.1}ms",
        font_ms,
        started.elapsed().as_secs_f64() * 1000.0
    ));
    StartupPreload {
        cjk_font,
        scheme,
        schemes,
        cfg_path,
        cfg,
        idx,
    }
}

fn main() -> eframe::Result<()> {
    trace::init();
    win::spawn_hotkey_thread();
    win::spawn_page_key_thread();
    // 先读设置，按行列数算出初始窗口尺寸，免得第一帧再跳一次
    let set_path = config::locate(config::CONFIG_FILE);
    let set = config::load_settings(&set_path);
    let start_size = panel_size(set.cols, set.rows, set.collapsed);
    // 字体读盘、方案解析、字形 worker 初始化都藏进 run_native 的窗口创建阶段
    let preload_scheme = set.scheme.clone();
    let fallback_scheme = set.scheme.clone();
    let preload = std::thread::spawn(move || load_startup_preload(&preload_scheme));
    let prefetch = glyph_prefetch::GlyphPrefetch::spawn();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(start_size)
            .with_min_inner_size([MIN_W, H_COLLAPSED])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_visible(false)
            .with_title("WindInput_Symbol")
            .with_icon(egui::IconData {
                rgba: icon_data::icon_rgba(64),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "WindInput_Symbol",
        opts,
        Box::new(move |cc| {
            let preload = preload
                .join()
                .unwrap_or_else(|_| load_startup_preload(&fallback_scheme));
            Ok(Box::new(App::new(cc, set, set_path, preload, prefetch)) as Box<dyn eframe::App>)
        }),
    )
}

#[derive(Default)]
struct Boot {
    requested: bool,
    /// 首屏必须就绪的字形缓存键
    required: HashSet<String>,
    waited: bool,
}

fn glyph_size_px(glyph_px: f32, ppp: f32) -> u32 {
    ((glyph_px * ppp.max(1.0) * 1.7).ceil() as u32).clamp(24, 128)
}

fn glyph_key(sym: &str, size_px: u32) -> String {
    format!("{}@{}@{}", sym, size_px, if dark() { 1 } else { 0 })
}

/// 字形纹理缓存键：按符号分桶，查表时直接用 &str，避免每帧拼 String
type GlyphTexMap = HashMap<Arc<str>, HashMap<(u32, bool), egui::TextureHandle>>;

struct TexKey {
    sym: Arc<str>,
    size_px: u32,
    dark: bool,
}

impl TexKey {
    fn parse(key: &str) -> Option<Self> {
        let (sym_size, dark) = key.rsplit_once('@')?;
        let (sym, size_px) = sym_size.rsplit_once('@')?;
        Some(Self {
            sym: Arc::from(sym),
            size_px: size_px.parse().ok()?,
            dark: dark == "1",
        })
    }
}

fn has_glyph_tex(tex: &GlyphTexMap, key: &str) -> bool {
    TexKey::parse(key).is_some_and(|k| {
        tex.get(&k.sym)
            .is_some_and(|m| m.contains_key(&(k.size_px, k.dark)))
    })
}

fn put_glyph_tex(
    ctx: &egui::Context,
    tex: &mut GlyphTexMap,
    order: &mut Vec<TexKey>,
    key: String,
    img: egui::ColorImage,
) -> Option<TextureId> {
    const TEX_LIMIT: usize = 1500;
    const TEX_EVICT: usize = 128;
    let tk = TexKey::parse(&key)?;
    let h = ctx.load_texture(key, img, egui::TextureOptions::LINEAR);
    let id = h.id();
    // 到达上限时只淘汰最早插入的一批，避免整批清空导致翻页卡顿尖峰
    if order.len() >= TEX_LIMIT {
        let n = TEX_EVICT.min(order.len());
        for old in order.drain(..n) {
            if let Some(inner) = tex.get_mut(&old.sym) {
                inner.remove(&(old.size_px, old.dark));
                if inner.is_empty() {
                    tex.remove(&old.sym);
                }
            }
        }
    }
    tex.entry(tk.sym.clone())
        .or_default()
        .insert((tk.size_px, tk.dark), h);
    order.push(tk);
    Some(id)
}

/// 底栏右侧的瞬时提示：符号走彩色字形纹理排在最前，后面文字用 UI 字体
struct Toast {
    sym: Option<String>,
    text: String,
    at: Instant,
}

impl Toast {
    fn text(text: impl Into<String>) -> Self {
        Toast {
            sym: None,
            text: text.into(),
            at: Instant::now(),
        }
    }

    fn with_sym(sym: &str, text: impl Into<String>) -> Self {
        Toast {
            sym: Some(sym.to_string()),
            text: text.into(),
            at: Instant::now(),
        }
    }
}

struct App {
    cfg: Config,
    set: Settings,
    cfg_path: PathBuf,
    set_path: PathBuf,
    cfg_err: Option<String>,

    /// 当前是否停在收藏视图（与 home 互斥，home 在收藏时置 false）
    fav: bool,
    /// 是否停在主页（最近使用）
    home: bool,
    /// 第一个下拉：一级分类。0 = 全部，1.. = 分类下标 + 1
    cat: usize,
    query: String,
    page: usize,
    /// 打开的下拉：None / Some(0) 一级 / Some(1) 二级
    dd_open: Option<u8>,
    dd_scroll: f32,
    dd_popup: Option<Rect>,
    dd_cat_r: Rect,
    dd_sub_r: Rect,
    dd_home_r: Rect,
    /// 设置面板是否展开
    settings_open: bool,
    /// 设置面板矩形（上一帧，用来判断点外面关闭）
    settings_r: Rect,
    /// 帮助窗口是否展开（显示启动参数用法）
    help_open: bool,
    /// 当前生效的方案名（data 目录下 json 文件名去扩展名）
    scheme: String,
    /// data 目录下的方案列表（展开「方案」二级菜单时刷新）
    schemes: Vec<String>,
    /// 「方案」二级菜单是否展开
    scheme_open: bool,
    /// 「方案」二级菜单矩形（上一帧，用于判断点外面关闭）
    scheme_r: Rect,
    /// 「发送模式」二级菜单是否展开
    mode_open: bool,
    /// 「发送模式」二级菜单矩形（上一帧，用于判断点外面关闭）
    mode_r: Rect,
    /// 本帧鼠标悬停在哪个带二级菜单的行上（由 dd_menu 填，调用方据此展开）
    dd_hover: Option<usize>,
    /// 主页菜单每一行的矩形（上一帧，把二级菜单对齐到「方案」行）
    dd_rows: Vec<Rect>,
    /// 正在录制显隐热键
    hk_armed: bool,
    /// 符号右键菜单：(弹出位置, 符号, 名称)
    ctx_menu: Option<(egui::Pos2, String, String)>,
    /// 右键菜单矩形（上一帧，用于点外面关闭）
    ctx_r: Rect,
    /// 网格大小菜单是否展开
    grid_open: bool,
    /// 网格大小按钮矩形
    grid_btn_r: Rect,
    /// 网格大小菜单矩形（上一帧）
    grid_menu_r: Rect,
    /// 本轮“点空白处关下拉”的那一下不要被网格当成点符号
    swallow_click: bool,
    collapsed: bool,

    shown: Vec<Entry>,
    /// 符号 → 所属分类路径（一级>二级），同一符号可挂多个分类
    cat_paths: Option<HashMap<Arc<str>, Vec<String>>>,
    title: String,
    dirty: bool,
    idx: config::SchemeIndex,

    glyphs: Option<glyph::GlyphRenderer>,
    prefetch: Option<glyph_prefetch::GlyphPrefetch>,
    proc: proc_info::ProcService,
    proc_seq: u64,
    boot: Boot,
    tex: GlyphTexMap,
    /// 纹理的插入顺序，容量到达上限时淘汰最早的一批（而不是整批清空）
    tex_order: Vec<TexKey>,
    all_total: usize,

    hwnd: HWND,
    positioned: bool,
    target: isize,
    /// 将接收符号的进程名（底栏中间显示）
    proc_name: String,
    /// 目标进程的图标（取不到就 None，底栏只显示名字）
    proc_icon: Option<egui::TextureHandle>,
    /// proc_name 对应哪个目标窗口 / 何时取的
    proc_for: isize,
    proc_at: Instant,
    toast: Option<Toast>,
    per_page: usize,
    drag_from: Option<((i32, i32), (i32, i32))>,
    /// 当前窗口尺寸（逻辑像素）
    win_size: (f32, f32),
    /// 首帧是否已核对过窗口实际物理尺寸
    size_synced: bool,
    /// 改完尺寸后把窗口拉回屏幕内的时刻
    clamp_at: Option<Instant>,
    need_save: bool,
    last_save: Instant,
    /// 触控板连续滚动累积量（鼠标滚轮走原始事件，不走这里）
    wheel_acc: f32,
    /// 触控板翻页冷却，避免一次滑动连翻多页
    last_wheel_at: Instant,
    /// 上一次套用到 egui 的主题（用于在切换后刷新控件配色）
    theme_applied: Option<bool>,
    /// 原生无边框窗口阴影是否已关掉（winit 会为此在顶边画一条 1px 线）
    shadow_disabled: bool,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        mut set: Settings,
        set_path: PathBuf,
        preload: StartupPreload,
        prefetch: glyph_prefetch::GlyphPrefetch,
    ) -> Self {
        trace::mark("app new start");
        // 后台线程尽早启动：字形 worker 已在 main 里预热，这里绑定重绘上下文并准备进程信息
        prefetch.attach_ctx(cc.egui_ctx.clone());
        let proc = proc_info::ProcService::spawn(cc.egui_ctx.clone());
        let StartupPreload {
            cjk_font,
            scheme,
            schemes,
            cfg_path,
            cfg: cfg_res,
            idx,
        } = preload;
        install_fonts(&cc.egui_ctx, cjk_font);
        trace::mark("fonts installed");
        unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        trace::mark("com init");
        let mut cfg_err = None;
        let cfg = match cfg_res {
            Ok(c) => c,
            Err(e) => {
                cfg_err = Some(e);
                Config::default()
            }
        };
        trace::mark("scheme loaded");
        set.scheme = scheme.clone();
        // 启动参数覆盖初始分类：exe [一级分类名] [二级分类名]
        let args: Vec<String> = std::env::args().skip(1).collect();
        apply_launch_args(&mut set, &cfg, &args);
        set.cols = set.cols.clamp(4, 20);
        set.rows = set.rows.clamp(1, 16);
        // 主题完全由用户选择，存在 设置.json 的 dark 字段里
        set_dark(set.dark);
        // 显隐热键：默认不设，读配置里的组合键
        win::set_hotkey(win::parse_hotkey(&set.hotkey));
        // 置顶开关：先把值存进静态量，拿到 hwnd 后再真正套用
        win::set_topmost(set.topmost);
        trace::mark(&format!("all entries ready n={}", idx.unique.len()));
        let init_size = panel_size(set.cols, set.rows, set.collapsed);
        let mut app = App {
            cfg,
            set,
            cfg_path,
            set_path,
            cfg_err,
            home: true,
            fav: false,
            cat: 1,
            query: String::new(),
            page: 0,
            dd_open: None,
            dd_scroll: 0.0,
            dd_popup: None,
            dd_cat_r: Rect::ZERO,
            dd_sub_r: Rect::ZERO,
            dd_home_r: Rect::ZERO,
            settings_open: false,
            settings_r: Rect::ZERO,
            help_open: false,
            scheme,
            schemes,
            scheme_open: false,
            scheme_r: Rect::ZERO,
            mode_open: false,
            mode_r: Rect::ZERO,
            dd_hover: None,
            dd_rows: Vec::new(),
            hk_armed: false,
            ctx_menu: None,
            ctx_r: Rect::ZERO,
            grid_open: false,
            grid_btn_r: Rect::ZERO,
            grid_menu_r: Rect::ZERO,
            swallow_click: false,
            collapsed: false,
            shown: Vec::new(),
            title: String::new(),
            dirty: true,
            idx,
            cat_paths: None,
            glyphs: None,
            prefetch: Some(prefetch),
            proc,
            proc_seq: 0,
            boot: Boot::default(),
            tex: HashMap::new(),
            tex_order: Vec::new(),
            all_total: 0,
            hwnd: HWND(std::ptr::null_mut()),
            positioned: false,
            target: 0,
            proc_name: String::new(),
            proc_icon: None,
            proc_for: 0,
            proc_at: Instant::now(),
            toast: None,
            per_page: 78,
            drag_from: None,
            win_size: (init_size.x, init_size.y),
            size_synced: false,
            clamp_at: None,
            need_save: false,
            last_save: Instant::now(),
            wheel_acc: 0.0,
            last_wheel_at: Instant::now() - Duration::from_secs(1),
            theme_applied: None,
            shadow_disabled: false,
        };
        app.all_total = app.cfg.cats.iter().map(|c| c.count).sum();
        app.home = app.set.home;
        app.fav = app.set.fav;
        if app.fav {
            app.home = false;
        }
        app.cat = app.set.cat.min(app.cfg.cats.len());
        app.collapsed = app.set.collapsed;
        app.rebuild();
        trace::mark("app new done");
        cc.egui_ctx.request_repaint();
        app
    }

    fn ensure_window(&mut self, ctx: &egui::Context) {
        if !win::hwnd_valid() {
            if let Some(h) = win::find_self("WindInput_Symbol") {
                self.hwnd = h;
                // 此刻 hwnd 才有效：把配置里的置顶值真正套用一次
                win::set_topmost(self.set.topmost);
                trace::mark("hwnd found");
            }
        }
        if win::hwnd_valid() && !self.positioned {
            self.positioned = true;
            let ppp = ctx.pixels_per_point();
            let want = panel_size(self.set.cols, self.set.rows, self.collapsed);
            let ww = (want.x * ppp) as i32;
            let hh = (want.y * ppp) as i32;
            match self.set.pos {
                Some([x, y]) => {
                    let ok = match win::work_area() {
                        Some(w) => {
                            x > w.left - 40
                                && y > w.top - 20
                                && x < w.right - 120
                                && y < w.bottom - 60
                        }
                        None => true,
                    };
                    if ok {
                        win::move_to(self.hwnd, x, y);
                    } else {
                        win::place_bottom_right(self.hwnd, ww, hh, (20.0 * ppp) as i32);
                    }
                }
                None => win::place_bottom_right(self.hwnd, ww, hh, (20.0 * ppp) as i32),
            }
            win::clamp_work_area(self.hwnd);
            trace::mark("window positioned");
        }
    }

    fn update_target(&mut self) {
        // 记录外部目标窗口（自己在最前时不更新）
        let fg = win::foreground();
        if !fg.0.is_null() && fg.0 as isize != self.hwnd.0 as isize {
            self.target = fg.0 as isize;
        }
        // 目标进程名：换了目标就取名字+图标，否则每秒只刷新名字
        if self.target != self.proc_for {
            self.proc_for = self.target;
            self.proc_at = Instant::now();
            self.proc_name.clear();
            self.proc_icon = None;
            if self.target != 0 {
                self.proc_seq = self.proc.request(self.target, true);
            } else {
                self.proc_seq = 0;
            }
        } else if self.proc_at.elapsed() > Duration::from_secs(1) {
            self.proc_at = Instant::now();
            if self.target != 0 {
                self.proc_seq = self.proc.request(self.target, false);
            }
        }
    }

    fn drain_proc(&mut self, ctx: &egui::Context) {
        loop {
            let Some(res) = self.proc.try_recv() else {
                break;
            };
            if res.seq != self.proc_seq || res.target != self.proc_for {
                continue;
            }
            self.proc_name = res.name;
            if res.want_icon {
                self.proc_icon = res.icon.map(|img| {
                    ctx.load_texture(
                        format!("procid-{}", res.target),
                        img,
                        egui::TextureOptions::LINEAR,
                    )
                });
            }
        }
    }

    fn drain_prefetch(&mut self, ctx: &egui::Context) {
        let mut outcomes = Vec::new();
        if let Some(pf) = &self.prefetch {
            while let Some(o) = pf.try_recv() {
                outcomes.push(o);
            }
        }
        let (mut ready, mut failed) = (0usize, 0usize);
        for o in outcomes {
            match o {
                glyph_prefetch::GlyphOutcome::Ready { key, image } => {
                    if self.boot.required.remove(&key) {
                        ready += 1;
                        put_glyph_tex(ctx, &mut self.tex, &mut self.tex_order, key, image);
                    } else if !has_glyph_tex(&self.tex, &key) {
                        put_glyph_tex(ctx, &mut self.tex, &mut self.tex_order, key, image);
                    }
                }
                glyph_prefetch::GlyphOutcome::Failed { key } => {
                    if self.boot.required.remove(&key) {
                        failed += 1;
                    }
                }
            }
        }
        if ready > 0 || failed > 0 {
            trace::mark(&format!(
                "glyph outcomes ready={} failed={} left={}",
                ready,
                failed,
                self.boot.required.len()
            ));
        }
    }

    fn request_boot_glyphs(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        let size_px = glyph_size_px(self.set.glyph_px, ppp);
        let mut syms = vec!["❤️".to_string(), "❌".to_string()];
        if !self.collapsed {
            let per = (self.set.cols.clamp(4, 20) * self.set.rows.clamp(1, 16)).max(1);
            for e in self.shown.iter().take(per) {
                syms.push(e.sym.to_string());
            }
        }
        let ink = ink();
        let mut reqs = Vec::new();
        for sym in syms {
            let key = glyph_key(&sym, size_px);
            if self.boot.required.insert(key.clone()) {
                reqs.push(glyph_prefetch::GlyphRequest {
                    key,
                    text: sym,
                    size_px,
                    ink,
                });
            }
        }
        trace::mark(&format!(
            "boot queue glyphs={} size_px={} ppp={:.3}",
            reqs.len(),
            size_px,
            ppp
        ));
        if let Some(pf) = &self.prefetch {
            pf.submit_many(reqs);
        }
    }

    // ---------------- 数据 ----------------

    fn rebuild(&mut self) {
        let t0 = Instant::now();
        self.shown.clear();
        let q = self.query.trim().to_lowercase();
        if !q.is_empty() {
            for e in &self.idx.unique {
                if e.search_hay().contains(&q) || e.sym.contains(&q) {
                    self.shown.push(e.clone());
                }
            }
            self.title = "搜索结果".into();
        } else if self.fav {
            for s in &self.set.favs {
                if let Some(e) = self.idx.by_sym.get(s.as_str()) {
                    self.shown.push(e.clone());
                } else if !s.is_empty() {
                    self.shown.push(Entry::bare(Arc::from(s.as_str())));
                }
            }
            self.title = "收藏夹".into();
        } else if self.home {
            for s in &self.set.recent {
                if let Some(e) = self.idx.by_sym.get(s.as_str()) {
                    self.shown.push(e.clone());
                } else if !s.is_empty() {
                    self.shown.push(Entry::bare(Arc::from(s.as_str())));
                }
            }
            self.title = "常用符号".into();
        } else if self.cat == 0 {
            // 一级选了「全部」
            match self.cur_sub() {
                0 => {
                    self.shown = self.idx.unique.clone();
                    self.title = "全部符号".into();
                }
                k => match self.flat_sub(k) {
                    Some((c, si)) => {
                        if let Some(sub) = self.cfg.cats.get(c).and_then(|cc| cc.subs.get(si)) {
                            self.shown = sub.entries.clone();
                            self.title = sub.name.clone();
                        }
                    }
                    None => {
                        self.set.sub_all = 0;
                        self.shown = self.idx.unique.clone();
                        self.title = "全部符号".into();
                    }
                },
            }
        } else {
            let k = self.cur_sub();
            let c = &self.cfg.cats[self.cat - 1];
            match k {
                0 => {
                    for sub in &c.subs {
                        self.shown.extend(sub.entries.clone());
                    }
                    self.title = format!("{} · 全部", c.name);
                }
                _ => {
                    let si = (k - 1).min(c.subs.len().saturating_sub(1));
                    self.shown = c.subs[si].entries.clone();
                    self.title = c.subs[si].name.clone();
                }
            }
        }
        self.dirty = false;
        if std::env::var_os("WIS_REBUILD_TRACE").is_some() {
            trace::mark(&format!(
                "rebuild q={:?} shown={} {:.3}ms",
                self.query,
                self.shown.len(),
                t0.elapsed().as_secs_f64() * 1000.0
            ));
        }
    }

    /// 切换方案：重新读 data/<名字>.json，重建全部符号与分类路径
    fn switch_scheme(&mut self, name: &str) {
        if name == self.scheme {
            return;
        }
        let (path, res) = config::load_scheme(name);
        let cfg = match res {
            Ok(c) => c,
            Err(e) => {
                self.toast = Some(Toast::text(format!("方案「{}」{}", name, e)));
                self.need_save = true;
                return;
            }
        };
        self.cfg = cfg;
        self.cfg_path = path;
        self.cfg_err = None;
        self.scheme = name.to_string();
        self.set.scheme = name.to_string();
        self.idx = config::SchemeIndex::from_config(&self.cfg);
        self.cat_paths = None;
        self.all_total = self.cfg.cats.iter().map(|c| c.count).sum();
        // 旧方案里的分类下标可能越界，统一夹回有效范围
        self.cat = self.cat.min(self.cfg.cats.len());
        self.set.cat = self.cat;
        for ci in 0..self.cfg.cats.len() {
            if self.set.sub_of(ci) > self.cfg.cats[ci].subs.len() {
                self.set.set_sub(ci, 0);
            }
        }
        let flat_max: usize = self.cfg.cats.iter().map(|c| c.subs.len()).sum();
        if self.set.sub_all > flat_max {
            self.set.sub_all = 0;
        }
        self.page = 0;
        self.clear_tex();
        self.dirty = true;
        self.need_save = true;
        self.toast = Some(Toast::text(format!("方案：{}", name)));
    }

    // ---------------- 分类选择 ----------------

    /// 第一个下拉的当前显示名（选「全部」时标明是一级）
    fn cat_label(&self) -> String {
        if self.cat == 0 {
            "一级：全部".into()
        } else {
            self.cfg
                .cats
                .get(self.cat - 1)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "一级：全部".into())
        }
    }

    /// 第二个下拉的当前选中项（0 = 全部）
    fn cur_sub(&self) -> usize {
        if self.cat == 0 {
            self.set.sub_all
        } else {
            *self.set.sub.get(self.cat - 1).unwrap_or(&0)
        }
    }

    fn set_cur_sub(&mut self, v: usize) {
        if self.cat == 0 {
            self.set.sub_all = v;
        } else {
            self.set.set_sub(self.cat - 1, v);
        }
    }

    /// 一级选「全部」时，第二个下拉列出全部二级；把 1 基下标还原成 (一级, 二级)
    fn flat_sub(&self, i: usize) -> Option<(usize, usize)> {
        if i == 0 {
            return None;
        }
        let mut k = i - 1;
        for (ci, c) in self.cfg.cats.iter().enumerate() {
            if k < c.subs.len() {
                return Some((ci, k));
            }
            k -= c.subs.len();
        }
        None
    }

    /// 第二个下拉的当前显示名（选「全部」时标明是二级）
    fn sub_label(&self) -> String {
        let k = self.cur_sub();
        if k == 0 {
            return "二级：全部".into();
        }
        let name = if self.cat == 0 {
            self.flat_sub(k)
                .and_then(|(c, s)| self.cfg.cats.get(c).and_then(|cc| cc.subs.get(s)))
                .map(|x| x.name.clone())
        } else {
            self.cfg
                .cats
                .get(self.cat - 1)
                .and_then(|c| c.subs.get(k - 1))
                .map(|x| x.name.clone())
        };
        name.unwrap_or_else(|| "二级：全部".into())
    }

    /// 第一个下拉的候选项（首项固定是「全部」）
    fn cat_items(&self) -> Vec<String> {
        let mut v = vec!["全部".to_string()];
        v.extend(self.cfg.cats.iter().map(|c| c.name.clone()));
        v
    }

    /// 第二个下拉的候选项（首项固定是「全部」）
    fn sub_items(&self) -> Vec<String> {
        let mut v = vec!["全部".to_string()];
        if self.cat == 0 {
            for c in &self.cfg.cats {
                v.extend(c.subs.iter().map(|x| x.name.clone()));
            }
        } else if let Some(c) = self.cfg.cats.get(self.cat - 1) {
            v.extend(c.subs.iter().map(|x| x.name.clone()));
        }
        v
    }

    fn page_metrics(&self, grid_h: f32, grid_w: f32) -> (usize, usize) {
        let fit = (((grid_w + GAP) / (CELL + GAP)).floor() as usize).max(4);
        let cols = self.set.cols.clamp(4, fit);
        let fit_rows = (((grid_h + GAP) / (CELL + GAP)).floor() as usize).max(1);
        let rows = self.set.rows.clamp(1, fit_rows);
        (cols, rows)
    }

    /// 屏幕（工作区）能容纳的最大列数/行数
    fn limits(&self, ctx: &egui::Context) -> (usize, usize) {
        let ppp = ctx.pixels_per_point().max(0.5) as f32;
        let (w, h) = match win::work_area() {
            Some(r) => (
                (r.right - r.left) as f32 / ppp,
                (r.bottom - r.top) as f32 / ppp,
            ),
            None => (1920.0 / ppp, 1080.0 / ppp),
        };
        let maxc = (((w - FRAME_H + GAP) / (CELL + GAP)).floor() as usize).clamp(4, 20);
        let maxr = (((h - FRAME_V + GAP) / (CELL + GAP)).floor() as usize).clamp(1, 16);
        (maxc, maxr)
    }

    // ---------------- 绘制辅助 ----------------

    fn chevron(&self, p: &egui::Painter, c: egui::Pos2, size: f32, left: bool, col: Color32) {
        let s = if left { -1.0 } else { 1.0 };
        let a = pos2(c.x - size * 0.28 * s, c.y - size * 0.5);
        let b = pos2(c.x + size * 0.3 * s, c.y);
        let d = pos2(c.x - size * 0.28 * s, c.y + size * 0.5);
        p.line_segment([a, b], Stroke::new(1.4, col));
        p.line_segment([b, d], Stroke::new(1.4, col));
    }

    fn tri(&self, p: &egui::Painter, c: egui::Pos2, size: f32, up: bool, col: Color32) {
        // up=true 时尖头朝上：底边在下、顶点在上
        let s = if up { 1.0 } else { -1.0 };
        let pts = vec![
            pos2(c.x - size, c.y + size * 0.55 * s),
            pos2(c.x + size, c.y + size * 0.55 * s),
            pos2(c.x, c.y - size * 0.7 * s),
        ];
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    }

    /// 彻底清空纹理缓存（方案 / 字号 / 主题变化时，旧纹理全部作废）
    fn clear_tex(&mut self) {
        self.tex.clear();
        self.tex_order.clear();
    }

    /// 贴图：按需渲染并缓存彩色字形
    fn glyph_tex(&mut self, ctx: &egui::Context, sym: &str) -> Option<TextureId> {
        let ppp = ctx.pixels_per_point().max(1.0);
        let size_px = glyph_size_px(self.set.glyph_px, ppp);
        self.glyph_tex_px(ctx, sym, size_px)
    }

    /// 贴图：按指定位图边长渲染并缓存（底栏小字号与格子共用同一套渲染/缓存）
    fn glyph_tex_px(&mut self, ctx: &egui::Context, sym: &str, size_px: u32) -> Option<TextureId> {
        // 主题也算进缓存键：深浅两套墨水色各自一份纹理，切换时不会串色
        let is_dark = dark();
        if let Some(t) = self
            .tex
            .get(sym)
            .and_then(|m| m.get(&(size_px, is_dark)))
        {
            return Some(t.id());
        }
        if self.glyphs.is_none() {
            trace::mark("ui glyph renderer lazy init");
            self.glyphs = glyph::GlyphRenderer::new();
        }
        trace::mark(&format!("glyph sync render {:?} px={}", sym, size_px));
        let r = self.glyphs.as_mut()?;
        let bmp = r.render(sym, size_px, ink())?;
        let img = glyph::to_color_image(&bmp);
        put_glyph_tex(
            ctx,
            &mut self.tex,
            &mut self.tex_order,
            glyph_key(sym, size_px),
            img,
        )
    }

    // ---------------- 界面 ----------------

    /// 无边框窗口拖动：按光标位移直接移动原生窗口
    fn drag_area(&mut self, ui: &mut egui::Ui, rect: Rect, id: &str) {
        let r = ui.interact(rect, Id::unique(id), Sense::click_and_drag());
        if r.drag_started() {
            if let Some(wr) = win::get_rect(self.hwnd) {
                self.drag_from = Some((win::cursor_pos(), (wr.left, wr.top)));
            }
        }
        if r.dragged() {
            if let Some((c0, w0)) = self.drag_from {
                let c1 = win::cursor_pos();
                win::move_to(self.hwnd, w0.0 + (c1.0 - c0.0), w0.1 + (c1.1 - c0.1));
            }
        }
        if r.drag_stopped() {
            self.drag_from = None;
            self.need_save = true;
        }
    }

    /// 常用符号 / 收藏夹切换（爱心按钮、菜单项、快捷键 1 共用）
    fn toggle_fav(&mut self) {
        let on = self.fav;
        self.fav = !on;
        self.home = on;
        self.set.fav = self.fav;
        self.set.home = self.home;
        if !self.query.is_empty() {
            self.query.clear();
        }
        self.page = 0;
        self.dirty = true;
        self.need_save = true;
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        let p = ui.painter().clone();
        let cy = rect.center().y;
        let mut x = rect.left();

        // 拖动整条标题栏移动窗口
        self.drag_area(ui, rect, "hdr-drag");

        // 菜单按钮（原「主页」文字按钮）：汉堡图标，点开同一份主页下拉，移到爱心左边
        {
            let r = Rect::from_center_size(pos2(x + 12.0, cy), vec2(24.0, 22.0));
            let resp = ui.interact(r, Id::unique("hdr-menu"), Sense::click());
            let open = self.dd_open == Some(2);
            if open || resp.hovered() {
                p.rect_filled(
                    r,
                    Rounding::same(5.0),
                    if open { blue_bg() } else { hover_bg() },
                );
            }
            let col = if open {
                blue()
            } else if resp.hovered() {
                text_c()
            } else {
                idle_c()
            };
            let cc = r.center();
            for dy in [-4.0, 0.0, 4.0] {
                p.line_segment(
                    [pos2(cc.x - 6.5, cc.y + dy), pos2(cc.x + 6.5, cc.y + dy)],
                    Stroke::new(1.6, col),
                );

            }
            {
                // 悬停提示：第一行「菜单」，第二行显示当前方案
                let scheme_name = self.scheme.clone();
                resp.clone().on_hover_ui(move |ui| {
                    ui.label("菜单");
                    ui.label(
                        egui::RichText::new(format!("方案：{}", scheme_name))
                            .size(11.0)
                            .color(dim_c()),
                    );
                });
            }
            self.dd_home_r = r;
            if resp.clicked() {
                self.dd_open = if open { None } else { Some(2) };
                self.scheme_open = false;
                self.mode_open = false;
                self.dd_scroll = 0.0;
            }
            // 正在常用页时给个下划线提示
            if self.home {
                let uy = rect.bottom() - 2.0;
                p.line_segment(
                    [pos2(cc.x - 9.0, uy), pos2(cc.x + 9.0, uy)],
                    Stroke::new(2.0, blue()),
                );

            }
            x += 28.0;
        }

        // 收藏夹开关：直接用 Emoji 里的红心 ❤️（未收藏时淡化）
        {
            let r = Rect::from_center_size(pos2(x + 11.0, cy), vec2(24.0, 22.0));
            let resp = ui.interact(r, Id::unique("hdr-fav"), Sense::click());
            if resp.hovered() {
                p.rect_filled(r, Rounding::same(5.0), hover_bg());
            }
            let on = self.fav;
            let alpha = if on {
                255
            } else if resp.hovered() {
                180
            } else {
                108
            };
            if let Some(tid) = self.glyph_tex(ctx, "❤️") {
                p.image(
                    tid,
                    Rect::from_center_size(r.center(), vec2(17.0, 17.0)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                );
            }
            resp.clone().on_hover_text(if on {
                "收藏夹 · 点击回到常用符号（快捷键 1）"
            } else {
                "常用符号 · 点击查看收藏夹（快捷键 1）"
            });
            if resp.clicked() {
                self.toggle_fav();
            }
            x += 26.0;
        }
        x += 6.0;

        // 一级 / 二级分类下拉：宽度按顶栏剩余空间分配。
        // 空间不够时按顺序让位：先缩搜索框（150→48），再缩一级（78→40）、二级（108→46）。
        let cat_lb = self.cat_label();
        let sub_lb = self.sub_label();
        let f12 = FontId::proportional(12.5);
        let cat_txt = p
            .layout_no_wrap(cat_lb.clone(), f12.clone(), text_c())
            .size()
            .x;
        let sub_txt = p
            .layout_no_wrap(sub_lb.clone(), f12.clone(), text_c())
            .size()
            .x;
        // 顶栏左端固定到 60，右端（搜索框右边到窗口右边）固定 123
        let mid_total = (rect.width() - 60.0 - 123.0).max(0.0);
        let mut cat_mw = cat_txt.min(78.0);
        let mut sub_mw = sub_txt.min(108.0);
        // 搜索框实际宽度在下面按剩余空间独立计算，这里先按 150 → 48 预留可收缩量
        let ideal = (cat_mw + 26.0) + 6.0 + (sub_mw + 26.0) + 10.0 + 150.0;
        let mut d = (ideal - mid_total).max(0.0);
        if d > 0.0 {
            let k = d.min(102.0);
            d -= k;
            let k = d.min((cat_mw - 40.0).max(0.0));
            cat_mw -= k;
            d -= k;
            let k = d.min((sub_mw - 46.0).max(0.0));
            sub_mw -= k;
        }

        // 一级分类下拉
        let (cat_r, cat_clicked) =
            self.dd_button(ui, x, cy, "dd-cat", &cat_lb, self.dd_open == Some(0), cat_mw);
        self.dd_cat_r = cat_r;
        if cat_clicked {
            self.dd_open = if self.dd_open == Some(0) { None } else { Some(0) };
            self.scheme_open = false;
            self.mode_open = false;
            self.dd_scroll = -1.0;
        }
        x = cat_r.right() + 6.0;

        // 二级分类下拉
        let (sub_r, sub_clicked) =
            self.dd_button(ui, x, cy, "dd-sub", &sub_lb, self.dd_open == Some(1), sub_mw);
        self.dd_sub_r = sub_r;
        if sub_clicked {
            self.dd_open = if self.dd_open == Some(1) { None } else { Some(1) };
            self.scheme_open = false;
            self.mode_open = false;
            self.dd_scroll = -1.0;
        }
        x = sub_r.right() + 10.0;

        // 右侧：关闭 / 折叠 / 列数 / 搜索
        let close_r = Rect::from_center_size(pos2(rect.right() - 11.0, cy), vec2(22.0, 22.0));
        let cresp = ui.interact(close_r, Id::unique("hdr-close"), Sense::click());
        if cresp.hovered() {
            p.rect_filled(close_r, Rounding::same(5.0), hover_bg());
        }
        // 关闭图标也用 Emoji ❌（和红心一样走彩色字形渲染）
        if let Some(tid) = self.glyph_tex(ctx, "❌") {
            p.image(
                tid,
                Rect::from_center_size(close_r.center(), vec2(15.0, 15.0)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            p.text(
                close_r.center(),
                Align2::CENTER_CENTER,
                "❌",
                FontId::proportional(13.0),
                red(),
            );
        }
        cresp.clone().on_hover_text("关闭");
        if cresp.clicked() {
            self.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let col_r = Rect::from_center_size(pos2(close_r.left() - 12.0, cy), vec2(18.0, 22.0));
        let colresp = ui.interact(col_r, Id::unique("hdr-collapse"), Sense::click());
        let ccol = if colresp.hovered() { text_c() } else { dim_c() };
        if colresp.hovered() {
            p.rect_filled(col_r, Rounding::same(5.0), hover_bg());
        }
        self.tri(
            &p,
            pos2(col_r.center().x, col_r.center().y),
            4.5,
            !self.collapsed,
            ccol,
        );
        if colresp.clicked() {
            self.collapsed = !self.collapsed;
            self.set.collapsed = self.collapsed;
            self.need_save = true;
        }

        // 网格大小：只显示 “13 × 6”，点开菜单再调
        let grp_w = 58.0;
        let grp_r = Rect::from_center_size(
            pos2(col_r.left() - 14.0 - grp_w / 2.0, cy),
            vec2(grp_w, 22.0),
        );
        self.grid_btn_r = grp_r;
        let bresp = ui.interact(grp_r, Id::unique("hdr-grid"), Sense::click());
        let bfill = if self.grid_open {
            blue_bg()
        } else if bresp.hovered() {
            hover_bg()
        } else {
            card()
        };
        let bstroke = if self.grid_open || bresp.hovered() {
            blue()
        } else {
            border()
        };
        p.rect(grp_r, Rounding::same(11.0), bfill, Stroke::new(1.0, bstroke), egui::StrokeKind::Middle);
        p.text(
            grp_r.center(),
            Align2::CENTER_CENTER,
            format!("{} × {}", self.set.cols, self.set.rows),
            FontId::proportional(12.0),
            if self.grid_open { blue() } else { text_c() },
        );
        bresp.clone().on_hover_text("每行列数 × 显示行数");
        if bresp.clicked() {
            self.grid_open = !self.grid_open;
        }

        // 搜索框：宽度弹性，顶栏紧时先缩它（150 → 48）
        let sright = grp_r.left() - 8.0;
        // x 已经是二级按钮右侧 +10，正好是搜索框的左边界
        let sw = (sright - x).clamp(0.0, 150.0);
        let sleft = sright - sw;
        if sw >= 44.0 {
            let sr = Rect::from_center_size(pos2((sleft + sright) / 2.0, cy), vec2(sw, 24.0));
            p.rect(sr, Rounding::same(12.0), card(), Stroke::new(1.0, border()), egui::StrokeKind::Middle);
            let mag = pos2(sr.left() + 11.0, cy);
            p.circle_stroke(mag, 4.0, Stroke::new(1.2, dim_c()));
            p.line_segment(
                [pos2(mag.x + 3.0, mag.y + 3.0), pos2(mag.x + 6.5, mag.y + 6.5)],
                Stroke::new(1.2, dim_c()),
                );

            let has_clear = !self.query.is_empty();
            let eright = sr.right() - if has_clear { 20.0 } else { 8.0 };
            let edit_rect = Rect::from_min_max(
                pos2(sr.left() + 20.0, cy - 9.0),
                pos2(eright.max(sr.left() + 26.0), cy + 9.0),
            );
            let hint = if sw >= 118.0 {
                "搜索符号 / 名称"
            } else if sw >= 74.0 {
                "搜索"
            } else {
                ""
            };
            let before = self.query.clone();
            {
                let q = &mut self.query;
                ui.scope_builder(egui::UiBuilder::new().max_rect(edit_rect), |ui| {
                    ui.add_sized(
                        edit_rect.size(),
                        egui::TextEdit::singleline(q)
                            .id(Id::unique("search-edit"))
                            .frame(egui::Frame::NONE)
                            .hint_text(egui::RichText::new(hint).size(11.5).color(dim_c()))
                            .font(FontId::proportional(12.0))
                            .margin(vec2(1.0, 0.0)),
                    );
                });
            }
            if !self.query.is_empty() {
                let cr = Rect::from_center_size(pos2(sr.right() - 11.0, cy), vec2(14.0, 14.0));
                let cresp = ui.interact(cr, Id::unique("search-clear"), Sense::click());
                let cc = if cresp.hovered() { text_c() } else { dim_c() };
                p.circle_filled(cr.center(), 7.0, if cresp.hovered() { hover_bg() } else { Color32::TRANSPARENT });
                let d = 3.2;
                p.line_segment([pos2(cr.center().x - d, cr.center().y - d), pos2(cr.center().x + d, cr.center().y + d)], Stroke::new(1.2, cc));
                p.line_segment([pos2(cr.center().x + d, cr.center().y - d), pos2(cr.center().x - d, cr.center().y + d)], Stroke::new(1.2, cc));
                if cresp.clicked() {
                    self.query.clear();
                    self.page = 0;
                    self.dirty = true;
                }
            }
            if before != self.query {
                self.page = 0;
                self.dirty = true;
            }
        }
    }


    /// 下拉按钮：返回 (按钮矩形, 是否被点击)
    fn dd_button(
        &self,
        ui: &mut egui::Ui,
        x: f32,
        cy: f32,
        id: &str,
        label: &str,
        open: bool,
        maxw: f32,
    ) -> (Rect, bool) {
        let p = ui.painter().clone();
        let font = FontId::proportional(12.5);
        let full = p
            .layout_no_wrap(label.to_string(), font.clone(), text_c())
            .size()
            .x;
        let tw = full.min(maxw);
        let w = tw + 26.0;
        let r = Rect::from_center_size(pos2(x + w / 2.0, cy), vec2(w, 22.0));
        let resp = ui.interact(r, Id::unique(id), Sense::click());
        let clicked = resp.clicked();
        let fill = if open {
            blue_bg()
        } else if resp.hovered() {
            hover_bg()
        } else {
            card()
        };
        let stroke = if open || resp.hovered() {
            blue()
        } else {
            border()
        };
        p.rect(r, Rounding::same(11.0), fill, Stroke::new(1.0, stroke), egui::StrokeKind::Middle);
        let shown = fit_label(&p, label, &font, tw);
        let fitted = shown != label;
        p.text(
            pos2(r.left() + 11.0, cy),
            Align2::LEFT_CENTER,
            shown,
            font.clone(),
            if open { blue() } else { text_c() },
        );
        self.tri(
            &p,
            pos2(r.right() - 10.0, cy),
            3.2,
            false,
            if open { blue() } else { dim_c() },
        );
        if fitted {
            resp.on_hover_text(label.to_string());
        }
        (r, clicked)
    }

    /// 下拉列表：用独立图层画在网格之上，点击优先给列表。
    /// multi=true 时按可用空间自动分多列（二级分类最多 67 项，单列要滚很久）
    fn dd_menu(
        &mut self,
        ctx: &egui::Context,
        btn: Rect,
        items: &[String],
        active: usize,
        bottom: f32,
        bounds: Rect,
        multi: bool,
        seps: &[usize],
        checks: &[usize],
        arrows: &[usize],
        submenus: &[usize],
    ) -> Option<usize> {
        let font = FontId::proportional(12.5);
        let row_h = 22.0;
        let pad = 6.0;
        let sep_h = 9.0;
        // 每一行的矩形（调用方据此把二级菜单对齐到某一行）
        let mut rows: Vec<Rect> = vec![Rect::ZERO; items.len()];

        // 单列宽度：取最长项，夹在 90~150 之间
        let mut item_w = btn.width().max(90.0);
        {
            let probe = egui::Painter::new(
                ctx.clone(),
                egui::LayerId::background(),
                Rect::EVERYTHING,
            );
            for it in items {
                let tw = probe
                    .layout_no_wrap(it.clone(), font.clone(), text_c())
                    .size()
                    .x;
                item_w = item_w.max(tw + 30.0);
            }
        }
        let item_w = item_w.min(150.0);

        let avail = (bottom - btn.bottom() - 8.0).max(row_h + pad * 2.0);
        // 高度对齐到整行，避免出现被切掉一半的末行
        let max_rows = (((avail - pad * 2.0) / row_h).floor() as usize).max(1);

        // 列数：先按“尽量不滚动”算出需要几列，再受可用宽度限制
        let cols = if !multi || items.len() <= max_rows {
            1
        } else {
            let need = (items.len() + max_rows - 1) / max_rows;
            let room = ((bounds.width() - 40.0) / (item_w + 2.0)).floor() as usize;
            need.min(room.max(1)).min(5)
        };
        let rows_total = (items.len() + cols - 1) / cols;
        // 每一行的 y 偏移（行与行之间可以插一条分隔线）
        let mut line_y = vec![0.0f32; rows_total.max(1)];
        let mut acc = 0.0f32;
        for r in 0..rows_total {
            line_y[r] = acc;
            acc += row_h;
            if cols == 1 && seps.contains(&r) {
                acc += sep_h;
            }
        }
        let total_h = acc;
        let body = total_h.min((avail - pad * 2.0).max(row_h));
        let h = body + pad * 2.0;
        let w = cols as f32 * item_w + 8.0;
        let max_scroll = (total_h - body).max(0.0);
        // dd_scroll < 0 表示“刚打开”，把当前选中项滚到中间
        let mut scroll = if self.dd_scroll < 0.0 {
            (line_y[(active / cols).min(rows_total.saturating_sub(1))] - body * 0.5 + row_h * 0.5)
                .clamp(0.0, max_scroll)
        } else {
            self.dd_scroll.clamp(0.0, max_scroll)
        };
        // 左对齐到按钮，但别越出面板
        let mut x = btn.left();
        if x + w > bounds.right() - 8.0 {
            x = bounds.right() - 8.0 - w;
        }
        x = x.max(bounds.left() + 8.0);
        let pos = pos2(x, btn.bottom() + 5.0);

        let mut picked: Option<usize> = None;
        // 鼠标是否停在某个带二级菜单的行上（用于悬停展开）
        let mut hovered_sub: Option<usize> = None;
        let mut rect_out = Rect::from_min_size(pos, vec2(w, h));

        egui::Area::new(Id::unique("dd-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                rect_out = rect;
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    Rounding::same(8.0),
                    menu_bg(),
                    Stroke::new(1.0, menu_border()),
                    egui::StrokeKind::Middle,
                );


                let ptr = ui.input(|i| i.pointer.hover_pos()).unwrap_or(pos2(-1.0, -1.0));
                if max_scroll > 0.0 && rect.contains(ptr) {
                    let dy = ui.input(|i| i.smooth_scroll_delta.y);
                    scroll = (scroll - dy * 0.8).clamp(0.0, max_scroll);
                }

                let clip = p.with_clip_rect(rect.shrink(1.0));
                let y0 = rect.top() + pad - scroll;
                for (i, name) in items.iter().enumerate() {
                    let (r, c) = (i / cols, i % cols);
                    let rr = Rect::from_min_size(
                        pos2(rect.left() + 4.0 + c as f32 * item_w, y0 + line_y[r]),
                        vec2(item_w - 4.0, row_h),
                    );
                    rows[i] = rr;
                    // 行尾分隔线
                    if cols == 1 && seps.contains(&r) {
                        let sy = y0 + line_y[r] + row_h + sep_h * 0.5;
                        if sy > rect.top() + 2.0 && sy < rect.bottom() - 2.0 {
                            clip.line_segment(
                                [
                                    pos2(rect.left() + 8.0, sy),
                                    pos2(rect.right() - 8.0, sy),
                                ],
                                Stroke::new(1.0, menu_border()),
                );

                        }
                    }
                    if rr.bottom() < rect.top() + 2.0 || rr.top() > rect.bottom() - 2.0 {
                        continue;
                    }
                    let resp = ui.interact(rr, Id::unique(("dd-row", i)), Sense::click());
                    let on = i == active;
                    if on {
                        clip.rect_filled(rr, Rounding::same(6.0), menu_active_bg());
                    } else if resp.hovered() {
                        clip.rect_filled(rr, Rounding::same(6.0), menu_hover());
                    }
                    let shown = fit_label(&p, name, &font, item_w - 30.0);
                    clip.text(
                        pos2(rr.left() + 8.0, rr.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        font.clone(),
                        if on { blue() } else { text_c() },
                    );
                    // 勾选标记（用矢量画，别指望字体里有 ✓）
                    if checks.contains(&i) {
                        let cx = rr.right() - 11.0;
                        let cy = rr.center().y;
                        let st = Stroke::new(1.6, blue());
                        clip.line_segment([pos2(cx - 4.5, cy), pos2(cx - 1.0, cy + 3.5)], st);
                        clip.line_segment([pos2(cx - 1.0, cy + 3.5), pos2(cx + 5.0, cy - 4.0)], st);
                    }
                    // 带二级菜单的行：右侧画一个指向右的小箭头（矢量画，避免缺字）
                    if arrows.contains(&i) && !checks.contains(&i) {
                        let cx = rr.right() - 9.0;
                        let cy = rr.center().y;
                        let st = Stroke::new(
                            1.4,
                            if on || resp.hovered() { blue() } else { dim_c() },
                        );
                        clip.line_segment([pos2(cx - 2.0, cy - 3.5), pos2(cx + 1.5, cy)], st);
                        clip.line_segment([pos2(cx + 1.5, cy), pos2(cx - 2.0, cy + 3.5)], st);
                    }
                    // 悬停到该行即展开它的二级菜单
                    if submenus.contains(&i) && resp.hovered() {
                        hovered_sub = Some(i);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        picked = Some(i);
                    }
                }
                // 滚动条（贴右侧内缩，避免和卡片边框混成一条线）
                if max_scroll > 0.0 {
                    let track_top = rect.top() + pad;
                    let track_h = h - pad * 2.0;
                    let bar_h = (track_h * (body / total_h)).max(16.0);
                    let t = (scroll / max_scroll).clamp(0.0, 1.0);
                    let y = track_top + t * (track_h - bar_h);
                    p.rect_filled(
                        Rect::from_min_size(pos2(rect.right() - 7.0, y), vec2(3.0, bar_h)),
                        Rounding::same(1.5),
                        dim_c().gamma_multiply(0.8),
                    );
                }
            });

        self.dd_scroll = scroll;
        self.dd_popup = Some(rect_out);
        self.dd_rows = rows;
        // 交给调用方决定展开哪一个二级菜单
        self.dd_hover = hovered_sub;
        picked
    }

    /// 二级菜单：从主页菜单的第 `row` 行向右展开（「发送模式」「方案」共用）。
    /// `checks` 里的下标打勾；返回 (被点中的行下标, 菜单矩形)。
    #[allow(clippy::too_many_arguments)]
    fn sub_menu(
        &mut self,
        ctx: &egui::Context,
        inner: Rect,
        row: usize,
        items: &[String],
        checks: &[usize],
        area: &str,
        empty_hint: &str,
    ) -> (Option<usize>, Rect) {
        let anchor = self.dd_rows.get(row).copied().unwrap_or(Rect::ZERO);
        if anchor == Rect::ZERO || self.dd_popup.is_none() {
            return (None, Rect::ZERO);
        }

        let font = FontId::proportional(12.5);
        let row_h = 22.0;
        let pad = 6.0;
        let mut w = 110.0f32;
        {
            let probe = egui::Painter::new(
                ctx.clone(),
                egui::LayerId::background(),
                Rect::EVERYTHING,
            );
            for it in items {
                let tw = probe
                    .layout_no_wrap(it.clone(), font.clone(), text_c())
                    .size()
                    .x;
                w = w.max(tw + 38.0);
            }
        }
        let w = w.min(200.0);
        let n = items.len().max(1);
        let h = n as f32 * row_h + pad * 2.0;

        let menu = self.dd_popup.unwrap_or(anchor);
        // 优先贴在主页菜单右侧；右边放不下就翻到左侧
        let mut x = menu.right() + 2.0;
        if x + w > inner.right() - 2.0 {
            x = menu.left() - w - 2.0;
        }
        x = x.max(inner.left() + 2.0);
        let mut y = anchor.top() - pad;
        y = y.clamp(inner.top() + 2.0, (inner.bottom() - h - 2.0).max(inner.top() + 2.0));
        let pos = pos2(x, y);

        let mut picked: Option<usize> = None;
        let mut out = Rect::from_min_size(pos, vec2(w, h));

        egui::Area::new(Id::unique(area))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                out = rect;
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    Rounding::same(8.0),
                    menu_bg(),
                    Stroke::new(1.0, menu_border()),
                    egui::StrokeKind::Middle,
                );

                if items.is_empty() {
                    p.text(
                        pos2(rect.left() + 10.0, rect.top() + pad + row_h * 0.5),
                        Align2::LEFT_CENTER,
                        empty_hint,
                        FontId::proportional(12.0),
                        idle_c(),
                    );
                    return;
                }
                for (i, name) in items.iter().enumerate() {
                    let rr = Rect::from_min_size(
                        pos2(rect.left() + 4.0, rect.top() + pad + i as f32 * row_h),
                        vec2(w - 8.0, row_h),
                    );
                    let resp = ui.interact(rr, Id::unique((area, i)), Sense::click());
                    let on = resp.hovered();
                    if on {
                        p.rect_filled(rr, Rounding::same(6.0), menu_hover());
                    }
                    let shown = fit_label(&p, name, &font, w - 40.0);
                    p.text(
                        pos2(rr.left() + 9.0, rr.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        font.clone(),
                        if checks.contains(&i) { blue() } else { text_c() },
                    );
                    // 打勾：用于「当前方案」「已开启的开关」
                    if checks.contains(&i) {
                        let cx = rr.right() - 12.0;
                        let cy = rr.center().y;
                        let st = Stroke::new(1.6, blue());
                        p.line_segment([pos2(cx - 4.5, cy), pos2(cx - 1.0, cy + 3.5)], st);
                        p.line_segment([pos2(cx - 1.0, cy + 3.5), pos2(cx + 5.0, cy - 4.0)], st);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        picked = Some(i);
                    }
                }
            });

        (picked, out)
    }

    /// 「方案」二级菜单：列出 data 目录下的 json 方案，当前项打勾
    fn scheme_menu(&mut self, ctx: &egui::Context, inner: Rect) -> Option<String> {
        let items = if self.schemes.is_empty() {
            config::list_schemes()
        } else {
            self.schemes.clone()
        };
        let checks: Vec<usize> = items
            .iter()
            .position(|s| s == &self.scheme)
            .into_iter()
            .collect();
        let (picked, r) = self.sub_menu(
            ctx,
            inner,
            SCHEME_ROW,
            &items,
            &checks,
            "scheme-menu",
            "data 目录下没有方案",
        );
        self.scheme_r = r;
        picked.map(|i| items[i].clone())
    }

    /// 帮助窗口：启动参数用法（模态浮窗，标题栏带 × 关闭）
    fn help_window(&mut self, ctx: &egui::Context, _inner: Rect) {
        let mut open = self.help_open;
        egui::Window::new("启动参数帮助")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(430.0);
                help_contents(ui);
            });
        self.help_open = open;
    }

    /// 设置面板：行列数、符号大小、打开目录 / 配置文件
    fn settings_panel(&mut self, ctx: &egui::Context, inner: Rect) {
        // 尺寸按内容推导：高 = 标题块 + 行数×行距 + 分隔线区 + 底部按钮 + 下留白
        let pad_l: f32 = 14.0;
        let pad_r: f32 = 12.0;
        let row_step: f32 = 26.0;
        let h = (40.0 + 4.0 * row_step + 10.0 + 24.0 + 6.0).ceil(); // 3 步进行 + 1 热键行
        // 宽 = 各行的最大所需宽度：stepper(标签+控件) / 热键(标签+值) / 三等分按钮
        let step_labels = ["每行列数", "显示行数", "符号大小"];
        let label_max = widest(
            ctx,
            &[step_labels[0], step_labels[1], step_labels[2], "显隐热键"],
            12.5,
        );
        let stepper_w = pad_l + label_max + 20.0 + 96.0 + pad_r;
        let hotkey_w = pad_l
            + 72.0
            + widest(
                ctx,
                &["按下组合键…", "未设置", "Ctrl+Shift+Alt+X"],
                11.5,
            )
            + 30.0
            + pad_r;
        let btn_text_max = widest(ctx, &["程序目录", "配置文件", "方案文件"], 11.5);
        let btn_w = pad_l + 3.0 * (btn_text_max + 10.0) + 12.0 + pad_r;
        let w = stepper_w.max(hotkey_w).max(btn_w).ceil();
        // 贴在左侧，和「菜单」按钮上下对齐
        let mut pos = pos2(self.dd_home_r.left().max(inner.left()), inner.top() + HEADER_H + 4.0);
        if pos.y + h > inner.bottom() {
            pos.y = (inner.bottom() - h).max(inner.top());
        }

        let mut close = false;
        let mut act: Option<u8> = None;
        let mut d_cols = 0;
        let mut d_rows = 0;
        let mut d_px = 0.0f32;
        let (maxc, maxr) = self.limits(ctx);
        let (cols, rows, px) = (self.set.cols, self.set.rows, self.set.glyph_px);
        let mut out = Rect::ZERO;

        egui::Area::new(Id::unique("settings-pop"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                out = rect;
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    Rounding::same(10.0),
                    menu_bg(),
                    Stroke::new(1.0, menu_border()),
                    egui::StrokeKind::Middle,
                );


                p.text(
                    pos2(rect.left() + 14.0, rect.top() + 19.0),
                    Align2::LEFT_CENTER,
                    "设置",
                    FontId::proportional(13.5),
                    text_c(),
                );
                let cr = Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.top() + 19.0),
                    vec2(20.0, 20.0),
                );
                let cresp = ui.interact(cr, Id::unique("set-close"), Sense::click());
                if cresp.hovered() {
                    p.rect_filled(cr, Rounding::same(5.0), menu_hover());
                }
                p.text(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::proportional(14.0),
                    if cresp.hovered() { text_c() } else { dim_c() },
                );
                if cresp.clicked() {
                    close = true;
                }

                let l = rect.left() + 14.0;
                let rgt = rect.right() - 12.0;
                // 标题下的分隔线
                p.line_segment(
                    [pos2(l - 4.0, rect.top() + 32.0), pos2(rgt + 2.0, rect.top() + 32.0)],
                    Stroke::new(1.0, menu_border()),
                );

                let mut y = rect.top() + 40.0;
                let rowsdata = [
                    ("每行列数", "s-cols", format!("{}", cols)),
                    ("显示行数", "s-rows", format!("{}", rows)),
                    ("符号大小", "s-px", format!("{}", px.round() as i32)),
                ];
                for (label, id, val) in rowsdata.iter() {
                    let rr = Rect::from_min_max(pos2(l, y), pos2(rgt, y + 24.0));
                    let d = stepper_row(ui, rr, id, label, val);
                    if d != 0 {
                        match *id {
                            "s-cols" => d_cols = d,
                            "s-rows" => d_rows = d,
                            _ => d_px = if d > 0 { 2.0 } else { -2.0 },
                        }
                    }
                    y += 26.0;
                }

                // 显隐热键：点一下进入录制，按下组合键即生效
                {
                    let rr = Rect::from_min_max(pos2(l, y), pos2(rgt, y + 24.0));
                    p.text(
                        pos2(rr.left(), rr.center().y),
                        Align2::LEFT_CENTER,
                        "显隐热键",
                        FontId::proportional(12.5),
                        text_c(),
                    );
                    let vr = Rect::from_min_max(pos2(l + 72.0, y + 1.0), pos2(rgt, y + 23.0));
                    let resp = ui.interact(vr, Id::unique("s-hk"), Sense::click());
                    p.rect(
                        vr,
                        Rounding::same(6.0),
                        if resp.hovered() { menu_hover() } else { card() },
                        Stroke::new(1.0, menu_border()),
                        egui::StrokeKind::Middle,
                );

                    let txt = if self.hk_armed {
                        "按下组合键…".to_string()
                    } else if self.set.hotkey.is_empty() {
                        "未设置".to_string()
                    } else {
                        self.set.hotkey.clone()
                    };
                    let col = if self.hk_armed {
                        blue()
                    } else if self.set.hotkey.is_empty() {
                        idle_c()
                    } else {
                        text_c()
                    };
                    let shown = fit_label(&p, &txt, &FontId::proportional(11.5), vr.width() - 30.0);
                    p.text(
                        pos2(vr.center().x - 5.0, vr.center().y),
                        Align2::CENTER_CENTER,
                        shown,
                        FontId::proportional(11.5),
                        col,
                    );
                    if !self.set.hotkey.is_empty() && !self.hk_armed {
                        let xr = Rect::from_center_size(
                            pos2(vr.right() - 11.0, vr.center().y),
                            vec2(16.0, 16.0),
                        );
                        let xresp = ui.interact(xr, Id::unique("s-hk-clear"), Sense::click());
                        let xc = if xresp.hovered() { red() } else { dim_c() };
                        let d = 3.0;
                        p.line_segment(
                            [
                                pos2(xr.center().x - d, xr.center().y - d),
                                pos2(xr.center().x + d, xr.center().y + d),
                            ],
                            Stroke::new(1.2, xc),
                );

                        p.line_segment(
                            [
                                pos2(xr.center().x + d, xr.center().y - d),
                                pos2(xr.center().x - d, xr.center().y + d),
                            ],
                            Stroke::new(1.2, xc),
                );

                        if xresp.clicked() {
                            self.set.hotkey.clear();
                            win::set_hotkey(None);
                            self.hk_armed = false;
                            self.need_save = true;
                        }
                    } else if resp.clicked() {
                        self.hk_armed = !self.hk_armed;
                    }
                    y += 26.0;
                }

                // 第二个分隔线 + 最下面一排：程序目录 / 配置文件 / 方案文件
                p.line_segment(
                    [pos2(l - 4.0, y + 4.0), pos2(rgt + 2.0, y + 4.0)],
                    Stroke::new(1.0, menu_border()),
                );

                y += 10.0;
                let bw = (rgt - l - 12.0) / 3.0;
                let names = ["程序目录", "配置文件", "方案文件"];
                let ids = ["s-dir", "s-cfg", "s-sym"];
                for i in 0..3 {
                    let br =
                        Rect::from_min_size(pos2(l + i as f32 * (bw + 6.0), y), vec2(bw, 24.0));
                    if pop_btn(ui, br, ids[i], names[i]) {
                        act = Some(i as u8);
                    }
                }
            });

        self.settings_r = out;

        if d_cols != 0 {
            let v = (self.set.cols as i32 + d_cols).clamp(4, maxc as i32) as usize;
            if v != self.set.cols {
                self.set.cols = v;
                self.page = 0;
                self.need_save = true;
            }
        }
        if d_rows != 0 {
            let v = (self.set.rows as i32 + d_rows).clamp(1, maxr as i32) as usize;
            if v != self.set.rows {
                self.set.rows = v;
                self.page = 0;
                self.need_save = true;
            }
        }
        if d_px != 0.0 {
            let v = (self.set.glyph_px + d_px).clamp(14.0, 40.0);
            if (v - self.set.glyph_px).abs() > 0.1 {
                self.set.glyph_px = v;
                self.clear_tex();
                self.need_save = true;
            }
        }
        match act {
            Some(0) => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(config::exe_dir())
                    .spawn();
            }
            Some(1) => {
                let _ = std::process::Command::new("notepad.exe")
                    .arg(&self.set_path)
                    .spawn();
            }
            Some(2) => {
                let _ = std::process::Command::new("notepad.exe")
                    .arg(&self.cfg_path)
                    .spawn();
            }
            _ => {}
        }
        if close {
            self.settings_open = false;
        }
    }

    /// 网格大小菜单：点标题栏的 “13 × 6” 弹出，边点边生效
    fn grid_menu(&mut self, ctx: &egui::Context, inner: Rect) {
        // 尺寸按内容推导：高 = 上留白 + 行数×行距 + 下留白；宽 = 标签 + 控件区 + 左右边距
        let pad_l: f32 = 14.0;
        let pad_r: f32 = 12.0;
        let row_step: f32 = 26.0;
        let h = (12.0 + 2.0 * row_step + 8.0).ceil(); // 列数、行数两行
        let label_max = widest(ctx, &["列数", "行数"], 12.5);
        let w = (pad_l + label_max + 20.0 + 96.0 + pad_r).ceil();
        let mut pos = pos2(self.grid_btn_r.right() - w, self.grid_btn_r.bottom() + 5.0);
        pos.x = pos.x.max(inner.left() + 4.0);
        if pos.y + h > inner.bottom() - 2.0 {
            pos.y = (inner.bottom() - h - 2.0).max(inner.top() + 2.0);
        }

        let (maxc, maxr) = self.limits(ctx);
        let (cols, rows) = (self.set.cols, self.set.rows);
        let mut d_cols = 0;
        let mut d_rows = 0;
        let mut out = Rect::ZERO;

        egui::Area::new(Id::unique("grid-pop"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                out = rect;
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    Rounding::same(10.0),
                    menu_bg(),
                    Stroke::new(1.0, menu_border()),
                    egui::StrokeKind::Middle,
                );

                let l = rect.left() + 14.0;
                let rgt = rect.right() - 12.0;
                let mut y = rect.top() + 12.0;
                for (label, id, val) in [
                    ("列数", "g-cols", format!("{}", cols)),
                    ("行数", "g-rows", format!("{}", rows)),
                ] {
                    let rr = Rect::from_min_max(pos2(l, y), pos2(rgt, y + 24.0));
                    let d = stepper_row(ui, rr, id, label, &val);
                    if d != 0 {
                        if id == "g-cols" {
                            d_cols = d;
                        } else {
                            d_rows = d;
                        }
                    }
                    y += 26.0;
                }
            });

        self.grid_menu_r = out;

        if d_cols != 0 {
            let v = (self.set.cols as i32 + d_cols).clamp(4, maxc as i32) as usize;
            if v != self.set.cols {
                self.set.cols = v;
                self.page = 0;
                self.need_save = true;
            }
        }
        if d_rows != 0 {
            let v = (self.set.rows as i32 + d_rows).clamp(1, maxr as i32) as usize;
            if v != self.set.rows {
                self.set.rows = v;
                self.page = 0;
                self.need_save = true;
            }
        }
    }

    /// 符号右键菜单：复制 / 收藏（已收藏则显示「取消收藏」）
    fn symbol_menu(&mut self, ctx: &egui::Context, inner: Rect) {
        let Some((at, sym, name)) = self.ctx_menu.clone() else {
            return;
        };
        let fav = self.set.is_fav(&sym);
        let labels = [
            "复制 符号",
            "复制 符号名",
            if fav { "取消收藏" } else { "加入收藏" },
        ];
        // 尺寸按内容推导：宽 = 最长一行文字 + 文字左右留白；高 = 行数×行距 + 分隔线 + 上下留白
        let row_h = 26.0;
        let sep_h = 9.0;
        let w = (26.0 + widest(ctx, &labels, 12.5)).ceil();
        // 三行菜单 + 一条分隔线（在「复制符号名」与「加入收藏」之间）
        let h = 10.0 + row_h * 3.0 + sep_h;
        let mut pos = at;
        if pos.x + w > inner.right() - 6.0 {
            pos.x = inner.right() - 6.0 - w;
        }
        if pos.y + h > inner.bottom() - 4.0 {
            pos.y = inner.bottom() - 4.0 - h;
        }
        pos.x = pos.x.max(inner.left() + 6.0);
        pos.y = pos.y.max(inner.top() + 6.0);

        // 每行的 y 偏移：第二行之后插入一条分隔线
        let row_y = |i: usize| -> f32 { 5.0 + i as f32 * row_h + if i >= 2 { sep_h } else { 0.0 } };
        let mut act: Option<u8> = None;
        let mut out = Rect::ZERO;

        egui::Area::new(Id::unique("sym-ctx"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                out = rect;
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    Rounding::same(8.0),
                    menu_bg(),
                    Stroke::new(1.0, menu_border()),
                    egui::StrokeKind::Middle,
                );

                for (i, lb) in labels.iter().enumerate() {
                    let rr = Rect::from_min_size(
                        pos2(rect.left() + 4.0, rect.top() + row_y(i)),
                        vec2(w - 8.0, row_h),
                    );
                    let resp = ui.interact(rr, Id::unique(("ctx-row", i)), Sense::click());
                    if resp.hovered() {
                        p.rect_filled(rr, Rounding::same(6.0), menu_hover());
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    p.text(
                        pos2(rr.left() + 9.0, rr.center().y),
                        Align2::LEFT_CENTER,
                        *lb,
                        FontId::proportional(12.5),
                        text_c(),
                    );
                    if resp.clicked() {
                        act = Some(i as u8);
                    }
                }
                // 分隔线：在「复制符号名」与「加入收藏」之间
                let sy = rect.top() + row_y(2) - 3.0;
                p.line_segment(
                    [pos2(rect.left() + 7.0, sy), pos2(rect.right() - 7.0, sy)],
                    Stroke::new(1.0, menu_border()),
                );

            });

        self.ctx_r = out;

        match act {
            Some(0) => {
                win::set_clipboard(&sym);
                self.toast = Some(Toast::with_sym(&sym, "已复制"));
                self.ctx_menu = None;
            }
            Some(1) => {
                // 复制符号名：与悬停框第二行一致的中文说明
                win::set_clipboard(&name);
                self.toast = Some(Toast::text(format!("已复制符号名 {}", name)));
                self.ctx_menu = None;
            }
            Some(2) => {
                let now = self.set.toggle_fav(&sym);
                if self.fav && !now {
                    // 在收藏夹里取消收藏，立刻从列表里消失
                    self.dirty = true;
                }
                self.toast = Some(Toast::with_sym(
                    &sym,
                    if now { "已收藏" } else { "已取消收藏" },
                ));
                self.ctx_menu = None;
                self.need_save = true;
            }
            _ => {}
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, area: Rect) {
        let (cols, rows) = self.page_metrics(area.height(), area.width());
        let per_page = (cols * rows).max(1);
        self.per_page = per_page;
        let n = self.shown.len();
        let pages = ((n + per_page - 1) / per_page).max(1);
        if self.page >= pages {
            self.page = pages - 1;
        }
        let start = self.page * per_page;
        let end = ((self.page + 1) * per_page).min(n);
        let total_w = cols as f32 * CELL + (cols as f32 - 1.0) * GAP;
        let left = area.center().x - total_w / 2.0;
        let p = ui.painter().clone();

        if n == 0 {
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                if self.query.trim().is_empty() {
                    if self.fav {
                        "右击符号 → 收藏，就会出现在这里"
                    } else if self.home {
                        "点过的符号会留在这里"
                    } else {
                        "没有匹配的符号"
                    }
                } else {
                    "没有匹配的符号"
                },
                FontId::proportional(12.5),
                dim_c(),
            );
            return;
        }

        let mut clicked: Option<String> = None;
        let mut ctx_hit: Option<(egui::Pos2, String, String)> = None;
        for idx in start..end {
            let k = idx - start;
            let cx = k % cols;
            let cy = k / cols;
            let r = Rect::from_min_size(
                pos2(
                    left + cx as f32 * (CELL + GAP),
                    area.top() + cy as f32 * (CELL + GAP),
                ),
                vec2(CELL, CELL),
            );
            if r.bottom() > area.bottom() + 1.0 {
                break;
            }
            let resp = ui.interact(
                r,
                Id::unique(("sym", self.cat, self.cur_sub(), self.page, self.set.cols, idx)),
                Sense::click(),
            );
            let sym = self.shown[idx].sym.clone();
            let fill = if resp.hovered() { hover_bg() } else { card() };
            let stroke = if resp.hovered() { blue() } else { border() };
            p.rect(r, Rounding::same(8.0), fill, Stroke::new(1.0, stroke), egui::StrokeKind::Middle);
            let g = Rect::from_center_size(r.center(), vec2(self.set.glyph_px, self.set.glyph_px));
            match self.glyph_tex(ctx, &sym) {
                Some(tid) => {
                    p.image(
                        tid,
                        g,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    p.text(
                        g.center(),
                        Align2::CENTER_CENTER,
                        &sym,
                        FontId::proportional(18.0),
                        text_c(),
                    );
                }
            }
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                // 悬停提示：tooltip_delay 已设为 0，鼠标一进入符号即刻弹出；
                // 移到别的符号自动换内容，移出符号由 egui 自动收起。
                // 只有真正悬停的这 1 个符号才构造/克隆这些字段，别让整页符号每帧都白做一遍。
                let nm = tip_names(&self.shown[idx].names);
                let cp = self.shown[idx].cp.clone();
                let fav_mark = self.set.is_fav(&sym);
                if self.cat_paths.is_none() {
                    self.cat_paths = Some(build_cat_paths(&self.cfg));
                }
                let paths = self
                    .cat_paths
                    .as_ref()
                    .and_then(|m| m.get(&sym))
                    .cloned()
                    .unwrap_or_default();
                if !cp.is_empty() || !nm.is_empty() || !paths.is_empty() {
                    resp.clone().on_hover_ui(move |ui| {
                        tip_contents(ui, &cp, &nm, fav_mark, &paths);
                    });
                }
            }
            if resp.secondary_clicked() {
                // 右击：在光标处弹「复制符号 / 复制符号名 / 加入收藏」
                let at = resp.interact_pointer_pos().unwrap_or(r.center());
                let desc = tip_names(&self.shown[idx].names).join(" / ");
                ctx_hit = Some((at, sym.to_string(), desc));
            }
            // 双击发送（默认）还是单击发送，由主页菜单里的「双击发送」决定
            let fire = if self.set.dbl {
                resp.double_clicked()
            } else {
                resp.clicked()
            };
            if fire {
                clicked = Some(sym.to_string());
            }
        }
        if ctx_hit.is_some() {
            self.ctx_menu = ctx_hit;
        }
        if let Some(s) = clicked {
            if !self.swallow_click {
                self.insert(ctx, &s);
            }
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        let p = ui.painter().clone();
        let cy = rect.center().y;
        let font = FontId::proportional(11.0);
        let pages = self.pages();
        let pager = format!("{} / {}", self.page + 1, pages);

        // 左下角：‹ 页码 ›
        let mut x = rect.left();
        for left in [true, false] {
            if !left {
                // 页码夹在两个箭头之间
                let tw = p
                    .layout_no_wrap(pager.clone(), font.clone(), text_c())
                    .size()
                    .x;
                p.text(
                    pos2(x + 1.0, cy),
                    Align2::LEFT_CENTER,
                    &pager,
                    font.clone(),
                    dim_c(),
                );
                x += tw + 3.0;
            }
            let r = Rect::from_center_size(pos2(x + 8.0, cy), vec2(16.0, 16.0));
            let resp = ui.interact(r, Id::unique(("ft-nav", left)), Sense::click());
            if resp.hovered() {
                p.rect_filled(r, Rounding::same(4.0), hover_bg());
            }
            self.chevron(
                &p,
                r.center(),
                6.5,
                left,
                if resp.hovered() { text_c() } else { dim_c() },
            );
            if resp.clicked() {
                self.turn_page(if left { -1 } else { 1 });
            }
            x += 18.0;
        }

        // 中间：将要接收符号的进程名（有图标就在前面放一枚；没捕获到目标时连图标一起不画）
        let no_target = self.proc_name.is_empty();
        let label = if no_target {
            "未捕获目标窗口".to_string()
        } else {
            self.proc_name.clone()
        };
        let maxw = rect.width() * 0.5;
        let shown = fit_label(&p, &label, &font, maxw);
        let tw = p
            .layout_no_wrap(shown.clone(), font.clone(), text_c())
            .size()
            .x;
        let icon_w = if self.proc_icon.is_some() && !no_target {
            20.0
        } else {
            0.0
        };
        let start = rect.center().x - (tw + icon_w) / 2.0;
        if !no_target {
            if let Some(t) = &self.proc_icon {
                // 对齐到物理像素，避免半像素位置把边缘再啃掉一点
                let ppp = ui.ctx().pixels_per_point();
                let snap = |v: f32| (v * ppp).round() / ppp;
                let il = snap(start);
                let it = snap(cy - 8.0);
                let ir = Rect::from_min_max(pos2(il, it), pos2(il + 16.0, it + 16.0));
                p.image(
                    t.id(),
                    ir,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        p.text(
            pos2(start + icon_w, cy),
            Align2::LEFT_CENTER,
            shown,
            font.clone(),
            if no_target { idle_c() } else { dim_c() },
        );

        let live = match &self.toast {
            Some(t) if t.at.elapsed() < Duration::from_millis(1100) => {
                Some((t.sym.clone(), t.text.clone()))
            }
            _ => None,
        };
        match live {
            Some((Some(sym), text)) => {
                // 符号走彩色字形纹理（UI 字体没有 emoji 字形），排在最前
                let g = 13.0;
                let gap = 3.0;
                let ppp = ctx.pixels_per_point().max(1.0);
                let size_px = ((g * ppp * 1.7).ceil() as u32).clamp(24, 128);
                let tid = self.glyph_tex_px(ctx, &sym, size_px);
                let w_txt = p
                    .layout_no_wrap(text.clone(), font.clone(), dim_c())
                    .size()
                    .x;
                match tid {
                    Some(tid) => {
                        let x0 = rect.right() - (g + gap + w_txt);
                        p.image(
                            tid,
                            Rect::from_center_size(pos2(x0 + g / 2.0, cy), vec2(g, g)),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        p.text(
                            pos2(x0 + g + gap, cy),
                            Align2::LEFT_CENTER,
                            text,
                            font.clone(),
                            dim_c(),
                        );
                    }
                    None => {
                        p.text(
                            pos2(rect.right(), cy),
                            Align2::RIGHT_CENTER,
                            text,
                            font.clone(),
                            dim_c(),
                        );
                    }
                }
            }
            Some((None, text)) => {
                p.text(
                    pos2(rect.right(), cy),
                    Align2::RIGHT_CENTER,
                    text,
                    font.clone(),
                    dim_c(),
                );
            }
            None => {
                p.text(
                    pos2(rect.right(), cy),
                    Align2::RIGHT_CENTER,
                    format!("{} - {}", self.shown.len(), self.title),
                    font,
                    dim_c(),
                );
            }
        }
    }

    fn pages(&self) -> usize {
        let per = self.per_page.max(1);
        ((self.shown.len() + per - 1) / per).max(1)
    }

    fn turn_page(&mut self, delta: i32) {
        let page = self.page as i32 + delta;
        if page >= 0 {
            self.page = page as usize;
        }
    }

    // ---------------- 输入 ----------------

    fn insert(&mut self, ctx: &egui::Context, sym: &str) {
        self.set.push_recent(sym);
        let me = self.hwnd.0 as isize;
        let mut sent = false;
        if self.target != 0 && self.target != me {
            let h = HWND(self.target as *mut _);
            win::force_foreground(h);
            std::thread::sleep(Duration::from_millis(28));
            sent = win::send_unicode(sym);
        }
        if sent {
            // 命中目标窗口；开了“剪贴板”就再写一份到系统剪贴板
            if self.set.clipboard {
                win::set_clipboard(sym);
                self.toast = Some(Toast::with_sym(sym, "已输入 · 已复制"));
            } else {
                self.toast = Some(Toast::with_sym(sym, "已输入"));
            }
        } else {
            win::set_clipboard(sym);
            let _ = ctx;
            self.toast = Some(Toast::with_sym(sym, "已复制"));
        }
        self.dirty = true;
        self.need_save = true;
        // 「发后退出」：把符号送出去就关掉面板
        if self.set.exit_after {
            self.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn save(&mut self) {
        if let Some(r) = win::get_rect(self.hwnd) {
            self.set.pos = Some([r.left, r.top]);
        }
        config::save_settings(&self.set_path, &self.set);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 关掉 winit 给无边框窗口自动加的原生阴影：它会在窗口顶边留一条 1px 线（顶边“条条”），
        // 而且用户要求不要阴影。0.28 没有这个行为，0.38 的 egui-winit 才会默认打开。
        if !self.shadow_disabled {
            #[cfg(target_os = "windows")]
            if let Some(window) = frame.winit_window() {
                use winit::platform::windows::WindowExtWindows;
                window.set_undecorated_shadow(false);
                self.shadow_disabled = true;
            }
        }

        // 0.38 起窗口隐藏时不再调用 ui()，全局热键轮询必须放 logic()
        if win::HOTKEY_HIT.swap(false, std::sync::atomic::Ordering::Relaxed) {
            win::toggle();
            if win::VISIBLE.load(std::sync::atomic::Ordering::Relaxed) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }

        // 隐藏启动协调：定位窗口、收后台字形/进程结果、门禁齐了再请求隐藏绘制
        self.ensure_window(ctx);
        if win::starting() && win::hwnd_valid() && win::is_shown(self.hwnd) {
            win::finish_startup();
            trace::mark("window first shown");
        }
        self.drain_proc(ctx);
        if !self.boot.requested {
            self.boot.requested = true;
            self.request_boot_glyphs(ctx);
        }
        if self.glyphs.is_none() {
            // 趁后台预热字形时把 UI 线程渲染器也建好，避免首次翻页再付初始化开销
            self.glyphs = glyph::GlyphRenderer::new();
            trace::mark(&format!("ui glyph renderer ready={}", self.glyphs.is_some()));
        }
        if !self.boot.waited {
            // 首帧 ui 前等后台字形就绪：这样首帧直接画完整界面，由 eframe
            // post_rendering 唯一一次显示窗口，避免先短暂显示再隐藏造成焦点闪烁。
            self.boot.waited = true;
            let deadline = Instant::now() + Duration::from_millis(300);
            self.drain_prefetch(ctx);
            while !self.boot.required.is_empty() && Instant::now() < deadline {
                if !self.positioned {
                    self.ensure_window(ctx);
                }
                std::thread::sleep(Duration::from_millis(1));
                self.drain_prefetch(ctx);
            }
            if !self.boot.required.is_empty() {
                trace::mark(&format!(
                    "boot glyph wait timeout left={}",
                    self.boot.required.len()
                ));
                self.boot.required.clear();
            } else {
                trace::mark("boot glyphs ready");
                if let Some((touched, total, ws_kb)) = glyph::mapped_font_status() {
                    trace::mark(&format!(
                        "mmap font resident={touched}/{total} pages working_set={ws_kb}KB"
                    ));
                }
                // 首屏字形已全部收齐：释放 worker 线程与各自渲染器
                self.prefetch = None;
            }
        }
        self.drain_prefetch(ctx);
        self.update_target();

        if win::starting() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(90));
        }
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if root_ui.ctx().cumulative_frame_nr() == 2 {
            if let Some(Some(font)) = CJK_FONT.get() {
                trace::mark(&format!(
                    "mmap cjk resident={}/{} pages",
                    font.resident_pages(),
                    font.total_pages()
                ));
            }
        }
        let ctx_clone = root_ui.ctx().clone();
        let ctx = &ctx_clone;
        // 定时唤醒：窗口隐藏时也要靠它轮询全局热键
        ctx.request_repaint_after(Duration::from_millis(90));

        // 主题变了就刷新 egui 自带控件（搜索框、提示气泡）的配色
        if self.theme_applied != Some(dark()) {
            self.theme_applied = Some(dark());
            apply_visuals(ctx, dark());
        }

        self.ensure_window(ctx);

        if win::hwnd_valid() {
            // 让热键线程的“当前是否显示”与真实窗口状态一致（例如用户从任务栏最小化了）
            win::VISIBLE.store(win::is_shown(self.hwnd), std::sync::atomic::Ordering::Relaxed);
        }

        // 录制显隐热键：用 egui 的按键事件（比轮询物理键可靠）
        if self.hk_armed {
            let evs = ctx.input(|i| i.events.clone());
            for e in evs {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = e
                {
                    if key == egui::Key::Escape {
                        self.hk_armed = false;
                        break;
                    }
                    let Some(vk) = key_to_vk(key) else { continue };
                    if !(modifiers.ctrl || modifiers.alt || modifiers.shift) {
                        continue; // 必须带修饰键
                    }
                    let hk = win::Hotkey {
                        ctrl: modifiers.ctrl,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        win: false,
                        vk,
                    };
                    self.set.hotkey = win::hotkey_to_string(Some(hk));
                    win::set_hotkey(Some(hk));
                    self.hk_armed = false;
                    self.need_save = true;
                    ctx.request_repaint();
                    break;
                }
            }
        }

        // Esc：有关着的东西先关（下拉/右键菜单/设置面板），都没有就退出程序。
        // 隐藏面板走显隐热键或主页菜单；录制热键时 Esc 只取消录制，不往下走。
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !self.hk_armed {
            if self.mode_open {
                self.mode_open = false;
            } else if self.scheme_open {
                self.scheme_open = false;
            } else if self.dd_open.take().is_some() {
                self.dd_popup = None;
            } else if self.ctx_menu.take().is_some() {
                self.ctx_r = Rect::ZERO;
            } else if self.settings_open {
                self.settings_open = false;
            } else if self.help_open {
                self.help_open = false;
            } else {
                self.save();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // 1：切换爱心（常用 / 收藏夹）；2 / 3：打开一级、二级分类（搜索框有焦点时不抢键）
        let editing = ctx.memory(|m| m.focused().is_some());
        if !editing && !self.hk_armed && !self.collapsed {
            if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
                self.toggle_fav();
                self.dd_open = None;
                self.dd_popup = None;
                self.scheme_open = false;
                self.mode_open = false;
                if self.settings_open {
                    self.settings_open = false;
                }
                ctx.request_repaint();
            }
            for (key, which) in [(egui::Key::Num2, 0u8), (egui::Key::Num3, 1u8)] {
                if ctx.input(|i| i.key_pressed(key)) {
                    self.dd_open = if self.dd_open == Some(which) {
                        None
                    } else {
                        Some(which)
                    };
                    self.dd_scroll = -1.0;
                    self.scheme_open = false;
                    self.mode_open = false;
                    if self.settings_open {
                        self.settings_open = false;
                    }
                    ctx.request_repaint();
                }
            }
        }

        // 「发送模式」「方案」两个二级菜单都是悬停展开的：鼠标离开该行与它的二级菜单后自动收起
        if self.dd_open == Some(2) && (self.mode_open || self.scheme_open) {
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                let on_row = |row: usize| {
                    self.dd_rows
                        .get(row)
                        .map(|r| r.expand(3.0).contains(pos))
                        .unwrap_or(false)
                };
                if self.mode_open && !on_row(MODE_ROW) && !self.mode_r.expand(3.0).contains(pos) {
                    self.mode_open = false;
                }
                if self.scheme_open && !on_row(SCHEME_ROW) && !self.scheme_r.expand(3.0).contains(pos) {
                    self.scheme_open = false;
                }
            }
        }

        // 点下拉与按钮之外 → 关闭下拉（用上一帧的矩形，够用）
        if self.dd_open.is_some() && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                let inside = self
                    .dd_popup
                    .map(|r| r.expand(2.0).contains(pos))
                    .unwrap_or(false)
                    || self.dd_cat_r.expand(1.0).contains(pos)
                    || self.dd_sub_r.expand(1.0).contains(pos)
                    || self.dd_home_r.expand(1.0).contains(pos)
                    || (self.scheme_open && self.scheme_r.expand(2.0).contains(pos))
                    || (self.mode_open && self.mode_r.expand(2.0).contains(pos));
                if !inside {
                    self.dd_open = None;
                    self.dd_popup = None;
                    self.scheme_open = false;
                    self.mode_open = false;
                    // 关闭下拉的这次点击不再传给符号网格，否则会顺手打出一个符号
                    self.swallow_click = true;
                }
            }
        }

        // 点设置面板之外 → 关掉它（同样吞掉这一下点击）
        if self.settings_open && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                let inside = self.settings_r.expand(2.0).contains(pos)
                    || self.dd_home_r.expand(1.0).contains(pos);
                if !inside {
                    self.settings_open = false;
                    self.swallow_click = true;
                }
            }
        }

        // 点网格菜单之外 → 关掉它
        if self.grid_open && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !self.grid_menu_r.expand(2.0).contains(pos)
                    && !self.grid_btn_r.expand(1.0).contains(pos)
                {
                    self.grid_open = false;
                }
            }
        }

        // 点右键菜单之外 → 关掉它（右击别的符号会在网格里换成新菜单）
        if self.ctx_menu.is_some() && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !self.ctx_r.expand(2.0).contains(pos) {
                    self.ctx_menu = None;
                }
            }
        }
        // 折叠时不留浮层
        if self.collapsed {
            self.grid_open = false;
            self.ctx_menu = None;
            self.scheme_open = false;
            self.mode_open = false;
        }

        // 滚轮翻页：用原始 MouseWheel 事件，避免 smooth_scroll_delta 在后续帧残留导致一次滚两页
        let (line_steps, point_dy) = ctx.input(|i| {
            let mut lines = 0i32;
            let mut pts = 0.0f32;
            for e in &i.events {
                if let egui::Event::MouseWheel { unit, delta, .. } = e {
                    match unit {
                        egui::MouseWheelUnit::Line => lines += delta.y.round() as i32,
                        egui::MouseWheelUnit::Page => lines += (delta.y * 3.0).round() as i32,
                        egui::MouseWheelUnit::Point => pts += delta.y,
                    }
                }
            }
            (lines, pts)
        });
        if self.dd_open.is_none() {
            if line_steps != 0 {
                for _ in 0..line_steps.abs() {
                    self.turn_page(if line_steps > 0 { -1 } else { 1 });
                }
                self.wheel_acc = 0.0;
                self.last_wheel_at = Instant::now();
            } else if point_dy.abs() > 0.0 {
                self.wheel_acc += point_dy;
                let now = Instant::now();
                if self.wheel_acc.abs() >= 8.0
                    && now.duration_since(self.last_wheel_at) >= Duration::from_millis(120)
                {
                    self.turn_page(if self.wheel_acc > 0.0 { -1 } else { 1 });
                    self.wheel_acc = 0.0;
                    self.last_wheel_at = now;
                }
            }
        }

        // PageUp / ↑ 上一页，PageDown / ↓ 下一页（物理键轮询，面板可见即可，不依赖 egui 焦点）
        let d = win::PAGE_DELTA.swap(0, Ordering::Relaxed) as i32;
        if d != 0
            && !self.hk_armed
            && !self.collapsed
            && !ctx.text_edit_focused()
            && self.dd_open.is_none()
        {
            self.turn_page(d);
            ctx.request_repaint();
        }

        // 折叠成一条标题栏时不留下拉（没有空间展示）
        if self.collapsed && self.dd_open.is_some() {
            self.dd_open = None;
            self.dd_popup = None;
        }

        // 行列数 / 折叠状态决定窗口大小（启动时也生效）
        let want = panel_size(self.set.cols, self.set.rows, self.collapsed);
        if !self.size_synced && self.positioned && win::hwnd_valid() {
            if let Some(r) = win::get_rect(self.hwnd) {
                self.size_synced = true;
                let ppp = ctx.pixels_per_point().max(1.0);
                let aw = r.right - r.left;
                let ah = r.bottom - r.top;
                let ew = (want.x * ppp).round() as i32;
                let eh = (want.y * ppp).round() as i32;
                if (aw - ew).abs() > 2 || (ah - eh).abs() > 2 {
                    self.win_size = (want.x, want.y);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
                    self.clamp_at = Some(Instant::now() + Duration::from_millis(160));
                }
            }
        }
        if (self.win_size.0 - want.x).abs() > 0.5 || (self.win_size.1 - want.y).abs() > 0.5 {
            self.win_size = (want.x, want.y);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
            // 变大后可能顶出屏幕，等窗口真正改完再拉回来
            self.clamp_at = Some(Instant::now() + Duration::from_millis(160));
        }
        if let Some(t) = self.clamp_at {
            if Instant::now() >= t {
                self.clamp_at = None;
                if win::hwnd_valid() {
                    win::clamp_work_area(self.hwnd);
                }
            }
        }
        if self.need_save && self.last_save.elapsed() > Duration::from_secs(3) {
            self.need_save = false;
            self.save();
        }
        if self.dirty {
            self.rebuild();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(root_ui, |ui| {
                let full = ui.max_rect();
                let panel = full.shrink(EDGE);
                ui.painter().rect_filled(panel, Rounding::same(12.0), bg());
                ui.painter()
                    .rect_stroke(panel, Rounding::same(12.0), Stroke::new(1.0, border()), egui::StrokeKind::Inside);

                let inner = panel.shrink(PAD);
                let band = Rect::from_min_max(
                    pos2(panel.left(), full.top()),
                    pos2(panel.right(), inner.top()),
                );
                self.drag_area(ui, band, "top-band");
                let head = Rect::from_min_size(inner.min, vec2(inner.width(), HEADER_H));
                self.header(ui, ctx, head);
                if self.collapsed {
                    return;
                }
                let y = head.max.y + HEAD_GAP;
                let grid_rect = Rect::from_min_max(
                    pos2(inner.left(), y),
                    pos2(inner.right(), inner.bottom() - FOOTER_H - FOOT_GAP),
                );
                self.grid(ui, ctx, grid_rect);
                let foot = Rect::from_min_size(
                    pos2(inner.left(), inner.bottom() - FOOTER_H),
                    vec2(inner.width(), FOOTER_H),
                );
                self.footer(ui, ctx, foot);

                // 下拉列表（独立图层，所以画在网格上面也不会被抢点击）
                if let Some(which) = self.dd_open {
                    let bottom = inner.bottom() - FOOTER_H - 2.0;
                    if which == 2 {
                        // 主页菜单：常用 / 收藏夹 ┃ 复位位置 / 深浅色 ┃ 置顶 / 发送模式 ┃ 方案 / 帮助 / 设置…
                        let items = vec![
                            "常用符号".to_string(),
                            "收藏夹".to_string(),
                            "复位位置".to_string(),
                            if dark() {
                                "浅色模式".to_string()
                            } else {
                                "深色模式".to_string()
                            },
                            "置顶".to_string(),
                            "发送模式".to_string(),
                            "方案".to_string(),
                            "帮助".to_string(),
                            "设置…".to_string(),
                        ];
                        let mut checks = Vec::new();
                        if self.set.topmost {
                            checks.push(4);
                        }
                        let picked = self.dd_menu(
                            ctx,
                            self.dd_home_r,
                            &items,
                            usize::MAX,
                            bottom,
                            inner,
                            false,
                            &[1, 3, 5],
                            &checks,
                            &[MODE_ROW, SCHEME_ROW],
                            &[MODE_ROW, SCHEME_ROW],
                        );
                        // 悬停到带二级菜单的行 → 展开它，同时收起另一个
                        match self.dd_hover {
                            Some(MODE_ROW) => {
                                self.scheme_open = false;
                                self.mode_open = true;
                            }
                            Some(SCHEME_ROW) => {
                                self.mode_open = false;
                                if !self.scheme_open {
                                    self.schemes = config::list_schemes();
                                    self.scheme_open = true;
                                }
                            }
                            _ => {}
                        }
                        if let Some(i) = picked {
                            if i == MODE_ROW || i == SCHEME_ROW {
                                // 「发送模式」「方案」：悬停即展开二级菜单；
                                // 点击时保持展开，不切换也不收起
                            } else {
                            self.dd_open = None;
                            self.dd_popup = None;
                            self.scheme_open = false;
                            self.mode_open = false;
                            match i {
                                0 => {
                                    self.home = true;
                                    self.fav = false;
                                    self.set.home = true;
                                    self.set.fav = false;
                                    self.page = 0;
                                    self.dirty = true;
                                    self.need_save = true;
                                }
                                1 => {
                                    // 收藏夹：与左上角红心等效，直接切到收藏视图
                                    self.fav = true;
                                    self.home = false;
                                    self.set.fav = true;
                                    self.set.home = false;
                                    if !self.query.is_empty() {
                                        self.query.clear();
                                    }
                                    self.page = 0;
                                    self.dirty = true;
                                    self.need_save = true;
                                }
                                2 => {
                                    // 复位位置：回到右下角
                                    let ppp = ctx.pixels_per_point();
                                    win::place_bottom_right(
                                        self.hwnd,
                                        (self.win_size.0 * ppp).round() as i32,
                                        (self.win_size.1 * ppp).round() as i32,
                                        (18.0 * ppp) as i32,
                                    );
                                    self.set.pos = None;
                                    self.need_save = true;
                                }
                                3 => {
                                    let on = !dark();
                                    set_dark(on);
                                    self.set.dark = on;
                                    self.clear_tex(); // 字形纹理按主题重画
                                    self.need_save = true;
                                    ctx.request_repaint();
                                }
                                4 => {
                                    self.set.topmost = !self.set.topmost;
                                    win::set_topmost(self.set.topmost);
                                    self.need_save = true;
                                }
                                7 => {
                                    self.help_open = true;
                                    self.settings_open = false;
                                }
                                _ => {
                                    self.settings_open = true;
                                    self.help_open = false;
                                }
                            }
                            }
                        }
                    } else {
                        let (items, active, btn) = if which == 0 {
                            (self.cat_items(), self.cat, self.dd_cat_r)
                        } else {
                            let items = self.sub_items();
                            let active = self.cur_sub().min(items.len().saturating_sub(1));
                            (items, active, self.dd_sub_r)
                        };
                        if let Some(i) =
                            self.dd_menu(ctx, btn, &items, active, bottom, inner, which == 1, &[], &[], &[], &[])
                        {
                            if which == 0 {
                                self.cat = i;
                                if i == 0 {
                                    self.set.sub_all = 0;
                                }
                                self.set.cat = i;
                            } else {
                                self.set_cur_sub(i);
                            }
                            self.home = false;
                            self.fav = false;
                            self.set.home = false;
                            self.set.fav = false;
                            self.dd_open = None;
                            self.dd_popup = None;
                            self.scheme_open = false;
                            self.mode_open = false;
                            self.page = 0;
                            if !self.query.is_empty() {
                                self.query.clear();
                            }
                            self.dirty = true;
                            self.need_save = true;
                        }
                    }
                }

                // 「发送模式」二级菜单：贴在主页菜单的「发送模式」行右侧
                if self.dd_open == Some(2) && self.mode_open {
                    let items = vec![
                        "剪贴板".to_string(),
                        "双击发送".to_string(),
                        "发后退出".to_string(),
                    ];
                    let mut checks = Vec::new();
                    if self.set.clipboard {
                        checks.push(0);
                    }
                    if self.set.dbl {
                        checks.push(1);
                    }
                    if self.set.exit_after {
                        checks.push(2);
                    }
                    let (picked, r) = self.sub_menu(
                        ctx,
                        inner,
                        MODE_ROW,
                        &items,
                        &checks,
                        "mode-menu",
                        "没有可选项",
                    );
                    self.mode_r = r;
                    if let Some(i) = picked {
                        match i {
                            0 => self.set.clipboard = !self.set.clipboard,
                            1 => self.set.dbl = !self.set.dbl,
                            _ => self.set.exit_after = !self.set.exit_after,
                        }
                        // 开关可以连续点，菜单保持展开
                        self.need_save = true;
                        ctx.request_repaint();
                    }
                }

                // 「方案」二级菜单：贴在主页菜单的「方案」行右侧
                if self.dd_open == Some(2) && self.scheme_open {
                    if let Some(name) = self.scheme_menu(ctx, inner) {
                        self.scheme_open = false;
                        self.mode_open = false;
                        self.dd_open = None;
                        self.dd_popup = None;
                        self.switch_scheme(&name);
                    }
                }

                // 设置面板（独立图层，浮在最上面）
                if self.settings_open {
                    self.settings_panel(ctx, inner);
                }
                // 帮助窗口（启动参数用法）
                if self.help_open {
                    self.help_window(ctx, inner);
                }
                // 网格大小菜单
                if self.grid_open {
                    self.grid_menu(ctx, inner);
                }
                // 符号右键菜单，永远画在最上层
                if self.ctx_menu.is_some() {
                    self.symbol_menu(ctx, inner);
                }
            });

        // 关闭下拉的那次点击，等鼠标松开后解除“吞掉”状态
        if self.swallow_click && !ctx.input(|i| i.pointer.any_down()) {
            self.swallow_click = false;
        }

        if self.cfg_err.is_some() && self.shown.is_empty() {
            let msg = self.cfg_err.clone().unwrap_or_default();
            egui::Window::new("配置读取失败")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.colored_label(red(), format!("{}：{}", self.cfg_path.display(), msg));
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
    }
}

/// egui 的按键枚举 → Windows 虚拟键码（录制热键用）
fn key_to_vk(k: egui::Key) -> Option<u32> {
    use egui::Key as K;
    let vk = match k {
        K::Space => 0x20,
        K::Enter => 0x0D,
        K::Tab => 0x09,
        K::Escape => 0x1B,
        K::Backspace => 0x08,
        K::Insert => 0x2D,
        K::Delete => 0x2E,
        K::Home => 0x24,
        K::End => 0x23,
        K::PageUp => 0x21,
        K::PageDown => 0x22,
        K::ArrowLeft => 0x25,
        K::ArrowUp => 0x26,
        K::ArrowRight => 0x27,
        K::ArrowDown => 0x28,
        K::F1 => 0x70,
        K::F2 => 0x71,
        K::F3 => 0x72,
        K::F4 => 0x73,
        K::F5 => 0x74,
        K::F6 => 0x75,
        K::F7 => 0x76,
        K::F8 => 0x77,
        K::F9 => 0x78,
        K::F10 => 0x79,
        K::F11 => 0x7A,
        K::F12 => 0x7B,
        other => {
            let s = format!("{other:?}");
            let mut it = s.chars();
            let c = it.next()?;
            if it.next().is_none() && c.is_ascii_alphanumeric() {
                return Some(c.to_ascii_uppercase() as u32);
            }
            if let Some(n) = s.strip_prefix("Num").and_then(|x| x.parse::<u32>().ok()) {
                if n <= 9 {
                    return Some(0x60 + n);
                }
            }
            return None;
        }
    };
    Some(vk)
}

/// 测量一段文本在当前字体下不换行时的像素宽度（按内容推导弹层尺寸用）
fn text_w(ctx: &egui::Context, text: &str, size: f32) -> f32 {
    ctx.fonts_mut(|f| {
        f.layout(
            text.to_string(),
            FontId::proportional(size),
            Color32::WHITE,
            f32::INFINITY,
        )
        .size()
        .x
    })
}

/// 一组文本里最宽的那段的像素宽度
fn widest(ctx: &egui::Context, texts: &[&str], size: f32) -> f32 {
    texts
        .iter()
        .map(|s| text_w(ctx, s, size))
        .fold(0.0f32, f32::max)
}

/// 超宽文本截断成「前若干字 + …」
fn fit_label(p: &egui::Painter, text: &str, font: &FontId, max: f32) -> String {
    if p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max
    {
        return text.to_string();
    }
    let mut s = String::new();
    let mut last = false;
    for ch in text.chars() {
        let cand = format!("{}{}", s, ch);
        if p.layout_no_wrap(format!("{}…", cand), font.clone(), Color32::WHITE)
            .size()
            .x
            > max
        {
            last = true;
            break;
        }
        s = cand;
    }
    let _ = last;
    format!("{}…", s)
}

/// 帮助窗口正文：启动参数用法
fn help_line(ui: &mut egui::Ui, s: &str) {
    ui.label(egui::RichText::new(s).monospace().size(12.0));
}

fn help_contents(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("启动时可以带 0~2 个参数，直接打开指定分类：").size(13.0));
    ui.add_space(4.0);
    help_line(ui, "WindInput_Symbol.exe [一级分类名] [二级分类名]");
    ui.add_space(6.0);

    ui.label(egui::RichText::new("只传一个参数").size(13.0).strong());
    help_line(ui, "  ALL      显示全部符号");
    help_line(ui, "  FAV      显示收藏夹");
    help_line(ui, "  USED     显示常用符号");
    help_line(ui, "  文字数理  打开该一级分类（二级默认为全部）");
    help_line(ui, "  标点符号  打开第一个含此二级分类的一级分类");
    ui.add_space(6.0);

    ui.label(egui::RichText::new("传两个参数").size(13.0).strong());
    help_line(ui, "  WindInput_Symbol.exe Emoji表情 笑脸与情感");
    help_line(ui, "  → 直接定位到该一级下的该二级分类");
    ui.add_space(6.0);

    ui.label(
        egui::RichText::new("分类名按当前方案（菜单 → 方案）里的名字，精确匹配优先、也支持部分匹配；")
            .size(11.0)
            .color(dim_c()),
    );
    ui.label(
        egui::RichText::new("参数只在启动时生效，不改变已保存的默认视图。")
            .size(11.0)
            .color(dim_c()),
    );
}

/// 提示框内容：Unicode 与分类用 11px，名称 13px，全部居中
/// 悬停提示与右键「复制符号名」共用的名称列表：最多取 3 条，跳过形如「A / B」的合并项
fn tip_names(names: &[Arc<str>]) -> Vec<String> {
    names
        .iter()
        .take(3)
        .filter(|n| !n.contains(" / "))
        .map(|n| n.to_string())
        .collect()
}

fn tip_contents(ui: &mut egui::Ui, cp: &str, names: &[String], fav: bool, paths: &[String]) {
    ui.vertical_centered(|ui| {
        if !cp.is_empty() {
            ui.label(egui::RichText::new(cp).size(11.0).color(dim_c()));
        }
        if !names.is_empty() {
            ui.label(egui::RichText::new(names.join(" / ")).size(13.0));
        }
        if fav {
            ui.label(egui::RichText::new("已收藏").size(11.0).color(dim_c()));
        }
        for p in paths {
            ui.label(egui::RichText::new(p).size(11.0).color(dim_c()));
        }
    });
}

/// 符号 → 所属分类路径（一级>二级）。同一符号可挂在多个二级分类下，按配置顺序保留。
fn build_cat_paths(cfg: &Config) -> HashMap<Arc<str>, Vec<String>> {
    let mut m: HashMap<Arc<str>, Vec<String>> = HashMap::new();
    for c in &cfg.cats {
        for s in &c.subs {
            let path = format!("{}>{}", c.name, s.name);
            for e in &s.entries {
                let v = m.entry(e.sym.clone()).or_default();
                if !v.iter().any(|p| p == &path) {
                    v.push(path.clone());
                }
            }
        }
    }
    m
}

/// egui 自带控件（搜索框里的文字、hover 提示气泡）的配色跟着主题走
/// 设置面板里的一行：左侧标签，右侧 “− 值 ＋”，返回 -1 / 0 / 1
fn stepper_row(ui: &mut egui::Ui, r: Rect, id: &str, label: &str, val: &str) -> i32 {
    let p = ui.painter().clone();
    let cy = r.center().y;
    p.text(
        pos2(r.left(), cy),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        text_c(),
    );
    let plus = Rect::from_center_size(pos2(r.right() - 12.0, cy), vec2(22.0, 20.0));
    let minus = Rect::from_center_size(pos2(r.right() - 84.0, cy), vec2(22.0, 20.0));
    let valr = Rect::from_min_max(
        pos2(minus.right() + 2.0, r.top()),
        pos2(plus.left() - 2.0, r.bottom()),
    );
    let mut d = 0;
    for (k, (rect, txt, delta)) in [(minus, "-", -1), (plus, "+", 1)].iter().enumerate() {
        let resp = ui.interact(*rect, Id::unique((id, k)), Sense::click());
        if resp.hovered() {
            p.rect_filled(*rect, Rounding::same(5.0), menu_hover());
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            *txt,
            FontId::proportional(14.0),
            if resp.hovered() { text_c() } else { idle_c() },
        );
        if resp.clicked() {
            d = *delta;
        }
    }
    p.text(
        valr.center(),
        Align2::CENTER_CENTER,
        val,
        FontId::proportional(12.5),
        text_c(),
    );
    d
}

/// 设置面板底部的小按钮
fn pop_btn(ui: &mut egui::Ui, r: Rect, id: &str, label: &str) -> bool {
    let p = ui.painter().clone();
    let resp = ui.interact(r, Id::unique(id), Sense::click());
    let fill = if resp.hovered() { menu_hover() } else { card() };
    p.rect(r, Rounding::same(6.0), fill, Stroke::new(1.0, menu_border()), egui::StrokeKind::Middle);
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        fit_label(&p, label, &FontId::proportional(11.5), r.width() - 10.0),
        FontId::proportional(11.5),
        if resp.hovered() { text_c() } else { idle_c() },
    );
    resp.clicked()
}

fn apply_visuals(ctx: &egui::Context, d: bool) {
    let mut v = if d {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.override_text_color = Some(text_c());
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = popup_bg();
    v.window_stroke = Stroke::new(1.0, popup_border());
    v.window_corner_radius = Rounding::same(8.0);
    // 彻底关掉原生 tooltip / 菜单阴影（自定义弹层也已去掉手绘阴影）
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.widgets.noninteractive.bg_fill = card();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text_c());
    v.selection.bg_fill = blue().gamma_multiply(0.42);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    ctx.set_visuals(v);
    // 符号悬停提示即刻弹出：tooltip 延迟设为 0，鼠标一进入就显示（原生 0.5s 太慢）
    ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
}

/// 中文字体（页签/胶囊/状态条都是中文）：直接读系统完整字体，
/// 以后往符号库里加任何生僻字/新符号都不会有缺字限制。
fn install_fonts(ctx: &egui::Context, cjk: Option<Arc<glyph::MappedFont>>) {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(font) = cjk {
        let _ = CJK_FONT.set(Some(font.clone()));
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_blob(font, 0).into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "cjk".to_owned());
        fonts
            .families
            .get_mut(&egui::FontFamily::Monospace)
            .unwrap()
            .push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::TexKey;

    #[test]
    fn tex_key_parse() {
        let k = TexKey::parse("❤️@38@0").unwrap();
        assert_eq!(&*k.sym, "❤️");
        assert_eq!(k.size_px, 38);
        assert!(!k.dark);

        let k = TexKey::parse("❌@45@1").unwrap();
        assert_eq!(&*k.sym, "❌");
        assert_eq!(k.size_px, 45);
        assert!(k.dark);

        // 符号本体含 @ 时仍从右拆两次
        let k = TexKey::parse("a@b@128@1").unwrap();
        assert_eq!(&*k.sym, "a@b");
        assert_eq!(k.size_px, 128);
        assert!(k.dark);

        assert!(TexKey::parse("invalid").is_none());
        assert!(TexKey::parse("x@abc@0").is_none());
    }
}