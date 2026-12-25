//! 配置读取：symbols.json（一级 → 二级 → 符号三元组）+ config.json（界面设置）
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// 数据目录（与程序同级）：方案 *.json 与 NotoColorEmoji.ttf 都放这里
pub const DATA_DIR: &str = "data";
/// 默认方案名（data 目录下 json 的文件名前缀）
pub const DEFAULT_SCHEME: &str = "键影";
/// 老版本的符号表文件名（data/键影.json 不存在时自动搬过去）
pub const SYMBOL_FILE: &str = "symbols.json";
/// 界面设置文件名（仍放在程序目录，不进 data）
pub const CONFIG_FILE: &str = "config.json";
/// 旧文件名（自动迁移）
const SYMBOL_FILE_OLD: &str = "符影分类配置.json";
const CONFIG_FILE_OLD: &str = "设置.json";

/// 符号条目：字段用 Arc 共享，方案树 / 全量索引 / 当前视图可廉价克隆
#[derive(Clone, Debug)]
pub struct Entry {
    /// 码位串，如 "U+1F3F3 U+FE0F U+200D U+1F308"
    pub cp: Arc<str>,
    /// 符号本体（可能多码位）
    pub sym: Arc<str>,
    /// 名称（可多个别名）
    pub names: Arc<[Arc<str>]>,
    /// 首次搜索时懒构建的小写「别名 + 码位」拼串，所有克隆共享
    search_hay: Arc<OnceLock<Arc<str>>>,
}

impl Entry {
    /// 收藏/常用里没有对应方案条目的符号
    pub fn bare(sym: Arc<str>) -> Self {
        Self {
            cp: Arc::from(""),
            sym,
            names: Arc::from([]),
            search_hay: Arc::new(OnceLock::new()),
        }
    }

    /// 小写「别名（空格分隔）\\0 小写码位」，供搜索热路径一次 contains
    pub fn search_hay(&self) -> &str {
        self.search_hay
            .get_or_init(|| {
                let mut s = String::new();
                for n in self.names.iter() {
                    if !s.is_empty() {
                        s.push(' ');
                    }
                    s.push_str(&n.to_lowercase());
                }
                s.push('\0');
                s.push_str(&self.cp.to_lowercase());
                Arc::<str>::from(s)
            })
            .as_ref()
    }
}

#[derive(Clone, Debug)]
pub struct Sub {
    pub name: String,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug)]
pub struct Cat {
    pub name: String,
    pub subs: Vec<Sub>,
    pub count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub cats: Vec<Cat>,
}

impl Config {
    pub fn from_json(v: &Value) -> Config {
        let mut cats = Vec::new();
        let Some(map) = v.as_object() else {
            return Config::default();
        };
        for (cname, cval) in map {
            if cname.starts_with('_') {
                continue;
            }
            let Some(smap) = cval.as_object() else { continue };
            let mut subs = Vec::new();
            let mut count = 0;
            for (sname, sval) in smap {
                if sname.starts_with('_') {
                    continue;
                }
                let Some(arr) = sval.as_array() else { continue };
                let mut entries = Vec::new();
                for item in arr {
                    if let Some(e) = parse_entry(item) {
                        entries.push(e);
                    }
                }
                if entries.is_empty() {
                    continue;
                }
                count += entries.len();
                subs.push(Sub {
                    name: sname.clone(),
                    entries,
                });
            }
            if subs.is_empty() {
                continue;
            }
            cats.push(Cat {
                name: cname.clone(),
                subs,
                count,
            });
        }
        Config { cats }
    }

}

/// 方案派生索引：按符号去重的条目列表 + 符号查找表，随方案只建一次
#[derive(Default)]
pub struct SchemeIndex {
    /// 按符号去重（保持首次出现顺序），供搜索与「全部符号」使用
    pub unique: Vec<Entry>,
    /// 符号 → 条目，供收藏 / 常用查找
    pub by_sym: HashMap<Arc<str>, Entry>,
}

impl SchemeIndex {
    pub fn from_config(cfg: &Config) -> Self {
        let mut unique = Vec::new();
        let mut by_sym = HashMap::new();
        for c in &cfg.cats {
            for s in &c.subs {
                for e in &s.entries {
                    if let std::collections::hash_map::Entry::Vacant(v) =
                        by_sym.entry(e.sym.clone())
                    {
                        let item = e.clone();
                        v.insert(item.clone());
                        unique.push(item);
                    }
                }
            }
        }
        Self { unique, by_sym }
    }
}

fn parse_entry(v: &Value) -> Option<Entry> {
    match v {
        // ["U+02D9", "˙", ["上标点"]]
        Value::Array(a) if a.len() >= 2 => {
            let cp: Arc<str> = a.first().and_then(|x| x.as_str()).unwrap_or("").into();
            let sym: Arc<str> = a.get(1).and_then(|x| x.as_str()).unwrap_or("").into();
            let mut names = Vec::new();
            if let Some(nv) = a.get(2) {
                match nv {
                    Value::Array(list) => {
                        for n in list {
                            if let Some(s) = n.as_str() {
                                names.push(Arc::<str>::from(s));
                            }
                        }
                    }
                    Value::String(s) => names.push(Arc::<str>::from(s.as_str())),
                    _ => {}
                }
            }
            if sym.is_empty() {
                return None;
            }
            Some(Entry {
                cp,
                sym,
                names: names.into(),
                search_hay: Arc::new(OnceLock::new()),
            })
        }
        // {"码位":..,"符号":..,"名称":..} 兼容旧对象写法
        Value::Object(o) => {
            let sym: Arc<str> = o
                .get("符号")
                .or_else(|| o.get("sym"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .into();
            if sym.is_empty() {
                return None;
            }
            let cp: Arc<str> = o
                .get("码位")
                .or_else(|| o.get("cp"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .into();
            let mut names = Vec::new();
            if let Some(nv) = o.get("名称").or_else(|| o.get("names")) {
                match nv {
                    Value::Array(l) => {
                        for n in l {
                            if let Some(s) = n.as_str() {
                                names.push(Arc::<str>::from(s));
                            }
                        }
                    }
                    Value::String(s) => names.push(Arc::<str>::from(s.as_str())),
                    _ => {}
                }
            }
            Some(Entry {
                cp,
                sym,
                names: names.into(),
                search_hay: Arc::new(OnceLock::new()),
            })
        }
        _ => None,
    }
}

// ---------------- 设置 ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 窗口左上角（物理像素）；None = 默认停右下角
    pub pos: Option<[i32; 2]>,
    /// 每行列数
    pub cols: usize,
    /// 面板显示行数（窗口高度随之变化）
    #[serde(default = "row_default")]
    pub rows: usize,
    /// 最近使用（符号文本，最多 60 个）
    pub recent: Vec<String>,
    /// 是否停在主页（最近使用）
    pub home: bool,
    /// 第一个下拉：一级分类。0 = 全部，1.. = 分类下标 + 1
    pub cat: usize,
    /// 一级选「全部」时，第二个下拉的选中项：0 = 全部，1.. = 扁平下标 + 1
    pub sub_all: usize,
    /// 每个一级分类选中的二级：0 = 全部，1.. = 二级下标 + 1
    pub sub: Vec<usize>,
    /// 面板是否折叠
    pub collapsed: bool,
    /// 文字大小档位
    pub glyph_px: f32,
    /// 深色模式（用户自己选，写在本文件里）
    #[serde(default)]
    pub dark: bool,
    /// 显隐面板的全局热键，形如 "Ctrl+Alt+K"；空串 = 不设置
    #[serde(default)]
    pub hotkey: String,
    /// 双击符号发送后，是否同时写入系统剪贴板
    #[serde(default)]
    pub clipboard: bool,
    /// 是否双击才发送（false = 单击即发送），默认开
    #[serde(default = "dbl_default")]
    pub dbl: bool,
    /// 发送符号后是否退出程序（默认关）
    #[serde(default)]
    pub exit_after: bool,
    /// 收藏的符号文本（越靠前越新）
    #[serde(default)]
    pub favs: Vec<String>,
    /// 是否停在收藏视图
    #[serde(default)]
    pub fav: bool,
    /// 窗口是否置顶（默认开）
    #[serde(default = "topmost_default")]
    pub topmost: bool,
    /// 当前生效的方案名（data 目录下 json 文件名去扩展名）
    #[serde(default = "scheme_default")]
    pub scheme: String,
}

fn scheme_default() -> String {
    DEFAULT_SCHEME.to_string()
}

fn dbl_default() -> bool {
    true
}

fn topmost_default() -> bool {
    true
}

fn row_default() -> usize {
    6
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            pos: None,
            cols: 13,
            rows: row_default(),
            recent: Vec::new(),
            home: true,
            cat: 1,
            sub_all: 0,
            sub: Vec::new(),
            collapsed: false,
            glyph_px: 22.0,
            dark: false,
            hotkey: String::new(),
            clipboard: false,
            dbl: true,
            exit_after: false,
            favs: Vec::new(),
            fav: false,
            topmost: true,
            scheme: scheme_default(),
        }
    }
}

impl Settings {
    pub fn sub_of(&self, cat: usize) -> usize {
        *self.sub.get(cat).unwrap_or(&0)
    }
    pub fn set_sub(&mut self, cat: usize, idx: usize) {
        if self.sub.len() <= cat {
            self.sub.resize(cat + 1, 0);
        }
        self.sub[cat] = idx;
    }
    pub fn push_recent(&mut self, sym: &str) {
        self.recent.retain(|s| s != sym);
        self.recent.insert(0, sym.to_string());
        if self.recent.len() > 60 {
            self.recent.truncate(60);
        }
    }
    pub fn is_fav(&self, sym: &str) -> bool {
        self.favs.iter().any(|s| s == sym)
    }
    /// 收藏 / 取消收藏，返回操作后是否处于收藏状态
    pub fn toggle_fav(&mut self, sym: &str) -> bool {
        if let Some(i) = self.favs.iter().position(|s| s == sym) {
            self.favs.remove(i);
            false
        } else {
            self.favs.insert(0, sym.to_string());
            true
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 依次尝试的目录：程序目录 → 上一层 → 上两层 → 当前工作目录
fn search_dirs() -> Vec<PathBuf> {
    let dir = exe_dir();
    let mut dirs = vec![dir.clone()];
    let mut cur = dir;
    for _ in 0..2 {
        match cur.parent() {
            Some(p) => {
                cur = p.to_path_buf();
                dirs.push(cur.clone());
            }
            None => break,
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    dirs
}

/// 数据目录：优先用已存在的 data，都没有就指向程序目录下的 data
pub fn data_dir() -> PathBuf {
    for d in search_dirs() {
        let p = d.join(DATA_DIR);
        if p.is_dir() {
            return p;
        }
    }
    exe_dir().join(DATA_DIR)
}

/// data 目录下的所有方案名（json 文件名去扩展名），按名称排序
pub fn list_schemes() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(data_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let is_json = p
                .extension()
                .map(|x| x.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            if !is_json {
                continue;
            }
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if stem.starts_with('_') || stem.is_empty() {
                    continue;
                }
                v.push(stem.to_string());
            }
        }
    }
    v.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    v.dedup();
    v
}

/// 按方案名加载符号表，返回（实际读取的路径, 结果）。
/// data/<方案>.json 不存在时，把老版本的 symbols.json 搬进 data 再读。
pub fn load_scheme(name: &str) -> (PathBuf, Result<Config, String>) {
    let dir = data_dir();
    let target = dir.join(format!("{name}.json"));
    if target.is_file() {
        return (target.clone(), load_config(&target));
    }
    if let Some(old) = find_config(SYMBOL_FILE) {
        if std::fs::create_dir_all(&dir).is_ok() && std::fs::copy(&old, &target).is_ok() {
            return (target.clone(), load_config(&target));
        }
        return (old.clone(), load_config(&old));
    }
    (target.clone(), Err("读取失败: 找不到方案文件".to_string()))
}

/// 程序文件夹内的配置文件，找不到就往上一层找（方便从 target 目录直接跑）；
/// 新旧文件名都认，找到旧名会顺带迁成新名
pub fn find_config(name: &str) -> Option<PathBuf> {
    let dir = exe_dir();
    let mut dirs = vec![dir.clone()];
    if let Some(p) = dir.parent() {
        dirs.push(p.to_path_buf());
    }
    // 从 target/release 之类的构建目录直接启动时，再试一次当前工作目录
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    for d in &dirs {
        let c = d.join(name);
        if c.is_file() {
            return Some(c);
        }
    }
    let old = match name {
        CONFIG_FILE => CONFIG_FILE_OLD,
        SYMBOL_FILE => SYMBOL_FILE_OLD,
        _ => return None,
    };
    for d in &dirs {
        let c = d.join(old);
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

/// 定位配置文件并返回“应该写在哪”的路径：新名优先，旧名会被迁移到新名
pub fn locate(name: &str) -> PathBuf {
    match find_config(name) {
        Some(p) if p.file_name().map(|f| f == name).unwrap_or(false) => p,
        Some(p) => {
            // 命中旧文件名：把内容搬到新名，删掉旧文件
            let new = p.with_file_name(name);
            if name == CONFIG_FILE || name == SYMBOL_FILE {
                if let Ok(txt) = std::fs::read(&p) {
                    let _ = std::fs::write(&new, txt);
                }
                let _ = std::fs::remove_file(&p);
            }
            new
        }
        None => exe_dir().join(name),
    }
}

pub fn load_config(path: &Path) -> Result<Config, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("读取失败: {e}"))?;
    let v: Value = serde_json::from_str(&txt).map_err(|e| format!("JSON 解析失败: {e}"))?;
    Ok(Config::from_json(&v))
}

pub fn load_settings(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, s: &Settings) {
    if let Ok(txt) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(path, txt);
    }
}
