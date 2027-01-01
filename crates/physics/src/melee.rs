//! What a worm does to those beside it: no missiles, at most the dragon ball (`Task_FireBall`, 0x448db0, update 0x449100).
//! Left out: the suicide bomber's gas (`Task_Gass`, 0x44c8b0).

use crate::body::{Body, layer};
use crate::fixed::{ONE, cos, sin};
use crate::missile::TICK_MS;
use crate::shape;
use crate::weapon::{Blow, FireBall, Load, Push};
use crate::world::{Event, Puff, World};
use crate::worm::State;

/// Of an uppercut's start, at 100 %.
const RISE: i32 = 6 * ONE;
/// Px a tick.
const BALL_SPEED: i32 = 6;
/// From the worm, px. 0x41e6b0.
const BALL_START: [i32; 2] = [4, -3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ball {
    /// Never reused, also not by bodies.
    pub id: u32,
    /// +0x34.
    pub at: [i32; 2],
    /// -1: left. +0x6c.
    pub facing: i32,
    /// Loops. +0x3c.
    pub phase: i32,
    /// ms. +0x58.
    life: i32,
    blow: &'static Blow,
    pub(crate) gone: bool,
}

impl Push {
    /// `aim`: unit vector.
    fn speed(&self, facing: i32, aim: [i32; 2]) -> [i32; 2] {
        match *self {
            Push::Aimed(power) => aim.map(|a| a * power / 10),
            Push::Up { angle, power } => {
                let angle = angle * ONE / 360;
                [sin(angle) * power / 10 * facing, cos(angle) * power / -10]
            }
            Push::Down(speed) => [0, speed],
        }
    }
}

impl World {
    /// 0x41d470 with its last argument 1: only what rests, and not worm `i`, which is at `at`.
    pub(crate) fn blow(&mut self, i: usize, at: [i32; 2], blow: &Blow) {
        let facing = self.worm(i).facing;
        self.blow_to(i, at, facing, blow);
    }

    /// `facing`: where to, instead of the worm's.
    pub(crate) fn blow_to(&mut self, i: usize, at: [i32; 2], facing: i32, blow: &Blow) {
        let worm = self.worm(i);
        let aim = worm.direction(worm.aim);
        let push = blow.push.speed(facing, aim);
        let at = [at[0] + blow.ahead * facing * ONE, at[1]];
        for j in self.in_order() {
            let body = &self.bodies[j];
            if j == i || body.moving() || !reaches(blow, at, body) {
                continue;
            }
            self.strike_one(j, blow.hit, blow.damage, push);
            if let Some(sprite) = blow.sprite {
                self.events.push(Event::Struck { at, sprite });
            }
        }
    }

    /// 0x421020.
    pub(crate) fn enter_uppercut(&mut self, i: usize) {
        let Load::Uppercut { rise, .. } = self.worm(i).weapon.row().load else { return };
        self.bodies[i].speed = [0, -RISE * rise / 100];
        self.punch_hole(i);
    }

    /// Where it will be.
    fn punch_hole(&mut self, i: usize) {
        let Body { at: [x, y], speed: [_, vy], .. } = self.bodies[i];
        if vy < 0 {
            self.carve(shape::PUNCHED, [x >> 16, (y + vy >> 16) - 2]);
        }
    }

    /// `hole`: index of `shapes`.
    pub(crate) fn carve(&mut self, hole: usize, [x, y]: [i32; 2]) {
        let hole = &self.shapes[hole];
        self.events.extend(self.land.carve(&hole.mask, hole.origin, x, y).map(Event::Dug));
    }

    /// Hits on the way up only. 0x4210b0.
    pub(crate) fn uppercut(&mut self, i: usize) {
        let Body { at, speed: [_, vy], .. } = self.bodies[i];
        let moving = self.bodies[i].moving();
        let worm = self.worm(i);
        if vy >= 0 {
            worm.sink_from_uppercut();
        }
        if !moving {
            self.set_state(i, State::Thrown);
        } else if vy < 0 {
            self.events.push(Event::Smoke { at, puff: Puff::Uppercut, count: 1 });
            if let Load::Uppercut { blow, .. } = &self.worm(i).weapon.row().load {
                self.blow(i, at, blow);
            }
            self.punch_hole(i);
        }
    }

    /// The worm is gone with it: no dying, no grave. 0x41d2c0.
    pub(crate) fn burst_worm(&mut self, i: usize, size: i32) {
        let at = self.bodies[i].at;
        let worm = self.worm(i);
        worm.hurt(worm.health);
        self.bodies[i].gone = true;
        self.explode(at, size, 100);
    }

    /// 0x41f890.
    pub(crate) fn throw_ball(&mut self, i: usize, ball: &'static FireBall) {
        let at = self.bodies[i].at;
        let facing = self.worm(i).facing;
        let at = [at[0] + BALL_START[0] * facing * ONE, at[1] + BALL_START[1] * ONE];
        let id = self.new_id();
        self.balls.push(Ball { id, at, facing, phase: 0, life: ball.life, blow: &ball.blow, gone: false });
    }

    /// Message 3, in one row with the missiles. (That it ends 32 px outside the view's range is left out: it can't get there.)
    pub(crate) fn update_balls(&mut self) {
        for n in 0..self.balls.len() {
            let ball = &mut self.balls[n];
            ball.phase += 0x1999;
            ball.at[0] += BALL_SPEED * ball.facing * ONE;
            ball.life = (ball.life - TICK_MS).max(0);
            let Ball { at, facing, life, blow, .. } = *ball;
            if life == 0 || self.ball_hits(at, facing, blow) || self.land.solid(at[0] >> 16, at[1] >> 16) {
                self.balls[n].gone = true;
                self.events.extend(blow.sprite.map(|sprite| Event::Struck { at, sprite }));
            } else {
                self.stir();
            }
        }
    }

    /// The first within reach, also one that moves. 0x448f60.
    fn ball_hits(&mut self, at: [i32; 2], facing: i32, blow: &Blow) -> bool {
        let Some(j) = self.in_order().into_iter().find(|&j| reaches(blow, at, &self.bodies[j])) else { return false };
        self.strike_one(j, blow.hit, blow.damage, blow.push.speed(facing, [0, 0]));
        true
    }
}

fn reaches(blow: &Blow, at: [i32; 2], body: &Body) -> bool {
    let close = |k: usize| at[k].wrapping_sub(body.at[k]).wrapping_abs() < blow.reach[k] * ONE;
    !body.gone && body.layer != layer::LAND && blow.layers & 1 << body.layer != 0 && close(0) && close(1)
}
