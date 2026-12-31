# usage: python3 -I index.py w2.exe w2.exe.c outdir ; RTTI/vtables/source xrefs + game-code split
import sys,struct,re,bisect,os
from collections import defaultdict,Counter
b=open(sys.argv[1],'rb').read();src=open(sys.argv[2],encoding='latin1').read();out=sys.argv[3]
BASE=0x400000
SEC=[(0x401000,4271386,None),(0x814000,1115997,None),(0x925000,215040,None)]
pe=struct.unpack_from('<I',b,60)[0];osz=struct.unpack_from('<H',b,pe+20)[0]
SEC=[]
for i in range(3):
    vs,va,rs,ro=struct.unpack_from('<4I',b,pe+24+osz+40*i+8);SEC.append((BASE+va,min(vs,rs),ro))
def off(v):
    for a,n,r in SEC:
        if a<=v<a+n: return r+v-a
def va(o):
    for a,n,r in SEC:
        if r<=o<r+n: return a+o-r
u=lambda v:struct.unpack_from('<I',b,off(v))[0] if off(v) is not None else None
T0,T1=SEC[0][0],SEC[0][0]+SEC[0][1]
# RTTI
td={}
for m in re.finditer(rb'\.\?A[VU]([^\0]+)\0',b):
    a=va(m.start())
    if a: td[a-8]=m.group(1).decode()
nice=lambda n:n[:-2] if n.endswith('@@') and '@' not in n[:-2] and '?' not in n else n
ro,rn,rr=SEC[1]
ptrs=defaultdict(list)
for i in range(0,rn-3,4): ptrs[struct.unpack_from('<I',b,rr+i)[0]].append(ro+i)
vt=[];bases={}
for t,n in td.items():
    for p in ptrs.get(t,[]):
        col=p-12
        if u(col)!=0: continue
        chd=u(p+4)
        if off(chd) is None or not ro<=chd<ro+rn: continue
        nb=u(chd+8);arr=u(chd+12)
        if nb is None or nb>64 or off(arr) is None: continue
        for q in ptrs.get(col,[]):
            fs=[];w=q+4
            while T0<=(u(w) or 0)<T1 and (w==q+4 or w-4 not in ()):
                fs.append(u(w));w+=4
            if not fs: continue
            bl=[nice(td.get(u(u(arr+4*k)),'?')) for k in range(1,nb)]
            vt.append((nice(n),u(col+4),q+4,fs,bl));bases[nice(n)]=bl
# functions in .c
L=src.split('\n');st=[i for i,l in enumerate(L) if l=='{'];prev=0;F=[]
for i in st:
    e=i
    while L[e]!='}': e+=1
    h=' '.join(x for x in L[prev:i] if x.strip());m=re.search(r'(?:FUN_|thunk_FUN_)([0-9a-f]{8})\(',h)
    if m and 'thunk_' not in h: F.append((int(m.group(1),16),prev,e,'Library Function' in h))
    prev=e+1
fa=sorted({f[0] for f in F}|{x for v in vt for x in v[3]})
fn=lambda a:fa[bisect.bisect_right(fa,a)-1]
# source string xrefs
text=b[SEC[0][2]:SEC[0][2]+SEC[0][1]]
sx={}
for m in re.finditer(rb'(?<=\0)[\x20-\x7e]*\.cpp(?=\0)',b):
    a=va(m.start())
    if not a: continue
    r=[T0+x.start() for x in re.finditer(re.escape(struct.pack('<I',a)),text)]
    r2=[p for p in range(0)]
    sx[a]=(m.group().decode(),r,ptrs.get(a,[]))

# engine = 0x401000..0x496210 (link order ~alphabetical by .cpp); frontend/net/render ..0x5e5000; then MFC/CRT
ENG,FE=0x496210,0x5e5000
LANG=(0x461c40,0x469900) # GameText<Language> string getters
if __name__=='__main__':
    os.makedirs(out,exist_ok=True)
    own={}
    for n,so,q,fs,bl in vt:
        for k,a in enumerate(fs):
            if a not in own or len(bl)<own[a][0]: own[a]=(len(bl),f'{n}::vf{k}'+(f'@{so:x}' if so else ''))
    with open(out+'/vtables.tsv','w') as o:
        o.write('class\tsubobj_off\tvtable\tn\tbases\tmethods\n')
        for n,so,q,fs,bl in sorted(vt,key=lambda x:x[2]): o.write(f"{n}\t{so}\t{q:08x}\t{len(fs)}\t{','.join(bl)}\t{' '.join('%08x'%x for x in fs)}\n")
    F.sort();F=[(a,(max(s,next(i for i in range(e,s-1,-1) if '%08x('%a in L[i] and L[i][:1] not in ' /')) if s==0 else s),e,l) for a,s,e,l in F]
    o=open(out+'/functions.tsv','w');o.write('addr\tregion\tstart_line\tend_line\tvirtual\n')
    g=open(out+'/engine.c','w',encoding='latin1');n=Counter();ln=Counter()
    for a,s,e,_ in F:
        r='lang' if LANG[0]<=a<LANG[1] else 'engine' if a<ENG else 'frontend' if a<FE else 'lib'
        v=own.get(a,(0,''))[1];n[r]+=1;ln[r]+=e-s+1
        o.write(f'{a:08x}\t{r}\t{s+1}\t{e+1}\t{v}\n')
        if r=='engine': g.write((f'// {v}\n' if v else '')+'\n'.join(L[s:e+1]).strip('\n')+'\n\n')
    o.close();g.close()
    print(dict(n),dict(ln),'virtual labelled in engine',sum(1 for a,*_ in F if a<ENG and a in own))
