# Runs w2.exe's own missile code in an emulator and writes reference cases for crates/physics/tests/reference.rs:
#   env -u UV_PROJECT -u UV_PROJECT_ENVIRONMENT uv run -q --no-project --with unicorn scripts/re/py/oracle.py FLIGHTS SEED > FILE
#   ... oracle.py bullets COUNT SEED > FILE  (for crates/physics/src/gun.rs)
#   ... oracle.py mines COUNT SEED > FILE    (for crates/physics/src/mine.rs)
#   ... oracle.py flames COUNT SEED > FILE   (for crates/physics/src/flame.rs)
#   ... oracle.py petrol COUNT SEED > FILE   (for crates/physics/src/flame.rs)
#   ... oracle.py ropes COUNT SEED > FILE    (for crates/physics/src/rope.rs)
#   ... oracle.py bungees COUNT SEED > FILE  (for crates/physics/src/rope.rs)
#   ... oracle.py gas COUNT SEED > FILE      (for crates/physics/src/gas.rs)
#   ... oracle.py animals COUNT SEED > FILE  (for crates/physics/src/animal.rs)
#   ... oracle.py crates COUNT SEED > FILE   (for crates/physics/src/supply.rs)
#   ... oracle.py seekers COUNT SEED > FILE  (for crates/physics/src/homing.rs)
# Real: weapons' table 0x461410, aim 0x41e6b0, launch 0x421f20, constructor 0x4133f0, step 0x408750 with masks, the missiles' parent
# (Task_Filter, 0x447ae0) with update 0x413d10, clusters 0x4139d0, destructor 0x414620, craters 0x492ff0.
# Faked: malloc, messages (0x438150; explosions are noted and dig), effects, sounds of the worm, the fuse's label, the game's struct.
import random, struct, sys
from unicorn import *
from unicorn.x86_const import *

EXE = '/work/assets/game/app/w2.exe'
HEAP, HEAP_SIZE, STACK, END = 0x10000000, 0x1000000, 0x20000000, 0x30000000
W, H = 640, 400
WEAPONS = {'bazooka': 1, 'mortar': 3, 'grenade': 6, 'cluster': 7, 'banana': 8, 'dynamite': 21, 'holy': 43}
GUNS = {'shotgun': 11, 'handgun': 12, 'uzi': 13, 'minigun': 14}
ANIMALS = {'sheep': 23, 'skunk': 48}
PETROL = {'petrol': 47}
SEEKERS = {'homing': 2, 'pigeon': 4}
GRAVITY = 0x3d70
s32 = lambda v: (v & 0xffffffff) - ((v & 0x80000000) << 1)

mu = Uc(UC_ARCH_X86, UC_MODE_32)
exe = open(EXE, 'rb').read()
pe = struct.unpack_from('<I', exe, 0x3c)[0]
count, opt = struct.unpack_from('<H', exe, pe + 6)[0], struct.unpack_from('<H', exe, pe + 20)[0]
mu.mem_map(0x400000, 0x900000)
for i in range(count):
    size, va, raw, at = struct.unpack_from('<IIII', exe, pe + 24 + opt + 40 * i + 8)
    mu.mem_write(0x400000 + va, exe[at:at + min(raw, size)])
mu.mem_map(0, 0x1000)  # fs:[0], the exception list
mu.mem_map(HEAP, HEAP_SIZE)
mu.mem_map(STACK, 0x10000)
mu.mem_map(END, 0x1000)

put = lambda at, *v: mu.mem_write(at, struct.pack('<%dI' % len(v), *(x & 0xffffffff for x in v)))
def get(at, n=1):
    v = [s32(x) for x in struct.unpack('<%dI' % n, mu.mem_read(at, 4 * n))]
    return v[0] if n == 1 else v

top = HEAP
def alloc(size):
    global top
    at, top = top, top + (size + 31 & ~15)
    assert top < HEAP + HEAP_SIZE
    mu.mem_write(at, bytes(top - at))
    return at

def call(f, this, *args):
    sp = STACK + 0xf000
    put(sp, END, *args)
    mu.reg_write(UC_X86_REG_ESP, sp)
    mu.reg_write(UC_X86_REG_ECX, this)
    mu.reg_write(UC_X86_REG_FPCW, 0x27f)  # the C runtime's: 53 bits
    try: mu.emu_start(f, END)
    except UcError as e:
        raise Exception('%s in %#x at %#x, called from %s' % (e, f, mu.reg_read(UC_X86_REG_EIP), [
            hex(v) for v in struct.unpack('<400I', mu.mem_read(mu.reg_read(UC_X86_REG_ESP), 1600)) if 0x401000 <= v < 0x813d1a][:8]))
    return s32(mu.reg_read(UC_X86_REG_EAX))

# --- stubs: f(this, args) -> eax; `n`: bytes of arguments it takes off the stack
def stub(at, n, f):
    def hook(uc, *_):
        sp = uc.reg_read(UC_X86_REG_ESP)
        back, *args = struct.unpack('<8I', uc.mem_read(sp, 32))
        uc.reg_write(UC_X86_REG_EAX, (f(uc.reg_read(UC_X86_REG_ECX), args) or 0) & 0xffffffff)
        uc.reg_write(UC_X86_REG_ESP, sp + 4 + n)
        uc.reg_write(UC_X86_REG_EIP, back)
    mu.hook_add(UC_HOOK_CODE, hook, begin=at, end=at)

blasts, launches = [], []
def message(_, a):
    if a[3] == 0x1d:
        kind, x, y, strength, size, most = get(a[5], 6)
        blasts.append((x, y, size, strength, most))
        # Goes on in the land's vf2, `ret 0xc`, in place of itself, `ret 0x18`.
        sp = mu.reg_read(UC_X86_REG_ESP)
        put(sp + 0xc, get(sp), size, x >> 16, y >> 16)
        mu.reg_write(UC_X86_REG_ESP, sp + 0xc)
        mu.reg_write(UC_X86_REG_ECX, scape)
        return 0x492ff0
stub(0x5e052e, 0, lambda _, a: alloc(a[0]))
stub(0x5e0539, 0, lambda *_: 0)               # free
def on_message(uc, *_):
    sp = uc.reg_read(UC_X86_REG_ESP)
    to = message(0, get(sp + 4, 6))
    if not to:
        uc.reg_write(UC_X86_REG_EAX, 1)
        uc.reg_write(UC_X86_REG_ESP, sp + 4 + 0x18)
        to = get(sp)
    uc.reg_write(UC_X86_REG_EIP, to)
mu.hook_add(UC_HOOK_CODE, on_message, begin=0x438150, end=0x438150)
stub(0x4922f0, 0x10, lambda *_: 0)            # the changed part of the picture
stub(0x491f90, 0x10, lambda *_: 0)
stub(0x43f540, 0x14, lambda *_: 0)            # a bubble
stub(0x413280, 0, lambda *_: 0)               # the fuse's label
stub(0x43f200, 0x14, lambda *_: 0)            # a sound
stub(0x43f0a0, 8, lambda *_: 0)               # a team's voice
stub(0x417430, 0, lambda *_: 0)               # the worm's voice
stub(0x420120, 8, lambda _, a: launches.append(get(a[1], 11)))

# How often rare paths ran.
hits = {}
def watch(at, name):
    def hook(*_): hits[name] = hits.get(name, 0) + 1
    mu.hook_add(UC_HOOK_CODE, hook, begin=at, end=at)
watch(0x407528, 'skips off water')
watch(0x40a3f0, 'bounces')
watch(0x412f2b, 'bursts by touch')
watch(0x4138b0, 'starts in something')
watch(0x4139d0, 'scatters')

def getpixel(image, x, y): return call(0x404110, image, x, y)

def table():
    # The scheme's bytes, converted (0x4c1640), as resource 195 has them: power 2.
    scheme = alloc(0x400)
    mu.mem_write(scheme, b'\1' * 0x400)  # the other weapons': only not 0
    mu.mem_write(scheme, bytes([10, 1, 1, 0, 50, 100, 0, 100]))
    mu.mem_write(scheme + 0x8, bytes([1, 1, 0, 0, 50, 100, 5, 0, 0xf4, 1, 0xac, 0xd]))
    mu.mem_write(scheme + 0x24, bytes([1, 1, 0, 0, 75, 100, 25, 0, 0xf9, 1, 0xbc, 0x11]))
    mu.mem_write(scheme + 0x14, bytes([10, 1, 1, 0, 15, 0, 0, 0, 5, 0, 20, 0, 40, 15, 50]))
    mu.mem_write(scheme + 0x30, bytes([10, 1, 1, 0, 50, 100, 10, 0, 0]))
    mu.mem_write(scheme + 0x3a, bytes([10, 3, 1, 0, 20, 0, 0, 0, 0, 0, 5, 0, 30, 0, 45, 20, 50]))
    mu.mem_write(scheme + 0x4c, bytes([10, 1, 0, 0, 75, 100, 50, 0, 0, 0, 5, 0, 45, 0, 25, 75, 100]))
    mu.mem_write(scheme + 0x72, bytes([10, 1, 1, 0, 25, 100, 5, 1, 0]))
    mu.mem_write(scheme + 0x7b, bytes([10, 1, 1, 0, 5, 50, 5, 6, 10]))
    mu.mem_write(scheme + 0x84, bytes([10, 1, 1, 0, 5, 100, 5, 10, 15]))
    mu.mem_write(scheme + 0x8d, bytes([10, 1, 0, 0, 5, 100, 20, 20, 25]))
    mu.mem_write(scheme + 0xbb, bytes([10, 1, 0, 5, 75, 100, 50, 5]))
    mu.mem_write(scheme + 0xc3, bytes([10, 1, 0, 5, 50, 100, 50, 4]))
    mu.mem_write(scheme + 0xcb, bytes([10, 1, 0, 3, 75, 100, 50, 20]))
    mu.mem_write(scheme + 0x175, bytes([10, 1, 0, 3, 30, 100, 0, 10, 5]))
    mu.mem_write(scheme + 0x137, bytes([40, 2, 1, 0, 15, 75, 0, 40, 80, 100]))
    mu.mem_write(scheme + 0x12e, bytes([0, 1, 0, 0, 100, 125, 75, 3, 0]))
    call(0x461410, 0, scheme)

scape = 0
def landscape():
    global scape, base
    scape = alloc(0xd00)
    call(0x492120, scape)  # circles
    base = top

def bitmap():
    image = alloc(0x2c)
    call(0x401660, image, W, H, 1)
    put(image, 0x8152cc)
    return image

row = lambda weapon: 0xa1dd08 + {**WEAPONS, **GUNS, **ANIMALS, **PETROL, **SEEKERS}[weapon] * 0x1d4

class Game:
    def __init__(self, rects, water, wind, seed):
        global top
        top = base
        self.g = g = alloc(0xa000)
        self.scheme = alloc(0x6000)
        mu.mem_write(self.scheme + 0x52a0, bytes([96]))  # friction, %
        self.cm = cm = alloc(0x400)
        put(g + 0x24, self.scheme)
        put(g + 0x210, 0xa1dd08)
        put(g + 0x598, cm)
        put(g + 0x5f0, water)
        put(g + 0x5f4, max(water + 160, -2046 + 0x300) + 40)
        put(g + 0x578c, 0, W << 16, -2046 << 16, H << 16)
        put(g + 0x57b0, W, H)
        put(g + 0x2210, seed)
        call(0x407c30, cm, g)
        put(cm + 0x2b0, water, GRAVITY, wind)
        # Mask 2, by the engine's constructor.
        image = alloc(0x2c)
        call(0x401660, image, 8, 8, 1)
        put(image, 0x8152cc)
        for i in range(35): call(0x404160, image, i % 7, i // 7, 1)
        mask = alloc(0x9c)
        call(0x4933c0, mask, 0, 0, 7, 5, 3, 2, image)
        put(g + 0x164 + 2 * 4, mask)
        # The land: its picture is written straight into the bitmap; bit 0 is the leftmost.
        image = bitmap()
        data, stride = get(image + 0x18, 2)
        rows = [0] * H
        for x0, y0, x1, y1 in rects:
            for y in range(y0, y1): rows[y] |= (1 << x1) - (1 << x0)
        mu.mem_write(data, b''.join(r.to_bytes(stride, 'little') for r in rows))
        for x, y in [(rects[0][0], rects[0][1]), (rects[0][0] - 1, 0), (0, 0)]:
            if x >= 0: assert (getpixel(image, x, y) != 0) == bool(rows[y] >> x & 1)
        mask = alloc(0x9c)
        put(mask, 0x8372c4, 0, 0, W, H, 0, 0, image)
        put(g + 0x164 + 1 * 4, mask)
        land = alloc(0x200)
        put(land, 0x815aec)
        put(land + 0x30, g, 1, 0, 1, 1, 0, 1)
        put(land + 0xe0, -1, -1)
        call(0x407df0, cm, land)
        # In the port the land has no slot of its own in the list of steps.
        put(cm + 0x28, 0)
        # No soil below the picture, which nobody looks at.
        put(scape + 4, g)
        put(scape + 0x8f4, bitmap())
        put(scape + 0x8fc, bitmap(), image)
        put(scape + 0xc0c, 0, 0, W, H)
        # Free numbers for missiles' z.
        put(g + 0x614, *range(256))
        put(g + 0xa14, 256)
        root = alloc(0x100)
        call(0x4384f0, root, 0)
        put(root + 0x30, g)
        # The missiles' parent, which passes on message 3.
        self.parent = alloc(0xa8)
        call(0x447d00, self.parent, root, 0x17, 0)
        call(0x447d90, self.parent, 3)

    def launch(self, weapon, at, speed, bounce, fuse, target=(0, 0)):
        what = alloc(44)
        put(what, 0, 0, *at, *speed, *target, 0, bounce, fuse)
        m = alloc(0x3f4)
        call(0x4133f0, m, self.parent, row(weapon) + 0x38, what)
        return m

    def step(self): call(0x408750, self.cm)
    def update(self): call(0x447c50, self.parent, 0, 3, 0, 0)
    def after(self):
        call(0x4383e0, self.parent)
        call(0x4082a0, self.cm)
        put(self.g + 0x5d8, get(self.g + 0x5d8) + 1)
        put(self.g + 0x9480, 0)
    def missiles(self):
        count, at = get(self.parent + 0x14, 2)
        return [m for m in (get(at + 4 * i) for i in range(count)) if m]
    def state(self): return [v for m in self.missiles() for v in get(m + 0x84, 2) + get(m + 0x90, 2) + [get(m + 0x8c)]]
    def seed(self): return get(self.g + 0x2210) & 0xffffffff

def direction(angle): return call(0x483ea0, 0, angle), -call(0x483ef0, 0, angle)
def cdecl_free_mul(a, b): return call(0x483e40, 0, a, b)

def shots(rng):
    game = Game([(0, H - 1, W, H)], 10000, 0, 0)
    worm = alloc(0x400)
    for weapon in WEAPONS:
        for facing in (-1, 1):
            laid = weapon == 'dynamite'
            for aim in [0x8000] if laid else range(0, 0xfc01 if weapon == 'mortar' else 0x10001, 0x200):
                ticks, fuse, bounce = rng.randint(1, 74), rng.randint(1, 5), rng.randint(0, 1)
                put(worm + 0x30, game.g)
                put(worm + 0x84, 0, 0)
                put(worm + 0x17c, WEAPONS[weapon])
                put(worm + 0x1b8, facing)
                if laid: ticks = 1
                put(worm + 0x25c, 0xccc if laid else ticks * 0x369, aim)
                put(worm + 0x2a4, 1, 2)
                put(worm + 0x2d0, fuse - 1, bounce)
                # Launch data has it in ms, %.
                put(worm + 0x2f4, 0, 0)
                put(worm + 0x358, row(weapon))
                out = alloc(16)
                call(0x41e6b0, worm, out, out + 4, out + 8, out + 12, 0)
                launches.clear()
                call(0x421f20, worm, *get(out, 4))
                (w,) = launches
                # High above the land.
                m = game.launch(weapon, [W // 2 << 16, 0], w[4:6], w[9], w[10])
                assert m in game.missiles()
                print('shot', weapon, aim, facing, ticks, fuse, bounce * 30 + 30, *w[2:6],
                      get(m + 0x388), get(m + 0x70), get(m + 0x74), get(m + 0x5c), get(m + 0x38))

def terrain(rng):
    rects = [(0, 330 + rng.randint(0, 40), W, H)]
    # Slopes of single columns.
    for _ in range(3):
        x, y = rng.randint(0, W), rng.randint(200, 360)
        for _ in range(rng.randint(20, 90)):
            if x < W: rects.append((x, max(min(y, H - 1), 0), x + 1, H))
            x, y = x + 1, y + rng.choice((-2, -1, -1, 0, 0, 1, 1, 2))
    for _ in range(rng.randint(3, 14)):
        x, y = rng.randint(0, W - 2), rng.randint(20, H - 2)
        rects.append((x, y, min(x + rng.randint(1, 80), W), min(y + rng.randint(1, 40), H)))
    return rects

def flight(rng, rects, weapons=WEAPONS):
    weapon = rng.choice(list(weapons))
    x = rng.randint(-20 << 16, W + 20 << 16)
    y = rng.randint(-100 << 16, 300 << 16)
    angle = rng.randint(0, 0xffff)
    power = rng.choice((0, 0x10000, rng.randint(0, 0x10000), rng.randint(0, 0x10000), rng.randint(0, 0x4000)))
    fuse, bounce = rng.randint(1, 5) * 1000, rng.choice((30, 60))
    wind = rng.choice((0, rng.randint(-10, 10) * 65536 // 35, rng.randint(-0x8000, 0x8000)))
    water = rng.choice((10000, 10000, rng.randint(150, H)))
    seed = rng.getrandbits(32)
    game = Game(rects, water, wind, seed)
    burst = False
    speed = [cdecl_free_mul(d, power) * 24 for d in direction(angle)]
    target = (0, 0)
    if weapons is SEEKERS:
        put(game.g + 0x20, scape)                 # the land, as the pigeon looks at it
        put(scape, 0x83726c)
        target = rng.randint(0, W << 16), rng.randint(-100 << 16, H - 24 << 16)
        print('target', *target)
    print('flight', weapon, x, y, angle, power, fuse, bounce, wind, water, seed)
    for tick in range(1, 3000):
        blasts.clear()
        if tick == 1: game.launch(weapon, [x, y], speed, bounce, fuse, target)
        else: game.step()
        game.update()
        game.after()
        for b in blasts: print('burst', tick, *b)
        burst |= bool(blasts)
        left = game.missiles()
        if not left:
            print('end', tick, game.seed())
            return weapon, 'burst' if burst else 'sunk'
        if tick % 10 == 1 or blasts: print('at', tick, game.seed(), *game.state())
    raise Exception('it never ends')

# What bullets do to bodies: message 0x4c, which the base class takes as an impulse.
impacts = {}
def on_impact(uc, *_):
    sp = uc.reg_read(UC_X86_REG_ESP)
    _, _, what, _, data = get(sp, 5)
    if what == 0x4c: impacts[uc.reg_read(UC_X86_REG_ECX)] = get(data, 6)
mu.hook_add(UC_HOOK_CODE, on_impact, begin=0x40bba0, end=0x40bba0)
stub(0x43fea0, 0x10, lambda *_: 0)            # a puff

def bullet(rng, rects):
    # One shot of 0x41e6b0 and 0x41f410, at tick 0; bodies of the base class, the first one fires.
    weapon = rng.choice(list(GUNS))
    seed, aim, facing = rng.getrandbits(32), rng.randint(0, 0x80) * 0x200, rng.choice((-1, 1))
    round = rng.randint(1, get(row(weapon) + 0x38))
    x, y = rng.randint(20 << 16, W - 20 << 16), rng.randint(20 << 16, H - 60 << 16)
    bodies = [(x, y, 3)]
    angle = (aim if facing > 0 else 0x20000 - aim) // 2
    dx, dy = call(0x483ea0, 0, angle), call(0x483ef0, 0, angle)
    for _ in range(rng.randint(0, 4)):
        # Mostly about its way.
        far = rng.randint(0, 200)
        bodies.append((x + dx * far + rng.randint(-24 << 16, 24 << 16), y + dy * far + rng.randint(-24 << 16, 24 << 16),
                       rng.choice((2, 2, 3, 4, 8))))
    game = Game(rects, 10000, 0, seed)
    put(game.g + 0x600, 1)
    put(game.g + 0x20, scape)
    put(scape, 0x83726c)
    tasks = []
    for bx, by, layer in bodies:
        task = alloc(0x400)
        call(0x40b930, task, game.parent, layer, 2)
        put(task + 0x84, bx, by)
        tasks.append(task)
    worm = tasks[0]
    put(worm + 0x17c, GUNS[weapon])
    put(worm + 0x1b8, facing)
    put(worm + 0x260, aim)
    put(worm + 0x2a4, round, get(row(weapon) + 0x38))
    put(worm + 0x358, row(weapon))
    out, what = alloc(16), alloc(44)
    blasts.clear()
    impacts.clear()
    call(0x41e6b0, worm, out, out + 4, out + 8, out + 12, 0)
    put(what, 0, 0, *get(out, 4))
    call(0x41f410, worm, row(weapon) + 0x38, what)
    print('bullet', weapon, seed, aim, facing, round, *(v for b in bodies for v in b))
    print('stops', *(blasts[0][:3] if blasts else ()))
    print('after', game.seed(), *(v for t in tasks for v in get(t + 0x90, 2) + [impacts[t][5] if t in impacts else -1]))
    return weapon, 'body' if set(impacts) - {worm} else 'land' if blasts else 'nothing', 'itself' if worm in impacts else ''

def bullets(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    print('# By scripts/re/py/oracle.py bullets', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 25 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = bullet(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, file=sys.stderr)

def seekers(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    stub(0x43f150, 0x14, lambda *_: 0)
    stub(0x43f1c0, 4, lambda *_: 0)
    watch(0x411bc0, 'seeks')
    watch(0x411cfe, 'x too fast')
    watch(0x411ce3, 'y too fast')
    watch(0x411f17, 'land ahead')
    watch(0x411f28, 'turns on')
    watch(0x411f6b, 'turns back')
    watch(0x411e1f, 'land above')
    watch(0x411e28, 'land below')
    print('# By scripts/re/py/oracle.py seekers', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 10 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = flight(rng, rects, SEEKERS)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)

# Crates: real place search 0x432e60, constructor 0x40d3f0, update 0x40ceb0, steps; the burst 0x40c440 only ends it. Bodies of the base
# class beside them: they are in the way of the search and of the fall, none moves.
def crate(rng, rects):
    water, wind, seed = rng.choice((H, H, rng.randint(150, H))), rng.randint(-0x4000, 0x4000), rng.getrandbits(32)
    game = Game(rects, water, wind, seed)
    g = game.g
    put(g + 0x20, scape)
    put(scape, 0x83726c)
    # The picture, 8 bpp, is what the search looks at: also holes that show soil.
    solid = bytearray(W * H)
    for x0, y0, x1, y1 in rects:
        for y in range(y0, y1): solid[y * W + x0:y * W + x1] = bytes([1]) * (x1 - x0)
    dug = []
    for _ in range(rng.choice((0, 0, 1, 3))):
        x, y = rng.randint(0, W - 100), rng.randint(150, H - 70)
        dug.append((x, y, rng.randint(5, 100), rng.randint(5, 70)))
        for py in range(y, y + dug[-1][3]):
            for px in range(x, x + dug[-1][2]):
                if solid[py * W + px]: solid[py * W + px] = 2
    picture, mask = alloc(0x2c), get(scape + 0x900)
    call(0x401660, picture, W, H, 8)
    put(picture, 0x81532c)
    data, stride = get(picture + 0x18, 2)
    for y in range(H): mu.mem_write(data + stride * y, bytes(solid[y * W:y * W + W]))
    put(scape + 0x8fc, picture)
    data, stride = get(mask + 0x18, 2)
    for y in range(H):
        line = solid[y * W:y * W + W]
        mu.mem_write(data + stride * y, sum(1 << x for x in range(W) if line[x] == 1).to_bytes(stride, 'little'))
    top_border = rng.random() < 0.2
    put(g + 0x576c, int(top_border))
    put(g + 0x600, 1)  # damage
    for n, w, h, ox, oy in ((3, 9, 16, 4, 9), (5, 24, 29, 12, 19)):
        image = alloc(0x2c)
        call(0x401660, image, 24, 32, 1)
        put(image, 0x8152cc)
        for y in range(h):
            for x in range(w): call(0x404160, image, x, y, 1)
        mask = alloc(0x9c)
        call(0x4933c0, mask, 0, 0, w, h, ox, oy, image)
        put(g + 0x164 + n * 4, mask)
    print('crate', int(top_border), water, wind, seed)
    for d in dug: print('dug', *d)
    for _ in range(rng.choice((0, 2, 5, 12))):
        layer, shape = rng.choice(((2, 3), (3, 3), (8, 2), (9, 5), (11, 2), (15, 5)))
        at = [rng.randint(-10 << 16, W + 10 << 16), rng.randint(-30 << 16, H << 16)]
        body = alloc(0x400)
        call(0x40b930, body, game.parent, layer, shape)
        put(body + 0x84, *at)
        put(body + 0x40, 1)
        put(body + 0x48, 1)
        print('body', layer, shape, *at)
    to = alloc(8)
    found = call(0x432e60, g, to, to + 4, 0, 1) & 0xff
    print('place', found, *(get(to, 2) if found else (0, 0)), game.seed())
    if not found: return 'no place'
    if rng.random() < 0.3: put(to, rng.randint(20 << 16, W - 20 << 16), rng.randint(-200 << 16, 200 << 16))
    at = get(to, 2)
    what = alloc(0x164)
    put(what + 4, *at)
    put(what + 0x14, 1)
    put(what + 0x1c, 7, 3)
    c = alloc(0x284)
    call(0x40d3f0, c, game.parent, what, 2 if at[1] < -0x63ffff else 1)
    print('falls', *at)
    bursts.clear()
    data = alloc(32)
    rests = 0
    for tick in range(1, 1500):
        blasts.clear()
        game.step()
        rests = rests + 1 if get(c + 0x90, 2) == [0, 0] and get(c + 0xf8) == 0x68 else 0
        if rests > 40: break
        if rng.random() < 0.004:
            size, by = rng.choice((25, 50, 75)), [get(c + 0x84 + 4 * k) + rng.randint(-120, 120) * 65536 for k in range(2)]
            call(0x492ff0, scape, size, by[0] >> 16, by[1] >> 16)
            put(data, 1, *by, 100, size, 0, 0)
            call(0x40ceb0, c, 0, 0x1d, 28, data)
            print('blast', tick, size, *by)
        game.update()
        game.after()
        if bursts or not in_parent(game, c):
            print('end', tick, int(bool(bursts)))
            return 'burst' if bursts else 'sunk'
        if tick % 10 == 0:
            print('at', tick, *get(c + 0x84, 2), *get(c + 0x90, 2), get(c + 0xf8), get(c + 0x108))
    return 'lies'

bursts = []
in_parent = lambda game, body: body in game.missiles()

def crates(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    for at, n in ((0x40be20, 0), (0x40bd40, 4), (0x43f8c0, 12), (0x43f7d0, 48)): stub(at, n, lambda *_: 0)
    stub(0x40c440, 0, lambda this, _: bursts.append(this))
    watch(0x40c6d0, 'chute')
    print('# By scripts/re/py/oracle.py crates', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 10 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = crate(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)

def main():
    flights, seed = int(sys.argv[1]), int(sys.argv[2])
    rng = random.Random(seed)
    table()
    landscape()
    print('# By scripts/re/py/oracle.py', *sys.argv[1:], 'from w2.exe\'s own code.')
    print('size', W, H)
    shots(rng)
    seen = {}
    for n in range(flights):
        if n % 25 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = flight(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)
# The rope: a Task_Worm made by the base class's constructor, with the worm's table and mask. Real: shot 0x41d850, 0x41d8e0, chain
# 0x40adc0, 0x40afc0, input 0x416da0, step 0x4083a0 with the swing 0x4077f0, hits 0x417ad0. Faked: the change of state 0x417bd0.
ROPE = 0xa1dd08 + 0x25 * 0x1d4
states = []
def rope_state(this, a):
    states.append(a[0])
    put(this + 0xf8, a[0])
    if a[0] == 0x18: put(this + 0x78, 0xfc28 if mu.mem_read(ROPE + 0x36, 1)[0] else 0xfeb8, 0x9999, 0x3ae1)
    if a[0] == 0x19: put(this + 0x78, 0xfeb8, 0x9999, 0x75c2)
stub_rope = lambda: (stub(0x417bd0, 4, rope_state), stub(0x43f150, 0x14, lambda *_: 0),
    stub(0x426910, 0xc, lambda *_: 0), stub(0x4268c0, 0xc, lambda *_: 0), stub(0x414d80, 0, lambda *_: 0), stub(0x43f1c0, 4, lambda *_: 0),
    watch(0x407bbd, 'straightens'), watch(0x407bdc, 'bends'), watch(0x407c0a, 'hits'), watch(0x417ba7, 'pushed off'),
    watch(0x408570, 'held back'), watch(0x40b243, 'reels'))

def rope(rng, rects):
    seed = 0
    shots, length, lowest = rng.choice(((1, 90, 1), (1, 90, 1), (3, 100, 1), (3, 200, 0)))
    mu.mem_write(ROPE + 0x34, bytes([shots, length, lowest]))
    game = Game(rects, 10000, 0, seed)
    put(game.g + 0x20, scape)
    put(scape, 0x83726c)
    image = alloc(0x2c)
    call(0x401660, image, 16, 16, 1)
    put(image, 0x8152cc)
    for i in range(9 * 16): call(0x404160, image, i % 9, i // 9, 1)
    mask = alloc(0x9c)
    call(0x4933c0, mask, 0, 0, 9, 16, 4, 9, image)
    put(game.g + 0x164 + 3 * 4, mask)
    worm = alloc(0x400)
    call(0x40b930, worm, game.parent, 5, 3)
    put(worm, 0x815e8c)
    x, y = rng.randint(20 << 16, W - 20 << 16), rng.randint(80 << 16, H - 40 << 16)
    vx, vy = rng.randint(-0x80000, 0x80000), rng.randint(-0x80000, 0x40000)
    angle = rng.randint(0x4000, 0xc000)
    put(worm + 0x38, 0x1083c6, 3, 1)
    put(worm + 0x84, x, y)
    put(worm + 0x90, vx, vy)
    put(worm + 0xf8, 0x10)
    put(worm + 0x17c, 0x25)
    put(worm + 0x358, ROPE)
    states.clear()
    call(0x41d850, worm, angle)
    lines, ticks, held = [], 0, 0
    print('rope', x, y, vx, vy, angle, shots, length, lowest, end='')
    keys = []
    for tick in range(1, 400):
        if get(worm + 0xf8) == 0x18:
            game.step()
            if rng.random() < 0.08: held = rng.choice((0, 1, 2, 1, 2, 4, 8, 5, 6, 9, 10))
        put(worm + 0x1e4, held >> 2 & 1, held >> 3 & 1, held & 1, held >> 1 & 1)
        call(0x41d8e0, worm)
        if get(worm + 0xf8) == 0x18: call(0x416da0, worm)
        elif not get(worm + 0x26c): break
        put(game.g + 0x5d8, tick)
        keys.append('%x' % held)
        if tick % 10 == 0 or states:
            n, at = get(worm + 0xd8), get(worm + 0xf4)
            joints = get(at, 2 * n) if n else []
            joints = [v for i in range(0, 2 * n, 2) if joints[i] or joints[i + 1] for v in (i // 2, joints[i], joints[i + 1])]
            lines.append(('at', tick, *get(worm + 0x84, 5), get(worm + 0xd0), n, *joints))
            states.clear()
    print('', ''.join(keys) or '-')
    for l in lines: print(*l)
    print('end', len(keys))
    return 'held' if len(keys) == 399 else 'missed'

# The bungee: real 0x422fa0, 0x422b60, 0x41de30, and what the rope has; the worm is put somewhere, as if it just walked off there.
def roped_worm(x, y, weapon, water):
    game = Game([*RECTS], water, 0, 0)
    put(game.g + 0x20, scape)
    put(scape, 0x83726c)
    image = alloc(0x2c)
    call(0x401660, image, 16, 16, 1)
    put(image, 0x8152cc)
    for i in range(9 * 16): call(0x404160, image, i % 9, i // 9, 1)
    mask = alloc(0x9c)
    call(0x4933c0, mask, 0, 0, 9, 16, 4, 9, image)
    put(game.g + 0x164 + 3 * 4, mask)
    worm = alloc(0x400)
    call(0x40b930, worm, game.parent, 2, 3)
    put(worm, 0x815e8c)
    put(worm + 0x38, 0x1083c6, 3, 1)
    put(worm + 0x84, x, y)
    put(worm + 0x54, 0xca00)  # in water, of one made at (100, 100) px
    put(worm + 0xb0, 0)       # no skipping off it
    put(worm + 0xf8, 2)
    put(worm + 0x104, 1, 0)
    put(worm + 0x17c, weapon)
    put(worm + 0x1b8, 1)
    put(worm + 0x354, alloc(0x40))
    put(worm + 0x358, 0xa1dd08 + weapon * 0x1d4)
    return game, worm

def bungee(rng):
    # Where a worm can walk to: free.
    while True:
        x, y = rng.randint(10 << 16, W - 10 << 16), rng.randint(-60 << 16, 250 << 16)
        if not any(a < (x >> 16) + 5 and c > (x >> 16) - 4 and b < (y >> 16) + 7 and d > (y >> 16) - 9 for a, b, c, d in RECTS): break
    water, rate = rng.choice((10000, 10000, rng.randint(150, H))), rng.choice((0, 0, rng.randint(-0x40000, 0x40000)))
    game, worm = roped_worm(x, y, 0x26, water)
    # As the constructor has it, 0x4191a0.
    way = speed = 0
    while speed + GRAVITY < 0x80000: way, speed = way + speed, speed + GRAVITY
    put(worm + 0x1b0, way >> 16)
    put(worm + 0x1f8, rate)
    states.clear()
    call(0x422fa0, worm)
    print('bungee', x, y, water, rate, end='')
    keys, lines, held = [], [], 0
    jumps = get(worm + 0xf8) == 0x19
    for tick in range(1, 400 if jumps else 1):
        game.step()
        if rng.random() < 0.08: held = rng.choice((0, 1, 2, 1, 2, 4, 8, 5, 6, 9, 10))
        put(worm + 0x1e4, held >> 2 & 1, held >> 3 & 1, held & 1, held >> 1 & 1)
        call(0x416da0, worm)
        call(0x41de30, worm)
        put(game.g + 0x5d8, tick)
        keys.append('%x' % held)
        if tick % 10 == 0 or tick == 1:
            n, at = get(worm + 0xd8), get(worm + 0xf4)
            joints = get(at, 2 * n)
            joints = [v for i in range(0, 2 * n, 2) if joints[i] or joints[i + 1] for v in (i // 2, joints[i], joints[i + 1])]
            lines.append(('at', tick, *get(worm + 0x84, 5), get(worm + 0x1f8), get(worm + 0xd0), n, *joints))
        # It drowns.
        if get(worm + 0x88) >> 16 > water: break
    print('', ''.join(keys) or '-')
    for l in lines: print(*l)
    print('end', len(keys), *get(worm + 0x84, 2))
    return 'jumps' if jumps else 'state %s' % states[-1:] if states else 'falls'

def bungees(count, seed):
    global RECTS
    rng = random.Random(seed)
    table()
    landscape()
    stub_rope()
    stub(0x421f20, 0x10, lambda *_: 0)
    stub(0x41e6b0, 0x14, lambda *_: 0)
    watch(0x41dee8, 'no room')
    print('# By scripts/re/py/oracle.py bungees', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 25 == 0:
            RECTS = terrain(rng)
            print('land', *(v for r in RECTS for v in r))
        end = bungee(rng)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)

def ropes(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    stub_rope()
    print('# By scripts/re/py/oracle.py ropes', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 25 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = rope(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)

# Mines: constructor 0x410e50, update 0x4106b0, what wakes them 0x4104d0, duds 0x4356f0. Worms are bodies of the base class in layers
# that do not touch it; they come near by jumps. Blasts from elsewhere by message 0x1d.
def mine(rng, rects):
    laid, duds, seed = rng.random() < 0.4, rng.random() < 0.8, rng.getrandbits(32)
    x, y = rng.randint(10 << 16, W - 10 << 16), rng.randint(0, 300 << 16)
    vx, vy = (rng.randint(-0x80000, 0x80000), rng.randint(-0x80000, 0x80000)) if laid else (0, 0)
    fuse = 3000 if laid else rng.choice((0, 1000, 2000, 3000))
    water = rng.choice((10000, 10000, rng.randint(150, H)))
    game = Game(rects, water, 0, seed)
    put(game.g + 0x600, 1)
    mu.mem_write(game.scheme + 0x544d, bytes([duds]))
    call(0x4356a0, game.g + 0x121c, 0, 5)
    call(0x4356a0, game.g + 0x121c, 1, 1)
    # Mostly more duds than one in six.
    more, drawn = rng.choice((0, 5, 40)), rng.randint(0, 5)
    call(0x4356a0, game.g + 0x121c, 1, more)
    for i in range(drawn): call(0x4356f0, game.g + 0x121c, 0, HEAP + HEAP_SIZE - 16)
    worms = []
    for layer in (3, 4, 5):
        worm = alloc(0x400)
        call(0x40b930, worm, game.parent, layer, 2)
        put(worm + 0x84, -5000 << 16, 0)
        put(worm + 0x48, 1)
        worms.append(worm)
    what = alloc(44)
    put(what, 0, 0, x, y, vx, vy)
    if laid: kind = 0xa1dd08 + 22 * 0x1d4 + 0x38
    else:
        kind = alloc(36)
        put(kind, 0x30, 0, 0x3c, fuse, 0, 100, 50)
    m = alloc(0x198)
    call(0x410e50, m, game.parent, kind, what, int(not laid), int(laid))
    print('mine', int(laid), int(duds), more, drawn, x, y, vx, vy, fuse, water, seed)
    data, end = alloc(32), 'waits'
    for tick in range(1, 1200):
        if rng.random() < 0.02:
            n, far = rng.randint(0, 2), rng.choice((0, 0, 30, 30, 60, 120, 5000))
            to = [get(m + 0x84 + 4 * k) + rng.randint(-far, far) * 65536 + rng.randint(-0x8000, 0x8000) for k in range(2)]
            put(worms[n] + 0x84, *to)
            print('worm', tick, n, *to)
        blasts.clear()
        game.step()
        if rng.random() < 0.01:
            size, to = rng.choice((25, 50, 75)), [get(m + 0x84 + 4 * k) + rng.randint(-60, 60) * 65536 for k in range(2)]
            call(0x492ff0, scape, size, to[0] >> 16, to[1] >> 16)
            put(data, 1, *to, 100, size, 0, 0)
            call(0x4106b0, m, 0, 0x1d, 28, data)
            print('blast', tick, size, *to)
        game.update()
        game.after()
        gone = m not in game.missiles()
        if gone:
            print('end', tick, game.seed(), *(blasts[0] if blasts else ()))
            end = 'burst' if blasts else 'sunk'
            break
        if tick % 20 == 0:
            print('at', tick, game.seed(), *get(m + 0x84, 2), *get(m + 0x90, 2), get(m + 0x8c), get(m + 0x11c), get(m + 0x118), get(m + 0x128), get(m + 0x138))
    return ('laid' if laid else 'of the map'), end, 'dud' if end == 'waits' and get(m + 0x138) else ''

def mines(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    stub(0x406bb0, 0xc, lambda *_: 0)             # its number's picture
    stub(0x43f750, 4, lambda *_: 0)               # a puff
    watch(0x410812, 'duds')
    print('# By scripts/re/py/oracle.py mines', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 25 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = mine(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)
    print('under water:', [hex(call(0x458dc0, 0, v)) for v in (0x2d, 0x34, 0x59)], file=sys.stderr)

# Drums 0x40df30, 0x40e4e0 and flames 0x448400, 0x4488e0, 0x4485f0, 0x448710, 0x448300, burning 0x493170 with its shapes 0x4916f0. Explosions
# reach both parents, by a bit of code of ours in place of 0x438150. Other bodies are of the base class: only pushed.
# `petrol`: one is thrown among other bodies, instead of the drums; message 0x19 as between turns.
def flames(count, seed, petrol=False):
    global base
    from dec import R, direc, img
    rng = random.Random(seed)
    table()
    landscape()
    put(scape, 0x83726c)
    _, width, height, _, pixels, stride, *_ = img(direc(open(R + 'data/Gfx/Gfx.dir', 'rb').read())['masks.img'][0])
    masks = alloc(0x2c)
    call(0x401660, masks, width, height, 1)
    put(masks, 0x8152cc)
    for y in range(height):
        for x in range(width):
            if pixels[y * stride + x]: call(0x404160, masks, x, y, 1)
    drum_mask = alloc(0x9c)
    call(0x4933c0, drum_mask, 0x1e5, 7, 0x1f9, 0x26, 0x1ef, 0x16, masks)
    call(0x4916f0, scape, masks)
    # [to] = drums' parent, [to + 4] = flames', [to + 8..] = size, x, y, data
    to, code = alloc(32), alloc(128)
    ask = lambda parent: b'\xff\x35' + struct.pack('<I', to + 20) + b'\x68\x08\4\0\0\x6a\x1d\x6a\0' \
        + b'\x8b\x0d' + struct.pack('<I', parent) + b'\xb8\x50\x7c\x44\0\xff\xd0'
    mu.mem_write(code, b''.join(b'\xff\x35' + struct.pack('<I', to + 4 * k) for k in (4, 3, 2))
        + b'\xb9' + struct.pack('<I', scape) + b'\xb8\xf0\x2f\x49\0\xff\xd0' + ask(to) + ask(to + 4) + b'\xc2\x18\0')
    base = top
    global message
    def message(_, a):
        if a[3] == 0x1d:
            kind, x, y, strength, size = get(a[5], 5)
            put(to + 8, size, x >> 16, y >> 16, a[5])
            return code
    stub(0x43f750, 4, lambda *_: 0)               # a puff
    stub(0x43f8c0, 0xc, lambda *_: 0)             # the camera
    stub(0x40a0d0, 0x10, lambda *_: 0)            # a body's sound
    watch(0x40e280, 'drums')
    watch(0x448400, 'flames')
    watch(0x44802c, 'flames over 200')
    watch(0x4487c0, 'burns a body')
    watch(0x4482a8, 'holes')
    watch(0x44867a, 'turns round')
    watch(0x448adb, 'doused')
    watch(0x448366, 'fanned')
    print('# By scripts/re/py/oracle.py', sys.argv[1], count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 5 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        water, wind, start = rng.choice((10000, rng.randint(150, H))), rng.randint(-0x6000, 0x6000), rng.getrandbits(32)
        game = Game(rects, water, wind, start)
        put(game.g + 0x20, scape)
        put(game.g + 0x600, 1)
        put(game.g + 0x164 + 9 * 4, drum_mask)
        fires = alloc(0xa8)
        call(0x447d00, fires, get(game.parent + 4), 0x15, 0)
        for parent in (game.parent, fires): call(0x447d90, parent, 0x1d)
        call(0x447d90, fires, 3)
        call(0x447d90, fires, 0x19)
        put(to, game.parent, fires)
        middle = rng.randint(60, W - 60)
        place = lambda: [max(20, min(W - 20, middle + rng.randint(-150, 150))) * 65536, rng.randint(20, 250) * 65536]
        drums, others = [place() for _ in range(rng.randint(1, 5))], [place() for _ in range(rng.randint(0, 4))]
        if petrol:
            drums, others = [], [place() for _ in range(rng.randint(0, 6))]
            thrown, angle, power = place(), rng.randint(0, 0xffff), rng.randint(0, 0xc000)
            print('petrol', water, wind, start, *thrown, angle, power, *(v for at in others for v in at))
        else: print('case', water, wind, start, len(drums), *(v for at in drums + others for v in at))
        bodies, made = [], []
        for at in drums:
            drum = alloc(0x114)
            call(0x40df30, drum, game.parent, *at, 1)
            bodies.append(drum)
        for at in others:
            body = alloc(0x400)
            call(0x40b930, body, game.parent, 3, 2)
            put(body + 0x84, *at)
            put(body + 0x38, 2, 2, 1)                 # collides, mask, active
            put(body + 0x6c, 0x9999, 0x9999)
            bodies.append(body)
        data, first = alloc(32), rng.randint(5, 60)
        if petrol: first = 0
        for tick in range(1, 700):
            game.step()
            if petrol and tick == 1:
                bodies.append(game.launch('petrol', thrown, [cdecl_free_mul(d, power) * 24 for d in direction(angle)], 30, 3000))
            if tick == first or rng.random() < (0.002 if petrol else 0.005):
                size, at = rng.choice((25, 50)), [get(bodies[0] + 0x84 + 4 * k) + rng.randint(-20, 20) * 65536 for k in range(2)]
                if tick != first: at = place()
                call(0x492ff0, scape, size, at[0] >> 16, at[1] >> 16)
                put(data, 1, *at, 100, size, 0, 0)
                for parent in (game.parent, fires): call(0x447c50, parent, 0, 0x1d, 28, data)
                print('blast', tick, size, *at)
            game.update()
            call(0x447c50, fires, 0, 3, 0, 0)
            call(0x4383e0, fires)
            game.after()
            if petrol and rng.random() < 0.01:
                call(0x447c50, fires, 0, 0x19, 0, 0)
                print('dwindle', tick)
            if tick % 20 == 0:
                number, at = get(fires + 0x14, 2)
                hash = 0
                for f in (get(at + 4 * i) for i in range(number)):
                    for k in (0x48, 0x4c, 0x50, 0x54, 0x3c, 0x40, 0x5c, 0x60, 0x68, 0x6c, 0xa4): hash = (hash * 31 + get(f + k)) & 0xffffffff
                seen['most'] = max(seen.get('most', 0), number)
                image = get(scape + 0x900)
                bits, stride = get(image + 0x18, 2)
                solid = int.from_bytes(mu.mem_read(bits, stride * H), 'little').bit_count()
                left = game.missiles()
                print('at', tick, game.seed(), solid, number, hash, *(v for n, b in enumerate(bodies) if b in left
                    for v in get(b + 0x84, 2) + get(b + 0x90, 2) + ([get(b + 0x104)] if n < len(drums) else [0])))
    print(seen, hits, file=sys.stderr)

# A bomber's end 0x41d2c0 with its gas 0x44c8b0, 0x44cc30, 0x44cb70, among bodies of the base class that don't move. All touches are noted:
# that a worm takes only one a turn is its own doing.
def gas(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    stub(0x414e40, 0xc, lambda *_: 0)             # its health
    stub(0x414bc0, 4, lambda *_: 0)               # a comment
    stub(0x417bd0, 4, lambda *_: 0)               # its state
    stub(0x43fd30, 0x1c, lambda _, a: print('blast', a[3], a[4]))
    nothing = alloc(16)
    stub(nothing, 0, lambda *_: 0)
    stub(nothing + 1, 4, lambda *_: 0)            # the worm's destructor
    print('# By scripts/re/py/oracle.py gas', count, seed, 'from w2.exe\'s own code.')
    now, touched = [0], []
    global base
    base = top
    hooked = False
    for _ in range(count):
        start, wind = rng.getrandbits(32), rng.randint(-0x6000, 0x6000)
        game = Game([(0, H - 1, W, H)], 10000, wind, start)
        put(game.g + 0x5d8, rng.randint(0, 5000))
        at = [rng.randint(100 << 16, 500 << 16) for _ in range(2)]
        stub_this = lambda *_: game.parent
        mu.mem_write(0x433820, b'\xa1' + struct.pack('<I', nothing + 8) + b'\xc2\x08\0')
        put(nothing + 8, game.parent)
        bodies = []
        for _ in range(6):
            body = alloc(0x400)
            call(0x40b930, body, game.parent, rng.choice((2, 3, 4, 5, 8, 13)), 2)
            put(body + 0x84, *(v + rng.randint(-40 << 16, 40 << 16) for v in at))
            bodies.append(body)
        if not hooked:
            hooked = True
            def touch(uc, *_):
                back, _, what, _, data = get(uc.reg_read(UC_X86_REG_ESP), 5)
                if what == 0x52: touched.append((uc.reg_read(UC_X86_REG_ECX), get(data)))
            f = get(get(bodies[0]) + 8)
            mu.hook_add(UC_HOOK_CODE, touch, begin=f, end=f)
        worm, queue, vtable, strings = alloc(0x400), alloc(32), alloc(16), alloc(16)
        put(vtable, nothing + 1)
        put(worm, vtable)
        put(worm + 0x30, game.g)
        put(worm + 0x84, *at)
        put(worm + 0xfc, 1, 1)
        put(worm + 0x354, queue, 0xa1dd08 + 19 * 0x1d4)
        put(queue + 0xc, 0x10000)
        put(game.g + 0x18, strings)
        put(strings, vtable + 4 - 0x28)
        put(vtable + 4, nothing)
        put(nothing + 12, 0)
        tick = get(game.g + 0x5d8)
        print('burst', tick, start, wind, *at, *(v for b in bodies for v in [get(b + 0x34)] + get(b + 0x84, 2)))
        call(0x41d2c0, worm)
        game.after()
        for n in range(1, 90):
            touched.clear()
            call(0x447c50, game.parent, 0, 3, 0, 0)
            game.after()
            for body, poison in touched: print('touch', n, bodies.index(body), poison)
            clouds = [m for m in game.missiles() if m not in bodies]
            if n % 10 == 1 or not clouds:
                print('at', n, game.seed(), *(v for c in clouds for v in get(c + 0x38, 2) + [get(c + 0x48)]))
            if not clouds: break

# Sheep and skunks: as `flight`, set off by message 0x2d (no team: 0), with the gas. Not: what the thrower's state does.
def animal(rng, rects):
    weapon = rng.choice(list(ANIMALS))
    x, y = rng.randint(10 << 16, W - 10 << 16), rng.randint(-50 << 16, 300 << 16)
    angle = rng.randint(0, 0xffff)
    power = rng.choice((0xccc, 0xccc, 0, rng.randint(0, 0x10000)))
    wind = rng.choice((0, rng.randint(-0x8000, 0x8000)))
    water = rng.choice((10000, 10000, 10000, rng.randint(200, H)))
    seed = rng.getrandbits(32)
    presses = set(rng.randint(2, 900) for _ in range(rng.choice((0, 0, 1, 2))))
    game = Game(rects, water, wind, seed)
    mu.mem_write(0x433820, b'\xb8' + struct.pack('<I', game.parent) + b'\xc2\x08\0')  # find_task
    call(0x447d90, game.parent, 0x2d)
    speed = [cdecl_free_mul(d, power) * 24 for d in direction(angle)]
    print('flight', weapon, x, y, angle, power, 3000, 30, wind, water, seed)
    data = alloc(16)
    for tick in range(1, 3000):
        blasts.clear()
        if tick == 1: game.launch(weapon, [x, y], speed, 30, 3000)
        else: game.step()
        if tick in presses:
            print('press', tick)
            call(0x447c50, game.parent, 0, 0x2d, 4, data)
        game.update()
        game.after()
        for b in blasts: print('burst', tick, *b)
        left = [m for m in game.missiles() if get(m + 0x24) == 0xb]
        clouds = [m for m in game.missiles() if get(m + 0x24) == 0x19]
        if left and (tick % 20 == 1 or blasts):
            print('at', tick, game.seed(), *(v for m in left for v in get(m + 0x84, 2) + get(m + 0x90, 2) + [get(m + 0x8c)]))
            print('looks', tick, *(v for m in left for v in (get(m + 0x3dc), get(m + 0x3f0) & 0xffff, get(m + 0x388), get(m + 0x3b8))))
            if clouds: print('gas', tick, *(v for c in clouds for v in get(c + 0x38, 2) + [get(c + 0x48)]))
        if not left:
            print('end', tick, game.seed())
            return weapon, 'burst' if blasts else 'gone', 'pressed' if presses else ''
    raise Exception('it never ends')

def animals(count, seed):
    rng = random.Random(seed)
    table()
    landscape()
    stub(0x43f150, 0x14, lambda *_: 0)
    stub(0x43f1c0, 4, lambda *_: 0)
    stub(0x40a0d0, 0x10, lambda *_: 0)
    watch(0x411fa0, 'hops')
    watch(0x412535, 'turns at a wall')
    watch(0x41260f, 'too low to hop')
    watch(0x41255d, 'at the water')
    watch(0x412f10, 'turns in the air')
    watch(0x412d64, 'lands')
    watch(0x44c8b0, 'clouds')
    print('# By scripts/re/py/oracle.py animals', count, seed, 'from w2.exe\'s own code.')
    print('size', W, H)
    seen = {}
    for n in range(count):
        if n % 10 == 0:
            rects = terrain(rng)
            print('land', *(v for r in rects for v in r))
        end = animal(rng, rects)
        seen[end] = seen.get(end, 0) + 1
    print(seen, hits, file=sys.stderr)

if sys.argv[1] == 'seekers': seekers(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'animals': animals(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'crates': crates(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'gas': gas(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'flames': flames(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'petrol': flames(int(sys.argv[2]), int(sys.argv[3]), True)
elif sys.argv[1] == 'mines': mines(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'ropes': ropes(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'bungees': bungees(int(sys.argv[2]), int(sys.argv[3]))
elif sys.argv[1] == 'bullets': bullets(int(sys.argv[2]), int(sys.argv[3]))
else: main()
