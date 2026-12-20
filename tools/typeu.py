"""把文本以 KEYEVENTF_UNICODE 注入当前前台窗口"""
import ctypes, ctypes.wintypes as wt, time

u32 = ctypes.WinDLL('user32', use_last_error=True)
INPUT_KEYBOARD = 1
KEYEVENTF_UNICODE = 4


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [('wVk', wt.WORD), ('wScan', wt.WORD), ('dwFlags', wt.DWORD), ('time', wt.DWORD),
                ('dwExtraInfo', ctypes.c_void_p)]


class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [('ki', KEYBDINPUT), ('pad', ctypes.c_byte * 24)]
    _anonymous_ = ('u',)
    _fields_ = [('type', wt.DWORD), ('u', _U)]


def type_text(s):
    for ch in s:
        for code in ch.encode('utf-16-le')[0:]:
            pass
        units = [int.from_bytes(ch.encode('utf-16-le')[i:i + 2], 'little') for i in range(0, len(ch.encode('utf-16-le')), 2)]
        for u in units:
            for flags, dt in ((KEYEVENTF_UNICODE, 0.0), (KEYEVENTF_UNICODE | 2, 0.05)):
                i = INPUT()
                i.type = INPUT_KEYBOARD
                i.ki.wVk = 0
                i.ki.wScan = u
                i.ki.dwFlags = flags
                u32.SendInput(1, ctypes.byref(i), ctypes.sizeof(INPUT))
                time.sleep(dt)
