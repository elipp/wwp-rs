import sys;sys.path.insert(0,'/work/scripts/re/py')
from dec import *
from multiprocessing import Pool
def hdr(b,p):
    n,=struct.unpack_from('<H',b,p);return b[p+2:p+2+3*n],p+2+3*n
def bnk(b):
    m,sz=struct.unpack_from('<II',b);pal,p=hdr(b,8);p=al(p)
    n,=struct.unpack_from('<I',b,p);p+=4;S=[struct.unpack_from('<6H',b,p+12*i) for i in range(n)];p+=12*n
    n,=struct.unpack_from('<I',b,p);p+=4;F=[struct.unpack_from('<6H',b,p+12*i) for i in range(n)];p+=12*n
    n,=struct.unpack_from('<I',b,p);p+=4;I=[struct.unpack_from('<III',b,p+12*i) for i in range(n)];p+=12*n
    return pal,S,F,I,p
def spr(b):
    m,sz,fl=struct.unpack_from('<IIH',b);pal,p=hdr(b,10);I=[]
    if fl&0x4000:
        n,=struct.unpack_from('<H',b,p);p=al(p+2);I=[struct.unpack_from('<III',b,p+12*i) for i in range(n)];p+=12*n
    sp,f2,w,h,n=struct.unpack_from('<I4H',b,p);p=al(p+12);nf=1 if n&0x8000 else n
    F=[struct.unpack_from('<I4h',b,p+12*i) for i in range(nf)];return fl,pal,I,sp,f2,w,h,n,F,p+12*nf
def fnt(b):
    m,sz,fl=struct.unpack_from('<IIH',b);pal,p=hdr(b,10);cm=b[p:p+256];p+=256
    h,n=struct.unpack_from('<HH',b,p);p=al(p+4);G=[struct.unpack_from('<4HI',b,p+12*i) for i in range(n)];return fl,pal,cm,h,G,p+12*n
def job(a):
    n,b=a
    try:
        sz=struct.unpack_from('<I',b,4)[0]-len(b)
        if b[:3]==b'BNK':
            pal,S,F,I,p=bnk(b);r=[]
            tot=0;ok=True;ends=0
            D=[]
            for o,s,_ in I:
                d,e=lz(b,p+o);ok&=len(d)==s;D.append(len(d));ends=max(ends,e)
            fr=sum((f[1]+(f[4]-f[2])*(f[5]-f[3]))>D[f[0]] for f in F)
            sb=sum((s[3]+(1 if s[4]&0x8000 else s[4]))>len(F) for s in S)
            return ('BNK','size',sz,'chunk ok',ok,'trail',len(b)-ends,'badframes',fr,'badspr',sb,'n',len(S),len(F),len(I),'neg',sum(s[4]>>15 for s in S),'flags',tuple(sorted({s[0] for s in S})),'maxpal',len(pal)//3),n
        if b[:3]==b'SPR':
            fl,pal,I,sp,f2,w,h,nf,F,p=spr(b);D=[];e=0
            for o,_,s in I: d,e=lz(b,p+o);D.append(len(d)==s)
            if I: t=e-len(b);bf=0
            else: bf=sum(p+f[0]+(f[3]-f[1])*(f[4]-f[2])>len(b) for f in F);t=0 if F else -1
            return ('SPR',hex(fl),'size',sz,'chunks',bool(I),all(D),'end',t,'bad',bf,'f2',f2,'scroll',nf>>15),n
        fl,pal,cm,h,G,p=fnt(b);return ('FNT',hex(fl),'size',sz,'bad',sum(p+g[4]+g[2]*g[3]>len(b) for g in G),'cm',max(cm)<=len(G),'x',max(g[0] for g in G),'pal',len(pal)//3),n
    except Exception as e: return ('BAD',b[:3],repr(e)),n
if __name__=='__main__':
    J=[]
    for f in glob.glob(R+'**/*.[dD][iI][rR]',recursive=True):
        J+=[(f[len(R):]+':'+k,d) for k,(d,_) in direc(open(f,'rb').read()).items() if d[:4] in(b'BNK\x1a',b'SPR\x1a',b'FNT\x1a')]
    J.sort(key=lambda j:-len(j[1]));C=defaultdict(list)
    with Pool(4) as P:
        for k,n in P.imap_unordered(job,J): C[k].append(n)
    for k,v in sorted(C.items(),key=str): print(len(v),k,v[0])
