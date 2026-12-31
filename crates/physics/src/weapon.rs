//! The weapons' table: 0xa1dd08 + n * 0x1d4, `row(n)` = 0x43f080, with the scheme's part (0x460020) at the middle
//! power. Only what the weapons here use; offsets are the original's.

use crate::anim::REVERSED;
use crate::body::WATER;

/// With its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weapon {
    Bazooka = 1,
    Grenade = 6,
}

/// What a missile's sprite shows. +0x64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// Its body's angle.
    Angle = 1,
    /// The way it flies.
    Flight = 2,
}

/// Percent stay percent.
#[derive(Debug)]
pub struct Row {
    /// Its thrower says something before it bursts. +0x40.
    pub(crate) cries: bool,
    /// Layers that set it off. +0x44.
    pub(crate) triggers: u32,
    /// Its blast's center is lower by it * size / 200 px. +0x48.
    pub(crate) lower: i32,
    /// Percent. +0x4c.
    pub(crate) strength: i32,
    /// +0x50.
    pub(crate) size: i32,
    /// The engine's id. +0x60.
    pub sprite: usize,
    /// +0x64.
    pub faces: Faces,
    /// Puffs a second. +0x6c.
    pub trail: i32,
    /// Percent; 0 also: explosions do nothing to it. +0x7c.
    pub(crate) wind: i32,
    /// ms; the fuse is shown when it is less. +0x88.
    pub countdown: i32,
    /// ms; 0: the player's. +0x8c.
    pub fuse: i32,
    /// What else it collides with. +0xa8.
    pub(crate) collides: u32,
    /// Percent; 0: the player's. +0xac.
    pub bounce: i32,
    /// Percent of the scheme's. +0xb0.
    pub(crate) friction: i32,
    /// Px from the worm to its start. 0x41e6b0.
    pub(crate) ahead: i32,
    pub(crate) hand: Hand,
}

/// Animations of the worm that holds it; code in the original.
#[derive(Debug)]
pub(crate) struct Hand {
    /// Phase: the aim. 0x41e300.
    pub hold: u32,
    /// Backward: put away. 0x4206e0.
    pub raise: u32,
    /// Right after the shot, and what puts that away. 0x41cfd0.
    pub shot: Option<[u32; 2]>,
    /// Updates in `State::Thrown`. 0x41cfd0.
    pub wait: i32,
}

impl Hand {
    /// What puts it away from animation `id`, if that is one of its. 0x9255c8.
    pub fn lower(&self, id: u32) -> Option<u32> {
        match self.shot {
            _ if id == self.hold => Some(self.raise | REVERSED),
            Some([shot, lower]) if id == shot => Some(lower),
            _ => None,
        }
    }

    /// `id` is one of those `lower` returns.
    pub fn lowers(&self, id: u32) -> bool {
        id == self.raise | REVERSED || self.shot.is_some_and(|[_, lower]| id == lower)
    }
}

const BAZOOKA: Row = Row {
    cries: false,
    // Land, worms, 5, 6, crates, 15. Neither mines nor graves nor missiles.
    triggers: 0x867e,
    lower: 0,
    strength: 100,
    size: 50,
    sprite: 0x3c,
    faces: Faces::Flight,
    trail: 50,
    wind: 100,
    countdown: 0,
    fuse: 9000,
    collides: WATER,
    bounce: 1,
    friction: 0,
    ahead: 14,
    hand: Hand { hold: 0x219, raise: 0x1c0, shot: None, wait: 0 },
};

const GRENADE: Row = Row {
    cries: true,
    triggers: 0,
    lower: 10,
    strength: 100,
    size: 50,
    sprite: 0x3e,
    faces: Faces::Angle,
    trail: 0,
    wind: 0,
    countdown: 5000,
    fuse: 0,
    // Land, worms, 6, crates, 15. Neither mines nor missiles.
    collides: 0x865e | WATER,
    bounce: 0,
    friction: 100,
    ahead: 0,
    hand: Hand { hold: 0x24c, raise: 0x145, shot: Some([0x25b, 0x1b7]), wait: 5 },
};

impl Weapon {
    pub const ALL: [Weapon; 2] = [Weapon::Bazooka, Weapon::Grenade];

    pub fn row(self) -> &'static Row {
        match self {
            Weapon::Bazooka => &BAZOOKA,
            Weapon::Grenade => &GRENADE,
        }
    }
}
