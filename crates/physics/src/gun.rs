//! Bullets: no bodies, they hit at once. 0x41f410.

use crate::body::{Kind, layer};
use crate::fixed::{ONE, cos, mul, sin};
use crate::weapon::{Gun, Hit};
use crate::world::{Event, Impact, World};
use crate::worm::State;

/// Px. +0x68.
const RANGE: i32 = 0x780;
/// Layers that stop one, land aside (+0x4c), and that it does something to.
const STOPS: u32 = 0x10877c;
const HURTS: u32 = 0x874c;
/// Px along the way in which it stops at nothing but land.
const NEAR: i32 = 10 * ONE;
/// Px beside a body's center that still hit it; of layer 8 half.
const WIDE: i32 = 16 * ONE;
/// Of the box around the hit, px, at least.
const REACH: i32 = 16;
/// Ticks from a cry to the next.
const QUIET: i32 = 24;

impl World {
    /// Worm `i`'s; `dice`: the logic random of 0x41e6b0.
    pub(crate) fn shoot(&mut self, i: usize, gun: &Gun, dice: u32) {
        let from = self.bodies[i].at;
        let worm = self.worm(i);
        let (weapon, facing, round) = (worm.weapon, worm.facing, worm.round);
        let aim = if facing < 0 { 2 * ONE - worm.aim } else { worm.aim };
        let angle = (aim + gun.spread * ((dice & 0xffff) as i32 - 0x8000) / 360) / 2;
        let way = [sin(angle), cos(angle)];
        // The bullet's own spread (+0x48) and how much the size varies (+0x5c), both 0.
        self.random();
        self.random();
        let impact = self.stop(i, from, way).map(|distance| {
            let at = [0, 1].map(|k| from[k].wrapping_add(distance * way[k]));
            let crater = self.land.explode(gun.size, at[0] >> 16, at[1] >> 16);
            self.marked = None;
            Impact { at, size: gun.size, crater }
        });
        self.events.push(Event::Shot { weapon, from, facing, impact });
        if let Some(Impact { at, .. }) = impact {
            let push = way.map(|w| w * gun.strength / 30 * round / gun.shots);
            self.strike(i, gun, at, push);
        } else {
            // Where its puff is, far out.
            self.random();
            self.random();
        }
    }

    /// Px to what is in the way. 0x41f080.
    fn stop(&self, i: usize, from: [i32; 2], [ux, uy]: [i32; 2]) -> Option<i32> {
        let pixel = from.map(|a| a >> 16);
        let bodies = self.bodies.iter().enumerate().filter(|&(j, b)| j != i && !b.gone && STOPS & 1 << b.layer != 0);
        let body = bodies
            .filter_map(|(_, b)| {
                let [dx, dy] = [0, 1].map(|k| b.at[k].wrapping_sub(pixel[k] << 16));
                let along = mul(dx, ux) + mul(dy, uy);
                let beside = mul(dy, ux) - mul(dx, uy);
                let wide = if b.layer == layer::MINE { WIDE / 2 } else { WIDE };
                (along > NEAR && along >> 16 < RANGE && beside.abs() < wide).then_some(along >> 16)
            })
            .min();
        let land = self.land.ray(pixel[0], pixel[1], [ux, uy], RANGE);
        body.into_iter().chain(land).min()
    }

    /// The thrower too, the other way. 0x41d470.
    fn strike(&mut self, i: usize, gun: &Gun, at: [i32; 2], push: [i32; 2]) {
        let reach = gun.size.max(REACH);
        for j in self.in_order() {
            let body = &self.bodies[j];
            let [dx, dy] = [0, 1].map(|k| at[k].wrapping_sub(body.at[k]).wrapping_abs());
            if body.gone || HURTS & 1 << body.layer == 0 || dx >= reach * ONE || dy >= reach * ONE {
                continue;
            }
            let distance = Some((dx + dy >> 16) - 4).filter(|&d| d >= 4).unwrap_or(0);
            let damage = (2 * reach - distance) * gun.size / (2 * reach);
            let push = if j == i { push.map(|p| -p) } else { push };
            self.strike_one(j, gun.hit, damage, push);
        }
    }

    /// Message 0x4c. A flame's is the shotgun's: 2.
    pub(crate) fn strike_one(&mut self, i: usize, hit: Hit, damage: i32, push: [i32; 2]) {
        match self.bodies[i].kind {
            Kind::Worm(_) => self.worm_is_shot(i, hit, damage, push),
            Kind::Drum(_) => self.drum_is_shot(i, hit, damage),
            Kind::Crate(_) => self.crate_is_hit(i),
            _ => self.bodies[i].impulse(push),
        }
    }

    /// 0x41b310, case 0x4c.
    fn worm_is_shot(&mut self, i: usize, hit: Hit, mut damage: i32, push: [i32; 2]) {
        let (tick, fall_damage) = (self.ticks(), self.fall_damage);
        let worm = self.worm(i);
        if std::mem::replace(&mut worm.struck, true) || matches!(worm.state, State::Dying | State::Drowning | State::Bursting) {
            return;
        }
        match hit {
            Hit::Minigun | Hit::Torch => {
                damage /= worm.hits + 1;
                worm.hits += 1;
            }
            Hit::Uzi | Hit::Prod | Hit::Ball | Hit::Bat | Hit::Uppercut => worm.fall_damage = fall_damage,
            // The last point, too.
            Hit::Axe if worm.health > 1 => damage = worm.health * damage / 100,
            Hit::Axe => {}
            Hit::Shotgun => worm.scorch = ONE,
            Hit::Handgun => {}
        }
        let cries = tick - worm.cried > QUIET;
        if cries {
            worm.cried = tick;
        }
        self.bodies[i].impulse(push);
        if cries {
            self.random();
        }
        self.set_state(i, if hit == Hit::Shotgun { State::Sliding } else { State::Tumbling });
        self.worm(i).hurt(damage);
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::body::Body;
    use crate::shape::Shape;
    use crate::weapon::Weapon;

    fn world([width, height]: [usize; 2], rects: &[i64], seed: u32) -> World {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
        for r in rects.chunks_exact(4) {
            for y in r[1]..r[3] {
                image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
            }
        }
        let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
        World::new(Land::new(&image, &soil, [0; 4]), vec![Shape::full(9, 16, [4, 9]); 4], 10000, seed)
    }

    /// `w2.exe`'s own: where they stop, what they do to bodies, the seed after. By `scripts/re/py/oracle.py bullets`.
    /// `BULLETS`: another file of it.
    #[test]
    fn reference_bullets() {
        let text = match std::env::var_os("BULLETS") {
            Some(path) => std::fs::read_to_string(path).unwrap(),
            None => include_str!("../tests/data/bullets.txt").into(),
        };
        let (mut size, mut rects, mut count) = ([0; 2], Vec::new(), 0);
        let mut fired: Option<(World, &str)> = None;
        for line in text.lines() {
            let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
            let numbers = |s: &str| s.split_whitespace().map(|w| w.parse().unwrap()).collect::<Vec<i64>>();
            match what {
                "size" => size = [0, 1].map(|k| numbers(rest)[k] as usize),
                "land" => rects = numbers(rest),
                "bullet" => {
                    let (name, rest) = rest.split_once(' ').unwrap();
                    let weapon = match name {
                        "shotgun" => Weapon::Shotgun,
                        "handgun" => Weapon::Handgun,
                        "uzi" => Weapon::Uzi,
                        "minigun" => Weapon::Minigun,
                        _ => panic!("{name}"),
                    };
                    let [seed, aim, facing, round, ref bodies @ ..] = numbers(rest)[..] else { panic!("{line}") };
                    let mut empty = world([400, 400], &[], 0);
                    empty.water = 200;
                    empty.spawn_worm([100 * ONE; 2]).unwrap();
                    let mut world = world(size, &rects, seed as u32);
                    for b in bodies.chunks_exact(3) {
                        world.spawn(Body { at: [b[0] as i32, b[1] as i32], layer: b[2] as u32, ..empty.bodies[0].clone() });
                    }
                    let worm = world.worm(0);
                    (worm.weapon, worm.aim, worm.facing, worm.round) = (weapon, aim as i32, facing as i32, round as i32);
                    let dice = world.random();
                    world.shoot(0, weapon.row().gun().unwrap(), dice);
                    fired = Some((world, line));
                }
                "stops" => {
                    let (world, bullet) = fired.as_ref().unwrap();
                    let [Event::Shot { impact, .. }] = world.events[..] else { panic!("{bullet}") };
                    let ours = impact.map(|i| [i.at[0], i.at[1], i.size].map(i64::from).to_vec());
                    assert_eq!(ours.unwrap_or_default(), numbers(rest), "{bullet}");
                }
                "after" => {
                    let (world, bullet) = fired.take().unwrap();
                    let mut ours = vec![world.seed() as i64];
                    for b in &world.bodies {
                        let worm = b.worm().unwrap();
                        let damage = if worm.struck { worm.damage } else { -1 };
                        ours.extend([b.speed[0], b.speed[1], damage].map(i64::from));
                    }
                    assert_eq!(ours, numbers(rest), "{bullet}");
                    count += 1;
                }
                _ => {}
            }
        }
        assert!(count > 0);
    }
}
