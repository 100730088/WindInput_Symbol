# -*- coding: utf-8 -*-
"""把方案 JSON 重排成紧凑格式：每个符号三元组占一行，其余层级保持 2 空格缩进。"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT = os.path.join(os.path.dirname(HERE), 'Releases', 'data', '键影.json')


def is_triplet(x):
    return (
        isinstance(x, list)
        and len(x) == 3
        and isinstance(x[0], str)
        and x[0].startswith('U+')
        and isinstance(x[1], str)
        and isinstance(x[2], list)
        and all(isinstance(n, str) for n in x[2])
    )


def render(x, indent):
    pad = '  ' * indent
    if is_triplet(x):
        return [json.dumps(x, ensure_ascii=False, separators=(', ', ': '))]
    if isinstance(x, list):
        if not x:
            return ['[]']
        lines = ['[']
        items = [render(v, indent + 1) for v in x]
        for i, sub in enumerate(items):
            for j, l in enumerate(sub):
                lines.append(pad + '  ' + l if j == 0 else l)
            if i < len(items) - 1:
                lines[-1] += ','
        lines.append(pad + ']')
        return lines
    if isinstance(x, dict):
        if not x:
            return ['{}']
        lines = ['{']
        items = list(x.items())
        for i, (k, v) in enumerate(items):
            key = json.dumps(k, ensure_ascii=False) + ': '
            sub = render(v, indent + 1)
            # 单行值跟键同行；多行值首行也跟键同行（标准缩进风格）
            lines.append(pad + '  ' + key + sub[0])
            for l in sub[1:]:
                lines.append(l)
            if i < len(items) - 1:
                lines[-1] += ','
        lines.append(pad + '}')
        return lines
    return [json.dumps(x, ensure_ascii=False)]


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else DEFAULT
    before = os.path.getsize(path)
    data = json.load(open(path, encoding='utf-8'))
    lines = render(data, 0)
    out = '\n'.join(lines) + '\n'
    reparsed = json.loads(out)
    assert reparsed == data, '重排后数据不一致!'
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(out)
    print('原:', before, '字节 / 新:', os.path.getsize(path), '字节')
    print('校验通过，已写出', path)


if __name__ == '__main__':
    main()
