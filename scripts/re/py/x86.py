# run by ../asm.sh
# Annotates calls with vtable-method names, and float/double constants. ADDR+LEN limits, else to the next indexed function.
import sys,struct,bisect
from capstone import *
from capstone.x86 import *
R='/work/assets/game/app/'
a=sys.argv[1:]; land=a and a[0]=='-l'; a=a[1:] if land else a
b=open(R+('Landgen.exe' if land else 'w2.exe'),'rb').read()
pe=struct.unpack_from('<I',b,0x3c)[0];n=struct.unpack_from('<H',b,pe+6)[0];o=struct.unpack_from('<H',b,pe+20)[0]
S=[struct.unpack_from('<8sIIII',b,pe+24+o+40*i) for i in range(n)]
def at(v,l):
    v-=0x400000
    for _,vs,va,rs,ro in S:
        if va<=v<va+rs: return b[ro+v-va:ro+v-va+l]
N={}
if not land:
    for l in open('/work/local/re/functions.tsv'):
        f=l.rstrip('\n').split('\t')
        try: N[int(f[0],16)]=f[4] if len(f)>4 else ''
        except ValueError: pass
    for l in open('/work/local/re/symbols.tsv'):
        f=l.split('\t')
        if f[0]!='addr' and f[1]: N[int(f[0],16)]=f[1]
K=sorted(N)
md=Cs(CS_ARCH_X86,CS_MODE_32);md.detail=True
for s in a:
    v,_,l=s.partition('+');v=int(v,16)
    i=bisect.bisect_right(K,v)
    end=v+int(l,16) if l else (K[i] if i<len(K) else v+0x400)
    print('@@',hex(v),N.get(v,''))
    for x in md.disasm(at(v,end-v),v):
        if x.mnemonic=='int3': continue
        c=''
        for op in x.operands:
            if op.type==X86_OP_IMM and x.mnemonic=='call': c=N.get(op.imm&0xffffffff,'')
            if op.type==X86_OP_MEM and x.mnemonic[0]=='f' and op.mem.base==0 and op.mem.index==0:
                d=at(op.mem.disp&0xffffffff,8)
                if d: c=str(struct.unpack('<d',d)[0] if op.size==8 else struct.unpack('<f',d[:4])[0])
        print(f'{x.address:x} {x.mnemonic} {x.op_str}'+(f'  ; {c}' if c else ''))
