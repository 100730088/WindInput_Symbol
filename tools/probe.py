"""交互测试：启动 WindInput_Symbol，按脚本点击/右击并在关键步骤截图。

注意：GetWindowRect 的 top 比窗口内容顶高出约 26px，所以「真实窗口坐标 = 截图坐标 + 26」。
下面的坐标一律写真实窗口坐标。
用法: probe.py <场景名>
"""
import os, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W

u32 = W.u32
SCENE = sys.argv[1] if len(sys.argv) > 1 else 'ctx'
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')


def move(x, y):
    global L, T, box
    box = [0, 0, 0, 0]
    W.find(box)
    L, T = box[0], box[1]
    u32.SetCursorPos(int(L + x), int(T + y))
    time.sleep(0.25)


def lclick(x, y, dbl=False):
    move(x, y)
    for _ in range(2 if dbl else 1):
        u32.mouse_event(0x0002, 0, 0, 0, 0)
        time.sleep(0.05)
        u32.mouse_event(0x0004, 0, 0, 0, 0)
        time.sleep(0.08)
    time.sleep(0.6)


def rclick(x, y):
    move(x, y)
    u32.mouse_event(0x0008, 0, 0, 0, 0)
    time.sleep(0.06)
    u32.mouse_event(0x0010, 0, 0, 0, 0)
    time.sleep(0.7)


def shot(name):
    W.find(box)
    W.grab(box, os.path.join(OUT, name))
    print('shot', name)


p = subprocess.Popen([W.exe], cwd=W.d)
time.sleep(0.6)
np = subprocess.Popen(['notepad.exe'])   # 可丢弃的接收窗口
time.sleep(1.2)
nh = u32.FindWindowW('Notepad', None) or u32.FindWindowW('Notepad', '无标题 - 记事本')
if nh:
    u32.SetForegroundWindow(nh)
    time.sleep(0.5)
print('notepad hwnd', nh)
time.sleep(1.6)
box = [0, 0, 0, 0]
h = W.find(box)
print('hwnd', h, 'rect', box)
L, T = box[0], box[1]
u32.SetForegroundWindow(h)
time.sleep(0.4)

# 常用坐标（真实窗口坐标）
CELL1 = (40, 90)       # 第一格
HEART = (26, 26)       # 左上角爱心
HOME = (85, 26)        # 主页按钮
GRID = (460, 26)       # “12 × 6”
MENU_ROW2 = (90, 134)  # 右键菜单第二行
HOME_ROW1 = (80, 44)   # 主页菜单第一行「常用符号」
GRID_PLUS = (465, 60)  # 网格菜单「列数」的 +

if SCENE == 'ctx':
    rclick(*CELL1)
    shot('p1_ctx.png')
    lclick(*MENU_ROW2)
    shot('p2_fav.png')
    lclick(*HEART)
    shot('p3_favlist.png')
elif SCENE == 'grid':
    lclick(*GRID)
    shot('p4_grid.png')
elif SCENE == 'gridplus':
    lclick(*GRID)
    time.sleep(0.4)
    lclick(*GRID_PLUS)
    shot('p7_gridplus.png')
elif SCENE == 'dbl':
    lclick(*CELL1)
    shot('p5_single.png')
    lclick(*CELL1, dbl=True)
    shot('p5_dbl.png')
elif SCENE == 'home':
    lclick(*HOME)
    shot('p6_home.png')
elif SCENE == 'unfav':
    lclick(*HEART)
    time.sleep(0.3)
    rclick(*CELL1)
    shot('p11_ctx_fav.png')
    lclick(*MENU_ROW2)
    shot('p12_empty.png')
elif SCENE == 'common':
    lclick(*HOME)
    time.sleep(0.3)
    lclick(*HOME_ROW1)
    shot('p8_common.png')

print('pid', p.pid)
p.kill()
