"""重建改造版 exe：预处理汇编 -> cave.bin -> 取 cavecat 偏移 -> 打补丁"""
import subprocess, sys, re, os
import patch_exe

SRC, OBJ, BIN = 'cave.s', 'cave.o', 'cave.bin'


def sh(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        print(r.stdout, r.stderr)
        sys.exit(1)
    return r.stdout


sh(['gcc', '-c', '-x', 'assembler-with-cpp', SRC, '-o', OBJ])
sh(['objcopy', '-O', 'binary', '--only-section=.text', OBJ, BIN])
syms = {}
for line in sh(['objdump', '-t', OBJ]).splitlines():
    m = re.match(r'^\[\s*\d+\]\(sec\s+\d+\).*?0x([0-9a-f]+)\s+(\S+)\s*$', line)
    if m and m.group(2) in ('cave', 'cavecat'):
        syms[m.group(2)] = int(m.group(1), 16)
assert syms.get('cave') == 0, 'cave 必须位于节首，实际 %r' % syms
off = syms['cavecat']
print('cave.bin', os.path.getsize(BIN), 'bytes; cavecat off', hex(off))
n = patch_exe.build('SymbolKeyboard_unpacked.exe', BIN, 'SymbolKeyboard_cat.exe', off)
print('SymbolKeyboard_cat.exe', n, 'bytes')
