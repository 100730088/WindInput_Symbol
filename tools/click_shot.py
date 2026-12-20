"""点击面板某个位置并截图：click_and_shot.py x y out.bmp [wait]"""
import ctypes, sys, time, os

exec(open('shot_orig.py', encoding='utf-8').read().rsplit('main()', 1)[0])
u32 = ctypes.WinDLL('user32', use_last_error=True)


def click(x, y):
    u32.SetCursorPos(int(x), int(y))
    time.sleep(0.12)
    u32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.06)
    u32.mouse_event(0x0004, 0, 0, 0, 0)


if __name__ == '__main__':
    out = sys.argv[1]
    pts = sys.argv[2:]
    for i in range(0, len(pts), 2):
        click(pts[i], pts[i + 1])
        time.sleep(0.6)
    time.sleep(0.6)
    print(shot(out))
