"""验证右键菜单新文案：未收藏 / 已收藏 两种状态，及无爱心图标。"""
import io, json, os, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W

u32 = W.u32
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
CFG = os.path.join(W.d, 'config.json')


def clean():
    c = json.loads(io.open(CFG, encoding='utf-8').read())
    c.update({'fav': False, 'favs': [], 'recent': [], 'home': False,
              'cat': 0, 'sub_all': 0, 'cols': 12, 'rows': 6, 'dbl': True})
    io.open(CFG, 'w', encoding='utf-8', newline='').write(
        json.dumps(c, ensure_ascii=False, indent=2))


clean()
np = subprocess.Popen(['notepad.exe'])
time.sleep(1.2)
nh = u32.FindWindowW('Notepad', None)
if nh:
    u32.SetForegroundWindow(nh)
    time.sleep(0.4)
p = subprocess.Popen([W.exe], cwd=W.d)
time.sleep(3.2)
box = [0, 0, 0, 0]
h = W.find(box)
u32.SetForegroundWindow(h)
time.sleep(0.5)
W.find(box)
L, T = box[0], box[1]


def at(x, y):
    u32.SetCursorPos(int(L + x), int(T + y))
    time.sleep(0.25)


def click(x, y, right=False):
    at(x, y)
    down, up = (0x0008, 0x0010) if right else (0x0002, 0x0004)
    u32.mouse_event(down, 0, 0, 0, 0)
    time.sleep(0.05)
    u32.mouse_event(up, 0, 0, 0, 0)
    time.sleep(0.75)


def shot(name):
    W.find(box)
    W.grab(box, os.path.join(ROOT, name))
    print('shot', name)


click(40, 90, right=True)
shot('ctx_new_unfav.png')          # 未收藏：发送到剪贴板 / 添加到收藏夹
click(90, 134)                     # 点「添加到收藏夹」
shot('ctx_after_add.png')
click(40, 90, right=True)
shot('ctx_new_fav.png')            # 已收藏：取消收藏
click(90, 108)                     # 点「发送到剪贴板」
shot('ctx_after_copy.png')

try:
    p.kill()
    np.kill()
except Exception:
    pass
time.sleep(1.0)
clean()
print('done, config cleaned')
