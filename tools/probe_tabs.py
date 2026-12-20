"""唤出面板 -> 依次点击标签 -> 截图，用于观察 主页 / Emoji表情 页"""
import ctypes, ctypes.wintypes as wt, os, subprocess, sys, time
exec(open('shot_orig.py',encoding='utf-8').read().rsplit('main()',1)[0])

u32 = ctypes.WinDLL('user32', use_last_error=True)


def click(x, y):
    u32.SetCursorPos(x, y)
    time.sleep(0.1)
    u32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.05)
    u32.mouse_event(0x0004, 0, 0, 0, 0)


def main():
    d = os.path.abspath(sys.argv[1])
    p = subprocess.Popen([os.path.join(d, 'SymbolKeyboard_cat.exe')], cwd=d)
    time.sleep(3.0)
    key(VK_MENU); key(VK_SHIFT); key(VK_S)
    time.sleep(0.15)
    key(VK_S, True); key(VK_SHIFT, True); key(VK_MENU, True)
    time.sleep(1.2)
    for label, x, y, out in [('home', 1348, 761, 'p_home.bmp'),
                             ('emoji', 1600, 761, 'p_emoji.bmp'),
                             ('graph', 1530, 761, 'p_graph.bmp')]:
        click(x, y)
        time.sleep(0.9)
        shot(out)
        print(label, 'ok')
    p.kill()


main()
