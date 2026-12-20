import io, json, os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W

cfg_path = os.path.join(W.d, 'config.json')
orig = io.open(cfg_path, encoding='utf-8').read()

def make(dark, fav, out):
    cfg = json.loads(orig)
    cfg['dark'] = dark
    cfg['fav'] = fav
    cfg['home'] = False
    cfg['cat'] = 0
    cfg['sub_all'] = 0
    cfg['favs'] = ['＄', '😑', '①', '✂']
    io.open(cfg_path, 'w', encoding='utf-8', newline='').write(json.dumps(cfg, ensure_ascii=False, indent=2))
    p = subprocess.Popen([W.exe], cwd=W.d)
    time.sleep(3.2)
    box = [0, 0, 0, 0]
    h = W.find(box)
    if h:
        W.u32.SetForegroundWindow(h); time.sleep(0.5)
        W.u32.SetCursorPos(2, 2); time.sleep(0.6)
        W.find(box)
        W.grab(box, os.path.join(W.d, '..', out))
        print('shot', out, box)
    p.kill()
    time.sleep(0.6)

make(False, False, 'WindInput_Symbol_预览.png')
make(True, True, 'WindInput_Symbol_预览_深色.png')
io.open(cfg_path, 'w', encoding='utf-8', newline='').write(orig)
print('config restored')
