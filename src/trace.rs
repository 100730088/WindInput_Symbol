//! 可选的启动阶段计时：仅设置 WIS_STARTUP_TRACE 时写入临时目录。
use std::io::Write;
use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();
static ENABLED: OnceLock<bool> = OnceLock::new();

fn enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var_os("WIS_STARTUP_TRACE").is_some())
}

fn log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("wis_startup.log")
}

pub fn init() {
    let _ = START.get_or_init(Instant::now);
    if !enabled() {
        return;
    }
    let header = format!("=== wis startup pid={} ===\n", std::process::id());
    let _ = std::fs::write(log_path(), header);
}

pub fn mark(msg: &str) {
    if !enabled() {
        return;
    }
    let start = START.get_or_init(Instant::now);
    let line = format!("{:>8.1} ms  {}\n", start.elapsed().as_secs_f64() * 1000.0, msg);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = f.write_all(line.as_bytes());
    }
}
