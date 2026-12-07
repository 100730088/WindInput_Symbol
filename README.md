<div align="center">

# WindInput_Symbol —— 符影符号面板（清风输入法符号输入辅助工具）

Windows 符号输入浮窗：5102 个符号双击即打进任何窗口，emoji 彩色渲染，配置文件驱动，单文件 3 MB。

![浅色](docs/preview.png)&nbsp;&nbsp;![深色](docs/preview_dark.png)

</div>

---

## 特性

- **双击发送**：光标放在目标窗口（记事本、微信、Word…），双击面板符号即输入，焦点自动还回去；底栏正中显示目标进程的图标与名字。
- **配置驱动**：界面层级 = `symbols.json` 的层级。增删分类、调整顺序、加符号只改数据文件，不用改代码。
- **收藏夹**：右键符号「添加到收藏夹」，左上角爱心在常用符号/收藏夹之间切换。
- **搜索**：按中文名、别名、符号本体或码位过滤（如「闪电」「1F9」「U+2026」）。
- **彩色 emoji**：DirectWrite + Direct2D 逐字符渲染；系统字体画不了的新 emoji（🫠 🫡 🪿 等 138 项）自动改用自带的 Noto Color Emoji。
- **深浅色主题**、列数/行数可调（4~20 × 1~16）、显隐热键、剪贴板同步、面板位置记忆。

## 使用

到 [Releases](https://github.com/100730088/WindInput_Symbol/releases) 下载 `WindInput_Symbol_v1.0.zip`，解压后双击 `WindInput_Symbol.exe` 即可。

## 从源码构建

```
cargo build --release
```

产物在 `target\release\windinput_symbol.exe`，改名 `WindInput_Symbol.exe` 放到含 `symbols.json` 与 `fonts\` 的目录运行（仓库里两个都自带了）。
注意：程序按 exe 所在目录找 `symbols.json / config.json / fonts\`，别直接在 `target\release` 里双击运行。

release 配置已做体积优化（`opt-level="z"` + LTO + 单 codegen unit + strip + `panic="abort"`），产物约 3.0 MB。

## 文件说明

| 文件 | 说明 |
| --- | --- |
| `symbols.json` | 界面结构与符号数据（见下） |
| `config.json` | 程序运行时自己写：窗口位置、列数、行数、最近使用、收藏、深浅色、热键等；删掉恢复默认 |
| `fonts/NotoColorEmoji.ttf` | 备用彩色 emoji 字体（Noto Color Emoji 2.057，自带、无需安装） |

`symbols.json` 条目写法（每个条目独占一行）：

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
| ♥（左上角） | 常用符号 / 收藏夹切换 |
| 主页 ▾ | 常用符号、复位位置、剪贴板、双击发送、深浅色、设置 |
| 两个下拉 | 一级分类 / 二级分类（长列表自动分多列） |
| 搜索框 | 名称 / 符号 / 码位过滤，× 清空 |
| `12 × 6` | 弹出「列数 / 行数」加减菜单，窗口随之变大变小 |
| ∧ / ∨ | 折叠成一条标题栏 / 展开 |
| 右键符号 | 发送到剪贴板、添加到收藏夹 / 取消收藏 |
| 底栏 | 左：‹ 页码 ›；中：目标进程图标 + 进程名；右：本页数量 - 当前分类 |
| 键盘 `1 / 2 / 3` | 主页菜单 / 一级分类 / 二级分类 |
| `Esc` | 逐层关闭菜单/面板；没有可关的就退出程序 |

设置面板里可调：列数行数、符号大小（14~40）、显隐热键（默认不设，录制时按 Esc 取消）；
最下面一排可快捷打开程序目录 / config.json / symbols.json。

## 技术说明

- Rust + eframe/egui 0.28 + windows 0.62，无边框透明置顶窗口全手绘，无控制台窗口。
- 符号渲染：DirectWrite + Direct2D 逐字符画到纹理，先量「墨迹框」再居中/缩放——① ❶ 这类圈数字不切边，楔形文字等超大字形自动缩进格子；深色模式下 Mono 字符用浅色墨水重画。
- 发送：`SendInput` Unicode 直打；目标窗口通过前台窗口判定，图标经 `SHGetFileInfoW` 提取。
- Emoji 数据按 Unicode 官方 emoji-test.txt（18.0）+ CLDR 中文注解重建，支持中文关键词搜索；不含肤色/发色组合变体。
