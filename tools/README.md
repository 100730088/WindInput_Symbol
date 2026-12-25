# tools —— 数据生成脚本与源数据

脚本均为 Python 3（UTF-8），不在构建流程里，按需手动运行。界面资料（逆向、探针、截图测试）已归档到 `docs/_archive/tools/`（不进仓库）。

## 现行脚本（直接对当前仓库数据运行）

| 脚本 | 用途 | 输入 → 输出 | 依赖 |
| --- | --- | --- | --- |
| `build_emoji.py` | 按 Unicode 官方 emoji-test.txt（18.0）+ CLDR 中文注解重建方案里的「Emoji表情」分类（排除肤色/发色变体） | `emoji-test.txt`、`zh_annotations.xml`、`fonts/NotoColorEmoji.ttf` + `Releases/data/键影.json` → 写回 `Releases/data/键影.json`（改前先把旧文件备份到 `docs/_archive/symbol_before_emoji.json`） | `fontTools` |
| `subset_noto.py` | 裁剪 Noto Color Emoji 子集：只保留系统 Segoe UI Emoji 没有的码位（覆盖符号库所需条目，含 GSUB 合成表） | `fonts/NotoColorEmoji.ttf` + `Releases/data/键影.json` → `Releases/data/NotoColorEmoji.ttf`；结束时校验子集 cmap 完整 | `fontTools` |
| `compact_symbols.py` | 把方案 JSON 重排成紧凑格式：每个符号三元组占一行，其余层级 2 空格缩进；写前自检数据一致 | 参数指定方案文件，缺省 `Releases/data/键影.json`，原地写回 | 无 |

重建 Emoji 的典型顺序：`build_emoji.py` → `compact_symbols.py` →（如需重裁字体）`subset_noto.py`，改完跑程序核对。

## 建库期一次性转换脚本（留作过程参考）

以下脚本是把原版程序的分类数据转成当前嵌套方案格式的各阶段步骤，路径常量沿用当时的工作目录（输入中间文件 `symbols.json`、`符影分类配置.json`、`analysis/` 等，散件归档在 `docs/_archive/`），**不能直接对当前仓库结构运行**。

| 脚本 | 阶段作用 |
| --- | --- |
| `config_to_flat.py` | 两段式《符影分类配置.json》→ 平铺 `categories.json` |
| `gen_config_v2.py` | `categories.json` → 两段式《符影分类配置.json》 |
| `nest_config.py` | 两段式配置 → 以一级/二级分类嵌套的结构 |
| `build_symbols_v3.py` | 裸字符条目 → `[码位, 符号, 名称数组]` 三元组，补齐中文名并校验 |
| `map_unassigned.py` | 给无归属符号按 Unicode 块/名称规则建议二级分类，输出建议 CSV |
| `export_symbols.py` | 符号库 + 分类表 → CSV 明细（`symbols.csv` / `cat_detail.csv` / `cat_summary.csv` / `uncategorized.csv`） |

## 源数据

| 文件 | 说明 |
| --- | --- |
| `categories.json` | 从原版程序 .rdata 分类表提取的 67 个二级分类（`[id, 名称, 空格分隔符号串]`） |
| `emoji-test.txt` | Unicode 官方 emoji-test.txt（18.0） |
| `zh_annotations.xml` | CLDR 中文注解（生成中文名与搜索关键词） |
| `fonts/NotoColorEmoji.ttf` | Noto Color Emoji 2.057 完整原版（10.7 MB，裁剪源；与 `docs/_archive/NotoColorEmoji_full.ttf` 相同） |
