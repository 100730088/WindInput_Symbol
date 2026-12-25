# -*- coding: utf-8 -*-
"""用 Unicode 官方 emoji-test.txt(18.0) + CLDR 中文注解，重建方案文件（Releases/data/键影.json）的「Emoji表情」分类。

- 只取 fully-qualified、排除 Component、排除肤色(1F3FB..1F3FF)与发色(1F9B0..1F9B3)变体
- 9 个官方大类映射到原配置的 9 个中文子组
- 名称：CLDR 中文短名（tts）优先，其次原配置中文名；再补原配置别名 + CLDR 关键词 + 英文名
"""
import json
import os
import re
import shutil
import xml.etree.ElementTree as ET
from collections import OrderedDict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
CFG = os.path.join(ROOT, 'Releases', 'data', '键影.json')
TEST = os.path.join(HERE, 'emoji-test.txt')
ZH = os.path.join(HERE, 'zh_annotations.xml')

SKIN = set(range(0x1F3FB, 0x1F400))
HAIR = {0x1F9B0, 0x1F9B1, 0x1F9B2, 0x1F9B3}

GROUP_CN = OrderedDict([
    ('Smileys & Emotion', '笑脸与情感'),
    ('People & Body', '人物与身体'),
    ('Animals & Nature', '动物与自然'),
    ('Food & Drink', '食物与饮品'),
    ('Travel & Places', '旅行与地点'),
    ('Activities', '活动'),
    ('Objects', '物品'),
    ('Symbols', '标志'),
    ('Flags', '旗帜'),
])
ORDER = list(GROUP_CN.values())


def norm(cps):
    return tuple(c for c in cps if c not in (0xFE0F, 0xFE0E))


def cpkey(cps):
    return ' '.join('U+%04X' % c for c in cps)


# ---------- 1. 官方 emoji ----------
items = []          # (group_cn, cps, char, en_name)
g = None
for ln in open(TEST, encoding='utf-8'):
    ln = ln.rstrip('\n')
    if ln.startswith('# group:'):
        g = ln.split(':', 1)[1].strip()
    elif ln and not ln.startswith('#'):
        left, right = ln.split('#', 1)
        body, status = left.split(';')
        cps = [int(x, 16) for x in body.split()]
        status = status.strip()
        m = re.match(r'^(?:\S+\s+)?E\d+\.\d+\s+(.*)$', right.strip())
        name = m.group(1).strip() if m else re.sub(r'^\S+\s+', '', right).strip()
        if status != 'fully-qualified' or g not in GROUP_CN:
            continue
        if set(cps) & (SKIN | HAIR):
            continue
        items.append((GROUP_CN[g], cps, ''.join(chr(c) for c in cps), name))
print('官方 fully-qualified（无肤色/发色）:', len(items))

# ---------- 2. CLDR 中文注解 ----------
zh = {}
root = ET.parse(ZH).getroot()
for ann in root.iter('annotation'):
    cp = ann.get('cp') or ''
    if not cp:
        continue
    t = ann.get('type')
    d = zh.setdefault(cp, {'tts': '', 'kw': []})
    if t == 'tts':
        d['tts'] = (ann.text or '').strip()
    elif t is None:
        d['kw'] = [x.strip() for x in (ann.text or '').split('|') if x.strip()]
print('CLDR 条目:', len(zh))

# ---------- 3. 原配置里的中文名 ----------
cfg = json.load(open(CFG, encoding='utf-8'), object_pairs_hook=OrderedDict)
old_names = {}
for sub, arr in cfg['Emoji表情'].items():
    for e in arr:
        cps = tuple(int(x[2:], 16) for x in e[0].split())
        old_names.setdefault(norm(cps), list(e[2]))

# ---------- 3.5 字体覆盖：系统 Segoe UI Emoji + 随程序附带的 Noto Color Emoji ----------
from fontTools.ttLib import TTFont
_seg = TTFont(r'C://Windows//Fonts//seguiemj.ttf', fontNumber=0, lazy=True).getBestCmap()
_noto = TTFont(os.path.join(HERE, 'fonts', 'NotoColorEmoji.ttf'), fontNumber=0, lazy=True).getBestCmap()
def _ok(cp, cmap):
    return cp in (0x200D, 0xFE0F, 0xFE0E) or cp in cmap
def supported(cps):
    return all(_ok(c, _seg) for c in cps) or all(_ok(c, _noto) for c in cps)
def need_noto(cps):
    return all(_ok(c, _noto) for c in cps) and not all(_ok(c, _seg) for c in cps)

# ---------- 4. 组装 ----------
new = OrderedDict((k, []) for k in ORDER)
seen = set()
skipped = []
for group, cps, char, en in items:
    n = norm(cps)
    if n in seen:
        continue
    seen.add(n)
    names = []
    tts = zh.get(char, {}).get('tts', '')
    if tts:
        names.append(tts)
    for o in old_names.get(n, []):
        if o not in names:
            names.append(o)
    for kw in zh.get(char, {}).get('kw', [])[:4]:
        if kw not in names:
            names.append(kw)
    if not names:
        names.append(en)
    elif en and en.lower() not in [x.lower() for x in names]:
        names.append(en)
    if not supported(cps):
        skipped.append((cpkey(cps), char, names[0] if names else ''))
        continue
    new[group].append([cpkey(cps), char, names[:6]])

# 原配置里有、但新版官方没有的（旧写法），按原顺序补在末尾，避免丢内容
for sub, arr in cfg['Emoji表情'].items():
    for e in arr:
        cps = tuple(int(x[2:], 16) for x in e[0].split())
        if norm(cps) in seen:
            continue
        seen.add(norm(cps))
        new.setdefault(sub, []).append([e[0], e[1], e[2]])
        print('  保留旧写法:', e[0], e[2][:1])

cfg['Emoji表情'] = new

shutil.copy(CFG, os.path.join(ROOT, 'docs', '_archive', 'symbol_before_emoji.json'))
json.dump(cfg, open(CFG, 'w', encoding='utf-8'), ensure_ascii=False, indent=2)

tot = 0
for k, v in cfg.items():
    if isinstance(v, dict):
        n = sum(len(x) for x in v.values())
        tot += n
    else:
        n = len(v)
    print(f'{k}: {n}')
print('总位置', tot)
for k, v in new.items():
    print(f'  {k}: {len(v)}')
print('两个字体都没字形而略过:', len(skipped))
print('需要 Noto 备用字体:', sum(1 for k, v in new.items() for e in v if need_noto(tuple(int(x[2:], 16) for x in e[0].split()))))
for x in skipped[:6]:
    print('   ', x[0], x[2])
print('⚡ 存在:', any(e[1] == '\u26a1' for arr in new.values() for e in arr))
print('样例:', new['旅行与地点'][0], new['笑脸与情感'][0])
