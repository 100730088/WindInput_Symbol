"""启动 WindInput_Symbol，截取窗口区域 -> PNG。用法: wshot.py out.png [wait] [click x y ...]"""
import ctypes, ctypes.wintypes as wt, os, subprocess, sys, time
from PIL import Image

u32 = ctypes.WinDLL('user32', use_last_error=True)
g32 = ctypes.WinDLL('gdi32', use_last_error=True)

d = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', 'WindInput_Symbol'))
exe = os.path.join(d, 'WindInput_Symbol.exe')


def find(rect):
    h = u32.FindWindowW(None, 'WindInput_Symbol')
    if not h:
        return None
    r = wt.RECT()
    u32.GetWindowRect(h, ctypes.byref(r))
    rect[:] = [r.left, r.top, r.right, r.bottom]
    return h


def grab(box, out):
    l, t, r, b = box
    w, h = r - l, b - t
    hdc = u32.GetDC(0)
    mdc = g32.CreateCompatibleDC(hdc)
    bmp = g32.CreateCompatibleBitmap(hdc, w, h)
    g32.SelectObject(mdc, bmp)
    g32.BitBlt(mdc, 0, 0, w, h, hdc, l, t, 0x00CC0020)

    class BIH(ctypes.Structure):
        _fields_ = [('biSize', wt.DWORD), ('biWidth', wt.LONG), ('biHeight', wt.LONG),
                    ('biPlanes', wt.WORD), ('biBitCount', wt.WORD), ('biCompression', wt.DWORD),
                    ('biSizeImage', wt.DWORD), ('biXPelsPerMeter', wt.LONG), ('biYPelsPerMeter', wt.LONG),
                    ('biClrUsed', wt.DWORD), ('biClrImportant', wt.DWORD)]
    bi = BIH()
    bi.biSize = ctypes.sizeof(BIH)
    bi.biWidth = w
    bi.biHeight = -h
    bi.biPlanes = 1
    bi.biBitCount = 32
    buf = ctypes.create_string_buffer(w * 4 * h)
    g32.GetDIBits(mdc, bmp, 0, h, buf, ctypes.byref(bi), 0)
    img = Image.frombuffer('RGBA', (w, h), buf.raw, 'raw', 'BGRA', 0, 1)
    img.save(out)
    g32.DeleteObject(bmp)
    g32.DeleteDC(mdc)
    u32.ReleaseDC(0, hdc)
    return w, h


def click(x, y):
    u32.SetCursorPos(int(x), int(y))
    time.sleep(0.12)
    u32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.06)
    u32.mouse_event(0x0004, 0, 0, 0, 0)


if __name__ == '__main__':
    out = sys.argv[1]
    wait = float(sys.argv[2]) if len(sys.argv) > 2 else 3.0
    pts = sys.argv[3:]
    p = subprocess.Popen([exe], cwd=d)
    time.sleep(wait)
    box = [0, 0, 0, 0]
    h = find(box)
    print('hwnd', h, 'rect', box)
    if h:
        u32.SetForegroundWindow(h)
        time.sleep(0.3)
    for i in range(0, len(pts), 2):
        u32.SetCursorPos(int(pts[i]), int(pts[i + 1]))
        time.sleep(0.25)
        click(int(pts[i]), int(pts[i + 1]))
        time.sleep(0.7)
    time.sleep(0.8)
    print(grab(box, out))
    print('pid', p.pid)
    p.kill()
