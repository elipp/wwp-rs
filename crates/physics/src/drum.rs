//! `Task_OilDrum` (0x40df30, update 0x40e4e0). Offsets are the original's.

use crate::body::{Body, Kind, layer};
use crate::fixed::ONE;
use crate::flame::Fuel;
use crate::shape;
use crate::weapon::Hit;
use crate::world::World;

/// Land, standing worms, those that act, crates and water. Not each other.
const COLLIDES: u32 = 0x10060e;
const SIZE: i32 = 50;
const FUEL: Fuel = Fuel { life: 5000, every: 100, spreads: 15, lasts: false };
/// Of its four flames, each way.
const SPEED: i32 = 8 * ONE;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drum {
    /// What flames and shotguns did to it. +0x104.
    pub heat: i32,
    /// At its next update. +0xf8.
    pub(crate) burst: bool,
    /// It was in the water: nothing sets it off. +0xfc.
    sunk: bool,
}

impl Drum {
    /// Of heat. +0x108.
    pub const MOST: i32 = 50;
}

impl World {
    /// On the ground below.
    pub fn spawn_drum(&mut self, at: [i32; 2]) -> u32 {
        let id = self.spawn(Body {
            kind: Kind::Drum(Drum::default()),
            collides: 1 << layer::LAND,
            bounce: [0, ONE / 2],
            ..Body::new(layer::DRUM, shape::DRUM)
        });
        let i = self.bodies.len() - 1;
        self.place(i, at);
        self.bodies[i].collides = COLLIDES;
        let mut below = at;
        while below[1] >> 16 < self.water && self.place(i, below) {
            below[1] += ONE;
        }
        id
    }

    /// 0x40e4e0, case 0x4c. It is not pushed.
    pub(crate) fn drum_is_shot(&mut self, i: usize, hit: Hit, damage: i32) {
        let Kind::Drum(drum) = &mut self.bodies[i].kind else { return };
        if drum.sunk {
            return;
        }
        if hit == Hit::Shotgun {
            drum.heat += damage;
            drum.burst |= drum.heat >= Drum::MOST;
        } else {
            drum.burst = true;
        }
    }

    /// Message 3, in one row with the missiles.
    pub(crate) fn update_drum(&mut self, i: usize) {
        let depth = self.depth();
        let body = &mut self.bodies[i];
        let (at, moving) = (body.at, body.moving());
        let Kind::Drum(drum) = &mut body.kind else { return };
        if body.in_water {
            drum.sunk = true;
            // (Still collides: the original's set_collides(WATER) at 0x40e5d8 is never reached.)
            body.immune = true;
        }
        body.gone = drum.burst || at[1] >> 16 >= depth;
        let bursts = drum.burst && at[1] >> 16 < depth;
        if moving {
            self.stir();
        }
        if bursts {
            // 0x40e280.
            self.explode(at, SIZE, 100);
            for speed in [[-SPEED, -SPEED], [SPEED, -SPEED], [-SPEED, SPEED], [SPEED, SPEED]] {
                self.light(at, speed, 0, FUEL);
            }
        }
    }
}
