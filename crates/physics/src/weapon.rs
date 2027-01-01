//! The weapons' table: 0xa1dd08 + n * 0x1d4, `row(n)` = 0x43f080, with the scheme's part (0x460020) at the middle
//! power. Only what the weapons here use; offsets are the original's.

use crate::anim::REVERSED;
use crate::body::WATER;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::fixed::ONE;

/// With its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Weapon {
    Bazooka = 1,
    Mortar = 3,
    Grenade = 6,
    ClusterBomb = 7,
    BananaBomb = 8,
    Shotgun = 11,
    Handgun = 12,
    Uzi = 13,
    Minigun = 14,
    Dynamite = 21,
    Mine = 22,
    NinjaRope = 37,
}

/// What a missile's sprite shows. +0x64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// How far its fuse is.
    Fuse = 0,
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

/// Offsets of the row; 0x41f410. One bullet a shot.
#[derive(Debug, PartialEq, Eq)]
pub struct Gun {
    /// Shots of one pull. +0x38.
    pub(crate) shots: i32,
    /// ms from one to the next, on top of the animations'. +0x3c.
    pub(crate) pause: i32,
    /// Degrees, all of it. +0x40.
    pub(crate) spread: i32,
    /// Percent, of the push only. +0x54.
    pub(crate) strength: i32,
    /// Of the crater, and the damage. +0x58.
    pub(crate) size: i32,
    pub hit: Hit,
}

/// +0x64: what the hit does to a worm (0x41b310, case 0x4c) and how it looks (0x43fea0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Slides, does not tumble.
    Shotgun = 2,
    /// Each in a turn does less than the one before.
    Minigun = 3,
    Handgun = 4,
    /// Its first landing hurts.
    Uzi = 5,
}

/// Row 0x25's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// In the air, after the first; < 0: no limit. +0x34.
    pub(crate) shots: i32,
    /// Percent of 420 px. +0x35.
    pub(crate) length: i32,
    /// On the speed, a tick; code in the original (0x417bd0), by +0x36: 0xfeb8 if that is 0.
    pub(crate) drag: i32,
}

#[derive(Debug)]
pub enum Load {
    Missile(Shell),
    Gun(Gun),
    /// `mine`.
    Mine,
    /// `World::line`.
    Rope,
}

#[derive(Debug)]
pub struct Row {
    /// s; the greater of it and the scheme's counts. +0x18.
    pub(crate) retreat: i32,
    /// Pulls a turn. +0x10.
    pub(crate) uses: i32,
    /// Its thrower says something before it bursts. +0x40.
    pub(crate) cries: bool,
    pub load: Load,
    pub clusters: Option<Clusters>,
    /// Percent; fires with it at once. `None`: by holding fire. +0x3c.
    pub(crate) power: Option<i32>,
    /// Px from the worm to its start. 0x41e6b0.
    pub(crate) ahead: i32,
    /// 0x41eb80, 0x4206e0.
    pub(crate) lowest: i32,
    pub(crate) highest: i32,
    pub(crate) hand: Hand,
}

/// Animations of the worm that holds it; code in the original.
#[derive(Debug)]
pub(crate) struct Hand {
    /// Up, down and power are the player's. `false` for what is put down (row +0x2c = 2): ahead of the worm, also in a jump
    /// or on the rope; `hold` then plays by itself, forward to raise it and backward to put it away.
    pub aims: bool,
    /// Phase: the aim. 0x41e300.
    pub hold: u32,
    /// Backward: put away. 0x4206e0.
    pub raise: u32,
    /// Before the shot. 0x420c60.
    pub cock: Option<u32>,
    /// Right after the shot. 0x41cfd0.
    pub shot: Option<u32>,
    /// Puts `shot` away; `None`: `hold` comes back first. 0x420f80.
    pub lower: Option<u32>,
    /// Updates in `State::Thrown`. 0x41cfd0.
    pub wait: i32,
}

impl Row {
    pub fn shell(&self) -> Option<&Shell> {
        match &self.load {
            Load::Missile(shell) => Some(shell),
            _ => None,
        }
    }

    pub fn gun(&self) -> Option<&Gun> {
        match &self.load {
            Load::Gun(gun) => Some(gun),
            _ => None,
        }
    }

    /// The player's fuse counts.
    pub fn takes_fuse(&self) -> bool {
        self.shell().is_some_and(|s| s.fuse == 0)
    }

    /// Has a crosshair.
    pub fn aims(&self) -> bool {
        self.hand.aims
    }

    pub fn takes_bounce(&self) -> bool {
        self.shell().is_some_and(|s| s.bounce == 0)
    }
}

impl Hand {
    /// What puts it away from animation `id`, if that is one of its. 0x9255c8.
    pub fn lowered(&self, id: u32) -> Option<u32> {
        match self.shot {
            _ if id == self.hold && self.aims => Some(self.raise | REVERSED),
            shot if shot == Some(id) => self.lower,
            _ => None,
        }
    }

    /// `id` is one of those `lowered` returns.
    pub fn lowers(&self, id: u32) -> bool {
        id == self.raise | REVERSED || self.lower == Some(id)
    }
}

/// Land, worms, 5, 6, crates, 15. Neither mines nor graves nor missiles.
const TOUCHED: u32 = 0x867e;
/// Land, worms, 6, crates, 15. Neither mines nor missiles.
const SOLID: u32 = 0x865e;

const LAUNCHER: Hand = Hand { aims: true, hold: 0x219, raise: 0x1c0, cock: None, shot: None, lower: None, wait: 0 };

const fn throwing(hold: u32, raise: u32) -> Hand {
    Hand { aims: true, hold, raise, cock: None, shot: Some(0x25b), lower: Some(0x1b7), wait: 5 }
}

const fn gun(gun: Gun, uses: i32, hand: Hand) -> Row {
    Row { retreat: 0, uses, cries: false, load: Load::Gun(gun), clusters: None, power: None, ahead: 0, lowest: 0, highest: ONE, hand }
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

const BAZOOKA: Row = Row {
    retreat: 0,
    uses: 1,
    cries: false,
    load: Load::Missile(ROCKET),
    clusters: None,
    power: None,
    ahead: 14,
    lowest: 0,
    highest: ONE,
    hand: LAUNCHER,
};

const MORTAR: Row = Row {
    retreat: 0,
    uses: 1,
    cries: false,
    load: Load::Missile(Shell { strength: 0, size: 15, sprite: 0x40, wind: 0, ..ROCKET }),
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
    lowest: 0,
    highest: 0xfc00,
    hand: LAUNCHER,
};

const GRENADE: Row = Row {
    retreat: 0,
    uses: 1,
    cries: true,
    load: Load::Missile(BOMB),
    clusters: None,
    power: None,
    ahead: 0,
    lowest: 0,
    highest: ONE,
    hand: throwing(0x24c, 0x145),
};

const CLUSTER_BOMB: Row = Row {
    retreat: 0,
    uses: 1,
    cries: true,
    load: Load::Missile(Shell { lower: 0, strength: 0, size: 20, sprite: 0x41, ..BOMB }),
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
    lowest: 0,
    highest: ONE,
    hand: throwing(0x24f, 0x148),
};

const BANANA: Shell = Shell { lower: 50, size: 75, sprite: 0x3f, bounce: 60, ..BOMB };

const BANANA_BOMB: Row = Row {
    retreat: 0,
    uses: 1,
    cries: true,
    load: Load::Missile(BANANA),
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
    lowest: 0,
    highest: ONE,
    hand: throwing(0x252, 0x14b),
};

const SHOTGUN: Row = gun(
    Gun { shots: 1, pause: 500, spread: 0, strength: 100, size: 25, hit: Hit::Shotgun },
    2,
    Hand { aims: true, hold: 0x22b, raise: 0x1f7, cock: Some(0x22e), shot: Some(0x231), lower: None, wait: 10 },
);

const HANDGUN: Row = gun(
    Gun { shots: 6, pause: 500, spread: 10, strength: 50, size: 5, hit: Hit::Handgun },
    1,
    Hand { aims: true, hold: 0x23a, raise: 0x200, cock: None, shot: Some(0x23d), lower: None, wait: 2 },
);

const UZI: Row = gun(
    Gun { shots: 10, pause: 0, spread: 15, strength: 100, size: 5, hit: Hit::Uzi },
    1,
    Hand { aims: true, hold: 0x240, raise: 0x1f4, cock: None, shot: Some(0x243), lower: None, wait: 2 },
);

const MINIGUN: Row = gun(
    Gun { shots: 20, pause: 0, spread: 25, strength: 100, size: 5, hit: Hit::Minigun },
    1,
    Hand { aims: true, hold: 0x246, raise: 0x203, cock: None, shot: Some(0x249), lower: None, wait: 0 },
);

/// The scheme's power 3; the built-in default, 2, has 1 shot, 90 %.
pub(crate) const LINE: Line = Line { shots: 3, length: 100, drag: 0xfc28 };

const NINJA_ROPE: Row = Row {
    retreat: 0,
    uses: 1,
    cries: false,
    load: Load::Rope,
    clusters: None,
    power: None,
    ahead: 0,
    lowest: 0x8000,
    highest: ONE,
    hand: Hand { aims: true, hold: 0x225, raise: 0x1ee, cock: None, shot: Some(0x228), lower: Some(0x1f1), wait: 0 },
};

const fn laid(load: Load, cries: bool, hold: u32) -> Row {
    Row {
        retreat: 5,
        uses: 1,
        cries,
        load,
        clusters: None,
        power: Some(5),
        ahead: 0,
        lowest: 0,
        highest: ONE,
        hand: Hand { aims: false, hold, raise: hold, cock: None, shot: Some(0x25b), lower: Some(0x1b7), wait: 5 },
    }
}

const DYNAMITE: Row = laid(
    Load::Missile(Shell {
        lower: 50,
        size: 75,
        sprite: 0x59,
        faces: Faces::Fuse,
        fuse: 5000,
        bounce: 30,
        friction: 0,
        ..BOMB
    }),
    true,
    0x15a,
);

const MINE: Row = laid(Load::Mine, false, 0x190);

impl Weapon {
    pub const ALL: [Weapon; 12] = [
        Weapon::Bazooka,
        Weapon::Mortar,
        Weapon::Grenade,
        Weapon::ClusterBomb,
        Weapon::BananaBomb,
        Weapon::Shotgun,
        Weapon::Handgun,
        Weapon::Uzi,
        Weapon::Minigun,
        Weapon::Dynamite,
        Weapon::Mine,
        Weapon::NinjaRope,
    ];

    /// The weapon panel's row and F key; in it they are by number. +0x04, 0x4305d0.
    pub fn panel(self) -> usize {
        match self as usize {
            1..=5 => 1,
            6..=10 => 2,
            11..=15 => 3,
            16..=20 => 4,
            21..=26 => 5,
            27..=31 => 6,
            32..=36 => 7,
            _ => 8,
        }
    }

    /// A turn may start with it unasked. +0x08.
    fn usual(self) -> bool {
        !matches!(self, Weapon::BananaBomb | Weapon::Minigun | Weapon::Dynamite | Weapon::Mine)
    }

    pub fn row(self) -> &'static Row {
        match self {
            Weapon::Bazooka => &BAZOOKA,
            Weapon::Mortar => &MORTAR,
            Weapon::Grenade => &GRENADE,
            Weapon::ClusterBomb => &CLUSTER_BOMB,
            Weapon::BananaBomb => &BANANA_BOMB,
            Weapon::Shotgun => &SHOTGUN,
            Weapon::Handgun => &HANDGUN,
            Weapon::Uzi => &UZI,
            Weapon::Minigun => &MINIGUN,
            Weapon::Dynamite => &DYNAMITE,
            Weapon::Mine => &MINE,
            Weapon::NinjaRope => &NINJA_ROPE,
        }
    }
}

/// What a team has left of each. Records + 0x212c.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<Weapon, i32>", into = "BTreeMap<Weapon, i32>")]
pub struct Stock([i32; Weapon::ALL.len()]);

impl Stock {
    pub const UNLIMITED: i32 = -1;

    pub fn unlimited() -> Self {
        Self([Self::UNLIMITED; Weapon::ALL.len()])
    }

    fn index(weapon: Weapon) -> usize {
        Weapon::ALL.iter().position(|&w| w == weapon).expect("all are in it")
    }

    /// `UNLIMITED`, else how many. 0x426530.
    pub fn of(&self, weapon: Weapon) -> i32 {
        self.0[Self::index(weapon)]
    }

    pub fn has(&self, weapon: Weapon) -> bool {
        self.of(weapon) != 0
    }

    pub fn with(mut self, weapon: Weapon, count: i32) -> Self {
        self.0[Self::index(weapon)] = count;
        self
    }

    /// 0x426680.
    pub(crate) fn spend(&mut self, weapon: Weapon) {
        let left = &mut self.0[Self::index(weapon)];
        *left -= (*left > 0) as i32;
    }

    /// Of a row of the panel, by number. 0x451870.
    pub fn row(&self, panel: usize) -> impl Iterator<Item = Weapon> {
        Weapon::ALL.into_iter().filter(move |&w| w.panel() == panel && self.has(w))
    }

    /// Instead of one that is used up. 0x44e100.
    pub(crate) fn first(&self) -> Option<Weapon> {
        let has = || Weapon::ALL.into_iter().filter(|&w| self.has(w));
        has().find(|w| w.usual()).or(has().next())
    }
}

/// Of weapons not in it, the default's.
impl From<BTreeMap<Weapon, i32>> for Stock {
    fn from(counts: BTreeMap<Weapon, i32>) -> Self {
        counts.into_iter().fold(Self::default(), |stock, (weapon, count)| stock.with(weapon, count))
    }
}

impl From<Stock> for BTreeMap<Weapon, i32> {
    fn from(stock: Stock) -> Self {
        Weapon::ALL.into_iter().map(|w| (w, stock.of(w))).collect()
    }
}

/// `w2.exe`'s resource 195.
impl Default for Stock {
    fn default() -> Self {
        Self::unlimited()
            .with(Weapon::Mortar, 5)
            .with(Weapon::ClusterBomb, 3)
            .with(Weapon::BananaBomb, 0)
            .with(Weapon::Minigun, 0)
            .with(Weapon::Dynamite, 1)
            .with(Weapon::Mine, 2)
            .with(Weapon::NinjaRope, 5)
    }
}
