//! Missiles that steer to a target: the homing missile, the pigeon. Kind 1 of `Task_Missile` (row +0xa4): 0x4126c0.

use crate::body::{Kind, WATER};
use crate::fixed::{ONE, atan2, cos, div, mul, normalize, sin};
use crate::missile::TICK_MS;
use crate::weapon::Faces;
use crate::world::World;

/// By axis, a tick.
const FASTEST: i32 = 16 * ONE;
/// The pigeon's while it turns from land.
const TURNING: i32 = 12 * ONE;
/// Px it looks ahead at most, a step of that; up and down.
const AHEAD: i32 = 300;
const STEP: i32 = 20;
const BESIDE: [i32; 4] = [5, 10, 15, 20];

/// Of a shell. Offsets of the row.
#[derive(Debug, PartialEq, Eq)]
pub struct Seek {
    /// ms until it steers, and for how long. +0xc8, +0xcc.
    pub(crate) wait: i32,
    pub(crate) life: i32,
    /// Flies around land. +0xc4 = 2.
    pub(crate) avoids: bool,
    /// While it steers. +0xac, +0xb0, as +0x60, +0x64.
    pub sprite: usize,
    pub faces: Faces,
    /// Puffs a second then; their sprite, its speed in percent. +0xb8, +0xb4, +0xbc.
    pub trail: i32,
    pub puff: (usize, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Homing {
    /// +0x148.
    pub target: [i32; 2],
    /// ms. +0x360, +0x364.
    wait: i32,
    left: i32,
    /// Its speed by its own reckoning, without gravity, while it steers. +0x100, +0x104.
    speed: Option<[i32; 2]>,
    /// Of its wings, 0..=0xffff. Looks only. +0x3f0.
    pub phase: i32,
}

impl Homing {
    pub(crate) fn new(seek: &Seek, target: [i32; 2]) -> Self {
        Self { target, wait: seek.wait, left: seek.life, speed: None, phase: 0 }
    }

    pub fn steers(&self) -> bool {
        self.speed.is_some()
    }

    /// 0x411510, case 3.
    fn flap(&mut self, vx: i32) {
        self.phase = vx.abs() / 100 + 0xccc + self.phase & 0xffff;
    }
}

/// 0x411bc0. `width`: the land's.
fn seek([dx, dy]: [i32; 2], v: [i32; 2], width: i32) -> [i32; 2] {
    let mut way = [dx, dy];
    let far = normalize(&mut way);
    if far < ONE {
        return v;
    }
    let most = width * ONE;
    let push = (most - far).clamp(most / 4, most) / width;
    let [x, y] = [0, 1].map(|k| v[k] + mul(way[k], push) * 2);
    let [cx, cy] = [x, y].map(|v| v.clamp(-FASTEST, FASTEST));
    // (y may stay faster.)
    if cx != x {
        [cx, div(mul(cx, y), x)]
    } else if cy != y {
        [div(mul(cy, x), y), cy]
    } else {
        [x, y]
    }
}

impl World {
    /// 0x411d40.
    fn avoid(&self, at: [i32; 2], to: [i32; 2], v: [i32; 2]) -> [i32; 2] {
        let solid = |x: i32, y: i32| self.land.solid(x >> 16, y >> 16);
        let [x, y] = at;
        let mut way = to;
        let far = normalize(&mut way);
        let mut way = v;
        let mut speed = normalize(&mut way);
        let mut angle = atan2(way[0], -way[1]);
        // -1: land above it, 1: below.
        let beside = BESIDE.iter().find_map(|d| {
            let d = d * ONE;
            if solid(x, y - d) { Some(-1) } else { solid(x, y + d).then_some(1) }
        });
        let mut left = (far >> 16).min(AHEAD);
        let by = [sin(angle) * 10, -cos(angle) * 10];
        let mut look = at;
        let blocked = loop {
            if solid(look[0], look[1]) {
                break true;
            }
            look = [look[0] + by[0], look[1] + by[1]];
            left -= STEP;
            if left <= 0 {
                break false;
            }
        };
        if blocked {
            let back = match beside {
                None => to[0] > 0 && v[0] > 0,
                Some(side) => v[0].signum() == side,
            };
            angle += if back { -left } else { left } * ONE / 700;
            speed = TURNING;
        }
        [mul(speed, sin(angle)), -mul(speed, cos(angle))].map(|v| v.clamp(-FASTEST, FASTEST))
    }

    /// Part of `update_missile`. 0x4126c0.
    pub(crate) fn update_homing(&mut self, i: usize) {
        let body = &self.bodies[i];
        let (at, v) = (body.at, body.speed);
        let Kind::Missile(missile) = &body.kind else { return };
        let shell = missile.shell();
        let (Some(mut homing), Some(rule)) = (missile.homing, &shell.seek) else { return };
        homing.flap(v[0]);
        let mut speed = v;
        // What feels water is lost in it, for good. 0x413d10.
        if body.in_water && shell.triggers & WATER != 0 {
            (homing.wait, homing.left) = (0, 0);
        } else if homing.wait > 0 {
            homing.wait = (homing.wait - TICK_MS).max(0);
        } else if homing.left > 0 {
            let to = [homing.target[0].wrapping_sub(at[0]), homing.target[1].wrapping_sub(at[1])];
            let own = homing.speed.unwrap_or(v);
            let mut new = seek(to, own, self.land.bounds().x1);
            if rule.avoids {
                new = self.avoid(at, to, new);
                speed = new;
            } else if normalize(&mut to.clone()) >= ONE {
                // (At the target it just falls.)
                speed = new;
            }
            homing.left = (homing.left - TICK_MS).max(0);
            homing.speed = (homing.left > 0).then_some(new);
        }
        let body = &mut self.bodies[i];
        body.speed = speed;
        if let Kind::Missile(missile) = &mut body.kind {
            missile.homing = Some(homing);
        }
    }
}
