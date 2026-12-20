# -*- coding: utf-8 -*-
"""把分类配置表 符影分类配置.json 转回程序当前读取的 categories.json。

用法：
    python config_to_flat.py                      # 默认读工程根目录，写到 analysis/categories.json
    python config_to_flat.py <配置.json> <输出.json>

支持两种布局，按顶层是否有「分类信息」键自动识别：
  · 嵌套式（现行）：一级分类 -> 二级分类 -> [字符]
  · 两段式（旧） ：分类信息(一级->[二级名]) + 字符信息(二级名->[字符])

规则：按一级分类顺序展开，id = 一级起始ID + 下标；符号串用单个空格连接。
ASCII 组（id 1028）在程序里是硬编码特判，符号串会被忽略，这里统一写空串。
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, '..', '符影分类配置.json')
DST = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, 'categories.json')

# ASCII 组内容由程序运行时生成，写进串无效，统一留空
RUNTIME_GROUPS = {'ASCII'}


def load_layout(conf):
    """返回 (一级名 -> 起始ID, [(一级名, [(二级名, [字符])])])，屏蔽三种布局差异。

    起始 ID 仅用于兼容旧程序；新配置不再携带 id，按 1000 / 1100 / 1200 的页序推出。
    """
    if '分类信息' in conf:  # 旧两段式
        chars = conf['字符信息']
        ids = conf.get('_一级分类ID') or conf['一级分类ID']
        return ids, [(p, [(n, chars.get(n, [])) for n in names])
                     for p, names in conf['分类信息'].items()]

    # 嵌套式：跳过下划线开头的元信息键；起始 ID 按页序推（1000 + 100*页序）
    pages = [(k, list(v.items())) for k, v in conf.items() if not k.startswith('_')]
    ids = (conf.get('_一级分类ID')
           or {p: 1000 + 100 * i for i, (p, _) in enumerate(pages)})
    return ids, pages


def syms_of(arr):
    """条目可能是裸字符、{Unicode,符号,名称} 对象、或 [码位,符号,名称] 三元组，统一取字符。"""
    out = []
    for x in (arr or []):
        if isinstance(x, dict):
            out.append(x['符号'])
        elif isinstance(x, list):
            out.append(x[1])
        else:
            out.append(x)
    return out


def main():
    conf = json.load(open(SRC, encoding='utf-8'))
    ids, pages = load_layout(conf)

    rows = []
    missing = []
    for pname, subs in pages:
        base = ids[pname]
        for i, (name, arr) in enumerate(subs):
            cid = base + i
            if arr is None:
                missing.append(name)
                arr = []
            s = '' if name.upper() in RUNTIME_GROUPS else ' '.join(syms_of(arr))
            rows.append([cid, name, s])

    data = {
        '_note': '分类数据。categories 每行 [id, 名称, 符号串]；符号串用单个空格分隔，空串表示该分类不显示符号。',
        '_pages': 'id 1000-1028 = 文字数理, 1100-1128 = 图形图案, 1200-1208 = Emoji表情（页内顺序仍由 config.json 的 category*_display_order 决定）',
        'categories': rows,
    }
    with open(DST, 'w', encoding='utf-8', newline='\n') as f:
        f.write(json.dumps(data, ensure_ascii=False, indent=1))
        f.write('\n')

    print('写出 %s：%d 组' % (DST, len(rows)))
    if missing:
        print('警告：以下二级分类没有字符数组，已按空串处理：', missing)


if __name__ == '__main__':
    main()
