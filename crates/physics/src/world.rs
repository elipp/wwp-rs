//! `CollisionManager` (0x408750 steps, 0x4087a0 tests) and one logic tick (0x42e380).

use land::{Land, Rect};

use crate::bag::Bag;
use crate::body::{Body, Grave, Kind, POINT, Side, WATER, layer, travel};
use crate::fixed::{ONE, div, mul, normalize, random};
use crate::flame::Flame;
use crate::gas::Gas;
use crate::melee::Ball;
use crate::mine::DUDS;
use crate::missile::Throw;
use crate::shape::{MISSILE, Shape};
use crate::supply::Taken;
use crate::weapon::{LINE, Line, Weapon};
use crate::worm::{Act, FALL_DAMAGE, State};

pub const GRAVITY: i32 = 0x3d70;
/// The water's bottom, in pixels: below the line, but at least below `top`; `MARGIN` further everything is removed. 0x432e00.
const DEPTH: i32 = 160;
const DEPTH_TOP: i32 = 0x300;
const MARGIN: i32 = 40;
/// Of the map; with a border above it is 2. +0x5794.
const TOP: i32 = -2046;
/// Ticks until what just moved counts as settled. 0x43fb50.
const STIRRED: i32 = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// Not in the game: from nowhere.
    Throw(Throw),
    /// Ignored if it is gone.
    Worm { id: u32, act: Act },
    /// The one worm whose turn it is.
    Select(u32),
    /// Fire, while the team has a missile that it sets off; `None`: those from nowhere. Message 0x2d.
    SetOff(Option<usize>),
    /// Crates in the air lose their parachutes; `Game`: only while one comes. Message 0x18.
    Hurry,
    /// Not in the game.
    Explode { at: [i32; 2], size: i32 },
    /// Not in the game: one comes now, whatever the scheme. Only `Game` takes it.
    Crate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Explosion {
        at: [i32; 2],
        size: i32,
        /// Where the land may have changed.
        crater: Option<Rect>,
    },
    /// A gun's bullet: where its worm is.
    Shot { weapon: Weapon, from: [i32; 2], facing: i32, impact: Option<Impact> },
    /// A blow landed, or a dragon ball ended; the engine's sprite.
    Struck { at: [i32; 2], sprite: usize },
    /// The water took it.
    Flood(Rect),
    /// A flame, an uppercut, a blowtorch or a drill took some land.
    Dug(Rect),
    Smoke { at: [i32; 2], puff: Puff, count: i32 },
    /// A mine that went out instead of off.
    Dud([i32; 2]),
}

/// By the engine's sprite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puff {
    /// 0x273, a flame's.
    Flame,
    /// 0x26d, where it burnt something.
    Hit,
    /// 0x26e, the water put it out.
    Doused,
    /// 0x8f, of a burnt worm.
    Scorched,
    /// 0x5b, behind an uppercut, from a holy hand grenade that hit something.
    Rising,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Impact {
    pub at: [i32; 2],
    pub size: i32,
    /// As in `Event::Explosion`.
    pub crater: Option<Rect>,
}

#[derive(Clone, Copy)]
pub(crate) enum Other {
    Land,
    Body(usize),
}

/// Of `World::climb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Climb {
    Step,
    /// No ground.
    Off,
    Blocked,
}

/// Rising water: from, to (16.16), progress, its step. 0x44b830.
#[derive(Clone, Copy)]
struct Rise {
    from: i32,
    to: i32,
    progress: i32,
    step: i32,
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
    /// In the order they came.
    pub(crate) bodies: Vec<Body>,
    /// In the order they came.
    pub(crate) flames: Vec<Flame>,
    pub(crate) balls: Vec<Ball>,
    /// In the order it came.
    pub(crate) gas: Vec<Gas>,
    /// Indices of `bodies` in the order of steps and of tests within a layer; a change of layer moves one to the end.
    /// Holes close after the tick.
    slots: Vec<Option<usize>>,
    /// Pixels; water is below this.
    pub water: i32,
    rise: Option<Rise>,
    /// Pixels.
    pub top: i32,
    /// Of a fall by itself; the scheme's.
    pub fall_damage: i32,
    /// Ignores `Row::power`: all weapons charge. Not in the game.
    pub charge_all: bool,
    /// Some of the map's mines are; the scheme's.
    pub duds: bool,
    /// game + 0x121c.
    pub(crate) dud_bag: Bag<bool>,
    /// Whether a sheep out of a crate goes left. game + 0x1548.
    pub(crate) sheep_bag: Bag<bool>,
    /// The ninja rope's; the scheme's.
    pub(crate) line: Line,
    /// 0: all is at rest. +0x5e8.
    pub(crate) busy: i32,
    /// The last shot is out: message 0x4b.
    pub(crate) shot: bool,
    /// The rope held in this tick: shots left. 0x41dcd0.
    pub(crate) held: Option<i32>,
    /// What the active worm fired in this tick; the rope: at its first hold. Message 0x4a.
    pub(crate) fired: Option<Weapon>,
    /// Worms the gas got in this tick, and the comment: index below `gas::COMMENTS`.
    pub(crate) sickened: Vec<(u32, usize)>,
    /// Crates, in this tick.
    pub(crate) taken: Vec<Taken>,
    pub gravity: i32,
    /// Of the team at turn.
    pub(crate) fast_walk: bool,
    pub wind: i32,
    tick: i32,
    seed: u32,
    last_id: u32,
    pub(crate) marked: Option<Marked>,
    land_overlapped: bool,
    pub(crate) events: Vec<Event>,
}

impl World {
    /// `shapes`: see `Shape::cut`.
    pub fn new(land: Land, shapes: Vec<Shape>, water: i32, seed: u32) -> Self {
        Self {
            land,
            shapes,
            bodies: Vec::new(),
            flames: Vec::new(),
            balls: Vec::new(),
            gas: Vec::new(),
            slots: Vec::new(),
            water,
            rise: None,
            top: TOP,
            fall_damage: FALL_DAMAGE,
            charge_all: false,
            duds: true,
            dud_bag: Bag::new(DUDS.to_vec()),
            sheep_bag: Bag::new(vec![false, true]),
            line: LINE,
            busy: 0,
            shot: false,
            held: None,
            fired: None,
            sickened: Vec::new(),
            taken: Vec::new(),
            gravity: GRAVITY,
            fast_walk: false,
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

    pub fn flames(&self) -> &[Flame] {
        &self.flames
    }

    /// Dragon balls.
    pub fn balls(&self) -> &[Ball] {
        &self.balls
    }

    pub fn gas(&self) -> &[Gas] {
        &self.gas
    }

    pub fn ticks(&self) -> i32 {
        self.tick
    }

    /// Only the clock.
    #[cfg(test)]
    pub(crate) fn pass(&mut self, ticks: i32) {
        self.tick += ticks;
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub(crate) fn depth(&self) -> i32 {
        (self.water + DEPTH).max(self.top + DEPTH_TOP) + MARGIN
    }

    pub(crate) fn stir(&mut self) {
        self.busy = STIRRED;
    }

    pub fn busy(&self) -> bool {
        self.busy != 0
    }

    /// Message 0x5a: by `by` px within `seconds`.
    pub(crate) fn raise_water(&mut self, by: i32, seconds: i32) {
        let from = self.water * ONE;
        self.rise = Some(Rise { from, to: (from - by * ONE).max(0), progress: 0, step: ONE / (seconds * 50) });
        self.stir();
    }

    fn update_water(&mut self) {
        let Some(rise) = &mut self.rise else { return };
        let line = rise.from + mul(rise.to - rise.from, rise.progress) >> 16;
        rise.progress += rise.step;
        if rise.progress >= ONE {
            self.rise = None;
        }
        if line < self.water {
            self.events.extend(self.land.flood(line..self.water).map(Event::Flood));
            self.water = line;
            self.marked = None;
        }
        self.stir();
    }

    pub(crate) fn bury(&mut self, at: [i32; 2], look: i32) {
        self.spawn(Body {
            kind: Kind::Grave(Grave { look, phase: 0 }),
            collides: 1 << layer::LAND | WATER,
            bounce: [0x9999, 0x9999],
            push: ONE / 2,
            at,
            speed: [0, -2 * ONE],
            ..Body::new(layer::GRAVE, MISSILE)
        });
    }

    fn update_grave(&mut self, i: usize) {
        let depth = self.depth();
        let body = &mut self.bodies[i];
        if body.in_water {
            body.collides = WATER;
            body.immune = true;
        }
        body.gone |= body.at[1] >> 16 >= depth;
        if let Kind::Grave(grave) = &mut body.kind {
            grave.phase = grave.phase.wrapping_add(0x51e);
        }
        if body.moving() {
            self.stir();
        }
    }

    pub(crate) fn random(&mut self) -> u32 {
        random(&mut self.seed, self.tick)
    }

    pub fn spawn(&mut self, body: Body) -> u32 {
        let id = self.new_id();
        self.slots.push(Some(self.bodies.len()));
        self.bodies.push(Body { id, ..body });
        self.marked = None;
        id
    }

    /// Of bodies, flames, balls and gas.
    pub(crate) fn new_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    /// Takes back the last one.
    pub(crate) fn unspawn(&mut self) {
        self.bodies.pop();
        self.slots.pop();
        self.marked = None;
    }

    /// Index into `bodies`, which is sorted by id.
    pub(crate) fn find(&self, id: u32) -> Option<usize> {
        self.bodies.binary_search_by_key(&id, |b| b.id).ok()
    }

    pub fn tick(&mut self, inputs: &[Input]) -> Vec<Event> {
        self.busy = (self.busy - 1).max(0);
        // One that changes its layer meanwhile gets another step at the end.
        let mut slot = 0;
        while let Some(&body) = self.slots.get(slot) {
            slot += 1;
            if let Some(i) = body {
                self.step(i, slot as i32);
            }
        }
        for input in inputs {
            match input {
                Input::Throw(throw) => self.throw(throw),
                &Input::Worm { id, act } => self.act(id, act),
                &Input::Select(id) => self.select(id),
                &Input::SetOff(team) => self.set_off(team),
                Input::Hurry => self.hurry_crates(),
                Input::Crate => {}
                &Input::Explode { at, size } => self.explode(at, size, 100),
            }
        }
        // The missiles' parent comes before the teams (0x44a270, 0x44a830), so what a worm throws starts a tick later.
        // Clusters come at the end and are updated in the same tick (0x447ae0).
        let mut i = 0;
        while i < self.bodies.len() {
            match self.bodies[i].kind {
                Kind::Missile(_) => self.update_missile(i),
                Kind::Mine(_) => self.update_mine(i),
                Kind::Drum(_) => self.update_drum(i),
                Kind::Crate(_) => self.update_crate(i),
                _ => {}
            }
            i += 1;
        }
        self.update_balls();
        self.update_gas();
        // 0x44a1b0: after the missiles' parent, before the teams.
        self.update_flames();
        for i in 0..self.bodies.len() {
            if let Kind::Worm(_) = self.bodies[i].kind {
                self.update_worm(i);
            }
        }
        for i in 0..self.bodies.len() {
            if let Kind::Grave(_) = self.bodies[i].kind {
                self.update_grave(i);
            }
        }
        self.sweep();
        self.update_water();
        self.tick += 1;
        std::mem::take(&mut self.events)
    }

    /// Removes what is gone. 0x4082a0.
    fn sweep(&mut self) {
        self.flames.retain(|f| !f.gone);
        self.balls.retain(|b| !b.gone);
        self.gas.retain(|g| !g.gone);
        if self.bodies.iter().any(|b| b.gone) {
            let mut kept = 0;
            let moved: Vec<_> = self
                .bodies
                .iter()
                .map(|b| {
                    kept += !b.gone as usize;
                    (!b.gone).then(|| kept - 1)
                })
                .collect();
            for slot in &mut self.slots {
                *slot = slot.and_then(|i| moved[i]);
            }
            self.bodies.retain(|b| !b.gone);
            self.marked = None;
        }
        self.slots.retain(Option::is_some);
    }

    /// Bodies in the order of their slots.
    pub(crate) fn in_order(&self) -> Vec<usize> {
        self.slots.iter().flatten().copied().collect()
    }

    /// 0x40bdd0.
    pub(crate) fn set_layer(&mut self, i: usize, layer: u32) {
        if self.bodies[i].layer == layer {
            return;
        }
        self.bodies[i].layer = layer;
        for slot in &mut self.slots {
            if *slot == Some(i) {
                *slot = None;
            }
        }
        self.slots.push(Some(i));
        self.marked = None;
    }

    /// 0x4083a0.
    /// `index`: from 1.
    pub(crate) fn step(&mut self, i: usize, index: i32) {
        let body = &mut self.bodies[i];
        if body.immovable {
            return;
        }
        // So one whose ground is dug away hangs for up to 13 ticks.
        if (self.tick + index) % 13 == 0 || body.moving() {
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
        let roped = self.bodies[i].rope.is_some();
        if roped {
            self.swings(i);
        }
        let mut time = if roped { 0 } else { ONE };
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
                Some((other, side)) if self.bodies[i].worm().is_some() => self.worm_hits(i, other, side),
                Some((other, side)) => self.meet(i, other, side),
            }
        }
        let body = &mut self.bodies[i];
        if !roped {
            body.roll();
        }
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
            if body.worm().is_some_and(|w| w.state != State::Flying) {
                self.set_state(i, State::Flying);
            }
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
        // 0x408250.
        if body.rope.is_some() {
            let body = &mut self.bodies[i];
            body.speed[1] += gravity;
            body.falling = true;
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

    /// Body `i` ran into `other`.
    pub(crate) fn meet(&mut self, i: usize, other: Other, side: Side) {
        let layer = self.layer(other);
        let speed = self.bodies[i].speed;
        let mut walks = false;
        // 0x412c50.
        if let Kind::Missile(missile) = &mut self.bodies[i].kind {
            missile.knocked(speed);
            if missile.shell().triggers & 1 << layer != 0 {
                missile.hit = Some(speed);
                return;
            }
            walks = missile.animal.is_some();
            if !walks && side == Side::Down {
                // Whether it hops (row +0xb8: the sides, 8 = down; +0xbc: the odds, 0 here).
                self.random();
            }
        }
        if walks && self.animal_lands(i) {
            return;
        }
        self.meet_plain(i, other, side);
        if walks {
            self.animal_bounced(i, speed[0], side);
        }
    }

    /// 0x40a910.
    fn meet_plain(&mut self, i: usize, other: Other, side: Side) {
        if let Other::Body(j) = other {
            let dealt = match self.bodies[j].kind {
                Kind::Worm(_) => self.worm_is_hit(j, i, side),
                // As land. vf10, 0x40e200.
                Kind::Drum(_) | Kind::Crate(_) => false,
                _ => self.share(j, i, side),
            };
            if dealt {
                return;
            }
        }
        self.bounce(i, side);
        if let Other::Body(j) = other {
            self.bodies[j].settle();
        }
    }

    pub(crate) fn layer(&self, other: Other) -> u32 {
        match other {
            Other::Land => layer::LAND,
            Other::Body(j) => self.bodies[j].layer,
        }
    }

    /// `by` ran into `i`; always true. 0x40a670.
    pub(crate) fn share(&mut self, i: usize, by: usize, side: Side) -> bool {
        if let Ok([body, by]) = self.bodies.get_disjoint_mut([i, by]) {
            body.hit_by(by, side);
        }
        true
    }

    /// 0x40a5c0.
    fn bounce(&mut self, i: usize, side: Side) {
        let Body { at: [x, y], speed: [vx, _], slides, .. } = self.bodies[i];
        if slides && side.axis() == 0 {
            let x = if vx >= 0 { x + ONE } else { x - ONE };
            if self.place(i, [x, y - ONE]) || self.place(i, [x, y + ONE]) {
                self.bodies[i].slide();
                return;
            }
        }
        self.bodies[i].bounce(side);
    }

    pub(crate) fn free(&mut self, i: usize, at: [i32; 2]) -> bool {
        self.test(i, at).is_none()
    }

    /// Moves it there if that is free. vf51, 0x4092f0.
    pub(crate) fn place(&mut self, i: usize, at: [i32; 2]) -> bool {
        let free = self.free(i, at);
        if free {
            let body = &mut self.bodies[i];
            body.at = at;
            body.asleep = false;
        }
        free
    }

    /// Where a step of `dx` from `at` gets it, at most `most` px up or down. `Off` changes only x, `Blocked` nothing.
    /// vf54, 0x40a9f0.
    pub(crate) fn climb(&mut self, i: usize, at: &mut [i32; 2], dx: i32, most: i32) -> Climb {
        let x = at[0] + dx;
        let mut y = at[1];
        if self.free(i, [x, y]) {
            for _ in 0..most {
                if !self.free(i, [x, y + ONE]) {
                    *at = [x, y];
                    return Climb::Step;
                }
                y += ONE;
            }
            at[0] = x;
            return Climb::Off;
        }
        for _ in 0..most {
            y -= ONE;
            if self.free(i, [x, y]) {
                *at = [x, y];
                return Climb::Step;
            }
        }
        Climb::Blocked
    }

    pub(crate) fn test_beside(&mut self, i: usize, by: [i32; 2]) -> Option<Other> {
        let at = self.bodies[i].at;
        self.test(i, [at[0] + by[0], at[1] + by[1]])
    }

    /// What body `i` would touch at `at`: the lowest layer first. What it overlaps where it is now doesn't count.
    /// 0x4087a0.
    pub(crate) fn test(&mut self, i: usize, at: [i32; 2]) -> Option<Other> {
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
            let mut slots = self.slots.iter().flatten();
            let hit = slots.find(|&&j| {
                let b = &self.bodies[j];
                b.layer == layer && j != i && !b.gone && !b.overlapped && shape.touches(at, &self.shapes[b.shape], b.at)
            });
            hit.map(|&j| Other::Body(j))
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

    pub fn explode(&mut self, at: [i32; 2], size: i32, strength: i32) {
        self.blast(at, size, strength, 0);
    }

    /// Message 0x1d: 0x40fac0 for the land, 0x40a2d0 for the bodies. `most`: see `Shell`.
    pub(crate) fn blast(&mut self, at: [i32; 2], size: i32, strength: i32, most: i32) {
        let crater = self.land.explode(size, at[0] >> 16, at[1] >> 16);
        self.events.push(Event::Explosion { at, size, crater });
        self.fan(at, size);
        let radius = (2 * size + 4) * ONE;
        for i in 0..self.bodies.len() {
            let body = &mut self.bodies[i];
            if body.gone || body.immune {
                continue;
            }
            let mut way = [body.at[0].wrapping_sub(at[0]), body.at[1].wrapping_sub(at[1])];
            let distance = normalize(&mut way);
            let damage = if distance > radius { 0 } else { mul(size, div(radius - distance, radius)) };
            if damage != 0 {
                body.impulse(way.map(|u| mul(damage * u / 5, body.push) * strength / 100));
            }
            if self.rope_near(i, at, size) {
                self.set_state(i, State::LetGo);
            }
            let body = &mut self.bodies[i];
            if damage != 0 {
                if let Kind::Grave(_) = body.kind {
                    // Up or down only.
                    body.speed[0] = 0;
                    continue;
                }
                if let Kind::Drum(drum) = &mut body.kind {
                    drum.burst = true;
                }
                if let Kind::Crate(_) = body.kind {
                    self.crate_is_hit(i);
                    continue;
                }
                body.damage += damage;
                if body.worm().is_some() {
                    self.worm_is_blasted(i, most);
                }
            }
        }
    }
}
