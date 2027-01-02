//! The weapons' table: 0xa1dd08 + n * 0x1d4, `row(n)` = 0x43f080, with the scheme's part (0x460020) at the middle
//! power. Only what the weapons here use; offsets are the original's.

use crate::anim::REVERSED;
use crate::body::WATER;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::fixed::ONE;
use crate::flame::Fuel;
use crate::homing::Seek;

/// With its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Weapon {
    Bazooka = 1,
    HomingMissile = 2,
    Mortar = 3,
    HomingPigeon = 4,
    Grenade = 6,
    ClusterBomb = 7,
    BananaBomb = 8,
    BattleAxe = 9,
    Shotgun = 11,
    Handgun = 12,
    Uzi = 13,
    Minigun = 14,
    FirePunch = 16,
    DragonBall = 17,
    SuicideBomber = 19,
    Prod = 20,
    Dynamite = 21,
    Mine = 22,
    Sheep = 23,
    BlowTorch = 32,
    PneumaticDrill = 33,
    BaseballBat = 35,
    NinjaRope = 37,
    Bungee = 38,
    Parachute = 39,
    HolyHandGrenade = 43,
    PetrolBomb = 47,
    Skunk = 48,
    JetPack = 62,
    LowGravity = 63,
    FastWalk = 64,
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
    /// Wings, `Homing::phase`; with speed the next of four sprites.
    Flap = 3,
    /// Its own phase, `Animal::phase`.
    Walk = 6,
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
    /// ms it lies still after its fuse before it bursts. +0x9c, with +0x94 = 1.
    pub(crate) rest: i32,
    /// What else it collides with. +0xa8.
    pub(crate) collides: u32,
    /// Percent; 0: the player's. +0xac.
    pub bounce: i32,
    /// Percent of the scheme's. +0xb0.
    pub(crate) friction: i32,
    /// +0xa4 = 3.
    pub walk: Option<Walk>,
    /// Lit where it bursts. +0xf0 = 2, +0xf8..+0x104.
    pub(crate) fire: Option<Fuel>,
    /// +0xa4 = 1.
    pub seek: Option<Seek>,
}

/// Of a missile that walks: `animal`. Offsets as in `Shell`.
#[derive(Debug, PartialEq, Eq)]
pub struct Walk {
    /// Its hop, degrees from straight up. +0xc4.
    pub(crate) hop: i32,
    /// Px it is drawn higher. -(+0xd0).
    pub lift: i32,
    /// What its gas does a turn, and its sprite while it lets some go. +0xd8, +0xdc.
    pub gas: Option<(i32, usize)>,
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

/// A gun's +0x64, a blow's own: what it does to a worm (0x41b310, case 0x4c), a gun's also how it looks (0x43fea0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Prod = 1,
    /// Slides, does not tumble.
    Shotgun = 2,
    /// Each in a turn does less than the one before. The drill's, too.
    Minigun = 3,
    Handgun = 4,
    /// Its first landing hurts; so do `Prod`'s, `Ball`'s, `Bat`'s, `Uppercut`'s.
    Uzi = 5,
    Ball = 6,
    Bat = 7,
    /// As `Minigun`.
    Torch = 8,
    Uppercut = 9,
    /// Damage is percent of its health.
    Axe = 0xb,
}

/// Arguments of 0x41d470, `World::blow`.
#[derive(Debug, PartialEq, Eq)]
pub struct Blow {
    pub(crate) hit: Hit,
    /// Px from the worm to its middle.
    pub(crate) ahead: i32,
    /// Px from there to a body's middle, by axis.
    pub(crate) reach: [i32; 2],
    pub(crate) damage: i32,
    pub(crate) push: Push,
    /// Whom it hits.
    pub(crate) layers: u32,
    /// Shown where it hits; the engine's id.
    pub(crate) sprite: Option<usize>,
}

/// Power: tenths of px a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Push {
    /// The worm's aim.
    Aimed(i32),
    /// Degrees from straight up, forward.
    Up { angle: i32, power: i32 },
    /// Into the ground: 16.16.
    Down(i32),
}

/// Its words from row +0x34.
#[derive(Debug, PartialEq, Eq)]
pub struct FireBall {
    pub(crate) blow: Blow,
    /// ms. +0x4c.
    pub(crate) life: i32,
}

/// Its words from row +0x34.
#[derive(Debug, PartialEq, Eq)]
pub struct Torch {
    pub(crate) blow: Blow,
    /// ms. +0x40.
    pub(crate) life: i32,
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
    /// By itself, at an edge: `World::jump_bungee`. +0x30 = 7.
    Bungee,
    /// Opens by itself in a fall, or by fire in a jump.
    Parachute,
    // `melee`, row +0x2c = 4:
    /// At once. +0x30 = 2, 9.
    Blow(Blow),
    /// `State::Uppercut`; `rise`: percent. +0x30 = 1.
    Uppercut { blow: Blow, rise: i32 },
    /// +0x30 = 3.
    Ball(FireBall),
    /// `State::Chopping`. +0x30 = 0x12.
    Chop(Blow),
    /// `torch`. +0x30 = 0xb.
    Torch(Torch),
    /// `drill`; `life`: ms, +0x40. +0x30 = 8.
    Drill { blow: Blow, life: i32 },
    /// `State::Bursting`; size of its blast, +0x38, its gas's poison, +0x34. +0x30 = 5.
    Bomber { size: i32, poison: i32 },
    /// Sets this bit of `Team::on`, +0x38; costs no turn. +0x30 = 0x13.
    Utility(u32),
    /// `State::Jetting`; costs no turn. +0x34. +0x30 = 0x17.
    JetPack { fuel: i32 },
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
    /// Up, down and power are the player's. Else `hold` plays by itself, forward to raise it and backward to put it away.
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
    /// Played whole before the shot. 0x420c60.
    pub swing: Option<u32>,
    /// Played whole in `State::Thrown`. 0x41cfd0.
    pub after: Option<u32>,
    /// More ends like `hold`'s: what was played last, what puts it away. 0x925488.
    pub ends: &'static [(u32, u32)],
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

    /// Is put down ahead of the worm, also in a jump or on the rope. +0x2c = 2.
    pub(crate) fn laid(&self) -> bool {
        !self.hand.aims && matches!(self.load, Load::Missile(_) | Load::Mine)
    }

    /// Row +0x2c = 4 but the rope.
    pub(crate) fn melee(&self) -> bool {
        use Load::*;
        matches!(self.load, Blow(_) | Uppercut { .. } | Ball(_) | Chop(_) | Torch(_) | Drill { .. } | Bomber { .. } | Utility(_) | JetPack { .. })
    }

    /// 0x41fc60.
    pub(crate) fn utility(&self) -> Option<u32> {
        match self.load {
            Load::Utility(bit) => Some(bit),
            _ => None,
        }
    }

    /// The worm takes it in its hand. 0x41e100, 0x419130.
    pub(crate) fn held(&self) -> bool {
        !matches!(self.load, Load::Bungee | Load::Parachute)
    }

    /// The player's fuse counts.
    pub fn takes_fuse(&self) -> bool {
        self.shell().is_some_and(|s| s.fuse == 0)
    }

    /// Needs a target first: the cursor takes the player's keys until then. 0x458cc0.
    pub fn seeks(&self) -> bool {
        self.shell().is_some_and(|s| s.seek.is_some())
    }

    /// Has a crosshair.
    pub fn aims(&self) -> bool {
        self.hand.aims
    }

    pub fn takes_bounce(&self) -> bool {
        self.shell().is_some_and(|s| s.bounce == 0 && s.walk.is_none())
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

    /// What puts `id` away once it stands again, if that plays by itself. 0x925488.
    pub fn ended(&self, id: u32) -> Option<u32> {
        if !self.aims && self.hold == id {
            return Some(id | REVERSED);
        }
        self.ends.iter().find(|e| e.0 == id).map(|e| e.1)
    }

    /// `id` is one of those `lowered` and `ended` return.
    pub fn lowers(&self, id: u32) -> bool {
        id == self.raise | REVERSED || self.lower == Some(id) || self.ends.iter().any(|e| e.1 == id)
    }
}

/// Of `Team::on`.
pub(crate) const LOW_GRAVITY: u32 = 1;
pub(crate) const FAST_WALK: u32 = 2;

/// Land, worms, 5, 6, crates, 15. Neither mines nor graves nor missiles.
const TOUCHED: u32 = 0x867e;
/// Land, worms, 6, crates, 15. Neither mines nor missiles.
const SOLID: u32 = 0x865e;

/// Bit of `Shell::collides` that is no layer: each hit makes it smoke. 0x412960.
pub(crate) const SMOKES: u32 = 1 << 28;

/// As most are not.
const HAND: Hand =
    Hand { aims: true, hold: 0, raise: 0, cock: None, shot: None, lower: None, wait: 0, swing: None, after: None, ends: &[] };

const LAUNCHER: Hand = Hand { hold: 0x219, raise: 0x1c0, ..HAND };

const fn throwing(hold: u32, raise: u32) -> Hand {
    Hand { hold, raise, shot: Some(0x25b), lower: Some(0x1b7), wait: 5, ..HAND }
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
    rest: 0,
    collides: WATER,
    bounce: 1,
    friction: 0,
    walk: None,
    fire: None,
    seek: None,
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
    rest: 0,
    collides: SOLID | WATER,
    bounce: 0,
    friction: 100,
    walk: None,
    fire: None,
    seek: None,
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

const SEEKER: Hand = Hand { hold: 0x21f, raise: 0x1c6, ..HAND };

/// Tumbles until it steers.
const HOMING_MISSILE: Row = Row {
    load: Load::Missile(Shell {
        lower: 5,
        sprite: 0x47,
        faces: Faces::Angle,
        trail: 0,
        wind: 0,
        fuse: 10000,
        collides: 0,
        seek: Some(Seek {
            wait: 500,
            life: 3500,
            avoids: false,
            sprite: 0x46,
            faces: Faces::Flight,
            trail: 50,
            puff: (0x8e, 100),
        }),
        ..ROCKET
    }),
    hand: SEEKER,
    ..BAZOOKA
};

/// Water, too, sets it off; it is lost there.
const HOMING_PIGEON: Row = Row {
    load: Load::Missile(Shell {
        triggers: TOUCHED | WATER,
        lower: 25,
        size: 75,
        sprite: 0xba,
        faces: Faces::Flap,
        trail: 0,
        wind: 0,
        fuse: 10000,
        collides: 0,
        seek: Some(Seek {
            wait: 505,
            life: 4540,
            avoids: true,
            sprite: 0xba,
            faces: Faces::Flap,
            trail: 10,
            puff: (0x91, 20),
        }),
        ..ROCKET
    }),
    power: Some(33),
    hand: SEEKER,
    ..BAZOOKA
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

/// Bursts once it lies still.
const HOLY_HAND_GRENADE: Row = Row {
    load: Load::Missile(Shell {
        lower: 75,
        strength: 125,
        size: 100,
        sprite: 0x44,
        countdown: 3000,
        fuse: 3000,
        rest: 1800,
        collides: SOLID | WATER | SMOKES,
        bounce: 30,
        ..BOMB
    }),
    hand: throwing(0x258, 0x151),
    ..GRENADE
};

/// Bursts by touch, thrown as the grenade.
const PETROL_BOMB: Row = Row {
    load: Load::Missile(Shell {
        strength: 75,
        size: 15,
        sprite: 0x43,
        faces: Faces::Angle,
        trail: 0,
        wind: 0,
        friction: 100,
        fire: Some(Fuel { life: 4000, every: 100, spreads: 20, lasts: true }),
        ..ROCKET
    }),
    hand: throwing(0x255, 0x14e),
    ..GRENADE
};

const SHOTGUN: Row = gun(
    Gun { shots: 1, pause: 500, spread: 0, strength: 100, size: 25, hit: Hit::Shotgun },
    2,
    Hand { hold: 0x22b, raise: 0x1f7, cock: Some(0x22e), shot: Some(0x231), wait: 10, ..HAND },
);

const HANDGUN: Row = gun(
    Gun { shots: 6, pause: 500, spread: 10, strength: 50, size: 5, hit: Hit::Handgun },
    1,
    Hand { hold: 0x23a, raise: 0x200, shot: Some(0x23d), wait: 2, ..HAND },
);

const UZI: Row = gun(
    Gun { shots: 10, pause: 0, spread: 15, strength: 100, size: 5, hit: Hit::Uzi },
    1,
    Hand { hold: 0x240, raise: 0x1f4, shot: Some(0x243), wait: 2, ..HAND },
);

const MINIGUN: Row = gun(
    Gun { shots: 20, pause: 0, spread: 25, strength: 100, size: 5, hit: Hit::Minigun },
    1,
    Hand { hold: 0x246, raise: 0x203, shot: Some(0x249), ..HAND },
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
    hand: Hand { hold: 0x225, raise: 0x1ee, shot: Some(0x228), lower: Some(0x1f1), ..HAND },
};

/// No animations: it is never in hand.
const BUNGEE: Row = Row { load: Load::Bungee, lowest: 0, hand: Hand { aims: false, ..HAND }, ..NINJA_ROPE };

const PARACHUTE: Row = Row { load: Load::Parachute, ..BUNGEE };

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
        hand: Hand { aims: false, hold, raise: hold, shot: Some(0x25b), lower: Some(0x1b7), wait: 5, ..HAND },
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

/// Goes off by its fuse or by fire.
const ANIMAL: Shell = Shell { faces: Faces::Walk, collides: TOUCHED | WATER, bounce: 0, friction: 0, ..BOMB };

const SHEEP: Row = Row {
    retreat: 0,
    ..laid(
        Load::Missile(Shell {
            lower: 50,
            size: 75,
            sprite: 0xa4,
            fuse: 20000,
            walk: Some(Walk { hop: 25, lift: 10, gas: None }),
            ..ANIMAL
        }),
        false,
        0x163,
    )
};

/// Its burst is none, just another one that lets gas go.
const SKUNK: Row = Row {
    retreat: 0,
    clusters: Some(Clusters {
        count: 1,
        speed: 0,
        slower: 0,
        angle: Some(0),
        spread: 0,
        shell: Shell {
            lower: 0,
            size: 30,
            sprite: 0xb8,
            fuse: 10000,
            walk: Some(Walk { hop: 15, lift: 4, gas: Some((5, 0xb9)) }),
            ..ANIMAL
        },
    }),
    ..laid(
        Load::Missile(Shell {
            lower: 0,
            size: 0,
            sprite: 0xb8,
            fuse: 5000,
            walk: Some(Walk { hop: 15, lift: 4, gas: None }),
            ..ANIMAL
        }),
        false,
        0x169,
    )
};

const fn melee(load: Load, hand: Hand) -> Row {
    Row { retreat: 0, uses: 1, cries: false, load, clusters: None, power: None, ahead: 0, lowest: 0, highest: ONE, hand }
}

/// Plays by itself, no crosshair.
const fn tool(hold: u32) -> Hand {
    Hand { aims: false, hold, raise: hold, ..HAND }
}

const BATTLE_AXE: Row = melee(
    Load::Chop(Blow {
        hit: Hit::Axe,
        ahead: 20,
        reach: [28, 30],
        damage: 50,
        push: Push::Down(10 * ONE),
        layers: 0x8644,
        sprite: None,
    }),
    Hand { ends: &[(0x19c, 0x599), (0x1a2, 0x599)], ..tool(0x199) },
);

const FIRE_PUNCH: Row = melee(
    Load::Uppercut {
        blow: Blow {
            hit: Hit::Uppercut,
            ahead: 8,
            reach: [16, 30],
            damage: 30,
            push: Push::Up { angle: 30, power: 75 },
            layers: 0x834c,
            sprite: Some(0x5a),
        },
        rise: 100,
    },
    Hand { swing: Some(0x123), after: Some(0x127), ends: &[(0x127, 0x5a5)], ..tool(0x1a5) },
);

const DRAGON_BALL: Row = melee(
    Load::Ball(FireBall {
        blow: Blow {
            hit: Hit::Ball,
            ahead: 0,
            reach: [4, 20],
            damage: 30,
            push: Push::Up { angle: 60, power: 75 },
            layers: 0x870c,
            sprite: Some(0x5a),
        },
        life: 700,
    }),
    Hand { swing: Some(0x186), after: Some(0x189), ends: &[(0x189, 0x5a5), (0x18d, 0x5a5)], ..tool(0x1a5) },
);

const SUICIDE_BOMBER: Row = melee(Load::Bomber { size: 30, poison: 5 }, tool(0x154));

const JET_PACK: Row = melee(Load::JetPack { fuel: 30 }, Hand { swing: Some(0x157), ..tool(0x154) });

const LOW_GRAVITY_ROW: Row = melee(Load::Utility(LOW_GRAVITY), tool(0x154));

const FAST_WALK_ROW: Row = melee(Load::Utility(FAST_WALK), tool(0x154));

/// Hurts by the fall only.
const PROD: Row = melee(
    Load::Blow(Blow {
        hit: Hit::Prod,
        ahead: 6,
        reach: [12, 12],
        damage: 0,
        push: Push::Up { angle: 45, power: 30 },
        layers: 0x34c,
        sprite: None,
    }),
    Hand { swing: Some(0x179), ends: &[(0x179, 0x17c)], ..tool(0x176) },
);

const BLOW_TORCH: Row = Row {
    lowest: 0x5400,
    highest: 0xaa00,
    ..melee(
        Load::Torch(Torch {
            blow: Blow {
                hit: Hit::Torch,
                ahead: 12,
                reach: [12, 25],
                damage: 15,
                push: Push::Up { angle: 15, power: 30 },
                layers: 0x874c,
                sprite: None,
            },
            life: 5000,
        }),
        Hand { hold: 0x9a, raise: 0x13c, ..HAND },
    )
};

const PNEUMATIC_DRILL: Row = melee(
    Load::Drill {
        blow: Blow {
            hit: Hit::Minigun,
            ahead: 0,
            reach: [20, 20],
            damage: 15,
            push: Push::Up { angle: 60, power: 30 },
            layers: 0x874c,
            sprite: None,
        },
        life: 5000,
    },
    Hand { ends: &[(0x175, 0x572)], ..tool(0x172) },
);

const BASEBALL_BAT: Row = Row {
    lowest: 0x8000,
    highest: 0xd800,
    ..melee(
        Load::Blow(Blow {
            hit: Hit::Bat,
            ahead: 26,
            reach: [26, 30],
            damage: 30,
            push: Push::Aimed(125),
            layers: 0x874c,
            sprite: Some(0x5c),
        }),
        Hand { hold: 0x213, raise: 0x1ba, shot: Some(0x216), lower: Some(0x1bd), wait: 25, ..HAND },
    )
};

impl Weapon {
    pub const ALL: [Weapon; 31] = [
        Weapon::Bazooka,
        Weapon::HomingMissile,
        Weapon::Mortar,
        Weapon::HomingPigeon,
        Weapon::Grenade,
        Weapon::ClusterBomb,
        Weapon::BananaBomb,
        Weapon::BattleAxe,
        Weapon::Shotgun,
        Weapon::Handgun,
        Weapon::Uzi,
        Weapon::Minigun,
        Weapon::FirePunch,
        Weapon::DragonBall,
        Weapon::SuicideBomber,
        Weapon::Prod,
        Weapon::Dynamite,
        Weapon::Mine,
        Weapon::Sheep,
        Weapon::BlowTorch,
        Weapon::PneumaticDrill,
        Weapon::BaseballBat,
        Weapon::NinjaRope,
        Weapon::Bungee,
        Weapon::Parachute,
        Weapon::HolyHandGrenade,
        Weapon::PetrolBomb,
        Weapon::Skunk,
        Weapon::JetPack,
        Weapon::LowGravity,
        Weapon::FastWalk,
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
            37..=41 => 8,
            42..=46 => 9,
            47..=51 => 10,
            // Util, without a key.
            _ => 0,
        }
    }

    /// A turn may start with it unasked. +0x08.
    fn usual(self) -> bool {
        use Weapon::*;
        !matches!(
            self,
            HomingMissile
                | HomingPigeon
                | BananaBomb
                | Minigun
                | DragonBall
                | SuicideBomber
                | Prod
                | Dynamite
                | Mine
                | Sheep
                | BaseballBat
                | Bungee
                | Parachute
                | HolyHandGrenade
                | Skunk
                | JetPack
                | LowGravity
                | FastWalk
        )
    }

    /// Comes in crates of its own; can be on. 0x4588c0.
    pub fn utility(self) -> bool {
        (0x3e..=0x46).contains(&(self as usize))
    }

    /// By `Team::on`: cannot be taken again. 0x45b660.
    pub fn is_on(self, on: u32) -> bool {
        self.row().utility().is_some_and(|bit| on & bit != 0)
    }

    /// In a crate: how likely, against the others, and how many. 0: never. +0x20, +0x24, by the scheme's.
    pub(crate) fn supply(self) -> (i32, i32) {
        use Weapon::*;
        match self {
            Bazooka | Shotgun | Handgun | Uzi | FirePunch | DragonBall | Prod => (0, 0),
            // One of those that come apart from the others (0x458850), which are not ported otherwise.
            SuicideBomber => (0, 0),
            HomingPigeon | Minigun | HolyHandGrenade => (40, 1),
            Grenade | ClusterBomb | BlowTorch | NinjaRope => (20, 3),
            PetrolBomb => (20, 2),
            HomingMissile | Mortar | BananaBomb | BattleAxe | Dynamite | Mine | Sheep | PneumaticDrill | BaseballBat | Bungee | Parachute
            | Skunk => (20, 1),
            JetPack | LowGravity => (10, 1),
            FastWalk => (20, 1),
        }
    }

    pub fn row(self) -> &'static Row {
        match self {
            Weapon::Bazooka => &BAZOOKA,
            Weapon::HomingMissile => &HOMING_MISSILE,
            Weapon::Mortar => &MORTAR,
            Weapon::HomingPigeon => &HOMING_PIGEON,
            Weapon::Grenade => &GRENADE,
            Weapon::ClusterBomb => &CLUSTER_BOMB,
            Weapon::BananaBomb => &BANANA_BOMB,
            Weapon::BattleAxe => &BATTLE_AXE,
            Weapon::Shotgun => &SHOTGUN,
            Weapon::Handgun => &HANDGUN,
            Weapon::Uzi => &UZI,
            Weapon::Minigun => &MINIGUN,
            Weapon::FirePunch => &FIRE_PUNCH,
            Weapon::DragonBall => &DRAGON_BALL,
            Weapon::SuicideBomber => &SUICIDE_BOMBER,
            Weapon::Prod => &PROD,
            Weapon::Dynamite => &DYNAMITE,
            Weapon::Mine => &MINE,
            Weapon::Sheep => &SHEEP,
            Weapon::BlowTorch => &BLOW_TORCH,
            Weapon::PneumaticDrill => &PNEUMATIC_DRILL,
            Weapon::BaseballBat => &BASEBALL_BAT,
            Weapon::NinjaRope => &NINJA_ROPE,
            Weapon::Bungee => &BUNGEE,
            Weapon::Parachute => &PARACHUTE,
            Weapon::HolyHandGrenade => &HOLY_HAND_GRENADE,
            Weapon::PetrolBomb => &PETROL_BOMB,
            Weapon::Skunk => &SKUNK,
            Weapon::JetPack => &JET_PACK,
            Weapon::LowGravity => &LOW_GRAVITY_ROW,
            Weapon::FastWalk => &FAST_WALK_ROW,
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

    /// 0x426640.
    pub(crate) fn add(&mut self, weapon: Weapon, count: i32) {
        let left = &mut self.0[Self::index(weapon)];
        if *left >= 0 {
            *left += count;
        }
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
            .with(Weapon::HomingMissile, 1)
            .with(Weapon::Mortar, 5)
            .with(Weapon::HomingPigeon, 0)
            .with(Weapon::ClusterBomb, 3)
            .with(Weapon::BananaBomb, 0)
            .with(Weapon::BattleAxe, 2)
            .with(Weapon::Minigun, 0)
            .with(Weapon::SuicideBomber, 0)
            .with(Weapon::Dynamite, 1)
            .with(Weapon::Mine, 2)
            .with(Weapon::Sheep, 1)
            .with(Weapon::BlowTorch, 3)
            .with(Weapon::PneumaticDrill, 3)
            .with(Weapon::BaseballBat, 1)
            .with(Weapon::NinjaRope, 5)
            .with(Weapon::Bungee, 2)
            .with(Weapon::Parachute, 2)
            .with(Weapon::HolyHandGrenade, 0)
            .with(Weapon::PetrolBomb, 2)
            .with(Weapon::Skunk, 1)
            .with(Weapon::JetPack, 0)
            .with(Weapon::LowGravity, 0)
            .with(Weapon::FastWalk, 0)
    }
}
