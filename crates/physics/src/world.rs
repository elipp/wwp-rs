//! `CollisionManager` (0x408750 steps, 0x4087a0 tests) and one logic tick (0x42e380).

use land::{Land, Rect};

use crate::body::{Body, Kind, POINT, Side, WATER, layer, travel};
use crate::fixed::{ONE, div, mul, normalize, random};
use crate::grenade::Throw;
use crate::shape::Shape;

pub const GRAVITY: i32 = 0x3d70;
/// Below the water line, in pixels: everything is removed. 0x432e00.
const DEPTH: i32 = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Throw(Throw),
    /// Not in the game.
    Explode { at: [i32; 2], size: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Explosion {
        at: [i32; 2],
        size: i32,
        /// Where the land may have changed.
        crater: Option<Rect>,
    },
}

#[derive(Clone, Copy)]
enum Other {
    Land,
    Body(usize),
}

/// What the overlap marks were made for; they are kept until it changes. 0x408320.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Marked {
    id: u32,
    at: [i32; 2],
    shape: usize,
    collides: u32,
}

pub struct World {
    pub land: Land,
    pub(crate) shapes: Vec<Shape>,
    /// In the order they came, which is that of steps and of tests within a layer.
    pub(crate) bodies: Vec<Body>,
    /// Pixels; water is below this.
    pub water: i32,
    pub gravity: i32,
    pub wind: i32,
    tick: i32,
    seed: u32,
    last_id: u32,
    pub(crate) marked: Option<Marked>,
    land_overlapped: bool,
    events: Vec<Event>,
}

impl World {
    /// `shapes`: see `Shape::cut`.
    pub fn new(land: Land, shapes: Vec<Shape>, water: i32, seed: u32) -> Self {
        Self {
            land,
            shapes,
            bodies: Vec::new(),
            water,
            gravity: GRAVITY,
            wind: 0,
            tick: 0,
            seed,
            last_id: 0,
            marked: None,
            land_overlapped: false,
            events: Vec::new(),
        }
    }

    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    pub fn ticks(&self) -> i32 {
        self.tick
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub(crate) fn depth(&self) -> i32 {
        self.water + DEPTH
    }

    pub(crate) fn random(&mut self) -> u32 {
        random(&mut self.seed, self.tick)
    }

    pub fn spawn(&mut self, body: Body) -> u32 {
        self.last_id += 1;
        self.bodies.push(Body { id: self.last_id, ..body });
        self.marked = None;
        self.last_id
    }

    pub fn tick(&mut self, inputs: &[Input]) -> Vec<Event> {
        for i in 0..self.bodies.len() {
            self.step(i);
        }
        for input in inputs {
            match input {
                Input::Throw(throw) => self.throw(throw),
                &Input::Explode { at, size } => self.explode(at, size, 100),
            }
        }
        for i in 0..self.bodies.len() {
            match self.bodies[i].kind {
                Kind::Plain => {}
                Kind::Grenade(_) => self.update_grenade(i),
            }
        }
        let count = self.bodies.len();
        self.bodies.retain(|b| !b.gone);
        if self.bodies.len() != count {
            self.marked = None;
        }
        self.tick += 1;
        std::mem::take(&mut self.events)
    }

    /// 0x4083a0.
    fn step(&mut self, i: usize) {
        let body = &mut self.bodies[i];
        if body.immovable {
            return;
        }
        // So one whose ground is dug away hangs for up to 13 ticks.
        if (self.tick + i as i32 + 1) % 13 == 0 || body.moving() {
            body.asleep = false;
        }
        if body.asleep {
            return;
        }
        let was_in_water = body.in_water;
        body.in_water = false;
        body.falling = false;
        self.mark(i);
        if !self.swim(i, was_in_water) {
            self.fall(i);
        }
        let mut time = ONE;
        for _ in 0..2 {
            if time == 0 {
                break;
            }
            let Body { at, speed, .. } = self.bodies[i];
            let moved = travel(at, speed, time, |at| self.test(i, at));
            self.bodies[i].at = moved.at;
            time = moved.left;
            match moved.hit {
                None => {}
                Some((Other::Land, side)) => self.bodies[i].bounce(side),
                Some((Other::Body(other), side)) => self.meet(i, other, side),
            }
        }
        let body = &mut self.bodies[i];
        body.roll();
        body.limit_speed();
        if body.speed == [0, 0] && self.test_beside(i, [0, ONE]).is_some() {
            self.bodies[i].falling = false;
        }
        let body = &mut self.bodies[i];
        if !body.moving() {
            body.asleep = true;
        }
    }

    /// `false` if it is not in the water. 0x407450.
    fn swim(&mut self, i: usize, was_in_water: bool) -> bool {
        let line = self.water << 16;
        let body = &self.bodies[i];
        if body.collides & WATER == 0 || body.at[1] >> 16 <= self.water {
            return false;
        }
        let [vx, vy] = body.speed;
        let skims = !was_in_water
            && mul(vx, body.skim).abs() > 3 * vy.abs()
            && vy.abs() < 0x80000
            && vx.abs() > 0x60000;
        let above = [body.at[0], line];
        if skims && self.test(i, above).is_none() {
            let body = &mut self.bodies[i];
            body.at = above;
            body.speed = [mul(vx, 0xcccc), -vy];
            return false;
        }
        let body = &mut self.bodies[i];
        body.drag(body.in_water_drag);
        body.speed[1] += 0x4ccc;
        body.in_water = true;
        true
    }

    /// 0x4075e0.
    fn fall(&mut self, i: usize) {
        let body = &self.bodies[i];
        let gravity = mul(self.gravity, body.gravity);
        if gravity == 0 {
            return;
        }
        let wind = mul(self.wind, body.wind);
        if body.speed == [0, 0] && self.test_beside(i, [0, if gravity < 1 { -ONE } else { ONE }]).is_some() {
            return;
        }
        self.bodies[i].speed[1] += gravity;
        if self.test_beside(i, [if wind < 1 { -ONE } else { ONE }, 0]).is_none() {
            self.bodies[i].speed[0] += wind;
        }
        let body = &mut self.bodies[i];
        body.drag(body.air_drag);
        body.falling = true;
    }

    /// Body `i` ran into `other`. 0x40a910.
    fn meet(&mut self, i: usize, other: usize, side: Side) {
        if let Ok([body, other]) = self.bodies.get_disjoint_mut([i, other]) {
            other.hit_by(body, side);
        }
    }

    fn test_beside(&mut self, i: usize, by: [i32; 2]) -> Option<Other> {
        let at = self.bodies[i].at;
        self.test(i, [at[0] + by[0], at[1] + by[1]])
    }

    /// What body `i` would touch at `at`: the lowest layer first. What it overlaps where it is now doesn't count.
    /// 0x4087a0.
    fn test(&mut self, i: usize, at: [i32; 2]) -> Option<Other> {
        let Body { collides, shape, .. } = self.bodies[i];
        if collides & POINT != 0 && collides & 1 << layer::LAND != 0 {
            return self.land.solid(at[0] >> 16, at[1] >> 16).then_some(Other::Land);
        }
        self.mark(i);
        let shape = &self.shapes[shape];
        (0..u32::BITS).filter(|layer| collides & 1 << layer != 0).find_map(|layer| {
            if layer == layer::LAND {
                return (!self.land_overlapped && self.land.touches(&shape.mask, shape.origin, at)).then_some(Other::Land);
            }
            self.bodies
                .iter()
                .enumerate()
                .find(|&(j, b)| {
                    b.layer == layer && j != i && !b.gone && !b.overlapped && shape.touches(at, &self.shapes[b.shape], b.at)
                })
                .map(|(j, _)| Other::Body(j))
        })
    }

    /// Marks what body `i` overlaps where it is. 0x408320, 0x408140.
    fn mark(&mut self, i: usize) {
        let Body { id, at, shape, collides, .. } = self.bodies[i];
        let marked = Some(Marked { id, at, shape, collides });
        if self.marked == marked {
            return;
        }
        self.marked = marked;
        if collides & POINT != 0 {
            return;
        }
        let shape = &self.shapes[shape];
        if collides & 1 << layer::LAND != 0 {
            self.land_overlapped = self.land.touches(&shape.mask, shape.origin, at);
        }
        for (j, b) in self.bodies.iter_mut().enumerate() {
            if collides & 1 << b.layer != 0 {
                b.overlapped = j != i && !b.gone && shape.touches(at, &self.shapes[b.shape], b.at);
            }
        }
    }

    /// Message 0x1d: 0x40fac0 for the land, 0x40a2d0 for the bodies.
    pub fn explode(&mut self, at: [i32; 2], size: i32, strength: i32) {
        let crater = self.land.explode(size, at[0] >> 16, at[1] >> 16);
        self.events.push(Event::Explosion { at, size, crater });
        let radius = (2 * size + 4) * ONE;
        for body in self.bodies.iter_mut().filter(|b| !b.gone && !b.immune) {
            let mut way = [body.at[0].wrapping_sub(at[0]), body.at[1].wrapping_sub(at[1])];
            let distance = normalize(&mut way);
            if distance > radius {
                continue;
            }
            let damage = mul(size, div(radius - distance, radius));
            if damage != 0 {
                body.impulse(way.map(|u| mul(damage * u / 5, body.push) * strength / 100));
                body.damage += damage;
            }
        }
    }
}
