"""启动 WindInput_Symbol -> 截图（全屏 BMP），用于核对界面"""
import subprocess, sys, time, os

exec(open('shot_orig.py', encoding='utf-8').read().rsplit('main()', 1)[0])

d = os.path.abspath(sys.argv[1])
out = sys.argv[2] if len(sys.argv) > 2 else 'app.bmp'
wait = float(sys.argv[3]) if len(sys.argv) > 3 else 4.0
p = subprocess.Popen([os.path.join(d, 'WindInput_Symbol.exe')], cwd=d)
time.sleep(wait)
print(shot(out))
print('pid', p.pid)
