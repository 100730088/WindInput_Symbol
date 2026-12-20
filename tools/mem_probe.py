"""采样 WindInput_Symbol 进程内存曲线（工作集 / 私有提交）。"""
import ctypes, os, subprocess, sys, time
from ctypes import wintypes

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W


class PMC(ctypes.Structure):
    _fields_ = [
        ('cb', wintypes.DWORD),
        ('PageFaultCount', wintypes.DWORD),
        ('PeakWorkingSetSize', ctypes.c_size_t),
        ('WorkingSetSize', ctypes.c_size_t),
        ('QuotaPeakPagedPoolUsage', ctypes.c_size_t),
        ('QuotaPagedPoolUsage', ctypes.c_size_t),
        ('QuotaPeakNonPagedPoolUsage', ctypes.c_size_t),
        ('QuotaNonPagedPoolUsage', ctypes.c_size_t),
        ('PagefileUsage', ctypes.c_size_t),
        ('PeakPagefileUsage', ctypes.c_size_t),
    ]


k32 = ctypes.WinDLL('kernel32', use_last_error=True)
k32.OpenProcess.restype = wintypes.HANDLE
k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
k32.K32GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(PMC), wintypes.DWORD]
k32.K32GetProcessMemoryInfo.restype = wintypes.BOOL
k32.CloseHandle.argtypes = [wintypes.HANDLE]


def mem(pid):
    h = k32.OpenProcess(0x0410, False, pid)  # QUERY_INFORMATION | VM_READ
    if not h:
        return None
    c = PMC()
    c.cb = ctypes.sizeof(PMC)
    ok = k32.K32GetProcessMemoryInfo(h, ctypes.byref(c), c.cb)
    k32.CloseHandle(h)
    if not ok:
        return None
    return (c.WorkingSetSize // 1024, c.PagefileUsage // 1024,
            c.PeakWorkingSetSize // 1024, c.QuotaPagedPoolUsage // 1024)


exe = sys.argv[1] if len(sys.argv) > 1 else W.exe
p = subprocess.Popen([exe], cwd=W.d)
t0 = time.time()
print('pid', p.pid)
print('t(s) | working_set | private_commit | peak_ws | paged_pool   (KB)')
for t in (2, 5, 10, 20, 40):
    while time.time() - t0 < t:
        time.sleep(0.2)
    m = mem(p.pid)
    print(f'{t:5d} | {m[0]:11d} | {m[1]:14d} | {m[2]:7d} | {m[3]:10d}' if m else f'{t}: n/a')

# 让鼠标在面板上悬停/移动，模拟实际使用中的重绘
box = [0, 0, 0, 0]
h = W.find(box)
if h:
    W.u32.SetForegroundWindow(h)
    L, T = box[0], box[1]
    for i in range(12):
        W.u32.SetCursorPos(L + 40 + (i % 6) * 36, T + 90 + (i // 6) * 36)
        time.sleep(0.35)
m = mem(p.pid)
print('hover | ', m)

p.kill()
time.sleep(0.5)
print('done')
