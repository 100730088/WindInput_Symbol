//! 把 ⚡ 图标编译进 exe 资源（资源管理器 / 任务栏显示）。
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

include!("src/icon_data.rs");

fn put_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put_i32(v: &mut Vec<u8>, x: i32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn make_ico(sizes: &[usize]) -> Vec<u8> {
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in sizes {
        let rgba = icon_rgba(s);
        let mut d = Vec::new();
        put_u32(&mut d, 40); // BITMAPINFOHEADER
        put_i32(&mut d, s as i32);
        put_i32(&mut d, (s * 2) as i32); // 彩色位图 + AND 掩码
        put_u16(&mut d, 1);
        put_u16(&mut d, 32);
        put_u32(&mut d, 0); // BI_RGB
        put_u32(&mut d, 0);
        put_i32(&mut d, 0);
        put_i32(&mut d, 0);
        put_u32(&mut d, 0);
        put_u32(&mut d, 0);
        for y in (0..s).rev() {
            for x in 0..s {
                let i = (y * s + x) * 4;
                d.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        let mask_row = ((s + 31) / 32) * 4;
        d.resize(d.len() + mask_row * s, 0);
        images.push(d);
    }
    let mut ico = Vec::new();
    put_u16(&mut ico, 0);
    put_u16(&mut ico, 1);
    put_u16(&mut ico, sizes.len() as u16);
    let mut off = 6 + 16 * sizes.len() as u32;
    for (&s, img) in sizes.iter().zip(&images) {
        let wh = if s >= 256 { 0 } else { s as u8 };
        ico.extend_from_slice(&[wh, wh, 0, 0]);
        put_u16(&mut ico, 1);
        put_u16(&mut ico, 32);
        put_u32(&mut ico, img.len() as u32);
        put_u32(&mut ico, off);
        off += img.len() as u32;
    }
    for img in images {
        ico.extend_from_slice(&img);
    }
    ico
}

fn main() {
    println!("cargo:rerun-if-changed=src/icon_data.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let ico = out.join("bolt.ico");
    fs::write(&ico, make_ico(&[16, 32, 48, 64, 128, 256])).expect("write icon");

    let rc = out.join("icon.rc");
    let ico_s = ico.to_string_lossy().replace('\\', "/");
    fs::write(&rc, format!("1 ICON \"{}\"\n", ico_s)).expect("write rc");

    let obj = out.join("icon.res");
    let status = Command::new("windres")
        .args(["-O", "coff", "-i"])
        .arg(&rc)
        .arg("-o")
        .arg(&obj)
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", obj.display()),
        _ => println!("cargo:warning=windres 不可用，跳过 exe 图标嵌入（窗口图标仍生效）"),
    }
}
