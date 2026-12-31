# Prototype of the object step (0x4083a0, 0x407080, 0x4075e0, 0x40a5c0) for one object against land. `python3 -I phys.py` prints
# reference throws of the grenade (in crates/physics/tests/world.rs). Land = solid(px, py); no water, wind factor or other objects.
import math
def trunc(n,d): return n//d if (n<0)==(d<0) or n==0 else -(-n//d)
def mul(a,b): return trunc(a*b,65536)
def div(a,b): return trunc(a*65536,b)
M=0xffff0000
def down(a): return a>>16<<16
T=[int(math.sin(2*math.pi*i/1024)*65536) for i in range(1281)]
def sin(a,o=0):
    i=(a>>6)&0x3ff; t=T[i+o]; return t+mul(T[i+o+1]-t,(a&0x3f)<<10)
def cos(a): return sin(a,256)
class Obj:
    gravity=0x3d70; mask=(7,5,3,2)            # w, h, origin
    def __init__(s,solid,x,y,vx,vy,xb=0x9999,yb=0,fr=0xf5c2,rot=0x100000):
        s.solid=solid;s.x,s.y,s.vx,s.vy=x,y,vx,vy;s.xb,s.yb,s.fr,s.rot=xb,yb,fr,rot;s.angle=0;s.asleep=False;s.falling=False
    def hit(s,x,y):
        w,h,ox,oy=s.mask;x=(x>>16)-ox;y=(y>>16)-oy
        return any(s.solid(x+i,y+j) for i in range(w) for j in range(h))
    def moving(s): return s.vx or s.vy or s.falling
    def move(s,t):                            # -> side or 0, time left
        x0,y0=s.x,s.y;x1=x0+mul(s.vx,t);y1=y0+mul(s.vy,t)
        if x0>>16==x1>>16 and y0>>16==y1>>16: s.x,s.y=x1,y1;return 0,0
        sw=abs(x1-x0)<abs(y1-y0)              # major axis a, minor b
        a0,b0,a1,b1=(y0,x0,y1,x1) if sw else (x0,y0,x1,y1)
        H=(lambda a,b:s.hit(b,a)) if sw else s.hit
        neg,pos=(1,3) if sw else (4,2); bneg,bpos=(4,2) if sw else (1,3)
        d=abs(a1-a0);db=b1-b0;a=a0;b=b0;f=0
        while a!=a1:
            n=a1 if abs(a1-a)<0x10000 else down(a+(0x10000 if a1>a0 else -0x10000))
            if H(n,b):
                a=down(a)
                side=neg
                if a1>a0: a+=0xffff;side=pos
                s.x,s.y=(b,a) if sw else (a,b);return side,t-mul(t,f)
            f=div(d-abs(a1-n),d);nb=b0+mul(db,f);a=n
            if nb>>16!=b>>16 and H(n,nb):
                side=bneg if b1<b0 else bpos
                b=down(b)+(0 if b1<b0 else 0xffff)
                s.x,s.y=(b,n) if sw else (n,b);return side,t-mul(t,f)
            b=nb
        s.x,s.y=x1,y1;return 0,0
    def bounce(s,side):
        if side in(1,3): s.vx=mul(s.vx,s.fr);s.vy=-mul(s.vy,s.yb)
        else: s.vx=-mul(s.vx,s.xb);s.vy=mul(s.vy,s.fr)
        if abs(s.vx)+abs(s.vy)<0x6666: s.vx=s.vy=0
    def step(s,index,tick):
        if (tick+index)%13==0 or s.moving(): s.asleep=False
        if s.asleep: return []
        s.falling=False;hits=[]
        if s.vx or s.vy or not s.hit(s.x,s.y+0x10000): s.vy+=s.gravity;s.falling=True
        t=0x10000
        for _ in range(2):
            if t==0: break
            side,t=s.move(t)
            if side: hits.append(side);s.bounce(side)
        if s.rot:
            v=abs(s.vy)//3;c=mul(s.rot,0x6487e)
            spin=(div(v,c) if s.vx>=0 else -div(v,c)) if abs(s.vx)<v else div(s.vx,c)
            s.angle+=spin
        lim=0x200000;s.vx=max(-lim,min(lim,s.vx));s.vy=max(-lim,min(lim,s.vy))
        if not(s.vx or s.vy) and s.hit(s.x,s.y+0x10000): s.falling=False
        if not s.moving(): s.asleep=True
        return hits
def throw(solid,x,y,power,angle,bounce,ticks,log=(),wake=1):
    # angle: 0 = up, clockwise, 0x10000 = full turn; speed = dir * power * 24 (0x41e6b0 + 0x421f20)
    o=Obj(solid,x<<16,y<<16,mul(sin(angle),power)*24,-mul(cos(angle),power)*24,yb=trunc(bounce*65536,100))
    st=[];r=[]
    for k in range(ticks):
        h=o.step(1,k)
        st+=[(k+1,q) for q in h]
        if o.asleep and not r: r=[k+1]
        if k+1 in log: print(f'   tick {k+1:3}: x {o.x:#x} y {o.y:#x} vx {o.vx:#x} vy {o.vy:#x} angle {o.angle:#x}')
    print(f'   rest at tick {r[0] if r else None}, x {o.x/65536:.3f} y {o.y/65536:.3f}, {len(st)} hits, first {st[:6]}')
    return o
if __name__=='__main__':
    floor=lambda x,y:y>=600
    wall=lambda x,y:y>=600 or x>=300
    for n,l,p,b in(('floor',floor,0x8000,30),('floor',floor,0x8000,60),('floor',floor,0x10000,60),('wall',wall,0x8000,60),('floor',floor,0xccc,30)):
        print(n,f'(100,590) angle 0x2000 power {p:#x} bounce {b}%'); throw(l,100,590,p,0x2000,b,1200,(1,2,3,50,250))
