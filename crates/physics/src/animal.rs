//! Missiles that walk: the sheep, the skunk. Kind 3 of `Task_Missile` (row +0xa4): 0x4133a0, walk 0x4123e0, gas 0x412300.
//! The super sheep's flight (0x412f60) is not ported.

use crate::body::{Kind, Side, WATER, layer};
use crate::fixed::{ONE, cos, mul, sin};
use crate::weapon::Walk;
use crate::world::{Climb, World};
use crate::worm::State;

/// A tick. +0xb0 percent of it, 100.
const STEP: i32 = 2 * ONE;
/// Px up or down in a step. +0xb4.
const CLIMB: i32 = 4;
/// Of a hop, percent. +0xc8.
const HOP: i32 = 100;
/// Hops if this is not free: px ahead, up. And only if the last one, above it, is.
const AHEAD: [[i32; 2]; 2] = [[60, 8], [30, 0]];
const ABOVE: i32 = 48;
/// Let go in a jump: degrees, percent.
const THROWN: [i32; 2] = [40, 25];
/// ms the fuse has left at most once the turn is over.
const LATE: i32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animal {
    /// +0x3dc.
    pub facing: i32,
    /// Of its looks, 0..=0xffff; a tick's step. +0x3f0, +0x128 / 25.
    pub phase: i32,
    step: i32,
    /// Had no update yet. +0x394.
    fresh: bool,
    /// Lets gas go. +0x3b8.
    pub loose: bool,
    /// Fire sets it off. +0x338.
    pub obeys: bool,
    /// The worm it is from.
    pub(crate) by: Option<u32>,
}

impl Animal {
    pub(crate) fn new(at: [i32; 2], speed: [i32; 2], by: Option<u32>) -> Self {
        let step = ((at[0].wrapping_add(at[1]) / 256 & 0xffff) / 20 + ONE) / 25;
        let facing = if speed[0] < 0 { -1 } else { 1 };
        Self { facing, phase: 0, step, fresh: true, loose: false, obeys: true, by }
    }
}

impl World {
    fn animal(&mut self, i: usize) -> &mut Animal {
        match &mut self.bodies[i].kind {
            Kind::Missile(missile) => missile.animal.as_mut().expect("its shell walks"),
            _ => unreachable!("only missiles walk"),
        }
    }

    /// One that fire sets off.
    pub(crate) fn obeys(&self, team: Option<usize>) -> bool {
        self.bodies.iter().any(|b| {
            matches!(&b.kind, Kind::Missile(m) if !b.gone && m.team == team && m.animal.is_some_and(|a| a.obeys))
        })
    }

    /// Message 0x2d: bursts in this tick's update.
    pub(crate) fn set_off(&mut self, team: Option<usize>) {
        for body in self.bodies.iter_mut().filter(|b| !b.in_water) {
            if let Kind::Missile(missile) = &mut body.kind
                && missile.team == team
                && missile.animal.is_some_and(|a| a.obeys)
            {
                missile.due = true;
            }
        }
    }

    /// Part of `update_missile`.
    pub(crate) fn update_animal(&mut self, i: usize) {
        let Kind::Missile(missile) = &self.bodies[i].kind else { return };
        let (walk, team) = (missile.shell().walk.as_ref().expect("its shell walks"), missile.team);
        // 0x4133a0.
        if let Some(team) = team {
            let by = self.animal(i).by.and_then(|id| self.find(id));
            self.take_crate(self.bodies[i].at, team, by);
        }
        self.amble(i, walk);
        if let Some((poison, _)) = walk.gas {
            let Animal { facing, loose, .. } = *self.animal(i);
            let body = &self.bodies[i];
            // (Once it is sunk, it stops.)
            if loose && body.collides != WATER {
                self.spawn_gas([body.at[0] - facing * 4 * ONE, body.at[1] + 4 * ONE], poison);
            }
            self.animal(i).loose = true;
        }
        let in_water = self.bodies[i].in_water;
        let over = team.is_some_and(|team| !self.worms_mut().any(|(_, w)| w.team == team && w.selected));
        if let Kind::Missile(missile) = &mut self.bodies[i].kind
            && let Some(animal) = &mut missile.animal
        {
            animal.phase = animal.phase + animal.step & 0xffff;
            animal.fresh = false;
            if animal.obeys && over {
                missile.fuse = missile.fuse.min(LATE);
                animal.obeys = false;
            }
            animal.obeys &= !in_water;
        }
    }

    /// 0x411fa0.
    fn hop(&mut self, i: usize, [angle, percent]: [i32; 2]) {
        let power = ((self.random() & 0xffff) as i32 + 0x28000) * percent * 2 / 100;
        let angle = angle * ONE / 360;
        let facing = self.animal(i).facing;
        self.bodies[i].impulse([facing * mul(sin(angle), power), -mul(cos(angle), power)]);
    }

    /// 0x4123e0.
    fn amble(&mut self, i: usize, walk: &Walk) {
        let Animal { fresh, by, .. } = *self.animal(i);
        let thrower = by.and_then(|id| self.find(id)).and_then(|w| self.bodies[w].worm());
        if fresh && thrower.is_some_and(|w| matches!(w.state, State::Crouching | State::Jumping)) {
            self.hop(i, THROWN);
            return;
        }
        if self.bodies[i].moving() {
            return;
        }
        let from = self.bodies[i].at;
        let mut at = from;
        let step = STEP * self.animal(i).facing;
        let way = self.climb(i, &mut at, step, CLIMB);
        if way != Climb::Blocked {
            self.place(i, at);
        } else {
            self.animal(i).facing *= -1;
        }
        let mut hops = way != Climb::Step;
        if at[1] >> 16 >= self.water {
            at[1] = (self.water - 1) * ONE;
            hops = true;
        }
        hops |= (at[1] - from[1]).abs() >= 4 * ONE;
        // (Looks by going there.)
        let facing = self.animal(i).facing;
        hops |= !AHEAD.iter().all(|[dx, up]| self.place(i, [at[0] + facing * dx * ONE, at[1] - up * ONE]));
        hops = hops && self.place(i, [at[0], at[1] - ABOVE * ONE]);
        let collides = std::mem::replace(&mut self.bodies[i].collides, 1 << layer::LAND);
        self.place(i, at);
        self.bodies[i].collides = collides;
        if hops {
            self.hop(i, [walk.hop, HOP]);
        }
    }

    /// Of 0x412c50, before the bounce: `true`: it stands, there is none.
    pub(crate) fn animal_lands(&mut self, i: usize) -> bool {
        let [x, y] = self.bodies[i].at;
        if !self.place(i, [x, y + ONE]) {
            self.bodies[i].speed = [0, 0];
            return true;
        }
        self.place(i, [x, y]);
        false
    }

    /// Of 0x412c50, after it; `vx`: before it.
    pub(crate) fn animal_bounced(&mut self, i: usize, vx: i32, side: Side) {
        if self.random() & 0xf000_0000 == 0 && side.axis() == 0 {
            self.animal(i).facing = if vx < 0 { -1 } else { 1 };
        }
    }
}
