//! `Task_Mine` (0x410e50, update 0x4106b0). The map's own and those worms lay. Offsets are the original's.

use crate::body::{Body, FRICTION, Kind, WATER, layer};
use crate::fixed::{ONE, atan};
use crate::missile::TICK_MS;
use crate::shape;
use crate::world::{Event, World};

/// Land, standing worms, 6, crates, 15 and water. Not mines.
const COLLIDES: u32 = 0x108646;
/// Worms in any state. Row +0x40.
const WAKES: u32 = 0x3c;
/// Px, across and down added. Row +0x38.
const RANGE: i32 = 0x30;
/// ms. Row +0x3c (scheme), +0x44.
const ARMING: i32 = 4000;
const FUSE: i32 = 3000;
/// Row +0x50; the scheme's middle power.
const SIZE: i32 = 50;
/// The blast's center below it. 0x4104a0.
const LOWER: i32 = 16 * ONE;
const BOUNCE: i32 = 0x9999;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mine {
    /// ms until it wakes for worms; 0: it does. +0x11c.
    arming: i32,
    /// Wakes at all: until the round is over. +0x104.
    live: bool,
    /// ms; runs once it is lit. +0x118.
    pub fuse: i32,
    /// A worm came near. +0x128.
    pub lit: bool,
    /// +0x120.
    range: i32,
    /// By a worm: never a dud. +0x13c.
    laid: bool,
    /// Went out instead of off. +0x138.
    pub dud: bool,
}

/// Draws all of them before any comes again (`RandomList`, 0x4356f0).
#[derive(Clone, Debug)]
pub(crate) struct Bag {
    left: Vec<bool>,
    drawn: Vec<bool>,
}

impl Bag {
    /// One in six. 0x42cb50.
    pub(crate) fn duds() -> Self {
        Self { left: vec![false, false, false, false, false, true], drawn: Vec::new() }
    }

    fn draw(&mut self, dice: u32) -> bool {
        let one = self.left.swap_remove((dice & 0xffff) as usize % self.left.len());
        self.drawn.push(one);
        if self.left.is_empty() {
            std::mem::swap(&mut self.left, &mut self.drawn);
        }
        one
    }
}

impl World {
    /// The map's: armed, on the ground below. `fuse`: ms.
    pub fn spawn_mine(&mut self, at: [i32; 2], fuse: i32) -> u32 {
        let id = self.mine(at, [0, 0], Mine { arming: 0, live: true, fuse, lit: false, range: RANGE, laid: false, dud: false });
        let i = self.bodies.len() - 1;
        self.arm(i);
        let mut below = [at[0], at[1] + ONE];
        while below[1] >> 16 < self.water && self.place(i, below) {
            below[1] += ONE;
        }
        if let Some(slope) = self.slope(i, below, 4) {
            self.bodies[i].angle = atan(slope);
        }
        id
    }

    /// A worm's.
    pub(crate) fn lay_mine(&mut self, at: [i32; 2], speed: [i32; 2]) -> u32 {
        self.mine(at, speed, Mine { arming: ARMING, live: true, fuse: FUSE, lit: false, range: RANGE, laid: true, dud: false })
    }

    /// (Where there is no room it stays at the default place, far above the map.)
    fn mine(&mut self, at: [i32; 2], speed: [i32; 2], mine: Mine) -> u32 {
        let id = self.spawn(Body {
            kind: Kind::Mine(mine),
            collides: 1 << layer::LAND,
            bounce: [BOUNCE, BOUNCE],
            // Until it is armed.
            friction: 0,
            in_water_drag: (at[0].wrapping_add(at[1]) / 256 & 0xffff) / 20 + 0xcccc,
            ..Body::new(layer::MINE, shape::MISSILE)
        });
        let i = self.bodies.len() - 1;
        self.place(i, at);
        self.bodies[i].speed = speed;
        self.bodies[i].collides = COLLIDES;
        id
    }

    /// Message 0x16: the round is over.
    pub(crate) fn calm(&mut self) {
        self.calm_flames();
        for body in &mut self.bodies {
            if let Kind::Mine(mine) = &mut body.kind {
                (mine.live, mine.lit) = (false, false);
            }
        }
    }

    /// 0x4101c0.
    fn arm(&mut self, i: usize) {
        self.bodies[i].friction = FRICTION;
        self.bodies[i].slides = true;
        if let Kind::Mine(mine) = &mut self.bodies[i].kind {
            mine.arming = 0;
        }
    }

    /// A worm within `range` px. 0x4104d0.
    fn wakes(&self, i: usize, range: i32) -> bool {
        let [x, y] = self.bodies[i].at;
        self.bodies.iter().any(|b| {
            let [dx, dy] = [x.wrapping_sub(b.at[0]), y.wrapping_sub(b.at[1])].map(|d| (d >> 16).abs());
            !b.gone && WAKES & 1 << b.layer != 0 && dx + dy <= range
        })
    }

    /// Message 3: once a tick, after the step; in one row with the missiles.
    pub(crate) fn update_mine(&mut self, i: usize) {
        let body = &self.bodies[i];
        let Body { at, speed: [vx, vy], in_water, .. } = *body;
        let moving = body.moving();
        let Kind::Mine(mut mine) = body.kind.clone() else { return };
        // The slower, the less often it looks.
        let every = (10 - ((vx.abs() + vy.abs()) * 4 >> 16)).max(1);
        if mine.arming > 0 {
            mine.arming -= TICK_MS;
            if mine.arming <= 0 {
                self.arm(i);
                mine.arming = 0;
            }
        } else if in_water {
        } else if !mine.lit {
            mine.lit = self.ticks() % every == 0 && mine.live && self.wakes(i, mine.range);
        } else {
            mine.fuse -= TICK_MS;
            if mine.fuse < 1 {
                let dice = self.random();
                let dud = self.dud_bag.draw(dice);
                if !(dud && self.duds && !mine.laid && self.wakes(i, 2 * SIZE + 10)) {
                    self.bodies[i].gone = true;
                    self.explode([at[0], at[1] + LOWER], SIZE, 100);
                    return;
                }
                mine = Mine { fuse: 0, lit: false, range: 0, dud: true, ..mine };
                self.events.push(Event::Dud(at));
            }
        }
        if at[1] >> 16 >= self.depth() {
            self.bodies[i].gone = true;
            return;
        }
        if moving || mine.lit || mine.arming != 0 {
            self.stir();
        }
        let body = &mut self.bodies[i];
        body.kind = Kind::Mine(mine);
        if in_water {
            // Sinks through everything.
            body.collides = WATER;
        }
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::shape::Shape;
    use crate::world::Input;

    fn world([width, height]: [usize; 2], rects: &[i64], water: i32, seed: u32) -> World {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
        for r in rects.chunks_exact(4) {
            for y in r[1]..r[3] {
                image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
            }
        }
        let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
        World::new(Land::new(&image, &soil, [0; 4]), vec![Shape::full(7, 5, [3, 2]); 4], water, seed)
    }

    /// `w2.exe`'s own, over random land: falling, arming, worms and blasts beside them, duds, water. By
    /// `scripts/re/py/oracle.py mines`. `MINES`: another file of it.
    #[test]
    fn reference_mines() {
        let text = match std::env::var_os("MINES") {
            Some(path) => std::fs::read_to_string(path).unwrap(),
            None => include_str!("../tests/data/mines.txt").into(),
        };
        let (mut size, mut rects, mut count) = ([0; 2], Vec::new(), 0);
        let (mut mined, mut tick) = (None::<(World, u32, &str)>, 1);
        // Of the next tick.
        let mut inputs = Vec::new();
        for line in text.lines() {
            let (what, rest) = line.split_once(' ').unwrap();
            if what == "#" {
                continue;
            }
            let n: Vec<i64> = rest.split_whitespace().map(|w| w.parse().unwrap()).collect();
            let at = |k: usize| [n[k] as i32, n[k + 1] as i32];
            match what {
                "size" => size = [n[0] as usize, n[1] as usize],
                "land" => rects = n,
                "mine" => {
                    let mut new = world(size, &rects, n[9] as i32, n[10] as u32);
                    new.duds = n[1] != 0;
                    new.dud_bag.left.extend((0..n[2]).map(|_| true));
                    for _ in 0..n[3] {
                        new.dud_bag.draw(0);
                    }
                    for layer in 3..=5 {
                        let at = [-5000 * ONE, 0];
                        new.spawn(Body { at, immovable: true, immune: true, ..Body::new(layer, shape::MISSILE) });
                    }
                    let id = if n[0] != 0 { new.lay_mine(at(4), at(6)) } else { new.spawn_mine(at(4), n[8] as i32) };
                    (mined, tick) = (Some((new, id, line)), 1);
                    inputs.clear();
                }
                "worm" | "blast" | "at" | "end" => {
                    let (world, id, mine) = mined.as_mut().unwrap();
                    // An `at` or `end` is after its tick, the others before.
                    let after = what == "at" || what == "end";
                    let mut events = Vec::new();
                    while tick < n[0] + after as i64 {
                        events = world.tick(&std::mem::take(&mut inputs));
                        tick += 1;
                        assert!(tick > n[0] || world.find(*id).is_some(), "gone at {}: {mine}\n{line}", tick - 1);
                    }
                    let found = world.find(*id);
                    match what {
                        "worm" => {
                            world.bodies[n[1] as usize].at = at(2);
                            world.marked = None;
                        }
                        "blast" => inputs.push(Input::Explode { at: at(2), size: n[1] as i32 }),
                        "at" => {
                            let body = &world.bodies[found.unwrap_or_else(|| panic!("gone: {mine}\n{line}"))];
                            let Kind::Mine(m) = &body.kind else { unreachable!() };
                            let mut ours = vec![world.seed() as i64];
                            ours.extend([body.at[0], body.at[1], body.speed[0], body.speed[1], body.angle].map(i64::from));
                            ours.extend([m.arming, m.fuse, m.lit as i32, m.dud as i32].map(i64::from));
                            assert_eq!(ours, n[1..], "{mine}\n{line}");
                        }
                        _ => {
                            assert!(found.is_none(), "{mine}\n{line}");
                            let mut ours = vec![world.seed() as i64];
                            if n.len() > 2 {
                                let Some(Event::Explosion { at: [x, y], size, .. }) = events.last() else { panic!("{mine}") };
                                ours.extend([*x, *y, *size, 100, 0].map(i64::from));
                            }
                            assert_eq!(ours, n[1..], "{mine}\n{line}");
                            count += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        assert!(count > 0);
    }
}
