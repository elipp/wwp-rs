# usage: python3 -I weapon.py w2.exe.c INDEX : what fills weapon row INDEX (0xa1dd08 + n*0x1d4):
# hardcoded (0x45c5e0, 0x45e390, order of execution) then scheme bytes s[i] (0x460020).
# m = int index in the missile struct (row+0x38), t = Task_Missile field for the main/cluster section.
import re,sys
t=open(sys.argv[1],errors='replace').read().split('\n')
n=int(sys.argv[2]);b=n*0x1d4
def fn(a):
    i=next(i for i,l in enumerate(t) if re.match(r'\S.*FUN_%s\('%a,l) and not l.endswith(';'))
    j=i
    while t[j]!='}': j+=1
    return range(i,j)
for f in('0045c5e0','0045e390','00460020'):
    print('#',f)
    for i in fn(f):
        m=re.match(r'\s+\*\((.*?) ?\*\)\((?:in_EAX|param_1) \+ (\w+)\) = (.*);',t[i])
        if not m:
            if re.search(r'puVar|do|while|for|FUN_',t[i]) and f!='00460020' and '-v' in sys.argv: print('   ',i+1,t[i])
            continue
        o=int(m[2],0)-b
        if 0<=o<0x1d4:
            k=(o-0x38)//4
            s=''
            if k>=3 and k<3+43: s='t+%x'%(0x2dc+(k-3)*4)
            elif k>=0x35: s='c+%x'%(0x2dc+(k-0x35)*4)
            print(f'+{o:03x} m{k:<3} {s:7} {re.sub("unaff_ESI","s",m[3])}  :{i+1}')
