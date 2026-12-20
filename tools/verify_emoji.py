"""实测：在搜索框里粘贴 emoji，看界面字体链能否正常显示。"""
import ctypes, os, subprocess, sys, time
from ctypes import wintypes

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W

u32 = W.u32
k32 = ctypes.WinDLL('kernel32', use_last_error=True)
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')


def set_clip(text):
    data = text.encode('utf-16-le') + b'\x00\x00'
    k32.GlobalAlloc.restype = wintypes.HGLOBAL
    k32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
    k32.GlobalLock.restype = wintypes.LPVOID
    k32.GlobalLock.argtypes = [wintypes.HGLOBAL]
    k32.GlobalUnlock.argtypes = [wintypes.HGLOBAL]
    k32.GlobalUnlock.restype = wintypes.BOOL
    u32.SetClipboardData.restype = wintypes.HANDLE
    u32.SetClipboardData.argtypes = [wintypes.UINT, wintypes.HANDLE]
    u32.OpenClipboard(0)
    u32.EmptyClipboard()
    h = k32.GlobalAlloc(0x0002, len(data))
    ptr = k32.GlobalLock(h)
    ctypes.memmove(ptr, data, len(data))
    k32.GlobalUnlock(h)
    u32.SetClipboardData(13, h)  # CF_UNICODETEXT
    u32.CloseClipboard()


def ctrl_v():
    for vk, flags in [(0x11, 0), (0x56, 0), (0x56, 2), (0x11, 2)]:
        u32.keybd_event(vk, 0, flags, 0)
        time.sleep(0.03)


p = subprocess.Popen([W.exe], cwd=W.d)
time.sleep(3.2)
box = [0, 0, 0, 0]
h = W.find(box)
u32.SetForegroundWindow(h)
time.sleep(0.6)
W.find(box)
L, T = box[0], box[1]

# 点搜索框（12 列、560 宽的标题栏里约在 x=350）
u32.SetCursorPos(L + 350, T + 26)
time.sleep(0.25)
u32.mouse_event(0x0002, 0, 0, 0, 0)
time.sleep(0.05)
u32.mouse_event(0x0004, 0, 0, 0, 0)
time.sleep(0.5)

set_clip('笑脸😀')
ctrl_v()
time.sleep(1.2)
W.grab(box, os.path.join(ROOT, 'v_emoji.png'))
print('shot v_emoji.png')

p.kill()
time.sleep(0.5)
print('done')
