"""从脱壳 exe 的 .rdata 分类表生成 categories.json（67 组，含 id / 名称 / 空格分隔符号串）"""
import struct, json, io

d = open('SymbolKeyboard_unpacked.exe', 'rb').read()
BASE = 0x140000000
RD_VA, RD_OFF = 569344, 564224
CONTENT = 0xa4d60
IDTAB = [(0x98b00, 29), (0x98ea0, 29), (0x98cd0, 9)]   # 1000-, 1100-, 1200-
SLOT_IDS = [1000 + i for i in range(29)] + [1100 + i for i in range(29)] + [1200 + i for i in range(9)]


def off(va):
    return RD_OFF + (va - BASE - RD_VA)


def wstr(va):
    o = off(va)
    e = d.index(b'\x00\x00', o)
    while (e - o) % 2:
        e += 1
    return d[o:e].decode('utf-16le', 'replace')


rows = []
for i, cid in enumerate(SLOT_IDS):
    o = off(BASE + CONTENT) + i * 16
    name = wstr(struct.unpack_from('<Q', d, o)[0])
    syms = wstr(struct.unpack_from('<Q', d, o + 8)[0])
    rows.append((cid, name, syms))

out = io.StringIO()
out.write('{\n')
out.write('  "_note": "分类数据。categories 每行 [id, 名称, 符号串]；符号串用单个空格分隔，空串表示该分类不显示符号",\n')
out.write('  "_pages": "id 1000-1028 = 文字数理, 1100-1128 = 图形图案, 1200-1208 = Emoji表情（页内顺序仍由 config.json 的 category*_display_order 决定）",\n')
out.write('  "categories": [\n')
for i, (cid, name, syms) in enumerate(rows):
    tail = ',' if i < len(rows) - 1 else ''
    out.write('    [%d, %s, %s]%s\n' % (cid, json.dumps(name, ensure_ascii=False), json.dumps(syms, ensure_ascii=False), tail))
out.write('  ]\n}\n')
text = out.getvalue()
open('categories.json', 'w', encoding='utf-8', newline='\n').write(text)
print('wrote categories.json', len(text.encode('utf-8')), 'bytes,', len(rows), 'groups')
