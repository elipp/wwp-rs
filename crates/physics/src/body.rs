//! `GameCollisionTask` (0x40b930) and what a step does to one body alone. Ropes: `rope`.

use crate::drum::Drum;
use crate::fixed::{ONE, div, mul};
use crate::mine::Mine;
use crate::missile::Missile;
use crate::rope::Rope;
use crate::supply::Crate;
use crate::worm::Worm;

pub mod layer {
    pub const LAND: u32 = 1;
    /// Of a worm that stands, that acts or is thrown about, that jumps.
    pub const WORM: u32 = 2;
    pub const BUSY_WORM: u32 = 3;
    pub const JUMPER: u32 = 4;
    /// On a rope, or just off it.
    pub const ROPED: u32 = 5;
    pub const MINE: u32 = 8;
    pub const CRATE: u32 = 9;
    pub const GRAVE: u32 = 0xb;
    pub const MISSILE: u32 = 0xd;
    pub const DRUM: u32 = 0xf;
}

/// Bits of `Body::collides` that are no layers.
pub const WATER: u32 = 1 << 20;
/// With the land's: test only the pixel at the position, only against land.
pub const POINT: u32 = 1 << 29;

/// Slower than this is standing still.
const STILL: i32 = 0x6666;
const MAX_SPEED: i32 = 0x200000;
/// The scheme's friction byte, 96 in every built-in one.
pub const FRICTION: i32 = 96 * ONE / 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Missile(Missile),
    Mine(Mine),
    Drum(Drum),
    Crate(Crate),
    Worm(Worm),
    Grave(Grave),
}

/// `Task_Cross` (0x40d7a0, 0x40dab0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grave {
    /// 1..=6.
    pub look: i32,
    pub phase: i32,
}

/// Offsets are the original's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// Never reused in a world; set by `World::spawn`.
    pub id: u32,
    pub kind: Kind,
    /// +0x34.
    pub layer: u32,
    /// Bits of layers. +0x38.
    pub collides: u32,
    /// Index into the world's. +0x3c.
    pub shape: usize,
    /// At a wall it tries to get over a bump first (0x40a490). +0x44.
    pub slides: bool,
    /// +0x48.
    pub immovable: bool,
    /// +0x4c.
    pub mass: i32,
    /// For rolling; 0: none. +0x50.
    pub radius: i32,
    /// Factors on the speed, each tick. +0x54, +0x58.
    pub in_water_drag: i32,
    pub air_drag: i32,
    /// Factors. +0x5c, +0x60.
    pub wind: i32,
    pub gravity: i32,
    /// By axis. +0x6c, +0x70.
    pub bounce: [i32; 2],
    /// Factor on the speed along the surface at a hit. +0x74.
    pub friction: i32,
    /// +0x84.
    pub at: [i32; 2],
    /// Not wrapped. +0x8c.
    pub angle: i32,
    /// +0x90.
    pub speed: [i32; 2],
    /// +0xb0.
    pub skim: i32,
    /// +0xb4, +0xb8, +0xc0.
    pub asleep: bool,
    pub in_water: bool,
    pub falling: bool,
    /// +0xc4.
    pub rope: Option<Rope>,
    /// How much explosions push it. +0xd4.
    pub push: i32,
    /// Collected. +0xdc.
    pub damage: i32,
    /// Explosions do nothing to it (0x413d10, case 0x1d).
    pub immune: bool,
    /// Marked by `World::mark`. +0xe8.
    pub overlapped: bool,
    /// Removed at the end of the tick, ignored until then.
    pub gone: bool,
}

impl Body {
    pub fn new(layer: u32, shape: usize) -> Self {
        Self {
            id: 0,
            kind: Kind::Plain,
            layer,
            collides: 0,
            shape,
            slides: false,
            immovable: false,
            mass: ONE,
            radius: 16 * ONE,
            in_water_drag: 0xcccc,
            air_drag: ONE,
            wind: 0,
            gravity: ONE,
            bounce: [0, 0],
            friction: FRICTION,
            at: [0, -1024 * ONE],
            angle: 0,
            speed: [0, 0],
            skim: ONE,
            asleep: false,
            in_water: false,
            falling: false,
            rope: None,
            push: ONE,
            damage: 0,
            immune: false,
            overlapped: false,
            gone: false,
        }
    }

    /// 0x406fe0.
    pub fn moving(&self) -> bool {
        self.speed != [0, 0] || self.in_water || self.falling
    }

    /// vf53, 0x40a980.
    pub fn impulse(&mut self, by: [i32; 2]) {
        if !self.immovable {
            for k in 0..2 {
                self.speed[k] = self.speed[k].wrapping_add(div(by[k], self.mass));
            }
        }
    }

    pub(crate) fn drag(&mut self, factor: i32) {
        self.speed = self.speed.map(|v| mul(v, factor));
    }

    pub(crate) fn settle(&mut self) {
        if self.speed[0].abs() + self.speed[1].abs() < STILL {
            self.speed = [0, 0];
        }
    }

    /// Off the land. 0x40a5c0, 0x40a3f0.
    pub(crate) fn bounce(&mut self, side: Side) {
        let across = side.axis();
        let along = 1 - across;
        self.speed[across] = -mul(self.speed[across], self.bounce[across]);
        self.speed[along] = mul(self.speed[along], self.friction);
        self.settle();
    }

    /// `other` ran into `self`. vf10, 0x40a670.
    pub(crate) fn hit_by(&mut self, other: &mut Body, side: Side) {
        let across = side.axis();
        let along = 1 - across;
        let theirs = mul(other.speed[across], other.mass);
        let ours = mul(self.speed[across], self.mass);
        other.speed[along] = mul(other.speed[along], self.friction);
        if other.speed[along].abs() < STILL {
            other.speed[along] = 0;
        }
        // Parting already.
        if theirs.signum() == ours.signum() && other.speed[across].abs() <= self.speed[across].abs() {
            return;
        }
        let difference = theirs - ours;
        // A small one goes over whole.
        let impulse = if difference.abs() < STILL { difference } else { mul(difference, ONE / 2) };
        self.speed[across] += div(impulse, self.mass);
        other.speed[across] -= div(impulse, other.mass);
        other.settle();
        self.settle();
    }

    /// The sliding bounce's, if there is a way over the bump.
    pub(crate) fn slide(&mut self) {
        self.speed[0] = mul(self.speed[0], self.friction * 30 / 32);
        self.settle();
    }

    pub fn worm(&self) -> Option<&Worm> {
        match &self.kind {
            Kind::Worm(worm) => Some(worm),
            _ => None,
        }
    }

    /// Point 7 of the step.
    pub(crate) fn roll(&mut self) {
        if self.radius == 0 {
            return;
        }
        let around = mul(self.radius, 0x6487e);
        let [vx, vy] = self.speed;
        let fall = vy.abs() / 3;
        let spin = if vx.abs() >= fall {
            div(vx, around)
        } else if vx >= 0 {
            div(fall, around)
        } else {
            -div(fall, around)
        };
        self.angle = self.angle.wrapping_add(spin);
    }

    pub(crate) fn limit_speed(&mut self) {
        self.speed = self.speed.map(|v| v.clamp(-MAX_SPEED, MAX_SPEED));
    }
}

/// Where the moving one hit the other: the way it was going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Up,
    Right,
    Down,
    Left,
}

impl Side {
    fn new(axis: usize, forward: bool) -> Self {
        match (axis, forward) {
            (0, false) => Side::Left,
            (0, _) => Side::Right,
            (_, false) => Side::Up,
            _ => Side::Down,
        }
    }

    pub fn axis(self) -> usize {
        matches!(self, Side::Up | Side::Down) as usize
    }
}

pub(crate) struct Travel<H> {
    pub at: [i32; 2],
    /// Of the time given.
    pub left: i32,
    pub hit: Option<(H, Side)>,
}

/// The far edge of the pixel it is in, going that way.
fn edge(a: i32, forward: bool) -> i32 {
    a & !0xffff | if forward { 0xffff } else { 0 }
}

/// Moves for `time` (0..=1.0) or until it hits, pixel by pixel along the longer way. 0x407080.
pub(crate) fn travel<H>(
    from: [i32; 2],
    speed: [i32; 2],
    time: i32,
    mut hit: impl FnMut([i32; 2]) -> Option<H>,
) -> Travel<H> {
    let to = [0, 1].map(|k| from[k].wrapping_add(mul(speed[k], time)));
    if from.map(|a| a >> 16) == to.map(|a| a >> 16) {
        return Travel { at: to, left: 0, hit: None };
    }
    let way = [0, 1].map(|k| to[k].wrapping_sub(from[k]));
    let major = (way[0].abs() < way[1].abs()) as usize;
    let minor = 1 - major;
    let place = |a, b| if major == 0 { [a, b] } else { [b, a] };
    let forward = to[major] > from[major];
    let whole = way[major].abs();
    let (mut a, mut b) = (from[major], from[minor]);
    // The part of the way that is behind it.
    let mut done = 0;
    while a != to[major] {
        let next = if (to[major] - a).abs() < ONE {
            to[major]
        } else {
            (if forward { a + ONE } else { a - ONE }) & !0xffff
        };
        if let Some(what) = hit(place(next, b)) {
            return Travel {
                at: place(edge(a, forward), b),
                left: time - mul(time, done),
                hit: Some((what, Side::new(major, forward))),
            };
        }
        done = div(whole - (to[major] - next).abs(), whole);
        let beside = from[minor] + mul(way[minor], done);
        a = next;
        if beside >> 16 != b >> 16
            && let Some(what) = hit(place(next, beside))
        {
            let forward = way[minor] >= 0;
            return Travel {
                at: place(next, edge(b, forward)),
                left: time - mul(time, done),
                hit: Some((what, Side::new(minor, forward))),
            };
        }
        b = beside;
    }
    Travel { at: to, left: 0, hit: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_a_pixel_nothing_is_tested() {
        let t = travel([0x8000, 0x8000], [0x7fff, -0x8000], ONE, |_| -> Option<()> { panic!() });
        assert_eq!((t.at, t.left), ([0xffff, 0], 0));
    }

    #[test]
    fn a_corner_is_hit_on_the_minor_axis() {
        let corner = |at: [i32; 2]| (at.map(|a| a >> 16) == [2, 1]).then_some(());
        let t = travel([0, 0], [2 * ONE, ONE], ONE, corner);
        assert_eq!((t.at, t.left, t.hit), ([2 * ONE, 0xffff], 0, Some(((), Side::Down))));
        let t = travel([4 * ONE, 0x2ffff], [-2 * ONE, -ONE], ONE, corner);
        assert_eq!((t.at, t.left, t.hit), ([2 * ONE, 2 * ONE], 0, Some(((), Side::Up))));
    }

    #[test]
    fn a_wall_leaves_time() {
        let wall = |at: [i32; 2]| (at[0] >> 16 >= 3).then_some(());
        let t = travel([0, 0], [4 * ONE, 0], ONE, wall);
        assert_eq!((t.at, t.left, t.hit), ([0x2ffff, 0], ONE / 2, Some(((), Side::Right))));
    }
}
