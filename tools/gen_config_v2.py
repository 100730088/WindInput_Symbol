# -*- coding: utf-8 -*-
"""生成两段式分类配置表：分类信息（一级 -> [二级]）+ 字符信息（二级 -> [字符]）。

输入：analysis/categories.json（67 行 [id, 名称, 空格分隔符号串]）
      analysis/../symbols.json（仅用于统计交叉情况）
输出：符影分类配置.json
"""
import json
import os
import sys
import unicodedata
from collections import defaultdict, Counter

HERE = os.path.dirname(os.path.abspath(__file__))
SRC_CAT = os.path.join(HERE, 'categories.json')
SRC_SYM = os.path.join(HERE, '..', 'symbols.json')
OUT = os.path.join(HERE, '..', '符影分类配置.json')

PAGE_ID = {1000: '文字数理', 1100: '图形图案', 1200: 'Emoji表情'}


def page_of(cid):
    return cid - cid % 100


# ASCII 组（id 1028）的串在 .rdata 里是空的，内容由 0x14002f260 运行时生成
ASCII_CHARS = [chr(9), chr(0x20)] + [chr(c) for c in range(0x21, 0x7f)]


def tokens(cid, name, s):
    if name.upper() == 'ASCII':
        return list(ASCII_CHARS)
    return [t for t in s.split(' ') if t]


def norm(s):
    return s.replace('\ufe0e', '').replace('\ufe0f', '')


def dump_chars(chars, indent='    ', per_line=16):
    """把字符数组格式化成每行若干项，避免单行过宽。"""
    if not chars:
        return '[]'
    parts = [json.dumps(c, ensure_ascii=False) for c in chars]
    lines = []
    for i in range(0, len(parts), per_line):
        lines.append(indent + '  ' + ', '.join(parts[i:i + per_line]))
    return '[\n' + ',\n'.join(lines) + '\n' + indent + ']'


def main():
    cat = json.load(open(SRC_CAT, encoding='utf-8'))['categories']
    groups = [(cid, name, tokens(cid, name, s)) for cid, name, s in cat]

    # ---- 一级 -> 二级 ----
    lv1_order = []
    lv1_map = defaultdict(list)
    for cid, name, _ in groups:
        pid = page_of(cid)
        if pid not in lv1_map:
            lv1_order.append(pid)
        lv1_map[pid].append(name)

    # ---- 二级 -> 字符 ----
    char_map = {name: toks for _, name, toks in groups}

    # ---- 统计 ----
    pos = sum(len(t) for _, _, t in groups)
    where = defaultdict(list)
    for cid, name, t in groups:
        for x in t:
            where[norm(x)].append(name)
    dup_keys = {k: v for k, v in where.items() if len(v) > 1}

    # ---- 组装文件 ----
    out = {
        '_说明': [
            '符号输入法（符影）分类配置表。两段式：分类信息定义层级，字符信息定义内容。',
            '分类信息：一级分类 -> 其下二级分类名数组（按界面顺序）；数组顺序即界面顺序，id = 一级起始ID + 下标。',
            '字符信息：二级分类名 -> 该分类包含的字符数组（按界面顺序）。数组元素是单个字符序列，不再用空格分隔。',
            '同一个字符可以出现在多个二级分类中（原版即如此），这是有意的交叉挂载，不是重复错误。',
            'ASCII 组（id 1028）在原版 .rdata 中为空串，内容由程序运行时生成，此处已按运行时规则展开为 96 个字符。',
            '字符按原样保存，保留变体选择符（U+FE0E/U+FE0F）；与原符号库比对时需先去掉这些选择符。',
        ],
        '一级分类ID': {PAGE_ID[p]: p for p in lv1_order},
        '分类信息': {PAGE_ID[p]: lv1_map[p] for p in lv1_order},
        '字符信息': char_map,
    }

    # ---- 手写序列化：分类信息内联、字符信息每类一段 ----
    buf = []
    buf.append('{\n')
    buf.append('  "_说明": [\n')
    buf.append(',\n'.join('    ' + json.dumps(x, ensure_ascii=False) for x in out['_说明']))
    buf.append('\n  ],\n')

    buf.append('  "一级分类ID": ' +
               json.dumps(out['一级分类ID'], ensure_ascii=False, indent=2).replace('\n', '\n  ') + ',\n')

    buf.append('  "分类信息": {\n')
    rows = []
    for p in lv1_order:
        rows.append('    %s: %s' % (json.dumps(PAGE_ID[p], ensure_ascii=False),
                                    json.dumps(lv1_map[p], ensure_ascii=False)))
    buf.append(',\n'.join(rows))
    buf.append('\n  },\n')

    buf.append('  "字符信息": {\n')
    rows = []
    for cid, name, toks in groups:
        rows.append('    %s: %s' % (json.dumps(name, ensure_ascii=False), dump_chars(toks)))
    buf.append(',\n'.join(rows))
    buf.append('\n  }\n')
    buf.append('}\n')

    text = ''.join(buf)
    json.loads(text)  # 语法自检
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)

    # ---- 往返校验：从配置表反推 67 行扁平格式 ----
    conf = json.loads(text)
    flat = []
    for p in lv1_order:
        base = conf['一级分类ID'][PAGE_ID[p]]
        for i, name in enumerate(conf['分类信息'][PAGE_ID[p]]):
            flat.append([base + i, name, ' '.join(conf['字符信息'][name])])
    ok = True
    for (cid, name, s), (c2, n2, s2) in zip(cat, flat):
        if cid != c2 or name != n2:
            ok = False
            print('!! 结构不一致', cid, name, '->', c2, n2)
        if name.upper() != 'ASCII' and s.rstrip(' ') != s2:
            ok = False
            print('!! 字符串不一致', name)

    print('输出 %s  %.1f KB' % (os.path.basename(OUT), os.path.getsize(OUT) / 1024.0))
    print('一级分类 %d 个，二级分类 %d 个，字符位置 %d 个' % (len(lv1_order), len(char_map), pos))
    for p in lv1_order:
        n2 = len(lv1_map[p])
        print('  %s(id %d): %d 个二级分类' % (PAGE_ID[p], p, n2))
    print('跨分类字符 %d 个（不同写法归一后计）' % len(dup_keys))
    print('往返校验:', 'PASS' if ok else 'FAIL')

    # 交叉最多的几个
    top = sorted(dup_keys.items(), key=lambda kv: -len(kv[1]))[:5]
    print('挂载最多:', [(repr(k), len(v), v) for k, v in top])


if __name__ == '__main__':
    main()
