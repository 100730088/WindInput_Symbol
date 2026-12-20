"""启动 → 发 Alt+Shift+S 唤出面板 → 截屏存 BMP，用于人工核对分类计数"""
import ctypes, ctypes.wintypes as wt, os, subprocess, sys, time

u32 = ctypes.WinDLL('user32', use_last_error=True)
g32 = ctypes.WinDLL('gdi32', use_last_error=True)

INPUT_KEYBOARD = 1
KEYEVENTF_KEYUP = 2
VK_MENU, VK_SHIFT, VK_S = 0x12, 0x10, 0x53


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [('wVk', wt.WORD), ('wScan', wt.WORD), ('dwFlags', wt.DWORD), ('time', wt.DWORD),
                ('dwExtraInfo', ctypes.POINTER(wt.ULONG))]


class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [('ki', KEYBDINPUT), ('pad', ctypes.c_byte * 24)]
    _anonymous_ = ('u',)
    _fields_ = [('type', wt.DWORD), ('u', _U)]


def key(vk, up=False):
    i = INPUT()
    i.type = INPUT_KEYBOARD
    i.ki.wVk = vk
    i.ki.dwFlags = KEYEVENTF_KEYUP if up else 0
    u32.SendInput(1, ctypes.byref(i), ctypes.sizeof(INPUT))


def shot(path):
    w = u32.GetSystemMetrics(78)   # SM_CXVIRTUALSCREEN
    h = u32.GetSystemMetrics(79)
    x = u32.GetSystemMetrics(76)
    y = u32.GetSystemMetrics(77)
    hdc = u32.GetDC(0)
    mdc = g32.CreateCompatibleDC(hdc)
    bmp = g32.CreateCompatibleBitmap(hdc, w, h)
    g32.SelectObject(mdc, bmp)
    g32.BitBlt(mdc, 0, 0, w, h, hdc, x, y, 0x00CC0020)

    class BIH(ctypes.Structure):
        _fields_ = [('biSize', wt.DWORD), ('biWidth', wt.LONG), ('biHeight', wt.LONG), ('biPlanes', wt.WORD),
                    ('biBitCount', wt.WORD), ('biCompression', wt.DWORD), ('biSizeImage', wt.DWORD),
                    ('biXPelsPerMeter', wt.LONG), ('biYPelsPerMeter', wt.LONG), ('biClrUsed', wt.DWORD),
                    ('biClrImportant', wt.DWORD)]
    bi = BIH()
    bi.biSize = ctypes.sizeof(BIH)
    bi.biWidth = w
    bi.biHeight = -h          # top-down
    bi.biPlanes = 1
    bi.biBitCount = 32
    bi.biCompression = 0
    stride = w * 4
    buf = ctypes.create_string_buffer(stride * h)
    g32.GetDIBits(mdc, bmp, 0, h, buf, ctypes.byref(bi), 0)
    hdr = b'BM' + (54 + len(buf)).to_bytes(4, 'little') + b'\0\0\0\0' + (54).to_bytes(4, 'little')
    hdr += (40).to_bytes(4, 'little') + w.to_bytes(4, 'little', signed=True) + (-h).to_bytes(4, 'little', signed=True)
    hdr += (1).to_bytes(2, 'little') + (32).to_bytes(2, 'little') + (0).to_bytes(4, 'little') + len(buf).to_bytes(4, 'little')
    hdr += b'\0' * 16
    open(path, 'wb').write(hdr + buf.raw)
    g32.DeleteObject(bmp)
    g32.DeleteDC(mdc)
    u32.ReleaseDC(0, hdc)
    return w, h


def main():
    d = sys.argv[1]
    out = sys.argv[2]
    p = subprocess.Popen([os.path.abspath(os.path.join(d, 'SymbolKeyboard.exe'))], cwd=d)
    time.sleep(3.0)
    key(VK_MENU)
    key(VK_SHIFT)
    key(VK_S)
    time.sleep(0.15)
    key(VK_S, True)
    key(VK_SHIFT, True)
    key(VK_MENU, True)
    time.sleep(1.2)
    print(shot(out))
    print('pid', p.pid)
    p.kill()


main()
