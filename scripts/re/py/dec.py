import struct,glob,os,zlib,sys
from collections import Counter,defaultdict
R="/work/assets/game/app/"
def lz(s,p,limit=1<<26):
    o=bytearray()
    while True:
        c=s[p]
        if c<0x80: o.append(c);p+=1;continue
        if c&0x78:
            n=(c>>3&15)+2;d=((c&7)<<8|s[p+1])+1;p+=2
        else:
            d=(c&7)<<8|s[p+1]
            if d==0: return bytes(o),p+2
            n=s[p+2]+18;p+=3
        if d>len(o): raise ValueError('dist')
        for _ in range(n): o.append(o[-d])
def al(x): return (x+3)&~3
def direc(b):
    m,sz,do=struct.unpack_from('<III',b);assert m==0x1a524944
    r={}
    for i in range(1024):
        p,=struct.unpack_from('<I',b,do+4+4*i)
        while p:
            n,of,ln=struct.unpack_from('<III',b,do+p);e=b.index(b'\0',do+p+12);r[b[do+p+12:e].decode()]=(b[of:of+ln],i);p=n
    return r
def img(b,strict=True):
    m,sz=struct.unpack_from('<II',b);assert m==0x1a474d49
    p=8;fl,=struct.unpack_from('<H',b,p);p+=2;pal=b''
    if fl&0x8000: n,=struct.unpack_from('<H',b,p);p+=2;pal=b[p:p+3*n];p+=3*n
    w,h=struct.unpack_from('<HH',b,p);p=al(p+4)
    bpp=fl&255;pitch=al((w*bpp+7)//8)
    if fl&0x4000:
        d,e=lz(b,p); return fl,w,h,pal,d,(pitch if len(d)>=pitch*h else w),len(d)-pitch*h,e-len(b)
    row=(w*bpp+7)//8;return fl,w,h,pal,b[p:p+row*h],row,0,p+row*h-len(b)
if __name__=='__main__':
    C=Counter();bad=defaultdict(list)
    def one(n,d):
        try:
            if d[:4]==b'IMG\x1a': r=img(d);C['img',hex(r[0]),'dlen',r[6],'end',r[7]]+=1
            else: C[d[:4]]+=1
        except Exception as e: bad[repr(e)].append((n,d[:16].hex()))
    for f in glob.glob(R+'**/*',recursive=True):
        if not os.path.isfile(f): continue
        l=f.lower()
        if l.endswith('.dir'):
            try:
                for k,(d,h) in direc(open(f,'rb').read()).items(): one(f+':'+k,d);C['ext',k.rsplit('.')[-1].lower(),d[:4]]+=1
            except Exception as e: bad['DIR '+repr(e)].append((f,open(f,'rb').read(16).hex()))
        elif l.endswith('.img'): one(f,open(f,'rb').read())
    for k,v in sorted(C.items(),key=str): print(k,v)
    for k,v in bad.items(): print('BAD',k,len(v),v[:3])
