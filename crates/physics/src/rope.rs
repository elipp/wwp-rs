//! The ninja rope: a chain of straight joints that bends round land, not a spring. `GameCollisionTask` vf45..vf48 and the
//! swing 0x4077f0, 0x4083a0; the worm's side 0x41d850, 0x41d8e0, 0x416da0.

use crate::body::Body;
use crate::fixed::{ONE, atan2, cos, div, mul, normalize, sin};
use crate::missile::{aimed, thrown};
use crate::weapon::Weapon;
use crate::world::{Other, World};
use crate::worm::{State, Worm};

/// Px of a joint; the last one is shorter.
pub const JOINT: i32 = 8;
const MOST_JOINTS: usize = 0x80;
const SHORTEST: i32 = 10 * ONE;
const MAX_SPEED: i32 = 0x100000;
/// Of a turn, a tick.
const MAX_TURN: i32 = 0x1999;
const TAU: i32 = 0x6487e;
/// Swings, bends and hits a tick.
const TRIES: i32 = 10;
/// +0x7c.
const REVERSE: i32 = 0x9999;
/// This near to straight up it is held back going further. +0x80, 0x41dd90.
const STEEP: i32 = 0x3ae1;
/// Px a tick, of the shot and of reeling.
pub const SHOT: i32 = 20;
const REEL: i32 = 4 * ONE;
/// Of left or right, a tick, both sideways and down.
const PUSH: i32 = ONE / 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joint {
    /// The way it turned as it bent round land at this joint's end: -1, 1; 0: no bend.
    pub(crate) side: i32,
    /// To the one before.
    pub(crate) angle: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rope {
    /// +0xc8.
    pub anchor: [i32; 2],
    /// 16.16 px. +0xd0.
    pub(crate) length: i32,
    /// On the speed, a tick. +0x78.
    drag: i32,
    /// `length` / 8 px + 1 of them. +0xd8, +0xf4.
    pub(crate) joints: Vec<Joint>,
}

fn ahead([x, y]: [i32; 2], angle: i32, by: i32) -> [i32; 2] {
    [x + mul(sin(angle), by), y - mul(cos(angle), by)]
}

impl Rope {
    /// Where each joint begins, from the anchor on, and its angle.
    pub fn points(&self) -> Vec<([i32; 2], i32)> {
        let (mut at, mut angle) = (self.anchor, 0);
        let point = |joint: &Joint| {
            angle += joint.angle;
            let from = at;
            at = [at[0] + sin(angle) * JOINT, at[1] - cos(angle) * JOINT];
            (from, angle)
        };
        self.joints.iter().map(point).collect()
    }

    fn angle(&self) -> i32 {
        self.joints.iter().map(|j| j.angle).sum()
    }
}

/// A worm's shot of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hook {
    /// +0x26c.
    pub flying: bool,
    /// 0: down, 0x4000: right. +0x278.
    pub angle: i32,
    /// Px. +0x270.
    pub length: i32,
    /// It held already, since the worm last touched something. +0x264.
    pub(crate) used: bool,
    /// Left; < 0: no limit. +0x268.
    pub(crate) shots: i32,
    /// Left or right is held on the rope. +0x2ec.
    pushing: bool,
}

impl Hook {
    /// 0x41d850.
    pub(crate) fn shoot(&mut self, angle: i32, shots: i32) {
        if !self.used {
            self.shots = if shots < 0 { shots } else { shots + 1 };
        }
        self.angle = angle;
        self.length = 0;
        self.flying = true;
    }

    pub(crate) fn drop(&mut self) {
        *self = Self { angle: self.angle, ..Self::default() };
    }

    pub(crate) fn hold(&mut self) {
        self.pushing = false;
    }
}

impl World {
    /// Px. +0x274.
    fn longest(&self) -> i32 {
        420 * self.line.length / 100
    }

    /// vf45, 0x40adc0.
    pub(crate) fn attach(&mut self, i: usize, anchor: [i32; 2], drag: i32) -> bool {
        let at = self.bodies[i].at;
        let mut way = [at[0] - anchor[0], at[1] - anchor[1]];
        let angle = atan2(way[0], -way[1]);
        let mut length = normalize(&mut way);
        if self.bodies[i].rope.is_some() || length < SHORTEST {
            return false;
        }
        if !self.place(i, ahead(anchor, angle, length)) {
            length -= ONE;
            if !self.place(i, ahead(anchor, angle, length)) {
                return false;
            }
        }
        let mut joints = vec![Joint::default(); (length / (JOINT * ONE)) as usize + 1];
        if joints.len() > MOST_JOINTS {
            return false;
        }
        joints[0].angle = angle;
        let body = &mut self.bodies[i];
        body.angle = (angle - 0x8000) & 0xffff;
        body.rope = Some(Rope { anchor, length, drag, joints });
        true
    }

    /// To another length, if there is room where it ends. vf48, 0x40afc0.
    pub(crate) fn reel(&mut self, i: usize, length: i32) -> bool {
        let Some(rope) = &self.bodies[i].rope else { return false };
        let count = (length / (JOINT * ONE)) as usize + 1;
        if length < SHORTEST || length >= rope.length && count > MOST_JOINTS {
            return false;
        }
        let last = count.min(rope.joints.len()) - 1;
        let (from, angle) = rope.points()[last];
        if !self.place(i, ahead(from, angle, length - last as i32 * JOINT * ONE)) {
            return false;
        }
        let body = &mut self.bodies[i];
        if let Some(rope) = &mut body.rope {
            rope.joints.resize(count, Joint::default());
            let faster = div(rope.length, length);
            rope.length = length;
            body.drag(faster);
        }
        true
    }

    /// The step's move on a rope. 0x4083a0.
    pub(crate) fn swings(&mut self, i: usize) {
        let body = &mut self.bodies[i];
        let Some(drag) = body.rope.as_ref().map(|r| r.drag) else { return };
        body.drag(drag);
        let mut time = ONE;
        for _ in 0..TRIES {
            if time == 0 {
                break;
            }
            if self.swing(i, &mut time).is_some() {
                self.reverse(i);
            }
        }
        let body = &mut self.bodies[i];
        let Some(rope) = &body.rope else { return };
        let angle = rope.angle() & 0xffff;
        body.angle = (angle - 0x8000) & 0xffff;
        let [vx, vy] = body.speed;
        let along = mul(vx, cos(angle)) + mul(vy, sin(angle));
        let rises = if angle <= 0x8000 { angle < STEEP && along < 0 } else { ONE - angle < STEEP && along > 0 };
        if rises {
            body.speed = body.speed.map(|v| v * 19 / 20);
        }
    }

    /// Round the last bend, until it hits, bends or straightens. 0x4077f0.
    fn swing(&mut self, i: usize, time: &mut i32) -> Option<Other> {
        let Body { speed: [vx, vy], ref rope, .. } = self.bodies[i];
        let rope = rope.as_ref()?;
        let (points, last) = (rope.points(), rope.joints.len() - 1);
        let from = points[last].1;
        let along = mul(vx, cos(from)) + mul(vy, sin(from));
        if along == 0 {
            self.bodies[i].speed = [0, 0];
            *time = 0;
            return None;
        }
        let along = along.clamp(-MAX_SPEED, MAX_SPEED);
        let side = if along >= 0 { 1 } else { -1 };
        // The joint after the last bend, and what turns.
        let bend = (1..=last).rev().find(|&j| rope.joints[j - 1].side != 0).unwrap_or(0);
        let radius = rope.length - bend as i32 * JOINT * ONE;
        if radius <= ONE {
            *time = 0;
            return None;
        }
        let before = bend.checked_sub(1).map(|j| (rope.joints[j].side, points[j].1));
        let center = points[bend].0;
        let turn = div(along, mul(TAU, radius)).clamp(-MAX_TURN, MAX_TURN);
        let parts = (along.abs() >> 16) + 1;
        let mut done = 0;
        for part in 1..=parts {
            let now = part * ONE / parts;
            let angle = from + mul(turn, now);
            if let Some((bent, straight)) = before
                && bent != side
                && (from <= straight && angle > straight || from >= straight && angle < straight)
            {
                // (No time passes.)
                if let Some(rope) = &mut self.bodies[i].rope {
                    rope.joints[bend].angle = 0;
                    rope.joints[bend - 1].side = 0;
                }
                return None;
            }
            let mut at = center;
            for j in bend..last {
                at = [at[0] + sin(angle) * JOINT, at[1] - cos(angle) * JOINT];
                if self.land.solid(at[0] >> 16, at[1] >> 16) {
                    if let Some(rope) = &mut self.bodies[i].rope {
                        rope.joints[j].side = side;
                    }
                    *time -= mul(*time, done);
                    return None;
                }
            }
            let to = ahead(center, angle, radius);
            if let Some(other) = self.test(i, to) {
                *time -= mul(*time, done);
                return Some(other);
            }
            let body = &mut self.bodies[i];
            if let Some(rope) = &mut body.rope {
                rope.joints[bend].angle = angle - before.map_or(0, |b| b.1);
            }
            body.speed = [mul(cos(angle), along), mul(sin(angle), along)];
            body.at = to;
            done = now;
        }
        *time = 0;
        None
    }

    /// Off what it swung into; with left or right held it gets faster. vf12, 0x40a940, 0x417ad0.
    fn reverse(&mut self, i: usize) {
        let body = &mut self.bodies[i];
        body.speed = body.speed.map(|v| -mul(v, REVERSE));
        let speed = body.speed;
        if body.worm().is_some_and(|w| w.hook.pushing) && speed[0].abs() + speed[1].abs() < MAX_SPEED {
            body.impulse(speed);
            self.worm(i).hook.pushing = false;
        }
    }

    /// Something of the rope or its end is this near (px) to `at`. vf8, 0x40b270.
    pub(crate) fn rope_near(&self, i: usize, at: [i32; 2], size: i32) -> bool {
        let body = &self.bodies[i];
        let Some(rope) = &body.rope else { return false };
        let mut points = rope.points().into_iter().map(|p| p.0).chain([body.at]);
        points.any(|[x, y]| (x - at[0]).abs() + (y - at[1]).abs() < (2 * size + 4) * ONE)
    }

    /// Worm `i`'s shot. 0x41d8e0.
    pub(crate) fn hook_flies(&mut self, i: usize) {
        let Body { at, speed: [_, vy], .. } = self.bodies[i];
        let longest = self.longest();
        let worm = self.worm(i);
        if !worm.hook.flying {
            return;
        }
        let flies = match worm.state {
            State::Roping | State::LetGo | State::Crouching | State::Jumping | State::Landing | State::Falling => true,
            State::Drowning => false,
            _ => worm.selected && worm.control && vy.abs() < 8 * ONE,
        };
        worm.hook.length += SHOT;
        if !flies || worm.hook.length >= longest {
            worm.hook.flying = false;
            return;
        }
        let Hook { angle, length, .. } = worm.hook;
        let way = [sin(angle), cos(angle)];
        let Some(steps) = self.land.ray(at[0] >> 16, at[1] >> 16, way, length) else { return };
        self.worm(i).hook.flying = false;
        let anchor = [at[0] + steps * way[0], at[1] + steps * way[1]];
        let drag = self.line.drag;
        for beside in 0..9 {
            // (Tried from where it is, too, if there is no room.)
            self.place(i, [at[0] + (beside % 3 - 1) * ONE, at[1] + (beside / 3 - 1) * ONE]);
            if self.attach(i, anchor, drag) {
                self.set_state(i, State::Hanging);
                let worm = self.worm(i);
                worm.hook.shots -= (worm.hook.shots > 0) as i32;
                let first = !std::mem::replace(&mut worm.hook.used, true);
                let left = worm.hook.shots;
                if first {
                    self.fired = Some(Weapon::NinjaRope);
                }
                self.held = (self.line.shots > 0).then_some(left);
                return;
            }
        }
        self.place(i, at);
    }

    /// Left, right, up, down held on the rope. 0x416da0.
    pub(crate) fn pull(&mut self, i: usize, [left, right, up, down]: [bool; 4]) {
        let way = right as i32 - left as i32;
        self.worm(i).hook.pushing = way != 0;
        if way != 0 {
            self.bodies[i].impulse([way * PUSH, PUSH]);
        }
        let Some(length) = self.bodies[i].rope.as_ref().map(|r| r.length) else { return };
        if up && !down {
            self.reel(i, length - REEL);
        } else if down && !up && length < self.longest() * ONE {
            self.reel(i, length + REEL);
        }
    }

    /// Fire on the rope: a missile goes the way the worm does. 0x4227b0.
    pub(crate) fn drop_missile(&mut self, i: usize) {
        let Body { id, at, speed, .. } = self.bodies[i];
        let worm = self.worm(i);
        let Worm { weapon, fuse, bounce, team, armed, target, .. } = *worm;
        if !armed || weapon.row().shell().is_none() {
            return;
        }
        let mut way = speed;
        let power = normalize(&mut way) / 24;
        if power < 0x28f {
            way = [0, ONE];
        }
        let ahead = weapon.row().ahead;
        let start = [at[0] + way[0] * ahead, at[1] + way[1] * ahead];
        let missile = thrown(weapon, start, way, power, fuse, bounce, Some(team));
        self.launch(aimed(missile, target.unwrap_or(at)), Some(id));
        self.fired = Some(weapon);
        self.shot = true;
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::shape::Shape;
    use crate::weapon::Line;

    fn world([width, height]: [usize; 2], rects: &[i64]) -> World {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
        for r in rects.chunks_exact(4) {
            for y in r[1]..r[3] {
                image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
            }
        }
        let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
        World::new(Land::new(&image, &soil, [0; 4]), vec![Shape::full(9, 16, [4, 9]); 4], 10000, 0)
    }

    /// `w2.exe`'s own, over random land with random keys: shot, attaching, swinging, bends, hits, reeling. By
    /// `scripts/re/py/oracle.py ropes`. `ROPES`: another file of it.
    #[test]
    fn reference_ropes() {
        let text = match std::env::var_os("ROPES") {
            Some(path) => std::fs::read_to_string(path).unwrap(),
            None => include_str!("../tests/data/ropes.txt").into(),
        };
        let numbers = |s: &str| s.split_whitespace().map(|w| w.parse().unwrap()).collect::<Vec<i64>>();
        let (mut size, mut rects, mut count) = ([0; 2], Vec::new(), 0);
        let mut running: Option<(World, &str, Vec<u32>, usize)> = None;
        for line in text.lines() {
            let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
            match what {
                "size" => size = [0, 1].map(|k| numbers(rest)[k] as usize),
                "land" => rects = numbers(rest),
                "rope" => {
                    let (rest, keys) = rest.rsplit_once(' ').unwrap();
                    let [x, y, vx, vy, angle, shots, length, lowest] = numbers(rest)[..] else { panic!("{line}") };
                    let mut empty = world([400, 400], &[]);
                    empty.water = 200;
                    empty.spawn_worm([100 * ONE; 2]).unwrap();
                    let mut world = world(size, &rects);
                    let drag = if lowest == 0 { 0xfeb8 } else { 0xfc28 };
                    world.line = Line { shots: shots as i32, length: length as i32, drag };
                    let body = Body { at: [x as i32, y as i32], ..empty.bodies[0].clone() };
                    world.spawn(body);
                    world.set_state(0, State::LetGo);
                    world.bodies[0].speed = [vx as i32, vy as i32];
                    world.worm(0).hook.shoot(angle as i32, shots as i32);
                    let keys = keys.chars().filter_map(|c| c.to_digit(16)).collect();
                    running = Some((world, line, keys, 0));
                }
                "at" | "end" => {
                    let (world, rope, keys, tick) = running.as_mut().unwrap();
                    let expected = numbers(rest);
                    while *tick < expected[0] as usize {
                        if world.worm(0).state == State::Hanging {
                            world.step(0, 1);
                        }
                        world.hook_flies(0);
                        if world.worm(0).state == State::Hanging {
                            let held = keys[*tick];
                            // (Never two opposite ones.)
                            world.pull(0, [0, 1, 2, 3].map(|k| held >> k & 1 != 0));
                        }
                        *tick += 1;
                    }
                    if what == "end" {
                        let held = world.worm(0).state == State::Hanging;
                        assert_eq!(held, *tick == 399, "{rope}");
                        if !held {
                            // It ends in the next one.
                            assert!(world.worm(0).hook.flying, "{rope}");
                            world.hook_flies(0);
                            assert!(!world.worm(0).hook.flying && world.bodies[0].rope.is_none(), "{rope}");
                        }
                        count += 1;
                        continue;
                    }
                    let body = &world.bodies[0];
                    let mut ours = vec![*tick as i64];
                    ours.extend([body.at[0], body.at[1], body.angle, body.speed[0], body.speed[1]].map(i64::from));
                    match &body.rope {
                        Some(rope) => {
                            ours.extend([rope.length as i64, rope.joints.len() as i64]);
                            for (j, joint) in rope.joints.iter().enumerate().filter(|(_, j)| **j != Joint::default()) {
                                ours.extend([j as i64, joint.side as i64, joint.angle as i64]);
                            }
                        }
                        None => ours.extend([0, 0]),
                    }
                    assert_eq!(ours, expected, "{rope}");
                }
                _ => {}
            }
        }
        assert!(count > 0);
    }
}
