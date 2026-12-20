# -*- coding: utf-8 -*-
"""把 NotoColorEmoji.ttf 裁剪到只含符号库需要的字形。

规则（与程序 want_alt/cover 逻辑对应）：
- 程序对每个码位判断：Segoe UI Emoji 有 → 用系统字体；没有且 Noto 有 → 整条符号用 Noto 渲染。
- 因此 Noto 子集必须覆盖：符号库中「任一码位不在 Segoe cmap 里」的条目的全部码位
  （多码位序列要整条保留，如 ZWJ 组合、Tag 旗）。
- 其余字形（Segoe 已覆盖的绝大部分、未收录的）全部丢弃。
"""
import io
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, 'WindInput_Symbol', 'symbols.json')
# 源字体：完整原版（已归档）；输出直接顶到程序目录的 NotoColorEmoji.ttf
NOTO = os.path.join(ROOT, 'archive', 'NotoColorEmoji_full.ttf')
SEGOE = 'C:/Windows/Fonts/seguiemj.ttf'
OUT = os.path.join(ROOT, 'WindInput_Symbol', 'fonts', 'NotoColorEmoji.ttf')

from fontTools.ttLib import TTFont

# 1. Segoe UI Emoji 的 cmap 覆盖
seg = TTFont(SEGOE, lazy=True)
seg_cps = set()
for table in seg['cmap'].tables:
    seg_cps.update(table.cmap.keys())
seg.close()
print('Segoe cmap:', len(seg_cps))

# 2. 符号库全部码位（按条目分组）
data = json.load(io.open(SRC, encoding='utf-8'))

def walk(x, acc):
    if isinstance(x, list) and len(x) == 3 and isinstance(x[0], str) and x[0].startswith('U+'):
        acc.append(x)
    elif isinstance(x, list):
        for v in x:
            walk(v, acc)
    elif isinstance(x, dict):
        for k, v in x.items():
            if k.startswith('_'):
                continue
            walk(v, acc)

entries = []
walk(data, entries)
print('符号条目:', len(entries))

# 3. 找出 Segoe 缺失的条目 → 整条保留
keep = set()
n_missing = 0
for code, char, names in entries:
    cps = set()
    for tok in code.split():
        if tok.startswith('U+'):
            cps.add(int(tok[2:], 16))
    cps.update(ord(c) for c in char)  # 双保险：符号本体逐码点
    if any(cp not in seg_cps for cp in cps):
        n_missing += 1
        keep |= cps
print('Segoe 缺失条目:', n_missing, '→ 保留码位:', len(keep))

# 4. 安全垫：变体选择符与 ZWJ（序列拼接总要用到）
for cp in (0x200D, 0xFE0E, 0xFE0F, 0x0020):
    keep.add(cp)

# 5. 只保留 Noto 里真实有字形的
noto = TTFont(NOTO, lazy=True)
noto_cps = set()
for table in noto['cmap'].tables:
    noto_cps.update(table.cmap.keys())
noto.close()
final = sorted(cp for cp in keep if cp in noto_cps)
dropped = keep - set(final)
print('Noto cmap:', len(noto_cps), '| 最终保留:', len(final))
if dropped:
    print('Noto 也没有的（跳过）:', [hex(c) for c in sorted(dropped)])

uni = ','.join(f'U+{cp:04X}' for cp in final)
# 注意：不能加 --layout-features=（空），GSUB 是 Tag 旗 / ZWJ 组合 emoji 的合成查表
cmd = [
    sys.executable, '-m', 'fontTools.subset', NOTO,
    '--unicodes=' + uni,
    '--output-file=' + OUT,
    '--no-hinting',
    '--name-IDs=0,1,2,3,4,6',
]
r = subprocess.run(cmd, capture_output=True, text=True)
if r.returncode != 0:
    print(r.stderr[-2000:])
    sys.exit(1)

size = os.path.getsize(OUT)
print('输出:', OUT, size, 'bytes')

# 6. 校验：子集 cmap 必须完整覆盖 final
sub = TTFont(OUT, lazy=True)
sub_cps = set()
for table in sub['cmap'].tables:
    sub_cps.update(table.cmap.keys())
sub.close()
miss = [hex(c) for c in final if c not in sub_cps]
assert not miss, f'子集缺码位: {miss}'
print('校验通过：子集完整覆盖全部所需码位')
