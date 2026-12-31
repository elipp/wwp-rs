# run by ../fn.sh. Functions of w2.exe from the decompile, with what local/re/symbols.tsv and fields.tsv know put in.
#   fn.sh ADDR|NAME ...     noted and ported: its note and where the Rust is, no C; else the C
#   fn.sh -f ADDR ...       the C in any case
#   fn.sh -c 0x4c ADDR ...  only that case of its switches
#   fn.sh -s TEXT           searches names and notes
#   fn.sh -r ADDR ...       the C as Ghidra has it (FUN_, offsets)
import os,re,subprocess,sys
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
rows=lambda f:[l.rstrip('\n').split('\t') for l in open(f'{R}/local/re/{f}',encoding='latin1')][1:]
F={r[0]:r for r in rows('functions.tsv')}
S={r[0]:(r+['']*5)[:5] for r in rows('symbols.tsv')}
A={r[1]:a for a,r in S.items() if r[1]}
BASE={'Worm':'Body','Missile':'Body','Mine':'Body','Body':'Task','TurnGame':'Task'}
fields={}
for r in rows('fields.tsv'):
    r=(r+['']*5)[:5];fields.setdefault(r[0],{})[int(r[1],16)]=(r[2],r[3])
def field(t,o):
    while t:
        if o in fields.get(t,{}): return fields[t][o]
        t=BASE.get(t)
T=r'(?:int|uint|undefined4|code)'
V={}
for r in rows('vtables.tsv'):
    if r[1]=='0' and r[0] in('GameCollisionTask','CollisionManager'):
        V['Body' if r[0][0]=='G' else 'Collisions']=[S[x][1] if x in S else '' for x in r[5].split()]
def virtual(t,n):
    while t:
        if t in V: return V[t][n] if n<len(V[t]) else ''
        t=BASE.get(t)
    return ''
def named(c,this):
    # `this`: the struct of param_1; `Collisions,param_2=Body` for more
    known={};types={}
    for one in this.split(','):
        var,_,t=one.rpartition('=');var=var or 'param_1'
        if t in('','-'): continue
        types[var]=t
        if re.search(r'\b'+T+r' \*+'+var+r'\b',c[:600]):       # indexed by words; `param_1 + 4` counts words there
            def ix(m):
                f=field(t,int(m[1],0)*4)
                if not f: return f'{var}[+{int(m[1],0)*4:#x}]'
                e=f'{var}.{f[0]}'
                if f[1]: known[e]=types[e]=f[1]
                return e
            c=re.sub(r'\b'+var+r'\[(0x[0-9a-f]+|\d+)\]',ix,c)
        else: known[var]=t
    aliased=set()
    while known:
        new={};n=0
        # a local that is set only once, to a struct
        for m in re.finditer(r'\b(\w+) = ([\w.]+);',c):
            if m[2] in types and '.' in m[2] and m[1] not in aliased and len(re.findall(r'(?:\b'+m[1]+r' = |&'+m[1]+r'\b)',c))==1:
                aliased.add(m[1]);known[m[1]]=types[m[1]]=types[m[2]];n+=1
        for v in list(known):
            def sub(m):
                nonlocal n
                f=field(known[v],int(m[1],0))
                if not f: return m[0]
                n+=1;e=f'{v}.{f[0]}'
                if f[1]: new[e]=types[e]=f[1]
                return e
            c=re.sub(r'\*\('+T+r' \*+\)\s*\('+re.escape(v)+r' \+\s+(0x[0-9a-f]+|\d+)\)',sub,c)
        if not n: break
        known.update(new)
    def vf(m):
        k=int(m[2],0)//4 if m[2] else 0;n=virtual(types.get(m[1]),k)
        return f'{m[1]}->vf{k}'+(f':{n}' if n else '')
    c=re.sub(r'\(\*\*\(code \*\*\)\(\*(?:\(int \*\))?([\w.]+) \+\s*(0x[0-9a-f]+|\d+)\)\)',vf,c)
    c=re.sub(r'\(\*\*\(code \*\*\)\*([\w.]+)()\)',vf,c)
    if 'param_1' in types: c=re.sub(r'\bparam_1\b','this',c)
    return re.sub(r'\b(?:thunk_)?FUN_([0-9a-f]{8})\b',lambda m:S[m[1]][1] or m[0] if m[1] in S else m[0],c)
NOISE=re.compile(r'^$|ExceptionList|puStack_c|^  (undefined|int|uint|char|short|ushort|byte|void)[a-z0-9_ ]* \**[a-zA-Z_0-9]+( \[[0-9]+\])?;$|^ *// WARNING')
_c=None
def source(a,raw):
    global _c
    if _c is None: _c=open(f'{R}/assets/decompile/w2.exe.c',encoding='latin1').read().split('\n')
    c=[l for l in _c[int(F[a][2])-1:int(F[a][3])] if not NOISE.search(l)]
    if raw: return c
    c=named('\n'.join(c),S[a][2] if a in S else '').split('\n')
    # one space a level; the indent stands for the braces
    return [' '*((len(l)-len(l.lstrip()))//2)+l.strip() for l in c if l.strip() not in('{','}')]
def cases(c,n):
    ind=lambda l:len(l)-len(l.lstrip());out=[];i=0
    lab=lambda l:re.match(r'\s*(case .*|default):$',l)
    while i<len(c):
        m=re.match(r'\s*case (\w+):$',c[i])
        if not m or int(m[1],0)!=n: i+=1;continue
        d=ind(c[i]);j=i
        while j<len(c) and lab(c[j]) and ind(c[j])==d: j+=1
        while j<len(c) and not(ind(c[j])<d or ind(c[j])==d and lab(c[j])): j+=1
        # falls through into the next one?
        last=c[j-1].strip()
        out+=c[i:j]+([] if re.match(r'(break|return|goto|continue)\b',last) else ['  (falls through or ends the switch: line %d of the C)'%j])+['--'];i=j
    return out
def rust(a):
    r=subprocess.run(['grep','-rnoE','--include=*.rs','--include=*.wesl','0x'+a.lstrip('0')+r'\b',R+'/crates'],capture_output=True,text=True).stdout
    w={}
    for l in r.split('\n'):
        if l and '/tests/' not in l: f,n=l[len(R)+8:].split(':')[:2];w.setdefault(f.replace('/src/','/'),[]).append(n)
    return [f+':'+','.join(n) for f,n in w.items()]
def head(a):
    s=S.get(a);w=rust(a);v=F[a][4] if a in F and len(F[a])>4 else ''
    h=f'@@ {a}'+(f' {s[1]}' if s and s[1] else '')+(f' ({v})' if v else '')
    if s: h+=f' [{s[3]}] {s[4]}'
    if w: h+='\n   rust: '+' '.join(w)
    return h,bool(s and s[4] and w)
def main(v):
    full=raw=False;case=None;todo=[]
    while v:
        x=v.pop(0)
        if x=='-f': full=True
        elif x=='-r': raw=full=True
        elif x=='-c': case=int(v.pop(0),0)
        elif x=='-s':
            t=' '.join(v).lower()
            for a in S:
                if t in ' '.join(S[a]).lower(): print(*head(a)[0].split('\n'))
            return 0
        else: todo.append(x)
    if not todo: print(__doc__ or open(__file__).read().split('import')[0]);return 2
    bad=0
    for x in todo:
        a=A.get(x) or re.sub('^(0x|FUN_)','',x).lower().zfill(8)
        if a not in F: print('no',x,file=sys.stderr);bad=1;continue
        h,ported=head(a);print(h)
        if case is not None:
            r=cases(source(a,raw),case);print('\n'.join(r) if r else ' no such case')
        elif ported and not full: print('   (-f: the C)')
        else: print('\n'.join(source(a,raw)))
    return bad
if __name__=='__main__': sys.exit(main(sys.argv[1:]))
