import struct, sys

# 两个挂钩点（都是 5 字节 jmp rel32 或 5+3 nop）
SITE_SYM = 0x25d40          # xor ecx,ecx / call [GetModuleHandleW]  8 字节
SITE_SYM_ORIG = bytes.fromhex('33c9ff15d8540600')
SITE_CAT = 0x2e040          # mov [rsp+0x10],rbx                      5 字节
SITE_CAT_ORIG = bytes.fromhex('48895c2410')

NEW_RVA = 0xdc000           # cave 必须在节首（它的取址算法按这个常量算 image base）


def rva2off(rva):
    return 0x400 + (rva - 0x1000)      # .text: RVA 0x1000 -> raw 0x400


def build(src_path, cave_path, out_path, cavecat_off=None):
    d = bytearray(open(src_path, 'rb').read())
    cave = open(cave_path, 'rb').read()
    pe = struct.unpack_from('<I', d, 0x3c)[0]
    so = struct.unpack_from('<H', d, pe + 20)[0]
    st = pe + 24 + so
    nsec = struct.unpack_from('<H', d, pe + 6)[0]
    off = rva2off(SITE_SYM)
    assert d[off:off + 8] == SITE_SYM_ORIG, 'symbol patch site mismatch'
    if cavecat_off is not None:
        off2 = rva2off(SITE_CAT)
        assert d[off2:off2 + 5] == SITE_CAT_ORIG, 'category patch site mismatch'
    assert d[st + 40 * nsec:st + 40 * nsec + 40] == b'\0' * 40, 'no room for section header'

    vsize = len(cave)
    raw_off = (len(d) + 0x1ff) // 0x200 * 0x200
    raw_size = (vsize + 0x1ff) // 0x200 * 0x200
    d += b'\0' * (raw_off - len(d))
    d += cave + b'\0' * (raw_size - len(cave))

    # .rdata 改为可写：分类挂钩要在启动时覆盖 67 组 {名称,符号串} 指针
    rd_changed = False
    for i in range(nsec):
        oo = st + 40 * i
        if d[oo:oo + 8].rstrip(b'\0') == b'.rdata':
            ch = struct.unpack_from('<I', d, oo + 36)[0]
            struct.pack_into('<I', d, oo + 36, ch | 0x80000000)   # IMAGE_SCN_MEM_WRITE
            rd_changed = True
            break
    assert rd_changed, '.rdata section not found'

    o = st + 40 * nsec
    d[o:o + 8] = b'.symj\0\0\0'
    struct.pack_into('<IIII', d, o + 8, vsize, NEW_RVA, raw_size, raw_off)
    struct.pack_into('<II', d, o + 24, 0, 0)                       # relocs / linenumbers
    struct.pack_into('<HHI', d, o + 32, 0, 0, 0x60000020)          # CODE | EXECUTE | READ
    struct.pack_into('<H', d, pe + 6, nsec + 1)
    struct.pack_into('<I', d, pe + 24 + 56, (NEW_RVA + vsize + 0xfff) & ~0xfff)

    # 挂钩 1：符号资源取数点 -> cave（节首）
    rel = (NEW_RVA - (SITE_SYM + 5)) & 0xffffffff
    d[off] = 0xE9
    struct.pack_into('<I', d, off + 1, rel)
    d[off + 5:off + 8] = b'\x90\x90\x90'

    # 挂钩 2：分类模型构建函数入口 -> cavecat
    if cavecat_off is not None:
        cat_rva = NEW_RVA + cavecat_off
        rel2 = (cat_rva - (SITE_CAT + 5)) & 0xffffffff
        d[off2] = 0xE9
        struct.pack_into('<I', d, off2 + 1, rel2)

    open(out_path, 'wb').write(d)
    return len(d)


if __name__ == '__main__':
    args = sys.argv[1:]
    cc = int(args[3], 0) if len(args) > 3 else None
    print(build(args[0], args[1], args[2], cc))
