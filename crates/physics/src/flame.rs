//! `Task_Fire` (0x448400, update 0x4488e0): flames that the wind blows about, that burn into the land and spread. The oil
//! drum's and the petrol bomb's; also of the napalm strike, the flamethrower, which are to call `light`. No bodies: a pixel.
//! Offsets are the original's.

use crate::fixed::{ONE, div, mul, normalize};
use crate::missile::TICK_MS;
use crate::weapon::Hit;
use crate::world::{Event, Puff, World};

/// At a time; one more replaces the oldest. Game +0x274.
pub const MOST: usize = 200;
/// Layers it burns: worms and drums.
const BURNS: u32 = 0x803c;
/// Of its full size.
const FULL: i32 = ONE - 1;
/// Weaker, it does not spread any more.
const WEAK: i32 = 0x1999;

/// What it lives on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fuel {
    /// ms, at most, while it lies. +0x9c.
    pub life: i32,
    /// ms until it spreads. +0xa0.
    pub every: i32,
    /// How often: its children once less. +0xa4.
    pub spreads: i32,
    /// Does not fade by itself nor burn land; over turns (`dwindle`) and by burning bodies it does. +0xa8.
    pub lasts: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flame {
    /// Never reused, also not by bodies.
    pub id: u32,
    /// Of `MOST`. +0x7c.
    slot: usize,
    /// Tick. +0x78.
    born: i32,
    /// +0x48, +0x50.
    pub at: [i32; 2],
    pub speed: [i32; 2],
    /// To which side it spreads; 0: both. +0x90.
    side: i32,
    fuel: Fuel,
    /// ms since it was lit; `None`: it has spread. +0x38.
    age: Option<i32>,
    /// Its size, 16.16, to 0. +0x3c.
    pub power: i32,
    /// Off `power` a tick. +0x44.
    fade: i32,
    /// +0x40.
    pub phase: i32,
    /// Where it is drawn, from `at`; anew each tick. +0x5c.
    pub shake: [i32; 2],
    /// Since the last puff, the last hole. +0x58, +0x64.
    smoke: i32,
    burnt: i32,
    /// ms until it burns a body again. +0x68.
    pause: i32,
    /// Thrown, not burning yet. +0x6c.
    pub flying: bool,
    /// Ran into land. +0x70.
    landed: bool,
    /// Until the round is over. +0x74.
    harms: bool,
    pub(crate) gone: bool,
}

impl Flame {
    /// Burns on over turns: the view does not go there.
    pub fn lasts(&self) -> bool {
        self.fuel.lasts
    }
}

impl World {
    /// 0x448400, 0x447f50. `side`: see `Flame`.
    pub(crate) fn light(&mut self, at: [i32; 2], speed: [i32; 2], side: i32, fuel: Fuel) {
        self.light_from(None, at, speed, side, fuel);
    }

    /// `by`: the one in whose update this is, it is not replaced.
    fn light_from(&mut self, by: Option<usize>, at: [i32; 2], speed: [i32; 2], side: i32, fuel: Fuel) {
        let phase = (self.random() & 0xffff) as i32;
        let fade = (self.random() & 0xffff) as i32 / 500 + 1000 * ONE / (fuel.life * 50);
        let mut taken = [false; MOST];
        for flame in self.flames.iter().filter(|f| !f.gone) {
            taken[flame.slot] = true;
        }
        let slot = taken.iter().position(|t| !t).unwrap_or_else(|| {
            let others = (0..self.flames.len()).filter(|&i| !self.flames[i].gone && Some(i) != by);
            let oldest = others.min_by_key(|&i| (self.flames[i].born, self.flames[i].slot)).expect("they are `MOST`");
            self.flames[oldest].gone = true;
            self.flames[oldest].slot
        });
        let (id, born) = (self.new_id(), self.ticks());
        self.flames.push(Flame {
            id,
            slot,
            born,
            at,
            speed,
            side,
            fuel,
            age: Some(0),
            power: FULL,
            fade,
            phase,
            shake: [0, 0],
            smoke: 0,
            burnt: 0,
            pause: 0,
            flying: true,
            landed: false,
            harms: true,
            gone: false,
        });
    }

    /// Message 0x16.
    pub(crate) fn calm_flames(&mut self) {
        self.flames.iter_mut().for_each(|f| f.harms = false);
    }

    /// Message 0x19.
    pub(crate) fn dwindle(&mut self) {
        self.flames.iter_mut().filter(|f| f.fuel.lasts).for_each(|f| f.power -= 0x1999);
    }

    /// An explosion blows them away and up again. 0x448300.
    pub(crate) fn fan(&mut self, at: [i32; 2], size: i32) {
        let radius = (4 * size + 4) * ONE;
        for flame in self.flames.iter_mut().filter(|f| !f.gone) {
            let mut way = [0, 1].map(|k| flame.at[k].wrapping_sub(at[k]));
            // (A sum that overflows is far away.)
            let distance = way[0].saturating_abs().saturating_add(way[1].saturating_abs());
            if distance > radius || distance == 0 {
                continue;
            }
            let force = mul(size, div(radius - distance, radius));
            flame.power = (flame.power + force * ONE / 100).min(FULL);
            normalize(&mut way);
            for k in 0..2 {
                flame.speed[k] += way[k] * force / 2;
            }
            (flame.flying, flame.landed) = (true, false);
        }
    }

    /// Those that come are updated in the same tick.
    pub(crate) fn update_flames(&mut self) {
        let mut i = 0;
        while i < self.flames.len() {
            if !self.flames[i].gone {
                self.update_flame(i);
            }
            i += 1;
        }
    }

    fn update_flame(&mut self, i: usize) {
        let Fuel { lasts, spreads, .. } = self.flames[i].fuel;
        if !lasts || spreads > 0 {
            self.stir();
        }
        let moved = self.drift(i);
        let (tick, water) = (self.ticks(), self.water);
        let flame = &mut self.flames[i];
        flame.smoke += (ONE - flame.power) / 24 + 0x51e;
        let puffs = flame.smoke >> 16;
        flame.smoke &= 0xffff;
        flame.pause = (flame.pause - TICK_MS).max(0);
        let (at, touches) = (flame.at, flame.pause == 0 && (tick + flame.fuel.spreads) & 0xf != 0);
        if puffs != 0 {
            self.events.push(Event::Smoke { at, puff: Puff::Flame, count: puffs });
        }
        if touches {
            self.scorch(i);
        }
        let flame = &mut self.flames[i];
        if let Some(age) = &mut flame.age
            && flame.power >= WEAK
            && flame.fuel.spreads > 0
        {
            *age += TICK_MS;
            if *age >= flame.fuel.every {
                self.spread(i);
            }
        }
        let flame = &mut self.flames[i];
        if !moved && !lasts {
            flame.power -= flame.fade;
        }
        if flame.power < 1 {
            flame.gone = true;
            return;
        }
        if at[1] >> 16 >= water {
            flame.gone = true;
            let count = flame.fuel.spreads * 4 + 4;
            self.events.push(Event::Smoke { at, puff: Puff::Doused, count });
            return;
        }
        flame.phase = flame.phase + 0x5e3 & 0xffff;
        let shake = [(); 2].map(|_| (self.random() & 0xffff) as i32 * 3 - 0x18000);
        let flame = &mut self.flames[i];
        flame.shake = shake;
        let burns = if lasts {
            false
        } else if flame.landed && flame.flying {
            flame.flying = false;
            true
        } else {
            // 0x4488b0.
            flame.burnt += flame.power / 40;
            let burns = flame.burnt >= ONE;
            flame.burnt &= 0xffff;
            burns
        };
        if flame.speed[0].abs() + flame.speed[1].abs() < 5 * ONE {
            flame.flying = false;
        }
        if burns && flame.harms {
            // 0x4482a0.
            let hole = match flame.power {
                0xc000.. => 0,
                0x8000.. => 1,
                0x4000.. => 2,
                _ => 3,
            };
            self.events.extend(self.land.burn(hole, at[0] >> 16, at[1] >> 16).map(Event::Dug));
        }
    }

    /// Whether it got anywhere. 0x448120.
    fn drift(&mut self, i: usize) -> bool {
        let Flame { at, mut speed, .. } = self.flames[i];
        let solid = |world: &Self, [x, y]: [i32; 2], below: i32| world.land.solid(x >> 16, (y >> 16) + below);
        if speed == [0, 0] && solid(self, at, 1) {
            return false;
        }
        self.stir();
        for (v, push) in speed.iter_mut().zip([self.wind, 2 * self.gravity]) {
            *v += push;
        }
        for v in &mut speed {
            *v = mul(*v + (self.random() & 0xffff) as i32 - 0x8000, 0xe666);
        }
        let mut to = at;
        for time in (0..=ONE).step_by(0x28f) {
            let next = [0, 1].map(|k| at[k].wrapping_add(mul(speed[k], time)));
            if solid(self, next, 0) {
                speed = [0, 0];
                self.flames[i].landed = true;
                break;
            }
            to = next;
        }
        let moved = to != at;
        if moved && solid(self, to, 1) {
            speed = [0, 0];
        }
        (self.flames[i].at, self.flames[i].speed) = (to, speed);
        moved
    }

    /// The first body within reach. 0x448710.
    fn scorch(&mut self, i: usize) {
        let Flame { at, speed, power, harms, .. } = self.flames[i];
        if !harms {
            return;
        }
        let reach = power * 15 + 5 * ONE;
        let near = |&j: &usize| {
            let body = &self.bodies[j];
            let close = |k: usize| at[k].wrapping_sub(body.at[k]).wrapping_abs() < reach;
            !body.gone && BURNS & 1 << body.layer != 0 && close(0) && close(1)
        };
        let Some(j) = self.in_order().into_iter().find(near) else { return };
        let body = &self.bodies[j];
        let mut way = [body.at[0] - at[0], body.at[1] - at[1] - 8 * ONE];
        normalize(&mut way);
        way[1] += if way[1] < 0 { -0x4ccc } else { 0x4ccc };
        self.strike_one(j, Hit::Shotgun, 1, [0, 1].map(|k| speed[k] / 8 + way[k]));
        self.flames[i].pause = (self.random() & 0x7f) as i32 + 100;
        self.events.push(Event::Smoke { at, puff: Puff::Hit, count: 1 });
        let flame = &mut self.flames[i];
        if flame.fuel.lasts {
            flame.power -= 30 * flame.fade;
            self.stir();
        }
    }

    /// Of 0x4488e0.
    fn spread(&mut self, i: usize) {
        let Flame { mut at, speed, side, fuel, .. } = self.flames[i];
        let speed = speed.map(|v| v * 3 / 4);
        let fuel = Fuel { spreads: fuel.spreads - 1, ..fuel };
        let sides = if side == 0 { vec![-1, 1] } else { vec![side] };
        for side in sides {
            // 0x4485f0. The second starts where the first is.
            let x = ((self.random() & 3) as i32 + 3) * side + (at[0] >> 16);
            let y = at[1] >> 16;
            let up = (0..7).find(|up| !self.land.solid(x, y - up));
            let side = if let Some(up) = up {
                at = [x * ONE, (y - up) * ONE];
                side
            } else {
                -side
            };
            self.light_from(Some(i), at, speed, side, fuel);
        }
        let flame = &mut self.flames[i];
        flame.age = None;
        flame.fuel.spreads = 0;
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::body::{Body, Kind, layer};
    use crate::shape::{self, Shape};
    use crate::missile::Throw;
    use crate::weapon::Weapon;
    use crate::world::Input;

    fn world([width, height]: [usize; 2], rects: &[i64], water: i32, seed: u32) -> World {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
        for r in rects.chunks_exact(4) {
            for y in r[1]..r[3] {
                image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
            }
        }
        let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
        let mut shapes = vec![Shape::full(7, 5, [3, 2]); 10];
        shapes[shape::DRUM] = Shape::full(20, 31, [10, 15]);
        for y in 21..31 {
            for x in 0..20 {
                shapes[shape::DRUM].mask.set(x, y, y < 27 && (y - 20..40 - y).contains(&x));
            }
        }
        World::new(Land::new(&image, &soil, [0; 4]), shapes, water, seed)
    }

    /// `w2.exe`'s own: drums, flames, bodies, blasts, over random land. By `scripts/re/py/oracle.py flames`. `FLAMES`: another
    /// file of it.
    #[test]
    fn reference_flames() {
        burn("FLAMES", include_str!("../tests/data/flames.txt"));
    }

    /// Petrol bombs, with what a turn does to their flames. `oracle.py petrol`, `PETROL`.
    #[test]
    fn reference_petrol() {
        burn("PETROL", include_str!("../tests/data/petrol.txt"));
    }

    fn burn(other: &str, text: &str) {
        let other = std::env::var_os(other).map(|path| std::fs::read_to_string(path).unwrap());
        let text = other.as_deref().unwrap_or(text);
        let (mut size, mut rects, mut count) = ([0; 2], Vec::new(), 0);
        let (mut running, mut tick) = (None::<(World, &str)>, 1);
        let mut inputs = Vec::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let (what, rest) = line.split_once(' ').unwrap();
            let n: Vec<i64> = rest.split_whitespace().map(|w| w.parse().unwrap()).collect();
            match what {
                "size" => size = [n[0] as usize, n[1] as usize],
                "land" => rects = n,
                "case" | "petrol" => {
                    let mut new = world(size, &rects, n[0] as i32, n[2] as u32);
                    new.wind = n[1] as i32;
                    let (rest, drums) = if what == "petrol" {
                        let [x, y, angle, power] = [3, 4, 5, 6].map(|k| n[k] as i32);
                        inputs = vec![Input::Throw(Throw { weapon: Weapon::PetrolBomb, at: [x, y], angle, power, fuse: 3000, bounce: 30, target: [0; 2] })];
                        (&n[7..], 0)
                    } else {
                        inputs.clear();
                        (&n[4..], n[3] as usize)
                    };
                    for (k, at) in rest.chunks_exact(2).map(|a| [a[0] as i32, a[1] as i32]).enumerate() {
                        if k < drums {
                            new.spawn_drum(at);
                        } else {
                            let other = Body::new(layer::BUSY_WORM, shape::MISSILE);
                            new.spawn(Body { at, collides: 1 << layer::LAND, bounce: [0x9999; 2], ..other });
                        }
                    }
                    (running, tick) = (Some((new, line)), 1);
                }
                _ => {
                    let (world, case) = running.as_mut().unwrap();
                    while tick < n[0] + (what == "at" || what == "dwindle") as i64 {
                        world.tick(&std::mem::take(&mut inputs));
                        tick += 1;
                    }
                    if what == "dwindle" {
                        world.dwindle();
                        continue;
                    }
                    if what == "blast" {
                        inputs.push(Input::Explode { at: [n[2] as i32, n[3] as i32], size: n[1] as i32 });
                        continue;
                    }
                    let hash = world.flames.iter().fold(0u32, |hash, f| {
                        let [[x, y], [vx, vy], [sx, sy]] = [f.at, f.speed, f.shake];
                        let values = [x, y, vx, vy, f.power, f.phase, sx, sy, f.pause, f.flying as i32, f.fuel.spreads];
                        values.iter().fold(hash, |hash, &v| hash.wrapping_mul(31).wrapping_add(v as u32))
                    });
                    let solid = (0..size[1] as i32).flat_map(|y| (0..size[0] as i32).map(move |x| (x, y)));
                    let solid = solid.filter(|&(x, y)| world.land.solid(x, y)).count();
                    let mut ours = vec![world.seed() as i64, solid as i64, world.flames.len() as i64, hash as i64];
                    for b in &world.bodies {
                        let heat = if let Kind::Drum(drum) = &b.kind { drum.heat } else { 0 };
                        ours.extend([b.at[0], b.at[1], b.speed[0], b.speed[1], heat].map(i64::from));
                    }
                    assert_eq!(ours, n[1..], "{case}\n{line}");
                    count += 1;
                }
            }
        }
        assert!(count > 0);
    }
}
