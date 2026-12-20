"""启动改造版 exe，直接读进程内存里的分类表，验证 categories.json 是否生效"""
import ctypes, ctypes.wintypes as wt, json, os, subprocess, sys, time

k32 = ctypes.WinDLL('kernel32', use_last_error=True)

PROCESS_ALL = 0x1F0FFF
CONTENT_RVA = 0xa4d60
IDTAB = [(0x98b00, 'A'), (0x98ea0, 'B'), (0x98cd0, 'C')]


def module_base(pid, name_lower):
    TH32CS_SNAPMODULE = 0x8

    class ME(ctypes.Structure):
        _fields_ = [('dwSize', wt.DWORD), ('th32ModuleID', wt.DWORD), ('th32ProcessID', wt.DWORD),
                    ('GlblcntUsage', wt.DWORD), ('ProccntUsage', wt.DWORD), ('modBaseAddr', ctypes.c_void_p),
                    ('modBaseSize', wt.DWORD), ('hModule', wt.HMODULE), ('szModule', wt.WCHAR * 256),
                    ('szExePath', wt.WCHAR * 260)]

    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid)
    me = ME()
    me.dwSize = ctypes.sizeof(ME)
    ok = k32.Module32FirstW(snap, ctypes.byref(me))
    base = None
    while ok:
        if me.szModule.lower() == name_lower:
            base = me.modBaseAddr
            break
        ok = k32.Module32NextW(snap, ctypes.byref(me))
    k32.CloseHandle(snap)
    return base


def main():
    d = sys.argv[1]
    exe = os.path.join(d, 'SymbolKeyboard.exe')
    p = subprocess.Popen([exe], cwd=d)
    time.sleep(float(sys.argv[2]) if len(sys.argv) > 2 else 3.0)
    if p.poll() is not None:
        print('process exited early', p.returncode)
        return 1
    h = k32.OpenProcess(PROCESS_ALL, False, p.pid)
    base = module_base(p.pid, 'symbolkeyboard.exe')
    print('pid', p.pid, 'base', hex(base))
    buf = ctypes.create_string_buffer(67 * 16)
    n = ctypes.c_size_t()
    k32.ReadProcessMemory(h, ctypes.c_void_p(base + CONTENT_RVA), buf, 67 * 16, ctypes.byref(n))
    print('read', n.value)

    def rdwstr(addr, maxch=4000):
        raw = b''
        step = 256
        while len(raw) < maxch * 2:
            b = ctypes.create_string_buffer(step)
            if not k32.ReadProcessMemory(h, ctypes.c_void_p(addr + len(raw)), b, step, ctypes.byref(n)):
                break
            raw += b.raw[:n.value]
            e = raw.find(b'\x00\x00')
            if e >= 0:
                while e % 2:
                    e += 1
                raw = raw[:e]
                break
        return raw.decode('utf-16le', 'replace')

    rows = []
    for i in range(67):
        name_p, sym_p = int.from_bytes(buf.raw[i * 16:i * 16 + 8], 'little'), int.from_bytes(buf.raw[i * 16 + 8:i * 16 + 16], 'little')
        nm = rdwstr(name_p, 40)
        sy = rdwstr(sym_p, 2000)
        rows.append((nm, sy))
        toks = sy.split()
        print('%2d  %-10s heap=%s  n=%-4d %s' % (i, nm, hex(sym_p), len(toks), ' '.join(toks[:8])))

    print('--- id 表 ---')
    for tva, tag in IDTAB:
        cnt = 29 if tag != 'C' else 9
        bb = ctypes.create_string_buffer(cnt * 16)
        k32.ReadProcessMemory(h, ctypes.c_void_p(base + tva), bb, cnt * 16, ctypes.byref(n))
        out = []
        for i in range(cnt):
            idv = int.from_bytes(bb.raw[i * 16:i * 16 + 4], 'little')
            out.append('%d:%s' % (idv, rdwstr(int.from_bytes(bb.raw[i * 16 + 8:i * 16 + 16], 'little'), 40)))
        print(tag, ' '.join(out))

    p.kill()
    return 0


sys.exit(main())
