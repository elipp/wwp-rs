# Prototype of the worm's jumps (0x41a3f0 case 0x14, 0x419d90 case 0x16) and walk (0x418c80, 0x40a9f0) against land, on phys.py.
# `python3 -I worm.py` prints the references in crates/physics/tests/worm.rs. No other objects, slopes' looks or fall damage.
import os,sys
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from phys import *
ROWS=['.#######.']*4+['#########']*6+['.#######.']*3+['..#####..']*3   # mask 3 of masks.img, origin (4, 9)
WALK=[0x8000,0x10000,0x18000,0x20000,0x38000,0x54000,0x6c000,0x80000,0x84000,0x88000,0x8c000,0x90000,0x90000,0x90000,0x90000]
class Worm(Obj):
    def hit(s,x,y):
        x=(x>>16)-4;y=(y>>16)-9
        return any(c=='#' and s.solid(x+i,y+j) for j,r in enumerate(ROWS) for i,c in enumerate(r))
    landed=None
    def bounce(s,side):
        if side==1: s.vx=s.vy=0;return
        if side==3 or s.vy>-0x10000:
            if s.hit(s.x,s.y+0x10000): s.landed=s.vy;s.vx=s.vy=0;return
        Obj.bounce(s,side)
def impulse(kind,face):
    a={'forward':0x2aaa,'up':0x4000,'back':0x38e3,'flip':0x3d70}[kind];x,y=mul(0x48000,cos(a)),mul(0x48000,sin(a))
    if kind=='forward': return face*x,-y
    if kind=='flip': return trunc(face*x*-3,2),trunc(y*-4,3)
    return -face*x,-y
def climb(w,x,y,by,n):                       # vf54 -> result, x, y
    nx=x+by
    if not w.hit(nx,y):
        for _ in range(n):
            if w.hit(nx,y+0x10000): return 1,nx,y
            y+=0x10000
        return -1,nx,None
    for _ in range(n):
        y-=0x10000
        if not w.hit(nx,y): return 1,nx,y
    return 0,x,None
def walk(solid,x,y,face,ticks,log=()):
    w=Worm(solid,x<<16,y<<16,0,0);state=2;anim=False;base=phase=0;cycle=-1
    for k in range(1,ticks+1):
        was=anim
        if state!=3: base=w.x;cycle=-1;phase=0
        r,nx,ny=climb(w,w.x,w.y,WALK[(phase&0xffff)*15>>16]*face-w.x+base,8)
        if r==-1:
            r2,mx,my=climb(w,w.x,w.y,face<<16,8)
            if r2!=-1: r,nx,ny=1,mx,my if my is not None else w.y
        if r==-1: print(f'   tick {k}: walks off at x {nx/65536}, falls');return
        if r==0: state=2;anim=False;print(f'   tick {k}: blocked at x {w.x/65536}');return
        state=3;anim=True
        if not w.hit(nx,ny): w.x,w.y=nx,ny
        if was:
            phase+=0xf5c
            if phase>>16!=cycle: base=w.x;cycle=phase>>16
        if k in log: print(f'   tick {k}: x {w.x:#x} y {w.y:#x} phase {phase:#x}')
if __name__=='__main__':
    floor=lambda x,y:y>=600
    for kind in('forward','up','back','flip'):
        w=Worm(floor,500<<16,593<<16,*impulse(kind,1),xb=0x9999);v=(w.vx,w.vy);top=w.y
        for k in range(400):
            w.step(1,k);top=min(top,w.y)
            if w.landed is not None: break
        print(f'{kind:8} speed {v[0]:#x} {v[1]:#x} lands on tick {k+1} x {w.x:#x} y {w.y:#x} vy {w.landed:#x} top {top/65536:.2f}')
    print('walk on the flat');walk(floor,500,593,1,60,(1,2,3,10,18,19,20,40,60))
    print('8 px step at 520');walk(lambda x,y:y>=(592 if x>=520 else 600),500,593,1,60,(60,))
    print('9 px step at 520');walk(lambda x,y:y>=(591 if x>=520 else 600),500,593,1,60,(60,))
    print('8 px drop at 520');walk(lambda x,y:y>=(608 if x>=520 else 600),500,593,1,60,(60,))
    print('9 px drop at 520');walk(lambda x,y:y>=(609 if x>=520 else 600),500,593,1,60,(60,))
