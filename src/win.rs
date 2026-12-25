//! Win32 相关：全局热键、把 Unicode 文本发到前台窗口、窗口显隐与定位。
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_UNICODE, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW, HWND_NOTOPMOST,
    HWND_TOPMOST, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
    IsIconic, IsWindowVisible,
};

pub static HOTKEY_HIT: AtomicBool = AtomicBool::new(false);
pub static VISIBLE: AtomicBool = AtomicBool::new(true);
static STARTING: AtomicBool = AtomicBool::new(true);
static HWND_BITS: AtomicIsize = AtomicIsize::new(0);

pub fn starting() -> bool {
    STARTING.load(Ordering::Relaxed)
}

pub fn finish_startup() {
    STARTING.store(false, Ordering::Relaxed);
}

pub fn hwnd() -> HWND {
    HWND(HWND_BITS.load(Ordering::Relaxed) as *mut _)
}

pub fn hwnd_valid() -> bool {
    HWND_BITS.load(Ordering::Relaxed) != 0
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 通过窗口标题找到自己的 HWND（eframe 不直接暴露原生句柄）
pub fn find_self(title: &str) -> Option<HWND> {
    let w = wide(title);
    let h = unsafe { FindWindowW(PCWSTR_NONE, windows::core::PCWSTR(w.as_ptr())) }.ok()?;
    if h.0.is_null() {
        return None;
    }
    HWND_BITS.store(h.0 as isize, Ordering::Relaxed);
    Some(h)
}

const PCWSTR_NONE: windows::core::PCWSTR = windows::core::PCWSTR(std::ptr::null());

pub fn force_foreground(h: HWND) {
    if h.0.is_null() {
        return;
    }
    unsafe {
        let fg = GetForegroundWindow();
        let cur = GetCurrentThreadId();
        let ftid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let attached = ftid != 0 && ftid != cur;
        if attached {
            let _ = AttachThreadInput(cur, ftid, true);
        }
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(cur, ftid, false);
        }
        let _ = cur;
    }
}

pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// 窗口所属进程的完整 exe 路径，取不到就返回空串
pub fn process_path(h: HWND) -> String {
    use windows::core::PWSTR;
    if h.0.is_null() {
        return String::new();
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if r.is_err() {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

/// 窗口所属进程的可执行文件名（不含 .exe），取不到就返回空串
pub fn process_name_from_path(path: &str) -> String {
    let base = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let name = base.strip_suffix(".exe").unwrap_or(base);
    // 太长的名字（某些 electron 应用）截一下，别把底栏撑满
    name.chars().take(28).collect()
}

/// 取 exe 的图标，返回 (宽, 高, RGBA 像素)；任何一步失败就 None
pub fn file_icon(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;

    if path.is_empty() {
        return None;
    }
    let w = wide(path);
    unsafe {
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            windows::core::PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let out = icon_rgba(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        out
    }
}

/// HICON → RGBA。老图标没有 alpha 通道，用 mask 位图补出来
unsafe fn icon_rgba(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(usize, usize, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(hicon, &mut ii).ok()?;
        let cleanup = |ii: &ICONINFO| {
            if !ii.hbmColor.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
            }
            if !ii.hbmMask.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
            }
        };
        if ii.hbmColor.is_invalid() {
            cleanup(&ii);
            return None;
        }

        let mut bm = BITMAP::default();
        if GetObjectW(
            HGDIOBJ(ii.hbmColor.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        ) == 0
        {
            cleanup(&ii);
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 || w > 256 || h > 256 {
            cleanup(&ii);
            return None;
        }

        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // 负高度 = 自上而下，省得再翻转
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;

        let mut buf = vec![0u8; (w * h * 4) as usize];
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            cleanup(&ii);
            return None;
        }
        let n = GetDIBits(
            hdc,
            ii.hbmColor,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        // alpha 全 0 的旧式图标：用 mask 的 1 位（1 = 透明）补出 alpha
        if n != 0 && !buf.chunks_exact(4).any(|p| p[3] != 0) && !ii.hbmMask.is_invalid() {
            let stride = ((w as usize + 31) / 32) * 4;
            let mut bi1 = BITMAPINFO::default();
            bi1.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi1.bmiHeader.biWidth = w;
            bi1.bmiHeader.biHeight = -h;
            bi1.bmiHeader.biPlanes = 1;
            bi1.bmiHeader.biBitCount = 1;
            bi1.bmiHeader.biCompression = BI_RGB.0;
            let mut mask = vec![0u8; stride * h as usize];
            GetDIBits(
                hdc,
                ii.hbmMask,
                0,
                h as u32,
                Some(mask.as_mut_ptr() as *mut _),
                &mut bi1,
                DIB_RGB_COLORS,
            );
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let bit = (mask[y * stride + x / 8] >> (7 - (x % 8))) & 1;
                    // GetDIBits 给的是 BGRA，索引 +3 是 alpha
                    buf[(y * w as usize + x) * 4 + 3] = if bit == 1 { 0 } else { 255 };
                }
            }
        }
        ReleaseDC(None, hdc);
        cleanup(&ii);

        if n == 0 {
            return None;
        }
        // BGRA → RGBA
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some((w as usize, h as usize, buf))
    }
}

/// 以 KEYEVENTF_UNICODE 逐码元发送，不依赖输入法/键盘布局
pub fn send_unicode(text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.is_empty() {
        return false;
    }
    let mut inputs: Vec<INPUT> = Vec::with_capacity(units.len());
    for u in units {
        let mut input = INPUT::default();
        input.r#type = INPUT_KEYBOARD;
        input.Anonymous.ki = KEYBDINPUT {
            wVk: VIRTUAL_KEY(0),
            wScan: u,
            dwFlags: KEYEVENTF_UNICODE,
            time: 0,
            dwExtraInfo: 0,
        };
        inputs.push(input);
    }
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    sent as usize == inputs.len()
}

/// 是否置顶（默认开）。show / move_to / place_bottom_right 都读这个，
/// 取消置顶后这些操作不会又把窗口拉回最前。
static TOPMOST: AtomicBool = AtomicBool::new(true);

pub fn set_topmost(on: bool) {
    TOPMOST.store(on, Ordering::Relaxed);
    let h = hwnd();
    if h.0.is_null() {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            h,
            Some(if TOPMOST.load(Ordering::Relaxed) {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            }),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn insert_pos() -> HWND {
    if TOPMOST.load(Ordering::Relaxed) {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    }
}

pub fn is_shown(h: HWND) -> bool {
    if h.0.is_null() {
        return false;
    }
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }
}

pub fn show(h: HWND, focus: bool) {
    if h.0.is_null() {
        return;
    }
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        } else {
            let _ = ShowWindow(h, if focus { SW_SHOWNOACTIVATE } else { SW_SHOW });
        }
        let _ = SetWindowPos(
            h,
            Some(insert_pos()),
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        if focus {
            force_foreground(h);
        }
    }
    VISIBLE.store(true, Ordering::Relaxed);
    PAGE_DELTA.store(0, Ordering::Relaxed);
}

/// 收起：最小化（任务栏图标还在，万一热键失灵也能点回来）
pub fn hide(h: HWND) {
    if h.0.is_null() {
        return;
    }
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
    }
    VISIBLE.store(false, Ordering::Relaxed);
    PAGE_DELTA.store(0, Ordering::Relaxed);
}

static LAST_TOGGLE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn toggle() {
    let h = hwnd();
    if !hwnd_valid() {
        log("toggle: hwnd invalid");
        return;
    }
    if STARTING.load(Ordering::Relaxed) {
        return;
    }
    VISIBLE.store(is_shown(h), Ordering::Relaxed);
    let t = now_ms();
    let last = LAST_TOGGLE_MS.load(Ordering::Relaxed);
    if t.saturating_sub(last) < 350 {
        return;
    }
    LAST_TOGGLE_MS.store(t, Ordering::Relaxed);
    if VISIBLE.load(Ordering::Relaxed) {
        hide(h);
    } else {
        show(h, true);
    }
}

pub fn work_area() -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    Some(r)
}

/// 工作区（去掉任务栏）右下角摆放
pub fn place_bottom_right(h: HWND, w: i32, ht: i32, margin: i32) {
    if h.0.is_null() {
        return;
    }
    let mut r = RECT::default();
    unsafe {
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_err()
        {
            return;
        }
        let x = r.right - w - margin;
        let y = r.bottom - ht - margin;
        let _ = SetWindowPos(h, Some(insert_pos()), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn move_to(h: HWND, x: i32, y: i32) {
    if h.0.is_null() {
        return;
    }
    unsafe {
        let _ = SetWindowPos(h, Some(insert_pos()), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// 改变大小后把窗口拉回工作区，避免撑出屏幕
pub fn clamp_work_area(h: HWND) {
    let (Some(r), Some(w)) = (get_rect(h), work_area()) else {
        return;
    };
    let mut x = r.left;
    let mut y = r.top;
    if r.right > w.right {
        x -= r.right - w.right;
    }
    if r.bottom > w.bottom {
        y -= r.bottom - w.bottom;
    }
    if x < w.left {
        x = w.left;
    }
    if y < w.top {
        y = w.top;
    }
    if x != r.left || y != r.top {
        move_to(h, x, y);
    }
}

pub fn cursor_pos() -> (i32, i32) {
    use windows::Win32::Foundation::POINT;
    let mut p = POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

pub fn get_rect(h: HWND) -> Option<RECT> {
    if h.0.is_null() {
        return None;
    }
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(h, &mut r).ok()?;
    }
    Some(r)
}

/// 用户设置的显隐热键（默认没有）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// 主键的虚拟键码
    pub vk: u32,
}

static HOTKEY: std::sync::Mutex<Option<Hotkey>> = std::sync::Mutex::new(None);
/// 刚设置的热键要先等用户松手，否则“设置时按下的那一下”会立刻触发一次显隐
static HK_ARM_PENDING: AtomicBool = AtomicBool::new(false);

pub fn set_hotkey(h: Option<Hotkey>) {
    if let Ok(mut g) = HOTKEY.lock() {
        *g = h;
    }
    HK_ARM_PENDING.store(true, Ordering::Relaxed);
}

fn hotkey_now() -> Option<Hotkey> {
    HOTKEY.lock().ok().and_then(|g| *g)
}

fn down(vk: i32) -> bool {
    unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

/// 按下修饰键时的当前状态
fn mods_now() -> (bool, bool, bool, bool) {
    let ctrl = down(0x11) || down(0xA2) || down(0xA3);
    let alt = down(0x12) || down(0xA4) || down(0xA5);
    let shift = down(0x10) || down(0xA0) || down(0xA1);
    let win = down(0x5B) || down(0x5C);
    (ctrl, alt, shift, win)
}

/// 全局热键：用户设置什么就轮询什么。
/// 不用 RegisterHotKey（会被别的程序抢占 / 消息队列投递不稳），改为轮询物理键状态：
/// 只要组合键“刚按下”就切一次显隐，与前台窗口无关。
pub fn spawn_hotkey_thread() {
    std::thread::spawn(|| {
        let mut was_down = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(25));
            let Some(hk) = hotkey_now() else {
                was_down = false;
                continue;
            };
            let (ctrl, alt, shift, win) = mods_now();
            let down_now = ctrl == hk.ctrl
                && alt == hk.alt
                && shift == hk.shift
                && win == hk.win
                && down(hk.vk as i32);
            // 刚设好的热键：等这一组键完全松开之后才开始生效
            if HK_ARM_PENDING.load(Ordering::Relaxed) {
                if !down_now {
                    HK_ARM_PENDING.store(false, Ordering::Relaxed);
                }
                was_down = true;
                continue;
            }
            if down_now && !was_down {
                toggle();
                HOTKEY_HIT.store(true, Ordering::Relaxed);
            }
            was_down = down_now;
        }
    });
}

/// 翻页键的按下沿累加到这里；面板可见时由 UI 帧取走。
pub static PAGE_DELTA: AtomicIsize = AtomicIsize::new(0);

/// 不注册任何钩子：2ms 轮询物理键状态，按下沿或短按抬起都记一次。
/// PageUp / ↑ 为 -1，PageDown / ↓ 为 +1；NumLock 关闭时小键盘 9/3 同义。
pub fn spawn_page_key_thread() {
    std::thread::spawn(|| {
        const VKS: [i32; 6] = [0x21, 0x26, 0x22, 0x28, 0x69, 0x63];
        const DELTAS: [isize; 6] = [-1, -1, 1, 1, -1, 1];
        let mut was = [false; 6];
        loop {
            let visible = VISIBLE.load(Ordering::Relaxed) && hwnd_valid() && is_shown(hwnd());
            if !visible {
                was = [false; 6];
                PAGE_DELTA.store(0, Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(14));
                continue;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
            let numlock_on = unsafe { GetKeyState(0x90) as u16 & 1 != 0 };
            for i in 0..VKS.len() {
                let enabled = i < 4 || !numlock_on;
                let state = if enabled {
                    unsafe { GetAsyncKeyState(VKS[i]) as u16 }
                } else {
                    0
                };
                let held = state & 0x8000 != 0;
                // 低位表示上次查询后按下过；与“当前已抬起”配合可兜住极短的点按
                let tapped = !held && state & 1 != 0;
                if (held && !was[i]) || tapped {
                    PAGE_DELTA.fetch_add(DELTAS[i], Ordering::Relaxed);
                }
                was[i] = held;
            }
        }
    });
}

/// 写系统剪贴板（不依赖窗口焦点，也不经过 egui）
pub fn set_clipboard(text: &str) -> bool {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = units.len() * 2;
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = match GlobalAlloc(GMEM_MOVEABLE, bytes) {
            Ok(h) => {
                let p = GlobalLock(h);
                if p.is_null() {
                    false
                } else {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), p as *mut u16, units.len());
                    let _ = GlobalUnlock(h);
                    let hh = HGLOBAL(h.0);
                    SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hh.0))).is_ok()
                }
            }
            Err(_) => false,
        };
        let _ = CloseClipboard();
        ok
    }
}

/// 主键的显示名
fn vk_name(vk: u32) -> String {
    match vk {
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x20 => "Space".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x1B => "Esc".into(),
        0x08 => "Backspace".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x14 => "CapsLock".into(),
        0x13 => "Pause".into(),
        0x2C => "PrintScreen".into(),
        0x90 => "NumLock".into(),
        0x91 => "ScrollLock".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        other => format!("VK{other:02X}"),
    }
}

fn vk_from_name(s: &str) -> Option<u32> {
    let t = s.trim();
    if t.len() == 1 {
        let c = t.chars().next()?;
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u32);
        }
        return match c {
            ';' => Some(0xBA),
            '=' => Some(0xBB),
            ',' => Some(0xBC),
            '-' => Some(0xBD),
            '.' => Some(0xBE),
            '/' => Some(0xBF),
            '`' => Some(0xC0),
            '[' => Some(0xDB),
            '\\' => Some(0xDC),
            ']' => Some(0xDD),
            '\'' => Some(0xDE),
            _ => None,
        };
    }
    let low = t.to_ascii_lowercase();
    if let Some(n) = low.strip_prefix('f').and_then(|x| x.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x6F + n);
        }
    }
    if let Some(n) = low.strip_prefix("num").and_then(|x| x.parse::<u32>().ok()) {
        if (0..=9).contains(&n) {
            return Some(0x60 + n);
        }
    }
    if let Some(hex) = low
        .strip_prefix("vk")
        .and_then(|x| u32::from_str_radix(x, 16).ok())
    {
        return Some(hex);
    }
    let named = [
        ("space", 0x20),
        ("tab", 0x09),
        ("enter", 0x0D),
        ("return", 0x0D),
        ("esc", 0x1B),
        ("escape", 0x1B),
        ("backspace", 0x08),
        ("insert", 0x2D),
        ("delete", 0x2E),
        ("home", 0x24),
        ("end", 0x23),
        ("pageup", 0x21),
        ("pagedown", 0x22),
        ("left", 0x25),
        ("up", 0x26),
        ("right", 0x27),
        ("down", 0x28),
        ("capslock", 0x14),
        ("pause", 0x13),
        ("printscreen", 0x2C),
        ("numlock", 0x90),
        ("scrolllock", 0x91),
    ];
    named.iter().find(|(k, _)| *k == low).map(|(_, v)| *v)
}

/// 组合键 → "Ctrl+Alt+K"，未设置返回空串
pub fn hotkey_to_string(hk: Option<Hotkey>) -> String {
    let Some(h) = hk else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();
    if h.ctrl {
        parts.push("Ctrl".into());
    }
    if h.alt {
        parts.push("Alt".into());
    }
    if h.shift {
        parts.push("Shift".into());
    }
    if h.win {
        parts.push("Win".into());
    }
    parts.push(vk_name(h.vk));
    parts.join("+")
}

/// "Ctrl+Alt+K" → 组合键；空串或非法返回 None
pub fn parse_hotkey(s: &str) -> Option<Hotkey> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut hk = Hotkey {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        vk: 0,
    };
    let mut key: Option<u32> = None;
    for part in s.split('+').map(|x| x.trim()).filter(|x| !x.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => hk.ctrl = true,
            "alt" => hk.alt = true,
            "shift" => hk.shift = true,
            "win" | "super" | "meta" => hk.win = true,
            _ => key = vk_from_name(part),
        }
    }
    hk.vk = key?;
    // 必须带修饰键，否则会跟正常打字冲突
    if !(hk.ctrl || hk.alt || hk.shift || hk.win) {
        return None;
    }
    Some(hk)
}

fn log(s: &str) {
    use std::io::Write;
    let p = std::env::temp_dir().join("windinput_symbol.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}", s);
    }
}
