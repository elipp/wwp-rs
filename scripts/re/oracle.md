# Checking the port against w2.exe's own code

`py/oracle.py` runs the original's machine code in an emulator (unicorn) and writes cases; `crates/physics/tests/reference.rs` replays them,
all bits compared. Not compiled from the decompile: Ghidra drops float arguments (every `FUN_0077f7d0()` = ftol), so its C is no reference.
Addresses are `w2.exe`. Its output `crates/physics/tests/data/missiles.txt` is committed; `functions.tsv`, for `fn.sh` and `asm.sh`, is in `local/re`.

## Running
    O="env -u UV_PROJECT -u UV_PROJECT_ENVIRONMENT uv run -q --no-project --with unicorn python3 scripts/re/py/oracle.py"
    $O 200 1 > crates/physics/tests/data/missiles.txt      # FLIGHTS SEED; the committed file is this one
    $O 1000 2 > /tmp/ref.txt && MISSILES=/tmp/ref.txt cargo test -p physics --test reference
- About 25 ms a flight. For more, run several seeds at the same time.
- stderr: how the flights ended, and how often rare paths ran (`watch(address, name)`). Look at it: a path that never ran is not checked.
- After a change of the generator or a new weapon: write the committed file again.

## State (2026-12-31)
Seeds 1 (200 flights), 2..5 (1000 each): no mismatch. ~9200 bounces, 82 skips off water.
Checked: shots (129 aims, both ways: start, speed, and what the table gives: fuse, bounce, friction, wind, collides), flights over random land with
wind and water (position, speed, angle, logic seed every 10th tick; tick, place, size and seed of the end).
Not checked: hitting worms or other bodies, being pushed by explosions, what a blast does to land and bodies, strength (in the file, not compared).
Found with it, both logic randoms the port did not take (0x412c50 row +0xb8, a hit on the floor; 0x413d10 row +0x40, the fuse passing 800 ms).

## How the original is run
- Image at 0x400000, stack, heap; page 0 is mapped because fs:[0] (exception list) lands there. FPU control word 0x27f. Imports are not
  resolved: whatever reaches one has to be stubbed.
- Real: table 0x461410; aim 0x41e6b0, launch 0x421f20; mask constructor 0x4933c0; `CollisionManager` 0x407c30, registering 0x407df0;
  `Task_Missile` 0x4133f0. One tick: 0x408750 (steps), 0x413d10 message 3 (update), 0x4082a0 (closes holes), then tick (game+0x5d8) += 1.
  In the first tick: constructor, then update, no step.
- Stubs, `stub(address, bytes of arguments, f)`: malloc 0x5e052e, free 0x432510, messages 0x438150 (0x1d = explosion, noted), bubbles 0x43f540,
  the fuse's label 0x413280, a worm's voice 0x417430, the missile's destructor 0x414620 (= it is gone), 0x420120 (takes the launch data).
  The bytes: n of the function's `ret n` (`asm.sh`); 0 for cdecl.
- Faked by hand: the game's struct (see `Game.__init__`), scheme +0x52a0 = 96 (friction), the scheme's converted bytes a weapon in `table()`
  (bazooka at 0, grenade at 0x30; all others 1, as 0 divides by zero).
- The land is a `Task_Land` with its bitmap written directly (1 bpp, bit 0 leftmost, rows of 4-byte multiples). It is taken out of the list of
  steps, as it has no slot in the port: `(tick + index) % 13` needs the same index.

## The file
    size W H
    shot WEAPON aim facing ticks fuse_s bounce  dx dy vx vy  fuse bounce friction wind collides
    land x0 y0 x1 y1 ...            rectangles, for the flights that follow
    flight WEAPON x y angle power fuse bounce wind water seed
    at tick x y vx vy angle seed
    burst tick x y size strength seed  |  sunk tick seed

## When it differs
- Only the seed: a logic random (0x432570) more or less. Find the tick between the last two `at` lines (print each tick instead of each
  10th), then the calls in the update and the hit; hook 0x432570 and print the return address.
- `Exception ... at ADDRESS, called from [...]`: a field or an import that is missing; `asm.sh` at that address.

## Adding to it
- A weapon of the same kind (+0xa4 = 2, e.g. mortar 3): its number in `WEAPONS`, its bytes in `table()` (offsets in 0x460020), its name in
  `weapon()` of `reference.rs`. Clusters spawn more missiles through 0x4139d0: not handled, there is one missile a game.
- An explosion's push: call 0x413d10 with message 0x1d {kind, x, y, strength, size, ..} between step and update. `normalize` 0x4840c0 is float:
  there the control word matters [G: that it is 0x27f in the game; Direct3D may lower it].
- Worms: need a `Task_Worm` (constructor and update 0x41b310), much larger, with sprites, teams and voices behind it.
