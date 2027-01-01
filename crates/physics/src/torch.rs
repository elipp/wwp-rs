//! The blowtorch, `State::Torching`: cuts a tunnel of fixed shapes and walks in it.

use crate::body::{Body, layer};
use crate::fixed::{ONE, mul};
use crate::missile::TICK_MS;
use crate::shape;
use crate::weapon::Load;
use crate::world::World;
use crate::worm::{State, WALK_PHASE};

/// Its animation; + 1 up, + 2 down.
pub const BURN: u32 = 0x97;
/// Px a cycle.
const STRIDE: i32 = 9;
/// Of the direction's y: more is up or down.
const LEVEL: i32 = 0x1999;
/// Px below it without ground: it falls.
const DROP: i32 = 6;

impl World {
    /// 0x421a30.
    pub(crate) fn enter_torch(&mut self, i: usize) {
        let at = self.bodies[i].at.map(|a| a & !0xffff);
        self.place(i, at);
        self.bodies[i].immovable = true;
        let worm = self.worm(i);
        (worm.base, worm.cycle, worm.phase) = (at[0], 0, 0);
        if let Load::Torch(torch) = &worm.weapon.row().load {
            worm.gas = torch.life;
        }
    }

    /// 0x421b20.
    pub(crate) fn torch(&mut self, i: usize) {
        let from @ [x, y] = self.bodies[i].at;
        let worm = self.worm(i);
        let Load::Torch(torch) = &worm.weapon.row().load else { return };
        if worm.anim.id != BURN {
            return;
        }
        let [_, dy] = worm.direction(worm.aim);
        worm.phase += WALK_PHASE;
        worm.anim.set_phase(worm.phase);
        if worm.phase >> 16 != worm.cycle {
            (worm.base, worm.cycle) = (x, worm.phase >> 16);
        }
        let right = worm.facing > 0;
        let x = (worm.phase & 0xffff) * worm.facing * STRIDE + worm.base;
        let y = y + mul(mul(dy, STRIDE * ONE), WALK_PHASE) * 4 / 5;
        self.blow(i, [x, y], &torch.blow);

        let way = if dy < -LEVEL { 0 } else if dy <= LEVEL { 1 } else { 2 };
        self.carve(shape::TORCHED + way + if right { 3 } else { 0 }, [x >> 16, y >> 16]);
        // Through bodies, not through what can't be dug.
        let collides = std::mem::replace(&mut self.bodies[i].collides, 1 << layer::LAND);
        let fits = self.place(i, [x, y]);
        self.bodies[i].collides = collides;
        if !fits {
            self.set_state(i, State::Standing);
            return;
        }
        if self.place(i, [x, y + DROP * ONE]) {
            self.place(i, from);
            self.set_state(i, State::Standing);
            return;
        }
        // Half of the way down to ground that is near.
        for (below, down) in [(5, 3), (4, 2), (3, 1)] {
            if self.place(i, [x, y + below * ONE]) {
                self.place(i, [x, y + down * ONE]);
                break;
            }
        }
        let worm = self.worm(i);
        worm.gas -= TICK_MS;
        if worm.gas < 1 {
            self.set_state(i, State::Standing);
        }
    }

    /// 0x421e70.
    pub(crate) fn leave_torch(&mut self, i: usize) {
        self.bodies[i].immovable = false;
        let Body { at: [x, mut y], .. } = self.bodies[i];
        if self.free(i, [x, y + DROP * ONE]) {
            return;
        }
        y += ONE;
        while self.place(i, [x, y]) {
            y += ONE;
        }
        let worm = self.worm(i);
        worm.anim.clear();
        worm.anim.push_at(worm.weapon.row().hand.hold, worm.aim);
        worm.measure = true;
    }
}
