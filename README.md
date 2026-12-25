<div align="center">

# WindInput_Symbol —— 符影符号面板（清风输入法符号输入辅助工具）

Windows 符号输入浮窗：5102 个符号双击即打进任何窗口，emoji 彩色渲染，配置文件驱动，单文件约 3.5 MB。

![浅色](docs/preview.png)&nbsp;&nbsp;![深色](docs/preview_dark.png)

</div>

---

## 特性

- **双击发送**：光标放在目标窗口（记事本、微信、Word…），双击面板符号即输入，焦点自动还回去；底栏正中显示目标进程的图标与名字。
- **配置驱动**：界面层级 = 方案文件（`data\键影.json`）的层级。增删分类、调整顺序、加符号只改数据文件，不用改代码。
- **多方案**：`data` 目录下每个 `.json` 就是一个方案，菜单「☰ → 方案」（右侧带箭头，悬停即展开）向右弹出切换，当前方案名后打勾，选择记忆在 `config.json`。
- **发送模式**：菜单「☰ → 发送模式」二级菜单里集中三个开关——剪贴板同步、双击发送（关掉即单击发送）、发后退出（送出符号即关闭面板，适合挂在快捷方式上一次取一个符号）。
- **收藏夹**：右键符号「加入收藏」，左上角爱心在常用符号/收藏夹之间切换。
- **搜索**：按中文名、别名、符号本体或码位过滤（如「闪电」「1F9」「U+2026」）。
- **彩色 emoji**：DirectWrite + Direct2D 逐字符渲染；系统字体画不了的新 emoji（🫠 🫡 🪿 等 138 项）自动改用自带的 Noto Color Emoji。
- **深浅色主题**、列数/行数可调（4~20 × 1~16）、显隐热键、剪贴板同步、面板位置记忆。

## 使用

到 [Releases](https://github.com/100730088/WindInput_Symbol/releases) 下载最新一版的 zip（当前 `WindInput_Symbol_v1.1.9.zip`），解压后保持 `config.json` 与 `data/` 同级，双击 `WindInput_Symbol.exe` 即可。本仓库的 `Releases\` 目录就是已解压好的自包含运行单元，整个拷走即可运行；`dist\` 里是历版 zip 归档。

### 启动参数

```
WindInput_Symbol.exe [一级分类名] [二级分类名]
```

启动时直接打开指定分类，只影响本次运行，不改写已保存的默认视图。可写进快捷方式的「目标」。

- 只传一个参数：`ALL` / `FAV` / `USED` = 全部 / 收藏夹 / 常用；传一级分类名则该级默认「全部」；传二级分类名则定位到第一个含该二级的一级分类。
- 传两个参数：精确定位到该一级下的该二级，如 `WindInput_Symbol.exe Emoji表情 笑脸与情感`。
- 分类名按当前方案（`data\键影.json`）里的名字，精确匹配优先、也支持部分匹配。菜单「☰ → 帮助」内有同样说明。

## 从源码构建

需要 Rust 1.85+（`edition = "2024"`）。

```
cargo build --release
```

产物在 `target\release\windinput_symbol.exe`，改名 `WindInput_Symbol.exe` 覆盖到 `Releases\` 目录运行（该目录已自带 `data\` 与 `config.json`）。
注意：程序按 exe 所在目录找 `data\` 和 `config.json`（找不到会回退到上一级、上两级和当前工作目录），别把 exe 单独拎出去跑。

`build.rs` 用 ⚡ 图标数据（`src/icon_data.rs`）生成多尺寸 PNG 压缩帧 ico，再调 `windres` 链接进 exe 资源；`windres` 不可用时只输出 warning 跳过，窗口图标仍由运行时绘制。
release 配置已做体积优化（`opt-level="z"` + LTO + 单 codegen unit + strip + `panic="abort"`），产物约 3.5 MB；当前构建零警告。

## 文件说明

| 文件 | 说明 |
| --- | --- |
| `data\键影.json` | 默认方案：界面结构与符号数据（见下） |
| `data\*.json` | 其它方案，文件名去掉 `.json` 就是「☰ → 方案」里的名字 |
| `data\NotoColorEmoji.ttf` | 备用彩色 emoji 字体（Noto Color Emoji 2.057，自带、无需安装） |
| `config.json` | 程序运行时自己写：窗口位置、列数、行数、最近使用、收藏、深浅色、热键、当前方案等；删掉恢复默认 |

方案条目写法（每个条目独占一行）：

```
["U+02D9", "˙", ["上标点"]]
```

- 第 0 项：码位串（多码位用空格分隔）
- 第 1 项：符号本体，程序按它渲染与输入
- 第 2 项：名称数组，可多个别名，供搜索匹配

层级即界面层级：一级分类（对象）→ 二级分类（数组）→ 符号条目。以 `_` 开头的键会被忽略。符号要写真实字符（UTF-8），不要写 `\u` 转义。

## 面板操作速查

| 位置 | 功能 |
| --- | --- |
| ☰（左上角） | 菜单：常用符号、收藏夹 ┃ 复位位置、浅色模式 ┃ 置顶（默认开）、发送模式 ┃ 方案、帮助、设置；悬停提示第二行显示当前方案 |
| ♥ | 常用符号 / 收藏夹切换 |
| 两个下拉 | 一级分类 / 二级分类（选「全部」时显示「一级：全部」「二级：全部」，长列表自动分多列） |
| 搜索框 | 名称 / 符号 / 码位过滤，× 清空 |
| `12 × 6` | 弹出「列数 / 行数」加减菜单，窗口随之变大变小 |
| ∧ / ∨ | 折叠成一条标题栏 / 展开 |
| 右键符号 | 复制 符号、复制 符号名、加入收藏 / 取消收藏 |
| 悬停符号 | 鼠标一放上就即刻显示提示框（无延迟），移出即消失；Unicode 与分类 11px、名称 13px、所属「一级>二级」分类多行，文字居中 |
| ❌（右上角） | 退出程序 |
| 底栏 | 左：‹ 页码 ›；中：目标进程图标 + 进程名；右：本页数量 - 当前分类 |
| 键盘 `1 / 2 / 3` | 切换爱心（常用/收藏夹）/ 一级分类 / 二级分类 |
| 键盘 `PageUp / PageDown`、`↑ / ↓` | 上一页 / 下一页（面板可见即可，搜索框有焦点时不抢键） |
| `Esc` | 逐层关闭菜单/面板；没有可关的就退出程序 |

设置面板里可调：列数行数、符号大小（14~40）、显隐热键（默认不设，录制时按 Esc 取消）；
最下面一排可快捷打开程序目录 / config.json / 当前方案 json。

## 技术说明

- Rust（2024 edition）+ eframe/egui 0.38 + windows 0.62，无边框透明置顶窗口全手绘，无控制台窗口；release 构建零警告。
- 符号渲染：DirectWrite + Direct2D 逐字符画到纹理，先量「墨迹框」再居中/缩放——① ❶ 这类圈数字不切边，楔形文字等超大字形自动缩进格子；深色模式下 Mono 字符用浅色墨水重画。
- 启动性能：首屏字形由后台线程并行预热（每线程独占渲染器，生成位图后交回 UI 线程上传）；目标窗口进程名与图标异步获取，不让 UI 线程做进程/Shell 调用。设置环境变量 `WIS_STARTUP_TRACE` 可把启动阶段计时写入临时目录的 `wis_startup.log`。
- 发送：`SendInput` Unicode 直打；目标窗口通过前台窗口判定，图标经 `SHGetFileInfoW` 提取。
- Emoji 数据按 Unicode 官方 emoji-test.txt（18.0）+ CLDR 中文注解重建，支持中文关键词搜索；不含肤色/发色组合变体。
- 方案数据与字体子集由 `tools/` 下的脚本生成，脚本输入输出与依赖见 [tools/README.md](tools/README.md)。

## 目录结构

```
WindInput_Symbol/
├─ Releases/                   # 发布单元：整个目录拷走即可运行
│  ├─ WindInput_Symbol.exe
│  ├─ config.json              # 配置（按 exe 目录定位，程序运行时写；不进仓库）
│  ├─ Readme.md                # 面向使用者的完整说明
│  └─ data/                    # 方案与字体
│     ├─ 键影.json             # 默认方案：界面结构与符号数据
│     ├─ Unicode.json          # 另一套方案示例（中英文分类）
│     └─ NotoColorEmoji.ttf    # 备用彩色 emoji 字体（裁剪版）
├─ dist/                       # 历史发布 zip 归档（不进仓库）
├─ docs/
│  ├─ preview.png / preview_dark.png
│  └─ _archive/                # 开发期归档、逆向与表格材料、归档脚本索引（不进仓库）
├─ tools/                      # 数据生成脚本与源数据
│  ├─ README.md                # 脚本用途、输入输出、依赖说明
│  ├─ build_emoji.py           # 重建 Emoji 分类（emoji-test + CLDR）
│  ├─ subset_noto.py           # 重建 Noto 子集字体
│  ├─ compact_symbols.py       # 方案 JSON 紧凑格式化
│  ├─ build_symbols_v3.py / nest_config.py / gen_config_v2.py /
│  │  config_to_flat.py / map_unassigned.py / export_symbols.py   # 建库期一次性转换脚本
│  ├─ categories.json / emoji-test.txt / zh_annotations.xml       # 源数据
│  └─ fonts/NotoColorEmoji.ttf # 完整原版字体（裁剪源）
├─ src/
│  ├─ main.rs                  # 窗口、绘制、交互、发送
│  ├─ config.rs                # 方案与配置解析、路径回退
│  ├─ glyph.rs                 # 符号 / emoji 渲染
│  ├─ glyph_prefetch.rs        # 首屏字形并行预热
│  ├─ proc_info.rs             # 目标进程名与图标异步获取
│  ├─ icon_data.rs             # ⚡ 图标像素数据（build.rs 与运行时共用）
│  ├─ trace.rs                 # 可选启动阶段计时（WIS_STARTUP_TRACE → wis_startup.log）
│  └─ win.rs                   # Windows API 封装
├─ build.rs                    # 生成并嵌入 exe 图标
├─ Cargo.toml / Cargo.lock
└─ README.md
```
