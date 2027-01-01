//! Poisonous gas (`Task_Gass`, 0x44c8b0, update 0x44cc30) and what it does to worms.

use crate::fixed::{ONE, mul};
use crate::world::World;
use crate::worm::Worm;

/// Of a suicide bomber. 0x41d2c0.
const CLOUDS: i32 = 20;
/// A tick.
const RISE: i32 = -0x2666;
const DRAG: i32 = 0xf333;
/// Px, as it grows; always.
const SPREAD: [i32; 2] = [1, 23];
const REACH: i32 = 12;
/// Ticks.
const TOUCHES: i32 = 11;
/// Comments on a poisoned worm. 0x927d70.
pub const COMMENTS: usize = 17;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gas {
    /// Never reused, also not by bodies. Ascending in `World::gas`.
    pub id: u32,
    /// +0x38.
    pub at: [i32; 2],
    /// +0x40.
    speed: [i32; 2],
    /// Over at 1.0. +0x48, +0x4c.
    pub phase: i32,
    step: i32,
    /// +0x34.
    poison: i32,
    pub(crate) gone: bool,
}

impl Gas {
    /// Px.
    fn reach(&self) -> i32 {
        let [from, to] = SPREAD;
        ((to - from) * self.phase >> 16) + from + REACH
    }
}

impl Worm {
    /// Message 0x52. Once a turn; `false`: not again.
    pub(crate) fn poison(&mut self, by: i32) -> bool {
        if self.sickened {
            return false;
        }
        self.sickened = true;
        self.sick += by;
        true
    }

    /// Message 0x3f: a turn's harm, down to 1.
    pub(crate) fn suffer(&mut self) {
        self.hurt(self.sick.min(self.health - 1).max(0));
    }
}

impl World {
    /// 0x44c8b0.
    pub(crate) fn spawn_gas(&mut self, at: [i32; 2], poison: i32) {
        let step = (self.random() & 0xffff) as i32 / 200 + 0x3d7;
        let id = self.new_id();
        self.gas.push(Gas { id, at, speed: [0, 0], phase: 0, step, poison, gone: false });
    }

    /// 0x41d2c0.
    pub(crate) fn burst_gas(&mut self, [x, y]: [i32; 2], poison: i32) {
        for _ in 0..CLOUDS {
            let [dx, dy] = [(); 2].map(|_| ((self.random() & 0xffff) as i32 - 0x8000) * 0x10);
            self.spawn_gas([x + dx, y + dy], poison);
        }
    }

    /// Message 3, in one row with the missiles.
    pub(crate) fn update_gas(&mut self) {
        for n in 0..self.gas.len() {
            let [x, y] = [(); 2].map(|_| (self.random() & 0xffff) as i32 - 0x8000);
            let push = [(x + self.wind) / 2, y / 2];
            let gas = &mut self.gas[n];
            for k in 0..2 {
                gas.at[k] += gas.speed[k];
                gas.speed[k] = mul(gas.speed[k] + [0, RISE][k] + push[k], DRAG);
            }
            gas.phase += gas.step;
            if gas.phase >= ONE {
                gas.gone = true;
                continue;
            }
            let (at, reach, poison) = (gas.at, gas.reach(), gas.poison);
            if self.ticks() % TOUCHES == 0 {
                self.gas_touches(at, reach, poison);
            }
            // 0x43fb60.
            self.busy = 50;
        }
    }

    /// 0x44cb70.
    fn gas_touches(&mut self, at: [i32; 2], reach: i32, poison: i32) {
        for i in self.in_order() {
            let body = &self.bodies[i];
            if body.gone || body.worm().is_none() || !touches(at, reach, body.at) {
                continue;
            }
            let id = body.id;
            if self.worm(i).poison(poison) {
                let comment = (self.random() & 0xff) as usize % COMMENTS;
                self.sickened.push((id, comment));
            }
        }
    }
}

/// (Each axis rounds down before its sign goes.)
fn touches(gas: [i32; 2], reach: i32, at: [i32; 2]) -> bool {
    [0, 1].map(|k| (gas[k].wrapping_sub(at[k]) >> 16).abs()).iter().sum::<i32>() <= reach
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;

    /// `scripts/re/oracle.md`. Places, phases, seed, and whom it touches when.
    #[test]
    fn as_the_original() {
        let path = std::env::var("GAS").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/gas.txt").into());
        let file = std::fs::read_to_string(path).unwrap();
        let img = |w, h| Img { palette: Palette::default(), pixels: Pixels::new(w, h) };
        let (mut world, mut bodies) = (World::new(Land::new(&img(8, 8), &img(256, 256), [0; 4]), Vec::new(), 10000, 0), Vec::new());
        let (mut n, mut due, mut bursts, mut touched) = (0, Vec::new(), 0, 0);
        // Up to update `to`; its touches: update, body.
        let step = |world: &mut World, bodies: &[Vec<i32>], n: &mut i32, to: i32, due: &mut Vec<[i32; 2]>| {
            while *n < to {
                *n += 1;
                world.update_gas();
                if world.ticks() % TOUCHES == 0 {
                    for gas in world.gas.iter().filter(|g| !g.gone) {
                        let hit = |b: &Vec<i32>| b[0] <= 5 && touches(gas.at, gas.reach(), [b[1], b[2]]);
                        due.extend((0..bodies.len()).filter(|&i| hit(&bodies[i])).map(|i| [*n, i as i32]));
                    }
                }
                world.gas.retain(|g| !g.gone);
                world.pass(1);
            }
        };
        let mut given = Vec::new();
        for line in file.lines().filter(|l| !l.starts_with(['#', 'b']) || l.starts_with("burst")) {
            let (what, rest) = line.split_once(' ').unwrap();
            let v: Vec<i64> = rest.split(' ').map(|v| v.parse().unwrap()).collect();
            let int: Vec<i32> = v.iter().map(|&v| v as i32).collect();
            match what {
                "burst" => {
                    world = World::new(Land::new(&img(8, 8), &img(256, 256), [0; 4]), Vec::new(), 10000, v[1] as u32);
                    world.pass(int[0]);
                    world.wind = int[2];
                    bodies = int[5..].chunks(3).map(<[i32]>::to_vec).collect();
                    world.burst_gas([int[3], int[4]], 5);
                    world.pass(1);
                    (n, bursts) = (0, bursts + 1);
                }
                "touch" => given.push([int[0], int[1]]),
                _ => {
                    step(&mut world, &bodies, &mut n, int[0], &mut due);
                    assert_eq!(world.seed(), v[1] as u32, "burst {bursts}, update {n}");
                    let clouds: Vec<i32> = world.gas.iter().flat_map(|g| [g.at[0], g.at[1], g.phase]).collect();
                    assert_eq!(clouds, int[2..], "burst {bursts}, update {n}");
                    touched += given.len();
                    assert_eq!(std::mem::take(&mut due), std::mem::take(&mut given), "burst {bursts}, update {n}");
                }
            }
        }
        assert!(bursts > 0 && touched > 0);
    }
}
