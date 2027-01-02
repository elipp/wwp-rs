//! Crates: `Task_Crate` (0x40d3f0, update 0x40ceb0), where they come down (0x4327f0), who takes them (0x40b490). Whether one comes:
//! `turn`. Offsets are the original's. Not ported: crates with traps, crate spy.

use crate::body::{Body, Kind, layer};
use crate::fixed::ONE;
use crate::flame::Fuel;
use crate::missile::thrown;
use crate::shape;
use crate::weapon::Weapon;
use crate::world::World;

/// Land, standing worms, those that act, each other, water.
const COLLIDES: u32 = 0x10020e;
const BOUNCE: i32 = 0x8000;
/// Once hurried.
const HURRIED: i32 = 0x3333;
/// On the speed, a tick, under its parachute.
const CHUTE_DRAG: i32 = 0xe8f5;
/// A tick, until it is there: 1.0.
const APPEAR: i32 = 0x51e;
/// Px free below it: opens its parachute from the first on, lets go of it below the second.
const OPENS: i32 = 180;
const LANDS: i32 = 100;
const SIZE: i32 = 50;
const LOWER: i32 = 16 * ONE;
const FUEL: Fuel = Fuel { life: 3000, every: 100, spreads: 5, lasts: false };
/// Of its four flames, each way.
const SPEED: i32 = 8 * ONE;
/// Of a sheep that was in it.
const SHEEP: [i32; 2] = [0x18000, -8 * ONE];
/// Each way from who takes it.
const REACH: i32 = 32 * ONE;
/// Layers that are in the way of a new one: standing worms, crates.
const TAKEN: u32 = 0x604;
/// Layers it keeps away from, and how far (px, across and down added): worms, mines, crates, drums.
const AVOIDED: u32 = 0x8704;
const AWAY: i32 = 64;
/// Px above the map.
const SKY: i32 = -256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goods {
    Weapon { weapon: Weapon, count: i32 },
    Health(i32),
}

/// What it says and looks like. +0x124.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Weapon,
    Health,
    Utility,
}

impl Goods {
    pub fn sort(&self) -> Sort {
        match self {
            Goods::Weapon { weapon, .. } if weapon.utility() => Sort::Utility,
            Goods::Weapon { .. } => Sort::Weapon,
            Goods::Health(_) => Sort::Health,
        }
    }
}

/// +0xf8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    /// 100: hangs in the air; 0..=1.0. +0x108.
    Appearing(i32),
    /// 0x65: under its parachute.
    Chute,
    /// 0x66.
    Sunk,
    /// 0x67: at its next update.
    Bursts,
    /// 0x68: falls, lies.
    Plain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crate {
    pub goods: Goods,
    pub drop: Drop,
    /// Of its looks. +0x274.
    pub phase: i32,
}

/// Who took what in this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    pub team: usize,
    pub goods: Goods,
}

impl World {
    pub(crate) fn crates(&self) -> usize {
        self.bodies.iter().filter(|b| matches!(b.kind, Kind::Crate(_)) && !b.gone).count()
    }

    /// 0x40d3f0. From above the map it comes by parachute, else it appears.
    pub fn spawn_crate(&mut self, at: [i32; 2], goods: Goods) -> u32 {
        // 0x453b20.
        let drop = if at[1] < -0x63ffff { Drop::Chute } else { Drop::Appearing(0) };
        let id = self.spawn(Body {
            kind: Kind::Crate(Crate { goods, drop, phase: 0 }),
            collides: 1 << layer::LAND,
            bounce: [0, BOUNCE],
            air_drag: if drop == Drop::Chute { CHUTE_DRAG } else { 0 },
            ..Body::new(layer::CRATE, shape::CRATE)
        });
        let i = self.bodies.len() - 1;
        let mut at = at;
        while !self.place(i, at) {
            at[1] -= 16 * ONE;
        }
        self.bodies[i].collides = COLLIDES;
        id
    }

    fn set_drop(&mut self, i: usize, to: Drop) {
        let body = &mut self.bodies[i];
        body.air_drag = if to == Drop::Chute { CHUTE_DRAG } else { ONE };
        if let Kind::Crate(c) = &mut body.kind {
            (c.drop, c.phase) = (to, 0);
        }
    }

    /// Message 0x18.
    pub(crate) fn hurry_crates(&mut self) {
        for i in 0..self.bodies.len() {
            if matches!(&self.bodies[i].kind, Kind::Crate(c) if matches!(c.drop, Drop::Appearing(_) | Drop::Chute)) {
                self.bodies[i].bounce[1] = HURRIED;
                self.set_drop(i, Drop::Plain);
            }
        }
    }

    /// By a blast, a blow or a bullet.
    pub(crate) fn crate_is_hit(&mut self, i: usize) {
        self.set_drop(i, Drop::Bursts);
    }

    /// Px free below it, in steps of 16. 0x40c940.
    fn clear_below(&mut self, i: usize, most: i32) -> i32 {
        let [x, y] = self.bodies[i].at;
        (0..most).step_by(16).find(|by| !self.free(i, [x, y + by * ONE])).unwrap_or(most)
    }

    /// Message 3, in one row with the missiles.
    pub(crate) fn update_crate(&mut self, i: usize) {
        let depth = self.depth();
        let body = &self.bodies[i];
        let (at, in_water) = (body.at, body.in_water);
        let Kind::Crate(Crate { goods, mut drop, .. }) = body.kind else { return };
        if body.moving() {
            self.stir();
        }
        if in_water && drop != Drop::Sunk {
            self.set_drop(i, Drop::Sunk);
            drop = Drop::Sunk;
        }
        if drop == Drop::Bursts {
            self.bodies[i].gone = true;
            self.burst_crate(at, goods);
            return;
        }
        if at[1] >> 16 >= depth {
            self.bodies[i].gone = true;
            return;
        }
        match drop {
            Drop::Appearing(shown) => {
                if shown + APPEAR >= ONE {
                    let clear = self.clear_below(i, OPENS) >= OPENS;
                    self.set_drop(i, if clear { Drop::Chute } else { Drop::Plain });
                } else if let Kind::Crate(c) = &mut self.bodies[i].kind {
                    c.drop = Drop::Appearing(shown + APPEAR);
                }
            }
            Drop::Chute => {
                if self.clear_below(i, LANDS) < LANDS {
                    self.set_drop(i, Drop::Plain);
                }
            }
            _ => {}
        }
        // Message 6.
        if let Kind::Crate(c) = &mut self.bodies[i].kind {
            c.phase = c.phase
                + match c.drop {
                    Drop::Chute | Drop::Sunk => 0x51e,
                    Drop::Plain => 0xa3d,
                    _ => 0,
                }
                & 0xffff;
        }
    }

    /// 0x40c440.
    fn burst_crate(&mut self, at: [i32; 2], goods: Goods) {
        self.explode([at[0], at[1] + LOWER], SIZE, 100);
        for speed in [[-SPEED, -SPEED], [SPEED, -SPEED], [-SPEED, SPEED], [SPEED, SPEED]] {
            self.light(at, speed, 0, FUEL);
        }
        // 0x40c1a0.
        if let Goods::Weapon { weapon: Weapon::Sheep, .. } = goods {
            let dice = self.random();
            let left = self.sheep_bag.draw(dice >> 8);
            let speed = [if left { -SHEEP[0] } else { SHEEP[0] }, SHEEP[1]];
            // Its way, for the side it faces.
            let mut sheep = thrown(Weapon::Sheep, at, [speed[0].signum() * ONE, 0], ONE, 0, 0, None);
            sheep.speed = speed;
            self.spawn(sheep);
        }
    }

    /// The first within reach. 0x40b490; `by`: the worm that gets what is in it.
    pub(crate) fn take_crate(&mut self, at: [i32; 2], team: usize, by: Option<usize>) -> bool {
        let near = |b: &Body| !b.gone && [0, 1].iter().all(|&k| at[k].wrapping_sub(b.at[k]).wrapping_abs() < REACH);
        let found = self.in_order().into_iter().find(|&i| matches!(self.bodies[i].kind, Kind::Crate(_)) && near(&self.bodies[i]));
        let Some(i) = found else { return false };
        let Kind::Crate(Crate { goods, .. }) = self.bodies[i].kind else { return false };
        self.bodies[i].gone = true;
        if let Goods::Health(health) = goods {
            if let Some(by) = by {
                self.worm(by).health += health;
            }
            // Message 8.
            self.worms_mut().filter(|(_, w)| w.team == team).for_each(|(_, w)| w.cure());
        }
        self.taken.push(Taken { team, goods });
        true
    }

    /// Where a new one may be: free, with ground below, the highest there is under the same roof. One random, if there is any. 0x4327f0.
    pub(crate) fn find_place(&mut self) -> Option<[i32; 2]> {
        let shape = &self.shapes[shape::CRATE];
        let [w, h] = [shape.mask.width(), shape.mask.height()];
        let [ox, oy] = shape.origin;
        let (width, rows) = (self.land.bounds().x1, self.water);
        let [columns, deep] = [width - w + 1, rows - h + 1];
        if columns < 1 || deep < 1 {
            return None;
        }
        // What is in the way, by pixel: the picture, so also holes that show soil.
        let index = |x: i32, y: i32| (x * rows + y) as usize;
        let mut solid = vec![false; (width * rows) as usize];
        for x in 0..width {
            for y in 0..rows {
                solid[index(x, y)] = self.land.color(x, y)[3] != 0;
            }
        }
        let bodies: Vec<&Body> = self.in_order().into_iter().map(|i| &self.bodies[i]).filter(|b| !b.gone).collect();
        for b in bodies.iter().filter(|b| TAKEN & 1 << b.layer != 0) {
            let shape = &self.shapes[b.shape];
            let [left, top] = [0, 1].map(|k| (b.at[k] >> 16) - shape.origin[k]);
            for y in 0..shape.mask.height() {
                for x in 0..shape.mask.width() {
                    let [px, py] = [left + x, top + y];
                    if (0..width).contains(&px) && (0..rows).contains(&py) && shape.mask.get(x, y) {
                        solid[index(px, py)] = true;
                    }
                }
            }
        }
        // Whether its box fits there, by its top left corner.
        let cell = |x: i32, y: i32| (x * deep + y) as usize;
        let mut free = vec![false; (columns * deep) as usize];
        // By row: the last column with something in the way.
        let mut last = vec![-1; rows as usize];
        for right in 0..width {
            for y in 0..rows {
                if solid[index(right, y)] {
                    last[y as usize] = right;
                }
            }
            let x = right + 1 - w;
            if x < 0 {
                continue;
            }
            let mut clear = 0;
            for bottom in 0..rows {
                clear = if last[bottom as usize] >= x { 0 } else { clear + 1 };
                if clear >= h {
                    free[cell(x, bottom + 1 - h)] = true;
                }
            }
            // No ground.
            for y in (0..deep).rev() {
                if !std::mem::take(&mut free[cell(x, y)]) {
                    break;
                }
            }
        }
        for b in bodies.iter().filter(|b| AVOIDED & 1 << b.layer != 0) {
            let [bx, by] = b.at.map(|v| v >> 16);
            for k in 0..=2 * AWAY {
                let x = bx - ox - AWAY + k;
                if !(0..columns).contains(&x) {
                    continue;
                }
                let half = AWAY - (k - AWAY).abs();
                let from = by - oy + 1 + half;
                let inside = |y: i32| from - y < 2 * half + 2;
                let valid = |y: i32| (0..deep - 1).contains(&y);
                // Up from its lower end: from the first that has none below it on.
                let mut below = true;
                let first = (from - 2 * half - 1..=from).rev().filter(|&y| valid(y)).find(|&y| {
                    let set = free[cell(x, y)];
                    !std::mem::replace(&mut below, set) && set
                });
                for y in first.into_iter().flat_map(|first| (0..=first).rev()).filter(|&y| valid(y)) {
                    if !std::mem::take(&mut free[cell(x, y)]) && !inside(y) {
                        break;
                    }
                }
            }
        }
        let count = free.iter().filter(|f| **f).count();
        if count == 0 {
            return None;
        }
        let n = self.random() as usize % count;
        let found = free.iter().enumerate().filter(|(_, f)| **f).nth(n)?.0 as i32;
        let (x, mut y) = (found / deep, found % deep);
        while y > 0 && free[cell(x, y - 1)] {
            y -= 1;
        }
        // Not under a border.
        if y == 0 && self.top < 0 {
            y = SKY;
        }
        Some([(x + ox) * ONE, (y + oy) * ONE])
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use land::mask::Mask;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::shape::Shape;
    use crate::world::Input;

    fn world([width, height]: [usize; 2], rects: &[i64], dug: &[Vec<i64>], water: i32, seed: u32) -> World {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
        for r in rects.chunks_exact(4) {
            for y in r[1]..r[3] {
                image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
            }
        }
        let mut soil = Img { palette: Palette(vec![[9, 0, 0]]), pixels: Pixels::new(256, 256) };
        soil.pixels.data.fill(1);
        let mut land = Land::new(&image, &soil, [0, 0, 0, 255]);
        for d in dug {
            let hole = Shape::full(d[2] as usize, d[3] as usize, [0, 0]);
            land.carve(&hole.mask, [0, 0], d[0] as i32, d[1] as i32);
        }
        let mut shapes = vec![Shape { mask: Mask::new(0, 0), origin: [0, 0] }; 6];
        shapes[shape::MISSILE] = Shape::full(7, 5, [3, 2]);
        shapes[shape::WORM] = Shape::full(9, 16, [4, 9]);
        shapes[shape::CRATE] = Shape::full(24, 29, [12, 19]);
        World::new(land, shapes, water, seed)
    }

    /// `w2.exe`'s own, over random land among bodies: the place, the way down, blasts. By `scripts/re/py/oracle.py crates`. `CRATES`:
    /// another file of it.
    #[test]
    fn reference_crates() {
        let text = match std::env::var_os("CRATES") {
            Some(path) => std::fs::read_to_string(path).unwrap(),
            None => include_str!("../tests/data/crates.txt").into(),
        };
        let (mut size, mut rects, mut dug) = ([0; 2], Vec::new(), Vec::new());
        let (mut head, mut case, mut bodies, mut count) = (Vec::new(), String::new(), Vec::new(), [0; 2]);
        let mut now = None::<(World, u32)>;
        let (mut tick, mut inputs) = (1, Vec::new());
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
                "crate" => {
                    (case, head) = (line.into(), n);
                    dug.clear();
                    bodies.clear();
                }
                "dug" => dug.push(n),
                "body" => bodies.push(Body { at: at(2), immovable: true, immune: true, ..Body::new(n[0] as u32, n[1] as usize) }),
                "place" => {
                    let mut new = world(size, &rects, &dug, head[1] as i32, head[3] as u32);
                    // Only for the search: there it moves the bottom, too.
                    let top = std::mem::replace(&mut new.top, if head[0] != 0 { 2 } else { -2046 });
                    new.wind = head[2] as i32;
                    bodies.drain(..).for_each(|b| {
                        new.spawn(b);
                    });
                    let place = new.find_place();
                    new.top = top;
                    assert_eq!((place, new.seed()), ((n[0] != 0).then(|| at(1)), n[3] as u32), "{case}");
                    now = Some((new, 0));
                    count[0] += 1;
                }
                "falls" => {
                    let (world, id) = now.as_mut().unwrap();
                    *id = world.spawn_crate(at(0), Goods::Health(25));
                    tick = 1;
                    inputs.clear();
                }
                "blast" | "at" | "end" => {
                    let (world, id) = now.as_mut().unwrap();
                    while tick < n[0] + (what != "blast") as i64 {
                        assert!(world.find(*id).is_some(), "{case}\n{line}");
                        world.tick(&std::mem::take(&mut inputs));
                        tick += 1;
                    }
                    let found = world.find(*id);
                    match what {
                        "blast" => inputs.push(Input::Explode { at: at(2), size: n[1] as i32 }),
                        "at" => {
                            let body = &world.bodies[found.unwrap_or_else(|| panic!("{case}\n{line}"))];
                            let Kind::Crate(c) = &body.kind else { unreachable!() };
                            let (drop, shown) = match c.drop {
                                Drop::Appearing(shown) => (100, shown),
                                Drop::Chute => (0x65, 0),
                                Drop::Sunk => (0x66, 0),
                                Drop::Bursts => (0x67, 0),
                                Drop::Plain => (0x68, 0),
                            };
                            let ours = [body.at[0], body.at[1], body.speed[0], body.speed[1], drop].map(i64::from);
                            assert_eq!(ours, n[1..6], "{case}\n{line}");
                            assert!(drop != 100 || shown as i64 == n[6], "{case}\n{line}");
                            count[1] += 1;
                        }
                        _ => assert!(found.is_none(), "{case}\n{line}"),
                    }
                }
                _ => {}
            }
        }
        assert!(count.iter().all(|&c| c > 0));
    }
}
