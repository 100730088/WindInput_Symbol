"""插入测试：打开记事本 -> 点击面板符号 -> 检查记事本是否收到字符（读剪贴板备份+截图）"""
import ctypes, ctypes.wintypes as wt, subprocess, sys, time, os

exec(open('shot_orig.py', encoding='utf-8').read().rsplit('main()', 1)[0])
u32 = ctypes.WinDLL('user32', use_last_error=True)


def find(cls):
    return u32.FindWindowW(cls, None)


def click(x, y):
    u32.SetCursorPos(int(x), int(y))
    time.sleep(0.12)
    u32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.06)
    u32.mouse_event(0x0004, 0, 0, 0, 0)


def get_text(hwnd_edit):
    """WM_GETTEXT 读记事本内容"""
    n = u32.SendMessageW(hwnd_edit, 0x000E, 0, 0)  # WM_GETTEXTLENGTH
    buf = ctypes.create_unicode_buffer(n + 2)
    u32.SendMessageW(hwnd_edit, 0x000D, n + 1, ctypes.byref(buf))  # WM_GETTEXT
    return buf.value


def main():
    np = subprocess.Popen(['notepad.exe'])
    time.sleep(2.0)
    top = find('Notepad')
    print('notepad hwnd', top)
    u32.SetWindowPos(top, 0, 60, 120, 760, 520, 0x0040)
    time.sleep(0.4)
    click(300, 250)          # 点记事本正文，让它成为前台
    time.sleep(0.9)
    print('fg', u32.GetForegroundWindow(), 'notepad', top)
    click(1333, 885)         # 点面板第一个符号格
    time.sleep(0.8)
    edit = u32.FindWindowExW(top, None, 'Edit', None)
    print('edit', edit)
    if edit:
        print('TEXT=', repr(get_text(edit)))
    shot('insert.bmp')
    np.kill()


main()
