# -*- coding: utf-8 -*-
"""把两段式《符影分类配置.json》改成以分类为主的嵌套结构。

旧：_说明 / 一级分类ID / 分类信息(一级->[二级名]) / 字符信息(二级名->[字符])
新：_说明 / _一级分类ID / 一级分类 -> 二级分类 -> [字符]

只调整结构，字符内容与顺序一字不动。
"""
import json
import sys

SRC = '../符影分类配置.json'
DST = '../符影分类配置.json'

NOTE = [
    "符号输入法（符影）分类配置表。按分类组织：一级分类下嵌套二级分类，二级分类下嵌套字符数组。",
    "一级分类的键即显示名；其下的键是二级分类名，数组顺序即界面顺序。",
    "二级分类的 id = 该一级分类的起始 ID（见 _一级分类ID） + 它在本组中的下标。",
    "数组元素是单个字符序列（可能含变体选择符或 ZWJ 组合），不是空格分隔的整串。",
    "同一个字符可以出现在多个二级分类中（原版即如此），这是有意的交叉挂载，不是重复错误。",
    "ASCII 组（id 1028）在原版 .rdata 中为空串，内容由程序运行时生成，此处已按运行时规则展开为 96 个字符。",
    "字符按原样保存，保留变体选择符（U+FE0E/U+FE0F）；与原符号库比对时需先去掉这些选择符。",
]


def q(s):
    """转成 JSON 字符串字面量（保留原字符，不转义成 \\uXXXX）。"""
    return json.dumps(s, ensure_ascii=False)


def dump_nested(d):
    """每个二级分类的字符数组写成一行（不手工折行），便于整体查看与 diff。"""
    pid = d['_一级分类ID']
    # 一级分类 = 所有非 _ 前缀的顶层键，值即「二级名 -> 字符数组」
    pages = {k: v for k, v in d.items() if not k.startswith('_')}

    out = ['{']

    # _说明
    out.append('  "_说明": [')
    for i, line in enumerate(d['_说明']):
        comma = ',' if i < len(d['_说明']) - 1 else ''
        out.append('    %s%s' % (q(line), comma))
    out.append('  ],')

    # _一级分类ID
    pairs = ['%s: %d' % (q(k), v) for k, v in pid.items()]
    out.append('  "_一级分类ID": { %s },' % ', '.join(pairs))

    # 一级 -> 二级 -> 字符（二级分类一行一组，不折行）
    for pi, (pname, subs) in enumerate(pages.items()):
        out.append('  %s: {' % q(pname))
        for si, (sname, chars) in enumerate(subs.items()):
            item_comma = ',' if si < len(subs) - 1 else ''
            body = ', '.join(q(c) for c in chars)
            out.append('    %s: [%s]%s' % (q(sname), body, item_comma))
        page_comma = ',' if pi < len(pages) - 1 else ''
        out.append('  }%s' % page_comma)

    out.append('}')
    return '\n'.join(out) + '\n'


def to_flat(d):
    """嵌套结构还原成旧两段式，用于往返校验。"""
    pages = {k: v for k, v in d.items() if not k.startswith('_')}
    flat_chars = {}
    for pname, subs in pages.items():
        for sname, chars in subs.items():
            flat_chars[sname] = chars
    return {
        '一级分类ID': d['_一级分类ID'],
        '分类信息': {p: list(s.keys()) for p, s in pages.items()},
        '字符信息': flat_chars,
    }


def main():
    src = open(SRC, encoding='utf-8').read()
    old = json.loads(src)

    nested = {'_说明': NOTE, '_一级分类ID': old['一级分类ID']}
    for pname, subs in old['分类信息'].items():
        nested[pname] = {sname: old['字符信息'][sname] for sname in subs}

    text = dump_nested(nested)

    # ---- 校验：解析回来，与原始内容逐项比对 ----
    back = json.loads(text)
    assert list(back.keys())[2:] == list(old['分类信息'].keys()), '一级分类顺序不符'
    assert back['_一级分类ID'] == old['一级分类ID'], '一级 ID 不符'
    n_pos = 0
    for pname, subs in old['分类信息'].items():
        assert list(back[pname].keys()) == subs, '%s 的二级顺序不符' % pname
        for sname in subs:
            assert back[pname][sname] == old['字符信息'][sname], '%s 内容不符' % sname
            n_pos += len(back[pname][sname])
    # 反向：还原成两段式必须与原文件完全相等
    assert to_flat(back) == json.loads(json.dumps({
        '一级分类ID': old['一级分类ID'],
        '分类信息': old['分类信息'],
        '字符信息': old['字符信息'],
    })), '往返还原不等'

    if '--check' in sys.argv:
        print('校验通过：%d 个一级分类、%d 个二级分类、%d 个字符位置，内容与顺序全等'
              % (len(old['分类信息']), len(old['字符信息']), n_pos))
        print('新文件大小 %d B（原 %d B）' % (len(text.encode('utf-8')), len(src.encode('utf-8'))))
        return

    open(DST, 'w', encoding='utf-8', newline='\n').write(text)
    print('已写入 %s：%d 个一级、%d 个二级、%d 个字符位置'
          % (DST, len(old['分类信息']), len(old['字符信息']), n_pos))


if __name__ == '__main__':
    main()
