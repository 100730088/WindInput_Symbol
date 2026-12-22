//! 字形渲染：DirectWrite + Direct2D(WIC 位图) 渲染单个字符/字符序列到 RGBA 纹理。
//! 走 Direct2D 是为了彩色 emoji（COLR/CPAL 彩色字体），GDI/GDI+ 只能出黑白轮廓。
//!
//! 关键点：不同字符的“墨迹”位置差别很大 —— 圈数字 ①/❶ 的下缘会压到 descender，
//! 楔形文字、缅甸文那类大字符更是会撑破 em 框。所以这里先在一块大画布上试画一遍，
//! 从像素里量出真实的墨迹包围盒，再按包围盒缩字号并把墨迹中心对齐到位图中心，
//! 这样任何字形都不会被切边。
use std::collections::HashMap;

use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory3, IDWriteFont, IDWriteFontCollection,
    IDWriteFontSetBuilder1, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    IWICBitmap, IWICImagingFactory, CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA,
    WICBitmapCacheOnLoad, WICBitmapLockRead,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn log(msg: &str) {
    if std::env::var_os("WIS_GLYPH_LOG").is_none() {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("wis_glyph.log"))
    {
        let _ = writeln!(f, "{}", msg);
    }
}

pub struct GlyphRenderer {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
    family: Vec<u16>,
    locale: Vec<u16>,
    formats: HashMap<u32, IDWriteTextFormat>,
    /// 备用彩色 emoji 字体（程序目录里的 Noto Color Emoji）
    alt_family: Vec<u16>,
    alt_coll: Option<IDWriteFontCollection>,
    alt_formats: HashMap<u32, IDWriteTextFormat>,
    seg_font: Option<IDWriteFont>,
    alt_font: Option<IDWriteFont>,
    /// 字符 → (系统 Segoe UI Emoji 是否覆盖, 备用字体是否覆盖)
    cover: HashMap<char, (bool, bool)>,
}

/// 这些区段里 Segoe UI Emoji 缺字形的字符，交给备用字体画
fn emoji_block(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        0x1F000..=0x1FBFF
            | 0x2600..=0x27BF
            | 0x2B00..=0x2BFF
            | 0x2190..=0x21FF
            | 0x00A9
            | 0x00AE
            | 0x203C
            | 0x2049
            | 0x2122
            | 0x2139
            | 0x24C2
            | 0x25AA..=0x25FE
            | 0x2934
            | 0x2935
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
    )
}

/// 从字体文件建一个私有字体集合（不走系统安装，纯内存）
fn load_collection(dw: &IDWriteFactory, path: &std::path::Path) -> Option<IDWriteFontCollection> {
    unsafe {
        let f3: IDWriteFactory3 = dw.cast().ok()?;
        let builder = f3.CreateFontSetBuilder().ok()?;
        let b1: IDWriteFontSetBuilder1 = builder.cast().ok()?;
        let p = wide(&path.to_string_lossy());
        let file = dw.CreateFontFileReference(PCWSTR(p.as_ptr()), None).ok()?;
        b1.AddFontFile(&file).ok()?;
        let set = builder.CreateFontSet().ok()?;
        let coll = f3.CreateFontCollectionFromFontSet(&set).ok()?;
        coll.cast().ok()
    }
}

fn first_font(coll: &IDWriteFontCollection, family: &str) -> Option<IDWriteFont> {
    let name = wide(family);
    unsafe {
        let mut idx = 0u32;
        let mut exists = windows::core::BOOL(0);
        coll.FindFamilyName(PCWSTR(name.as_ptr()), &mut idx, &mut exists)
            .ok()?;
        if !exists.as_bool() {
            return None;
        }
        let fam = coll.GetFontFamily(idx).ok()?;
        fam.GetFirstMatchingFont(
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
        )
        .ok()
    }
}

/// 数据目录里的备用 emoji 字体（data/NotoColorEmoji.ttf；老版本的 fonts/ 也认）
fn find_emoji_font() -> Option<std::path::PathBuf> {
    let dir = crate::config::exe_dir();
    for p in [
        crate::config::data_dir().join("NotoColorEmoji.ttf"),
        dir.join("fonts").join("NotoColorEmoji.ttf"),
        dir.join("NotoColorEmoji.ttf"),
        dir.parent()
            .map(|d| d.join("data").join("NotoColorEmoji.ttf"))
            .unwrap_or_default(),
    ] {
        if !p.as_os_str().is_empty() && p.is_file() {
            return Some(p);
        }
    }
    None
}

pub struct GlyphBitmap {
    pub size: u32,
    pub bgra: Vec<u8>,
}

pub fn to_color_image(bmp: &GlyphBitmap) -> egui::ColorImage {
    let n = (bmp.size * bmp.size) as usize;
    let mut px = Vec::with_capacity(n);
    for i in 0..n {
        let b = bmp.bgra[i * 4];
        let g = bmp.bgra[i * 4 + 1];
        let r = bmp.bgra[i * 4 + 2];
        let a = bmp.bgra[i * 4 + 3];
        px.push(egui::Color32::from_rgba_premultiplied(r, g, b, a));
    }
    egui::ColorImage::new([bmp.size as usize, bmp.size as usize], px)
}

impl GlyphRenderer {
    pub fn new() -> Option<GlyphRenderer> {
        unsafe {
            let d2d: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;

            // 系统字体里的 Segoe UI Emoji，用来判断某个字符缺不缺字形
            let mut sys: Option<IDWriteFontCollection> = None;
            let _ = dw.GetSystemFontCollection(&mut sys, false);
            let seg_font = sys.as_ref().and_then(|c| first_font(c, "Segoe UI Emoji"));

            // 程序目录里的 Noto Color Emoji（有就用，没有就退回系统字体）
            let (alt_coll, alt_font) = match find_emoji_font() {
                Some(p) => match load_collection(&dw, &p) {
                    Some(coll) => {
                        let f = first_font(&coll, "Noto Color Emoji");
                        log(&format!(
                            "alt font {} ok={}",
                            p.display(),
                            f.is_some()
                        ));
                        (Some(coll), f)
                    }
                    None => {
                        log("alt font load failed");
                        (None, None)
                    }
                },
                None => (None, None),
            };

            Some(GlyphRenderer {
                d2d,
                dw,
                wic,
                family: wide("Segoe UI"),
                locale: wide("zh-cn"),
                formats: HashMap::new(),
                alt_family: wide("Noto Color Emoji"),
                alt_coll,
                alt_formats: HashMap::new(),
                seg_font,
                alt_font,
                cover: HashMap::new(),
            })
        }
    }

    /// 字符是否被某个字体覆盖（缓存）
    fn cover(&mut self, c: char) -> (bool, bool) {
        if let Some(v) = self.cover.get(&c) {
            return *v;
        }
        let seg = self
            .seg_font
            .as_ref()
            .map(|f| unsafe { f.HasCharacter(c as u32) }.map(|b| b.as_bool()).unwrap_or(false))
            .unwrap_or(false);
        let alt = self
            .alt_font
            .as_ref()
            .map(|f| unsafe { f.HasCharacter(c as u32) }.map(|b| b.as_bool()).unwrap_or(false))
            .unwrap_or(false);
        self.cover.insert(c, (seg, alt));
        (seg, alt)
    }

    /// 这一段文本要不要改用备用字体（emoji 区段里系统字体缺字形的）
    fn want_alt(&mut self, text: &str) -> bool {
        if self.alt_font.is_none() {
            return false;
        }
        for c in text.chars() {
            if matches!(c, '\u{200D}' | '\u{FE0F}' | '\u{FE0E}') || !emoji_block(c) {
                continue;
            }
            let (seg, alt) = self.cover(c);
            if !seg && alt {
                return true;
            }
        }
        false
    }

    fn format(&mut self, px: u32) -> Option<&IDWriteTextFormat> {
        if !self.formats.contains_key(&px) {
            let f = unsafe {
                self.dw
                    .CreateTextFormat(
                        PCWSTR(self.family.as_ptr()),
                        None,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        px as f32,
                        PCWSTR(self.locale.as_ptr()),
                    )
                    .ok()?
            };
            unsafe {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            }
            self.formats.insert(px, f);
        }
        self.formats.get(&px)
    }

    /// 备用彩色 emoji 字体的排版格式
    fn alt_format(&mut self, px: u32) -> Option<&IDWriteTextFormat> {
        if !self.alt_formats.contains_key(&px) {
            let coll = self.alt_coll.clone()?;
            let f = unsafe {
                self.dw
                    .CreateTextFormat(
                        PCWSTR(self.alt_family.as_ptr()),
                        Some(&coll),
                        DWRITE_FONT_WEIGHT_NORMAL,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        px as f32,
                        PCWSTR(self.locale.as_ptr()),
                    )
                    .ok()?
            };
            unsafe {
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            }
            self.alt_formats.insert(px, f);
        }
        self.alt_formats.get(&px)
    }

    /// 在 w×h 的透明位图上按 rect 排版绘制，返回紧凑排列的预乘 BGRA
    fn draw(
        &mut self,
        units: &[u16],
        font_px: u32,
        w: u32,
        h: u32,
        rect: D2D_RECT_F,
        ink: (f32, f32, f32),
        alt: bool,
    ) -> Option<Vec<u8>> {
        let fmt = if alt {
            self.alt_format(font_px.max(4))?.clone()
        } else {
            self.format(font_px.max(4))?.clone()
        };
        unsafe {
            let bmp: IWICBitmap = self
                .wic
                .CreateBitmap(
                    w,
                    h,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapCacheOnLoad,
                )
                .ok()?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt: ID2D1RenderTarget = match self.d2d.CreateWicBitmapRenderTarget(&bmp, &props) {
                Ok(r) => r,
                Err(e) => {
                    log(&format!("rt err: {e:?}"));
                    return None;
                }
            };
            let _ = rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            rt.BeginDraw();
            let clear = D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            rt.Clear(Some(&clear));
            let colour = D2D1_COLOR_F {
                r: ink.0,
                g: ink.1,
                b: ink.2,
                a: 1.0,
            };
            let brush = match rt.CreateSolidColorBrush(&colour, None) {
                Ok(b) => b,
                Err(e) => {
                    log(&format!("brush err: {e:?}"));
                    return None;
                }
            };
            rt.DrawText(
                units,
                &fmt,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            if let Err(e) = rt.EndDraw(None, None) {
                log(&format!("enddraw err: {e:?}"));
            }

            let lock = bmp.Lock(std::ptr::null(), WICBitmapLockRead.0 as u32).ok()?;
            let mut buf_len = 0u32;
            let mut data: *mut u8 = std::ptr::null_mut();
            lock.GetDataPointer(&mut buf_len, &mut data).ok()?;
            let stride = lock.GetStride().ok()? as usize;
            let row = w as usize * 4;
            if data.is_null() || stride < row {
                return None;
            }
            let mut out = Vec::with_capacity(row * h as usize);
            for y in 0..h as usize {
                let p = data.add(y * stride);
                out.extend_from_slice(std::slice::from_raw_parts(p, row));
            }
            Some(out)
        }
    }

    /// 量墨迹：返回 (墨迹宽, 墨迹高, 墨迹中心相对排版框中心的偏移 x/y)
    fn ink_box(
        &mut self,
        units: &[u16],
        font_px: u32,
        canvas: u32,
        alt: bool,
    ) -> Option<(f32, f32, f32, f32)> {
        let c = canvas as f32;
        let rect = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: c,
            bottom: c,
        };
        let px = self.draw(units, font_px, canvas, canvas, rect, (1.0, 1.0, 1.0), alt)?;
        let n = canvas as usize;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        for y in 0..n {
            let base = y * n * 4;
            for x in 0..n {
                if px[base + x * 4 + 3] > 6 {
                    if x < x0 {
                        x0 = x;
                    }
                    if x > x1 {
                        x1 = x;
                    }
                    if y < y0 {
                        y0 = y;
                    }
                    if y > y1 {
                        y1 = y;
                    }
                }
            }
        }
        if x0 == usize::MAX {
            log(&format!("noink font={} n={}", font_px, n));
            return None;
        }
        let iw = (x1 - x0 + 1) as f32;
        let ih = (y1 - y0 + 1) as f32;
        let half = c / 2.0;
        let dx = (x0 + x1 + 1) as f32 / 2.0 - half;
        let dy = (y0 + y1 + 1) as f32 / 2.0 - half;
        Some((iw, ih, dx, dy))
    }

    /// 渲染文本到 size×size 的预乘 BGRA 位图（透明底）；ink 是单色字符的墨水色
    pub fn render(&mut self, text: &str, size: u32, ink: (f32, f32, f32)) -> Option<GlyphBitmap> {
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.is_empty() {
            return None;
        }
        let alt = self.want_alt(text);
        let b = size as f32;
        let limit = b * 0.92; // 留边距，任何字形都装得下
        let canvas = (size * 3).max(48);
        let mut font_px = (b * 0.85).round().max(4.0);
        let mut m = self.ink_box(&units, font_px as u32, canvas, alt)?;
        // 墨迹超出格子的（大号楔形文字、圈数字的下缘等）按比例降字号，最多试 3 轮
        for _ in 0..3 {
            let s = (limit / m.0.max(m.1)).min(1.0);
            if s >= 0.995 {
                break;
            }
            let f = (font_px * s).floor().max(4.0);
            if (f - font_px).abs() < 0.6 {
                break;
            }
            font_px = f;
            match self.ink_box(&units, font_px as u32, canvas, alt) {
                Some(n) => m = n,
                None => break,
            }
        }
        // 排版框中心放到“位图中心 − 墨迹偏移”，墨迹就正好落在格子正中
        let cx = b / 2.0 - m.2;
        let cy = b / 2.0 - m.3;
        let rect = D2D_RECT_F {
            left: cx - b * 2.0,
            top: cy - b * 2.0,
            right: cx + b * 2.0,
            bottom: cy + b * 2.0,
        };
        let px = self.draw(&units, font_px as u32, size, size, rect, ink, alt)?;
        if std::env::var_os("WIS_GLYPH_LOG").is_some() {
            log(&format!(
                "glyph {:?} size={} font={} ink={:.1}x{:.1}",
                text, size, font_px, m.0, m.1
            ));
        }
        Some(GlyphBitmap { size, bgra: px })
    }
}
