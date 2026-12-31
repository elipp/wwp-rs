//! The weapons' table: 0xa1dd08 + n * 0x1d4, `row(n)` = 0x43f080, with the scheme's part (0x460020) at the middle
//! power. Only what the weapons here use; offsets are the original's.

use crate::anim::REVERSED;
use crate::body::WATER;
use crate::fixed::ONE;

/// With its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weapon {
    Bazooka = 1,
    Mortar = 3,
    Grenade = 6,
    ClusterBomb = 7,
    BananaBomb = 8,
}

/// What a missile's sprite shows. +0x64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// Its body's angle.
    Angle = 1,
    /// The way it flies.
    Flight = 2,
}

/// Percent stay percent. Of the missile (offsets +0x44.. as here) or of its clusters (the same from +0x10c).
#[derive(Debug, PartialEq, Eq)]
pub struct Shell {
    /// Layers that set it off. +0x44.
    pub(crate) triggers: u32,
    /// Its blast's center is lower by it * size / 200 px. +0x48.
    pub(crate) lower: i32,
    /// Percent, of the push only. +0x4c.
    pub(crate) strength: i32,
    /// +0x50.
    pub(crate) size: i32,
    /// Damage a worm takes from all such blasts until it is shown; 0: no limit. +0x58.
    pub(crate) most: i32,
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
}

/// What its burst scatters. 0x4139d0.
#[derive(Debug)]
pub struct Clusters {
    /// +0xf8.
    pub(crate) count: i32,
    /// Percent of a throw's at full power. +0xfc.
    pub(crate) speed: i32,
    /// Percent of `speed` that some are slower. +0x100.
    pub(crate) slower: i32,
    /// Middle, degrees; `None`: back from what it hit. +0x104.
    pub(crate) angle: Option<i32>,
    /// All of it, degrees. +0x108.
    pub(crate) spread: i32,
    pub shell: Shell,
}

#[derive(Debug)]
pub struct Row {
    /// Its thrower says something before it bursts. +0x40.
    pub(crate) cries: bool,
    pub shell: Shell,
    pub clusters: Option<Clusters>,
    /// Percent; fires with it at once. `None`: by holding fire. +0x3c.
    pub(crate) power: Option<i32>,
    /// Px from the worm to its start. 0x41e6b0.
    pub(crate) ahead: i32,
    /// Highest aim. 0x41eb80, 0x4206e0.
    pub(crate) highest: i32,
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

/// Land, worms, 5, 6, crates, 15. Neither mines nor graves nor missiles.
const TOUCHED: u32 = 0x867e;
/// Land, worms, 6, crates, 15. Neither mines nor missiles.
const SOLID: u32 = 0x865e;

const LAUNCHER: Hand = Hand { hold: 0x219, raise: 0x1c0, shot: None, wait: 0 };

const fn throwing(hold: u32, raise: u32) -> Hand {
    Hand { hold, raise, shot: Some([0x25b, 0x1b7]), wait: 5 }
}

/// Bursts by touch.
const ROCKET: Shell = Shell {
    triggers: TOUCHED,
    lower: 0,
    strength: 100,
    size: 50,
    most: 0,
    sprite: 0x3c,
    faces: Faces::Flight,
    trail: 50,
    wind: 100,
    countdown: 0,
    fuse: 9000,
    collides: WATER,
    bounce: 1,
    friction: 0,
};

/// Bursts by its fuse.
const BOMB: Shell = Shell {
    triggers: 0,
    lower: 10,
    strength: 100,
    size: 50,
    most: 0,
    sprite: 0x3e,
    faces: Faces::Angle,
    trail: 0,
    wind: 0,
    countdown: 5000,
    fuse: 0,
    collides: SOLID | WATER,
    bounce: 0,
    friction: 100,
};

const BAZOOKA: Row =
    Row { cries: false, shell: ROCKET, clusters: None, power: None, ahead: 14, highest: ONE, hand: LAUNCHER };

const MORTAR: Row = Row {
    cries: false,
    shell: Shell { strength: 0, size: 15, sprite: 0x40, wind: 0, ..ROCKET },
    clusters: Some(Clusters {
        count: 5,
        speed: 20,
        slower: 30,
        angle: None,
        spread: 40,
        // (Not 6.)
        shell: Shell { triggers: 0x863e, size: 15, most: 50, sprite: 0x42, trail: 20, wind: 0, ..ROCKET },
    }),
    power: Some(100),
    ahead: 14,
    highest: 0xfc00,
    hand: LAUNCHER,
};

const GRENADE: Row =
    Row { cries: true, shell: BOMB, clusters: None, power: None, ahead: 0, highest: ONE, hand: throwing(0x24c, 0x145) };

const CLUSTER_BOMB: Row = Row {
    cries: true,
    shell: Shell { lower: 0, strength: 0, size: 20, sprite: 0x41, ..BOMB },
    clusters: Some(Clusters {
        count: 5,
        speed: 30,
        slower: 30,
        angle: Some(0),
        spread: 45,
        shell: Shell {
            triggers: TOUCHED,
            lower: 0,
            size: 20,
            most: 50,
            sprite: 0x42,
            trail: 20,
            countdown: 0,
            fuse: 9000,
            ..BOMB
        },
    }),
    power: None,
    ahead: 0,
    highest: ONE,
    hand: throwing(0x24f, 0x148),
};

const BANANA: Shell = Shell { lower: 50, size: 75, sprite: 0x3f, bounce: 60, ..BOMB };

const BANANA_BOMB: Row = Row {
    cries: true,
    shell: BANANA,
    clusters: Some(Clusters {
        count: 5,
        speed: 45,
        slower: 30,
        angle: Some(0),
        spread: 25,
        shell: Shell { triggers: TOUCHED, lower: 0, most: 100, countdown: 0, fuse: 9000, ..BANANA },
    }),
    power: None,
    ahead: 0,
    highest: ONE,
    hand: throwing(0x252, 0x14b),
};

impl Weapon {
    pub const ALL: [Weapon; 5] =
        [Weapon::Bazooka, Weapon::Mortar, Weapon::Grenade, Weapon::ClusterBomb, Weapon::BananaBomb];

    pub fn row(self) -> &'static Row {
        match self {
            Weapon::Bazooka => &BAZOOKA,
            Weapon::Mortar => &MORTAR,
            Weapon::Grenade => &GRENADE,
            Weapon::ClusterBomb => &CLUSTER_BOMB,
            Weapon::BananaBomb => &BANANA_BOMB,
        }
    }
}
