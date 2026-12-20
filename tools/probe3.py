import os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wshot as W
u32=W.u32
p=subprocess.Popen([W.exe], cwd=W.d)
time.sleep(3.2)
box=[0,0,0,0]; h=W.find(box); print('box',box)
u32.SetForegroundWindow(h); time.sleep(0.6)
W.find(box); L,T=box[0],box[1]
for i,(x,y) in enumerate([(460,26),(460,20),(455,26)]):
    u32.SetCursorPos(L+x,T+y); time.sleep(0.5)
    W.grab(box, f'g_hover{i}.png')
    u32.mouse_event(0x0002,0,0,0,0); time.sleep(0.05); u32.mouse_event(0x0004,0,0,0,0)
    time.sleep(0.8)
    W.grab(box, f'g_click{i}.png')
    # 关掉（点空白标题栏）
    u32.SetCursorPos(L+300,T+26); time.sleep(0.2)
    u32.mouse_event(0x0002,0,0,0,0); time.sleep(0.05); u32.mouse_event(0x0004,0,0,0,0); time.sleep(0.5)
print('pid',p.pid); p.kill()
