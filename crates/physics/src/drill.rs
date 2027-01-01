//! The pneumatic drill, `State::Drilling`: random holes below the worm, which falls into them.

use crate::fixed::ONE;
use crate::missile::TICK_MS;
use crate::shape;
use crate::weapon::Load;
use crate::world::World;
use crate::worm::State;

/// Its animation.
pub(crate) const DRILL: u32 = 0x175;
/// Of 16: a hole this tick.
const ODDS: u32 = 5;
/// Px the holes' middle is behind the worm.
const BEHIND: i32 = 2;

impl World {
    /// 0x4212b0. Left out: +0x28 of the game (0x10000 while it touches land 8 px below) [G: force feedback].
    pub(crate) fn drill(&mut self, i: usize) {
        let [x, y] = self.bodies[i].at;
        let worm = self.worm(i);
        worm.gas -= TICK_MS;
        let (left, facing) = (worm.gas, worm.facing);
        let Load::Drill { blow, .. } = &worm.weapon.row().load else { return };
        if self.random() >> 16 & 0xf < ODDS {
            let x = x + (self.random() & 0xffff) as i32 * 3 - 0x18000 - BEHIND * facing * ONE;
            let y = y + (self.random() & 0xffff) as i32;
            self.carve(shape::DRILLED, [x >> 16, y >> 16]);
            let side = if self.random() & 0x100 != 0 { -1 } else { 1 };
            self.blow_to(i, [x, y], side, blow);
        }
        if left < 1 {
            self.set_state(i, State::Standing);
        }
    }
}
