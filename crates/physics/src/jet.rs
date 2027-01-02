//! The jet pack, `State::Jetting` (0x15): 0x416970, 0x416c10, 0x418ad0.

use crate::fixed::{ONE, mul};
use crate::weapon::Load;
use crate::world::World;
use crate::worm::State;

/// Px a tick, each way.
const FASTEST: i32 = 5 * ONE;
/// Of `Jet::thrust`, a tick.
const KINDLE: i32 = 0x4ccc;
const FADE: i32 = 0x1999;
/// `Jet::tilt` to the right.
const TILT: i32 = 0x38000;
/// Less by one for each 1.0 of the tilt.
const FLY: u32 = 0xb5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jet {
    /// Left, 16.16; shown whole. +0x234.
    pub fuel: i32,
    /// Runs after the facing; mirrored from 0 on. +0x238.
    pub tilt: i32,
    /// How strong the flames are: sideways, up. +0x240, +0x244.
    pub thrust: [i32; 2],
}

fn ease(from: i32, to: i32, part: i32, least: i32) -> i32 {
    let step = mul(to - from, part).abs().max(least);
    from + (to - from).clamp(-step, step)
}

impl World {
    /// Its animation stays until the next update. 0x416970.
    pub(crate) fn enter_jet(&mut self, i: usize) {
        let worm = self.worm(i);
        let Load::JetPack { fuel } = worm.weapon.row().load else { return };
        worm.jet = Jet { fuel: fuel * ONE, tilt: worm.facing * TILT, thrust: [0, 0] };
    }

    /// Keys: left, right, up, down. 0x416c10.
    pub(crate) fn steer_jet(&mut self, i: usize, [left, right, up, down]: [bool; 4]) {
        let lift = self.gravity * 5 / 3;
        let worm = self.worm(i);
        let mut push = [0, 0];
        if left != right {
            worm.facing = if left { -1 } else { 1 };
            push[0] = worm.facing * (lift / 2);
            worm.jet.thrust[0] = (worm.jet.thrust[0] + KINDLE).min(ONE);
        }
        if up && !down {
            push[1] = -lift;
            worm.jet.thrust[1] = (worm.jet.thrust[1] + KINDLE).min(ONE);
        }
        let body = &mut self.bodies[i];
        body.impulse(push);
        body.speed = body.speed.map(|v| v.clamp(-FASTEST, FASTEST));
    }

    /// 0x418ad0.
    pub(crate) fn jet(&mut self, i: usize) {
        let worm = self.worm(i);
        let jet = &mut worm.jet;
        jet.tilt = ease(jet.tilt, worm.facing * TILT, FADE, ONE);
        worm.anim.clear();
        worm.anim.push(FLY - ((jet.tilt.abs() - 0x8000).max(0) >> 16) as u32);
        jet.fuel = (jet.fuel - (jet.thrust[0] + jet.thrust[1]) / 10).max(0);
        let empty = jet.fuel == 0;
        jet.thrust = jet.thrust.map(|t| ease(t, 0, FADE, FADE));
        if empty {
            self.set_state(i, State::Standing);
        }
    }
}
