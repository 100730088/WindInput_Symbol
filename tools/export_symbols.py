# -*- coding: utf-8 -*-
"""把 symbols.json + categories.json 合成为可直接转表格的结构化数据（CSV）。

输出到 .sheet-materials/<ts>/：
  symbols.csv      每个符号一行（界面顺序），含一级/二级分类、Unicode 码位
  cat_detail.csv   每个「分类 x 符号」一行（4807 行，含跨分类重复）
  cat_summary.csv  67 个二级分类 + 3 个一级分类的汇总
  uncategorized.csv 无分类归属的符号
"""
import json, csv, os, sys, unicodedata
from collections import defaultdict, Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, '.sheet-materials', 'out')
os.makedirs(OUT, exist_ok=True)

cat = json.load(open(os.path.join(ROOT, 'analysis', 'categories.json'), encoding='utf-8'))['categories']
sym = json.load(open(os.path.join(ROOT, 'symbols.json'), encoding='utf-8'))['symbols']

PAGE = {}  # 一级分类
for cid, name, s in cat:
    PAGE[cid] = '文字数理' if cid < 1100 else ('图形图案' if cid < 1200 else 'Emoji表情')

VS = {'\ufe0e', '\ufe0f'}
# C0 控制字符 unicodedata 不给名字，手工补
C0_NAMES = {0x09: 'CHARACTER TABULATION (TAB)', 0x0A: 'LINE FEED (LF)',
            0x0D: 'CARRIAGE RETURN (CR)', 0x08: 'BACKSPACE', 0x0B: 'LINE TABULATION',
            0x0C: 'FORM FEED', 0x07: 'BELL', 0x1B: 'ESCAPE'}
def norm(s):
    """去变体选择符后比对：分类串写的是 ☺️(U+263A U+FE0F)，符号库写的是 ☺(U+263A)。"""
    return ''.join(ch for ch in s if ch not in VS)

def cps(s):
    return ' '.join('U+%04X' % ord(c) for c in s)

def esc(s):
    out = []
    for c in s:
        o = ord(c)
        out.append('\\u%04x' % o if o <= 0xFFFF else '\\U%08x' % o)
    return ''.join(out)

def cname(s):
    parts = []
    for c in s:
        o = ord(c)
        if o in C0_NAMES:
            parts.append(C0_NAMES[o])
            continue
        try:
            parts.append(unicodedata.name(c))
        except ValueError:
            parts.append('UNNAMED-%04X' % o)
    return ' + '.join(parts)

def kind(s):
    o = [ord(c) for c in s]
    if len(s) == 1:
        return '单码位'
    if '\u200d' in s:
        return 'ZWJ合并序列'
    if len(s) == 2 and o[1] in (0xFE0E, 0xFE0F):
        return '基字符+变体选择符'
    if any(0x1F3FB <= x <= 0x1F3FF for x in o):
        return '肤色修饰'
    return '多码位组合'

# ASCII 组（id 1028）在 .rdata 里符号串是空串，内容由程序运行时生成：
#   0x14002f260 先压入 U+0009(TAB)、U+0020(空格)，再循环 0x21..0x7E 逐个压入，共 96 个。
#   建页函数 0x14002e040 遇到名称恰为 "ASCII" 的项会跳过符号串、直接取这个 vector。
RUNTIME_ASCII = [chr(0x09), chr(0x20)] + [chr(c) for c in range(0x21, 0x7F)]

def toks_of(name, s):
    if name == 'ASCII':
        return RUNTIME_ASCII
    return [t for t in s.split(' ') if t]

# ---- 分类索引：归一化符号 -> [(cid, 名称, 一级, 组内序号)] ----
idx = defaultdict(list)
rows_detail = []
for cid, name, s in cat:
    toks = toks_of(name, s)
    for pos, t in enumerate(toks, 1):
        rec = (cid, name, PAGE[cid], pos, t)
        idx[norm(t)].append(rec)
        rows_detail.append(rec)

# ---- 主表 ----
main_rows = []
unc = []
for i, (s, kw) in enumerate(sym, 1):
    hits = idx.get(norm(s), [])
    # 去重：同一分类内可能有同一符号的两种写法（带/不带 FE0F）
    seen, hs = set(), []
    for h in hits:
        if h[0] in seen:
            continue
        seen.add(h[0]); hs.append(h)
    if hs:
        lv1 = ' / '.join(sorted({h[2] for h in hs}, key=lambda x: ('文字数理', '图形图案', 'Emoji表情').index(x)))
        lv2 = ' / '.join(h[1] for h in hs)
        ids = ' / '.join(str(h[0]) for h in hs)
        main_rows.append([i, s, cps(s), esc(s), len(s), kind(s), cname(s),
                          lv1, lv2, ids, kw, '是' if len(hs) > 1 else '否'])
    else:
        main_rows.append([i, s, cps(s), esc(s), len(s), kind(s), cname(s),
                          '未分类', '未分类', '', kw, '否'])
        unc.append([i, s, cps(s), esc(s), len(s), kind(s), cname(s), kw])

H1 = ['序号', '符号', 'Unicode码位', '编码串', '码位数', '构成类型', 'Unicode名称',
      '一级分类', '二级分类', '二级分类ID', '关键词', '跨分类']
def w(path, header, rows):
    with open(os.path.join(OUT, path), 'w', encoding='utf-8-sig', newline='') as f:
        wr = csv.writer(f)
        wr.writerow(header); wr.writerows(rows)

w('symbols.csv', H1, main_rows)
w('uncategorized.csv', H1[:7] + ['关键词'], unc)

# ---- 分类明细 ----
libr = {norm(s) for s, _ in sym}
rows_detail2 = []
for h in rows_detail:
    x = h[4]
    rows_detail2.append([h[2], h[0], h[1], h[3], x, cps(x), esc(x), len(x), kind(x), cname(x),
                         '是' if norm(x) in libr else '否'])
w('cat_detail.csv', ['一级分类', '二级分类ID', '二级分类', '组内序号', '符号', 'Unicode码位',
                     '编码串', '码位数', '构成类型', 'Unicode名称', '在符号库中'], rows_detail2)

# ---- 汇总 ----
summ = []
for cid, name, s in cat:
    toks = toks_of(name, s)
    d = {norm(t) for t in toks}
    miss = [t for t in toks if norm(t) not in libr]
    summ.append([PAGE[cid], cid, name, len(toks), len(d), len(miss),
                 ' '.join(miss)])
for pg in ('文字数理', '图形图案', 'Emoji表情'):
    rs = [r for r in summ if r[0] == pg]
    summ.append([pg, '', '【小计】', sum(r[3] for r in rs), sum(r[4] for r in rs), sum(r[5] for r in rs), ''])
summ.append(['合计', '', '', sum(r[3] for r in summ if r[1] != '' and r[2] != '【小计】'),
             '', '', ''])
w('cat_summary.csv', ['一级分类', '二级分类ID', '二级分类', '符号数(含重复)', '符号数(去重)',
                      '不在符号库中', '缺失符号'], summ)

print('OUT =', OUT)
print('symbols.csv     ', len(main_rows), '行')
print('cat_detail.csv  ', len(rows_detail2), '行')
print('cat_summary.csv ', len(summ), '行')
print('uncategorized.csv', len(unc), '行')
print('一级分类分布:', Counter(r[7] for r in main_rows))
print('跨分类符号    :', sum(1 for r in main_rows if r[11] == '是'))
print('构成类型分布  :', Counter(r[5] for r in main_rows))
print('不在符号库的分类符号:', [(r[1], r[4], r[6]) for r in summ if r[5] and r[5] != '【小计】'])
