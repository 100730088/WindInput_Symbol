// ⚡ 程序图标的像素数据：纯 Rust 生成，build.rs（exe 资源）与运行时（窗口图标）共用。

/// 闪电轮廓，0..1 归一化坐标（y 向下）。
const BOLT: &[(f32, f32)] = &[
    (0.62, 0.02),
    (0.16, 0.56),
    (0.46, 0.56),
    (0.34, 0.98),
    (0.86, 0.38),
    (0.54, 0.38),
];

#[inline]
fn point_in_poly(x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = BOLT.len() - 1;
    for i in 0..BOLT.len() {
        let (xi, yi) = BOLT[i];
        let (xj, yj) = BOLT[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    };
    let qx = ax + t * dx - px;
    let qy = ay + t * dy - py;
    (qx * qx + qy * qy).sqrt()
}

/// 生成 size×size 的 ⚡ RGBA 像素（未预乘 alpha）。
pub fn icon_rgba(size: usize) -> Vec<u8> {
    let s = size as f32;
    let edge = 0.020 * s; // 描边宽度
    let aa = 0.9;         // 抗锯齿过渡宽度（像素）
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        let py = (y as f32 + 0.5) / s;
        for x in 0..size {
            let px = (x as f32 + 0.5) / s;
            let mut d = f32::MAX;
            for i in 0..BOLT.len() {
                let (ax, ay) = BOLT[i];
                let (bx, by) = BOLT[(i + 1) % BOLT.len()];
                let dd = seg_dist(px, py, ax, ay, bx, by);
                if dd < d {
                    d = dd;
                }
            }
            let sd = if point_in_poly(px, py) { d * s } else { -d * s };
            let alpha = ((sd + edge + aa) / (2.0 * aa)).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            // 深橙描边 → 亮黄主体，向下略微加深，模仿 emoji 的立体感
            let t = ((sd - edge + aa) / (2.0 * aa)).clamp(0.0, 1.0);
            let r = 176.0 + (255.0 - 176.0) * t;
            let g = 96.0 + (226.0 - 56.0 * py - 96.0) * t;
            let b = 0.0 + (96.0 - 76.0 * py) * t;
            out.extend_from_slice(&[r as u8, g as u8, b as u8, (alpha * 255.0) as u8]);
        }
    }
    out
}
