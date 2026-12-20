# -*- coding: utf-8 -*-
"""把分类配置里的裸字符改成带「Unicode 码位 + 符号 + 名称(可多个)」的条目。

输出结构（纯靠结构，不带 id）：
  {
    "_说明": [...],
    "文字数理": { "标点符号": [ {"Unicode":"U+02D9","符号":"˙","名称":["点"]}, ... ], ... },
    "图形图案": {...},
    "Emoji表情": {...}
  }

名称来源优先级：
  1) ASCII 组 96 个 → 内置中文名表（统一口径，不依赖符号库）
  2) 符号库 symbols.json 的关键词（同一符号多条记录取并集去重）
  3) U+3036 等库外零星字符 → 内置补充表
  4) 兜底 → Unicode 官方名
"""
import json
import os
import sys
import unicodedata
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, '..', '符影分类配置.json')
DST = SRC
SYM = os.path.join(HERE, '..', 'symbols.json')

META_KEYS = ('_说明', '_一级分类ID')

# ---------- ASCII 组 96 个字符的中文名（统一口径） ----------
ASCII_NAMES = {
    0x09: ['制表符', 'Tab'], 0x20: ['空格', '空白'], 0x21: ['感叹号', '叹号'],
    0x22: ['双引号', '引号'], 0x23: ['井号', '编号符号'], 0x24: ['美元符号', '美元'],
    0x25: ['百分号'], 0x26: ['和号', 'and符号'], 0x27: ['单引号', '撇号'],
    0x28: ['左圆括号', '左括号'], 0x29: ['右圆括号', '右括号'], 0x2A: ['星号', '乘号'],
    0x2B: ['加号', '正号'], 0x2C: ['逗号'], 0x2D: ['连字符', '减号'],
    0x2E: ['句点', '小数点'], 0x2F: ['斜杠', '正斜杠'], 0x3A: ['冒号'],
    0x3B: ['分号'], 0x3C: ['小于号'], 0x3D: ['等号'], 0x3E: ['大于号'],
    0x3F: ['问号'], 0x40: ['at符号', '艾特'], 0x5B: ['左方括号', '左中括号'],
    0x5C: ['反斜杠'], 0x5D: ['右方括号', '右中括号'], 0x5E: ['脱字符', '插入符'],
    0x5F: ['下划线'], 0x60: ['反引号'], 0x7B: ['左花括号', '左大括号'],
    0x7C: ['竖线', '管道符'], 0x7D: ['右花括号', '右大括号'], 0x7E: ['波浪号', '波浪线'],
}
for _c in range(0x30, 0x3A):
    ASCII_NAMES[_c] = ['数字%s' % chr(_c), chr(_c)]
for _c in range(0x41, 0x5B):
    ASCII_NAMES[_c] = ['大写字母%s' % chr(_c), chr(_c)]
for _c in range(0x61, 0x7B):
    ASCII_NAMES[_c] = ['小写字母%s' % chr(_c), chr(_c)]

# ---------- 符号库里没有、但分类里出现的零星字符 ----------
EXTRA_NAMES = {
    '\u3036': ['圈形邮政符号', '圆形邮政标记'],   # 〶 CIRCLED POSTAL MARK
}


def norm(s):
    """去掉变体选择符，用于与符号库比对。"""
    return s.replace('\ufe0e', '').replace('\ufe0f', '')


def code_points(s):
    return ' '.join('U+%04X' % ord(c) for c in s)


def sym_of(raw):
    """从条目里取出字符：裸字符 / 对象 / 三元组数组 三种输入都兼容（便于重跑）。"""
    if isinstance(raw, dict):
        return raw['符号']
    if isinstance(raw, list):
        return raw[1]
    return raw


def load_name_map():
    """符号(归一化) -> [名称]，同一符号的多条记录取并集。"""
    m = defaultdict(list)
    for item in json.load(open(SYM, encoding='utf-8'))['symbols']:
        sym, kw = item[0], item[1]
        for t in kw.replace('，', ',').split(','):
            t = t.strip()
            if t and t not in m[norm(sym)]:
                m[norm(sym)].append(t)
    return m


def names_for(sym, group, name_map):
    """按优先级取名称。"""
    if group == 'ASCII':
        return ASCII_NAMES.get(ord(sym), None) or ['未命名']
    if sym in EXTRA_NAMES:
        return EXTRA_NAMES[sym]
    got = name_map.get(norm(sym))
    if got:
        return got
    try:
        return [unicodedata.name(sym)]
    except ValueError:
        return ['未命名']


def dump(d, per_item_line=True):
    """生成文本：每个符号条目一行。"""
    out = ['{']
    # _说明
    out.append('  "_说明": [')
    for i, line in enumerate(d['_说明']):
        out.append('    %s%s' % (json.dumps(line, ensure_ascii=False),
                                 ',' if i < len(d['_说明']) - 1 else ''))
    out.append('  ],')

    pages = [(k, v) for k, v in d.items() if not k.startswith('_')]
    for pi, (pname, subs) in enumerate(pages):
        out.append('  %s: {' % json.dumps(pname, ensure_ascii=False))
        items = list(subs.items())
        for si, (sname, arr) in enumerate(items):
            comma = ',' if si < len(items) - 1 else ''
            if not arr:
                out.append('    %s: []%s' % (json.dumps(sname, ensure_ascii=False), comma))
                continue
            out.append('    %s: [' % json.dumps(sname, ensure_ascii=False))
            for ai, ent in enumerate(arr):
                body = json.dumps(ent, ensure_ascii=False, separators=(', ', ': '))
                out.append('      %s%s' % (body, ',' if ai < len(arr) - 1 else ''))
            out.append('    ]%s' % comma)
        out.append('  }%s' % (',' if pi < len(pages) - 1 else ''))
    out.append('}')
    return '\n'.join(out) + '\n'


NOTE = [
    "符号输入法（符影）分类配置表。完全按结构组织，不含 id：一级分类下嵌套二级分类，二级分类下嵌套符号条目。",
    "界面的页签、标签、顺序全部由本文件的层级与数组顺序决定，程序不依赖任何分类 id。",
    "每个符号是一条三元组数组 [码位, 符号, 名称]，顺序固定；名称是字符串数组，可含多个别名，用于搜索匹配。",
    "例：[\"U+02D9\", \"˙\", [\"上标点\"]]。用数组而非对象是为了去掉键名、压缩体积，取值一律按下标 0/1/2。",
    "码位为该字符全部码位，多码位（变体选择符、ZWJ 组合、国旗 Tag 序列）以空格分隔，如 \"U+1F3F3 U+FE0F U+200D U+1F308\"。",
    "「名称」不携带变体选择符差异：符号库里 ☺️ 与 ☺ 是两条记录，此处名称已取并集。",
    "同一个符号可以出现在多个二级分类中（原版即如此），这是有意的交叉挂载；各条目自带名称，互不引用。",
    "ASCII 组（原 id 1028）在原版 .rdata 中为空串，内容由程序运行时生成（TAB、空格、! 到 ~，共 96 个），此处已按该规则展开并补齐中文名。",
    "符号按原样保存，保留变体选择符（U+FE0E/U+FE0F）；与符号库比对时需先去掉这些选择符。",
]


def main():
    conf = json.load(open(SRC, encoding='utf-8'))
    name_map = load_name_map()

    pages = [(k, v) for k, v in conf.items() if k not in META_KEYS]
    new = {'_说明': NOTE}

    n_pos = 0
    stats = {'库中名称': 0, 'ASCII内置': 0, '补充表': 0, 'Unicode官方名': 0, '未命名': 0}
    multi_cp = 0
    for pname, subs in pages:
        new[pname] = {}
        for sname, arr in subs.items():
            ents = []
            for raw in arr:
                sym = sym_of(raw)
                ns = names_for(sym, sname, name_map)
                if sname == 'ASCII':
                    stats['ASCII内置'] += 1
                elif sym in EXTRA_NAMES:
                    stats['补充表'] += 1
                elif name_map.get(norm(sym)):
                    stats['库中名称'] += 1
                elif ns == ['未命名']:
                    stats['未命名'] += 1
                else:
                    stats['Unicode官方名'] += 1
                cp = code_points(sym)
                if ' ' in cp:
                    multi_cp += 1
                ents.append([cp, sym, ns])   # 三元组数组：码位、符号、名称
                n_pos += 1
            new[pname][sname] = ents

    text = dump(new)

    # ---- 校验 ----
    back = json.loads(text)
    assert [k for k in back if not k.startswith('_')] == [p for p, _ in pages], '一级顺序不符'
    for pname, subs in pages:
        assert list(back[pname].keys()) == list(subs.keys()), '%s 二级顺序不符' % pname
        for sname, arr in subs.items():
            got = back[pname][sname]
            assert len(got) == len(arr), '%s.%s 条数不符' % (pname, sname)
            for raw, ent in zip(arr, got):
                sym = sym_of(raw)
                assert len(ent) == 3, '%s.%s 不是三元组' % (pname, sname)
                assert ent[1] == sym, '%s.%s 符号顺序不符' % (pname, sname)
                assert ent[0] == code_points(sym), '%s.%s 码位算错' % (pname, sname)
                assert ent[2], '%s.%s 有符号缺名称' % (pname, sname)

    print('一级 %d / 二级 %d / 符号位置 %d' % (len(pages), sum(len(s) for _, s in pages), n_pos))
    print('名称来源：', stats)
    print('多码位条目 %d' % multi_cp)

    if '--check' in sys.argv:
        print('新文本 %d B，%d 行' % (len(text.encode('utf-8')), text.count('\n')))
        return

    open(DST, 'w', encoding='utf-8', newline='\n').write(text)
    print('已写入 %s：%d B，%d 行' % (DST, len(text.encode('utf-8')), text.count('\n')))


if __name__ == '__main__':
    main()
