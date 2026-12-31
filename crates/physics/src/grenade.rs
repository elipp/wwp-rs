//! The grenade: `Task_Missile` (0x4133f0, update 0x413d10) with row 6 of the weapons at 0xa1dd08.

use land::Land;

use crate::body::{Body, Kind, WATER, layer};
use crate::fixed::{ONE, cos, mul, sin};
use crate::shape;
use crate::world::World;

/// Of a throw at full power, a tick.
const SPEED: i32 = 24;
/// Row +0xa8: land, worms, 6, crates, 15, water. Neither mines nor missiles.
const COLLIDES: u32 = 0x10865e;
/// Rows +0x50 (percent of it: +0x4c, the strength; +0x48, how much lower the center is, twice over) at the scheme's
/// middle power, 0x460020.
const SIZE: i32 = 50;
const STRENGTH: i32 = 100;
const LOWER: i32 = 10 * SIZE / 200;
/// Pixels; outside it explodes.
const RANGE: std::ops::RangeInclusive<i32> = -4000 * ONE..=5920 * ONE;
pub const TICK_MS: i32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grenade {
    /// ms.
    pub fuse: i32,
    /// Whose; `None`: from nowhere.
    pub team: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Throw {
    pub at: [i32; 2],
    pub angle: i32,
    /// 0..=1.0.
    pub power: i32,
    /// ms.
    pub fuse: i32,
    /// Percent; the game has 30 and 60.
    pub bounce: i32,
}

/// 0x421f20. `direction`: a unit vector, `bounce`: percent.
pub(crate) fn thrown(at: [i32; 2], direction: [i32; 2], power: i32, fuse: i32, bounce: i32, team: Option<usize>) -> Body {
    Body {
        kind: Kind::Grenade(Grenade { fuse, team }),
        collides: COLLIDES,
        bounce: [0x9999, bounce * ONE / 100],
        at,
        speed: direction.map(|d| mul(d, power) * SPEED),
        // Its wind factor is 0.
        immune: true,
        ..Body::new(layer::MISSILE, shape::GRENADE)
    }
}

impl World {
    pub(crate) fn throw(&mut self, throw: &Throw) {
        let direction = [sin(throw.angle), -cos(throw.angle)];
        self.launch(thrown(throw.at, direction, throw.power, throw.fuse, throw.bounce, None));
    }

    pub(crate) fn launch(&mut self, body: Body) {
        // At the start only land counts.
        if blocked(&self.land, &self.shapes[body.shape], body.at) {
            self.marked = None;
            self.burst(body.at);
        } else {
            self.spawn(body);
        }
    }

    /// Message 3: once a tick, after the step.
    pub(crate) fn update_grenade(&mut self, i: usize) {
        self.stir();
        let body = &self.bodies[i];
        let (at, in_water) = (body.at, body.in_water);
        if body.moving() && !in_water {
            // Jitter, which the grenade has none of (row +0x74 = 0).
            self.random();
            self.random();
        }
        let mut burst = !RANGE.contains(&at[0]);
        if !in_water && let Kind::Grenade(grenade) = &mut self.bodies[i].kind {
            if grenade.fuse == 0 {
                burst = true;
            }
            grenade.fuse = (grenade.fuse - TICK_MS).max(0);
        }
        if at[1] >> 16 >= self.depth() {
            self.bodies[i].gone = true;
        } else if burst {
            self.bodies[i].gone = true;
            self.burst(at);
        } else if in_water {
            // Sinks through everything.
            self.bodies[i].collides = WATER;
        }
    }

    /// 0x413c40.
    fn burst(&mut self, [x, y]: [i32; 2]) {
        // How much the size varies, which is 0 (0x43f870, row +0x54).
        self.random();
        self.explode([x, y + LOWER * ONE], SIZE, STRENGTH);
    }
}

fn blocked(land: &Land, shape: &shape::Shape, at: [i32; 2]) -> bool {
    land.touches(&shape.mask, shape.origin, at)
}
