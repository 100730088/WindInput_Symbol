"""极简调试器：以 DEBUG_ONLY_THIS_PROCESS 启动，抓访问违例的 RIP / 访问地址。
直接按原始字节解析 DEBUG_EVENT（union 在偏移 12），避开 ctypes 对齐坑。"""
import ctypes, ctypes.wintypes as wt, os, sys

k32 = ctypes.WinDLL('kernel32', use_last_error=True)
DEBUG_ONLY_THIS_PROCESS = 0x2
DBG_CONTINUE = 0x00010002
DBG_EXCEPTION_NOT_HANDLED = 0x80010001


class STARTUPINFO(ctypes.Structure):
    _fields_ = [('cb', wt.DWORD), ('lpReserved', wt.LPWSTR), ('lpDesktop', wt.LPWSTR), ('lpTitle', wt.LPWSTR),
                ('dwX', wt.DWORD), ('dwY', wt.DWORD), ('dwXSize', wt.DWORD), ('dwYSize', wt.DWORD),
                ('dwXCountChars', wt.DWORD), ('dwYCountChars', wt.DWORD), ('dwFillAttribute', wt.DWORD),
                ('dwFlags', wt.DWORD), ('wShowWindow', wt.WORD), ('cbReserved2', wt.WORD),
                ('lpReserved2', ctypes.c_void_p), ('hStdInput', wt.HANDLE), ('hStdOutput', wt.HANDLE),
                ('hStdError', wt.HANDLE)]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [('hProcess', wt.HANDLE), ('hThread', wt.HANDLE), ('dwProcessId', wt.DWORD), ('dwThreadId', wt.DWORD)]


def q(b, o):
    return int.from_bytes(bytes(b[o:o + 8]), 'little')


def d(b, o):
    return int.from_bytes(bytes(b[o:o + 4]), 'little')


def main():
    d0 = sys.argv[1]
    exe = os.path.join(d0, 'SymbolKeyboard.exe')
    si = STARTUPINFO()
    si.cb = ctypes.sizeof(si)
    pi = PROCESS_INFORMATION()
    ok = k32.CreateProcessW(exe, None, None, None, False,
                            DEBUG_ONLY_THIS_PROCESS, None, d0, ctypes.byref(si), ctypes.byref(pi))
    if not ok:
        print('CreateProcess failed', ctypes.get_last_error())
        return 1
    h = pi.hProcess
    print('pid', pi.dwProcessId)
    buf = (ctypes.c_ubyte * 256)()
    base = None
    while True:
        if not k32.WaitForDebugEvent(buf, 20000):
            print('timeout')
            k32.TerminateProcess(h, 1)
            break
        code = d(buf, 0)
        cont = DBG_CONTINUE
        if code == 3:
            base = q(buf, 40)
            print('base', hex(base))
        elif code == 1:
            ecode = d(buf, 16)
            flags = d(buf, 20)
            addr = q(buf, 32)
            npar = d(buf, 40)
            params = [q(buf, 48 + i * 8) for i in range(min(npar, 3))]
            print('EXC code=%#x flags=%d addr=%#x rva=%s params=%s' %
                  (ecode, flags, addr, ('' if base is None else hex(addr - base)), [hex(x) for x in params]))
            if ecode == 0xC0000005:
                kind = 'write' if params and params[0] == 1 else 'read'
                print('  -> AV %s at %s' % (kind, hex(params[1]) if len(params) > 1 else '?'))
                k32.TerminateProcess(h, 1)
                break
            if flags & 1:
                cont = DBG_EXCEPTION_NOT_HANDLED
        elif code == 5:
            print('exit code', hex(d(buf, 12)))
            break
        k32.ContinueDebugEvent(d(buf, 4), d(buf, 8), cont)
    return 0


sys.exit(main())
