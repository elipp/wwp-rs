//! `Task_Missile` (0x4133f0, update 0x413d10), what a weapon's row says of it.

use crate::body::{Body, FRICTION, Kind, WATER, layer};
use crate::fixed::{ONE, cos, mul, sin};
use crate::shape;
use crate::weapon::Weapon;
use crate::world::World;

/// Of a throw at full power, a tick.
const SPEED: i32 = 24;
/// Pixels; outside it explodes.
const RANGE: std::ops::RangeInclusive<i32> = -4000 * ONE..=5920 * ONE;
pub const TICK_MS: i32 = 20;
/// Of the fuse, ms.
const CRY: i32 = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missile {
    pub weapon: Weapon,
    /// ms.
    pub fuse: i32,
    /// Whose; `None`: from nowhere.
    pub team: Option<usize>,
    /// It hit what sets it off: bursts in this tick's update. +0xf8.
    pub(crate) burst: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Throw {
    pub weapon: Weapon,
    pub at: [i32; 2],
    pub angle: i32,
    /// 0..=1.0.
    pub power: i32,
    /// ms; the player's.
    pub fuse: i32,
    /// Percent, the player's; the game has 30 and 60.
    pub bounce: i32,
}

/// 0x421f20. `direction`: a unit vector; `fuse`, `bounce`: the player's.
pub(crate) fn thrown(
    weapon: Weapon,
    at: [i32; 2],
    direction: [i32; 2],
    power: i32,
    fuse: i32,
    bounce: i32,
    team: Option<usize>,
) -> Body {
    let row = weapon.row();
    let or = |own: i32, players: i32| if own == 0 { players } else { own };
    Body {
        kind: Kind::Missile(Missile { weapon, fuse: or(row.fuse, fuse), team, burst: false }),
        collides: row.triggers | row.collides,
        wind: row.wind * ONE / 100,
        bounce: [0x9999, or(row.bounce, bounce) * ONE / 100],
        friction: FRICTION * row.friction / 100,
        at,
        speed: direction.map(|d| mul(d, power) * SPEED),
        immune: row.wind == 0,
        ..Body::new(layer::MISSILE, shape::MISSILE)
    }
}

impl World {
    pub(crate) fn throw(&mut self, throw: &Throw) {
        let direction = [sin(throw.angle), -cos(throw.angle)];
        let Throw { weapon, at, power, fuse, bounce, .. } = *throw;
        self.launch(thrown(weapon, at, direction, power, fuse, bounce, None), weapon);
    }

    pub(crate) fn launch(&mut self, body: Body, weapon: Weapon) {
        // What sets it off, and land. (`Row::ahead` keeps it clear of its thrower.)
        let shape = &self.shapes[body.shape];
        let triggers = weapon.row().triggers;
        let hit = |b: &Body| {
            !b.gone && triggers & 1 << b.layer != 0 && shape.touches(body.at, &self.shapes[b.shape], b.at)
        };
        if self.land.touches(&shape.mask, shape.origin, body.at) || self.bodies.iter().any(hit) {
            self.marked = None;
            self.burst(body.at, weapon);
        } else {
            self.spawn(body);
        }
    }

    /// Message 3: once a tick, after the step.
    pub(crate) fn update_missile(&mut self, i: usize) {
        self.stir();
        let body = &self.bodies[i];
        let (at, in_water) = (body.at, body.in_water);
        if body.moving() && !in_water {
            // Jitter, which none here has (row +0x80 = 0).
            self.random();
            self.random();
        }
        let depth = self.depth();
        let Kind::Missile(missile) = &mut self.bodies[i].kind else { return };
        let weapon = missile.weapon;
        let mut burst = missile.burst || !RANGE.contains(&at[0]);
        if !in_water {
            burst |= missile.fuse == 0;
            let before = missile.fuse;
            missile.fuse = (before - TICK_MS).max(0);
            if weapon.row().cries && before >= CRY && missile.fuse < CRY {
                // What it says.
                self.random();
            }
        }
        if at[1] >> 16 >= depth {
            self.bodies[i].gone = true;
        } else if burst {
            self.bodies[i].gone = true;
            self.burst(at, weapon);
        } else if in_water {
            // Sinks through everything.
            self.bodies[i].collides = WATER;
        }
    }

    /// 0x413c40.
    fn burst(&mut self, [x, y]: [i32; 2], weapon: Weapon) {
        // How much the size varies, which is 0 (0x43f870, row +0x54).
        self.random();
        let row = weapon.row();
        self.explode([x, y + row.lower * row.size / 200 * ONE], row.size, row.strength);
    }
}
