# usage: exedata.py EXE find BYTES|hex:.. | dump VA LEN
import sys,struct
d=open(sys.argv[1],'rb').read()
pe=struct.unpack_from('<I',d,0x3c)[0];n=struct.unpack_from('<H',d,pe+6)[0];o=struct.unpack_from('<H',d,pe+20)[0]
base=struct.unpack_from('<I',d,pe+52)[0]
S=[struct.unpack_from('<IIII',d,pe+24+o+40*i+8) for i in range(n)]
def va(f):
    for vs,v,rs,r in S:
        if r<=f<r+rs: return base+v+f-r
def off(a):
    for vs,v,rs,r in S:
        if v<=a-base<v+min(rs,vs or rs): return a-base-v+r
if sys.argv[2]=='find':
    p=sys.argv[3]; p=bytes.fromhex(p[4:]) if p.startswith('hex:') else p.encode()
    i=d.find(p); c=0
    while i>=0 and c<60:
        print(hex(i),hex(va(i) or 0),d[max(0,i-24):i+72]); i=d.find(p,i+1); c+=1
else:
    a=int(sys.argv[3],16);l=int(sys.argv[4],0);f=off(a)
    if f is None: print('not in file (bss)')
    else:
        for i in range(0,l,16): b=d[f+i:f+i+min(16,l-i)]; print(hex(a+i),b.hex(' '),''.join(chr(c) if 32<=c<127 else '.' for c in b))
