data=open('dec_dynamic.bin','rb').read()
n=len(data)
out=bytearray()
pos=0
while pos<n:
    flags=data[pos]; pos+=1
    for bit in range(8):
        if pos>=n: break
        if not (flags>>bit)&1:
            out.append(data[pos]); pos+=1
        else:
            if pos+1>=n: 
                pos=n; break
            c0=data[pos]; c1=data[pos+1]; pos+=2
            dist=((c1>>4)|(c0<<4))+1
            cnt=(c1&0x0f)+3
            if dist>len(out):
                print('BAD dist',dist,'outlen',len(out),'at',pos); raise SystemExit(1)
            src=len(out)-dist
            for i in range(cnt):
                out.append(out[src+i])
print('decoded bytes:',len(out))
print('head:',repr(bytes(out[:400])))
open('symbols_plain.txt','wb').write(out)
