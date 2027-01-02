# Checking the port against w2.exe's own code

`py/oracle.py` runs the original's machine code in an emulator (unicorn) and writes cases; `crates/physics/tests/reference.rs` replays them,
all bits compared. Not compiled from the decompile: Ghidra drops float arguments (every `FUN_0077f7d0()` = ftol), so its C is no reference.
Addresses are `w2.exe`. Its output `crates/physics/tests/data/missiles.txt` is committed; `functions.tsv`, for `fn.sh` and `asm.sh`, is in `local/re`.

## Running
    O="env -u UV_PROJECT -u UV_PROJECT_ENVIRONMENT uv run -q --no-project --with unicorn python3 scripts/re/py/oracle.py"
    $O 100 1 > crates/physics/tests/data/missiles.txt      # FLIGHTS SEED; the committed file is this one
    $O 250 2 > /tmp/ref.txt && MISSILES=/tmp/ref.txt cargo test -p physics --test reference
- About 0.1 s a flight (craters are dug pixel by pixel). For more, run several seeds at the same time.
- stderr: how the flights ended, and how often rare paths ran (`watch(address, name)`). Look at it: a path that never ran is not checked.
- After a change of the generator or a new weapon: write the committed file again.

## State (2026-12-31)
Weapons: bazooka, mortar, grenade, cluster bomb, banana bomb, dynamite, holy hand grenade (only it since 2027-01-01: seeds 1 (100), 2, 3 (250 each)). Seeds 1 (100 and 200 flights), 2..9 (250 each): no mismatch; ~900 scatters,
~5900 bursts by touch, ~5300 bounces, 70 skips off water.
Checked: shots (129 aims, mortar 127, both ways: start, speed, and what the table gives: fuse, bounce, friction, wind, collides), flights over
random land with wind and water, clusters too (position, speed, angle of all missiles and logic seed every 10th tick and after each explosion;
tick, place, size of all explosions; tick and seed of the end). Craters count: clusters fly through what was dug.
Not checked: hitting worms or other bodies, being pushed by explosions, what a blast does to bodies, strength and damage limit (in the file, not
compared), the mortar's highest aim (0xfc00) and fixed power (row +0x3c; `shots` runs with `charge_all`, as the file has it at many powers).
Found with it, both logic randoms the port did not take (0x412c50 row +0xb8, a hit on the floor; 0x413d10 row +0x40, the fuse passing 800 ms).

Mines (`oracle.py mines COUNT SEED`, `mines.txt`, `MINES`, test in `mine.rs`): constructor, falling, arming, waking, duds, being pushed by blasts, water.
Seeds 1 (100), 2..4 (200 each): no mismatch, ~125 duds. Not checked: hitting worms, a full map (24).

Flames and drums (`oracle.py flames COUNT SEED`, `flames.txt`, `FLAMES`, test in `flame.rs`): drums falling, set off, in water; flames' way, spreading, holes,
burning bodies, being fanned, put out. About 4 s a case. Seeds 1 (15), 2..12 (6 each), 21..26 (8 each): no mismatch. Not checked: worms in flames.

Petrol bombs (`oracle.py petrol COUNT SEED`, `petrol.txt`, `PETROL`, test in `flame.rs`): thrown among bodies, burst by touch, their lasting flames, message 0x19
(`dwindle`). Seeds 1 (15), 2..5 (80 each): no mismatch. Not checked: the thrower's overlap, how often a turn sends 0x19.

Bungees (`oracle.py bungees COUNT SEED`, `bungees.txt`, `BUNGEES`, test in `rope.rs`): who takes one, springing, swinging, bends, hits, keys, until in water. Seeds 1
(60), 2..7 (125 each): no mismatch. Not checked: the walk before it, state changes, animation, letting go.

Crates (`oracle.py crates COUNT SEED`, `crates.txt`, `CRATES`, test in `supply.rs`): place search among bodies and dug-out holes, coming down, lying, blasts,
water. Seeds 1 (50), 2..5 (80 each): no mismatch. Not checked: whether and which one comes, the burst itself, who takes it.

Gas (`oracle.py gas COUNT SEED`, `gas.txt`, `GAS`, test in `gas.rs`): a suicide bomber's end, its 20 clouds' way and life, whom they touch and when, among
bodies that don't move. Seeds 1 (20), 2, 3 (60 each): no mismatch. The blast's push on a body at rest (0x40a2d0; needs game+0x600 = 1): 14 places by hand, the
same. Not checked: how a worm slides after it, the comments' randoms.

Animals (`oracle.py animals COUNT SEED`, `animals.txt`, `ANIMALS`, test in `reference.rs`): sheep and skunks walking, hopping, turning, in water, set off by
fire, place, facing, phase, fuse, gas. Seeds 1 (30), 2..7 (120 each): no mismatch. Not checked: hitting bodies, let go in a jump, the turn's end.

Homing missiles and pigeons (`oracle.py seekers COUNT SEED`, `seekers.txt`, `SEEKERS`, test in `reference.rs`): steering, land ahead, water. Seeds 1 (60), 2..6 (200
each): no mismatch. Not checked: the cursor, hitting bodies, sprites.

## How the original is run
- Image at 0x400000, stack, heap; page 0 is mapped because fs:[0] (exception list) lands there. FPU control word 0x27f. Imports are not
  resolved: whatever reaches one has to be stubbed.
- Real: table 0x461410; aim 0x41e6b0, launch 0x421f20; mask constructor 0x4933c0; `CollisionManager` 0x407c30, registering 0x407df0;
  `Task_Missile` 0x4133f0, clusters 0x4139d0, destructor 0x414620, craters 0x492ff0 (circles 0x492120). The missiles' parent is a real
  `Task_Filter` (0x447d00, index 0x17; passes on only messages given to 0x447d90), its children are the missiles alive.
  One tick: 0x408750 (steps), 0x447c50 message 3 to the parent (updates 0x413d10), 0x4383e0 and 0x4082a0 (close holes), then tick (game+0x5d8) += 1.
  In the first tick: constructor, then update, no step. The parent reads its count anew (0x447ae0): clusters are updated in the tick they are born.
- Stubs, `stub(address, bytes of arguments, f)`: malloc 0x5e052e, free 0x5e0539, bubbles 0x43f540,
  the fuse's label 0x413280, a worm's voice 0x417430, 0x420120 (takes the launch data),
  the picture's changed part 0x4922f0, 0x491f90.
  The bytes: n of the function's `ret n` (`asm.sh`); 0 for cdecl.
- Messages 0x438150: dropped, but 0x1d (explosion) is noted and goes on in 0x492ff0 by a jump, as calls can't nest in a hook.
- Faked by hand: the game's struct (see `Game.__init__`), scheme +0x52a0 = 96 (friction), the scheme's converted bytes a weapon in `table()`
  (bazooka at 0, mortar 0x14, grenade 0x30, cluster bomb 0x3a, banana 0x4c, as 0x4c1640 makes them at power 2; all others 1, as 0 divides by zero).
- The land is a `Task_Land` with its bitmap written directly (1 bpp, bit 0 leftmost, rows of 4-byte multiples). It is taken out of the list of
  steps, as it has no slot in the port: `(tick + index) % 13` needs the same index.

## The file
    size W H
    shot WEAPON aim facing ticks fuse_s bounce  dx dy vx vy  fuse bounce friction wind collides
    land x0 y0 x1 y1 ...            rectangles, for the flights that follow
    flight WEAPON x y angle power fuse bounce wind water seed
    burst tick x y size strength limit          each explosion, before that tick's `at` or `end`
    at tick seed (x y vx vy angle)...           all missiles, in the order they came
    end tick seed                               the last one is gone
    press tick                                  message 0x2d before that tick's update (animals)
    looks tick (facing phase fuse loose)...
    gas tick (x y phase)...

## When it differs
- Only the seed: a logic random (0x432570) more or less. Find the tick between the last two `at` lines (print each tick instead of each
  10th), then the calls in the update and the hit; hook 0x432570 and print the return address.
- `Exception ... at ADDRESS, called from [...]`: a field or an import that is missing; `asm.sh` at that address.

## Adding to it
- A weapon of the same kind (+0xa4 = 2): its number in `WEAPONS`, its bytes in `table()` (offsets in 0x460020, values in 0x4c1640), its name in
  `weapon()` of `reference.rs`.
- An explosion's push: call 0x413d10 with message 0x1d {kind, x, y, strength, size, ..} between step and update. `normalize` 0x4840c0 is float:
  there the control word matters [G: that it is 0x27f in the game; Direct3D may lower it].
- Worms: need a `Task_Worm` (constructor and update 0x41b310), much larger, with sprites, teams and voices behind it.
