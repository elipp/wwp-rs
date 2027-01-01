//! `Task_Missile` (0x4133f0, update 0x413d10), what a weapon's row says of it.

use crate::animal::Animal;
use crate::body::{Body, FRICTION, Kind, WATER, layer};
use crate::fixed::{ONE, cos, mul, sin};
use crate::homing::Homing;
use crate::shape;
use crate::weapon::{Clusters, Faces, SMOKES, Shell, Weapon};
use crate::world::{Event, Puff, World};

/// Of a throw at full power, a tick.
pub(crate) const SPEED: i32 = 24;
/// Pixels; outside it explodes.
const RANGE: std::ops::RangeInclusive<i32> = -4000 * ONE..=5920 * ONE;
pub const TICK_MS: i32 = 20;
/// Px further down that one goes while it steers.
const STEERED: i32 = 0x80;
/// Of a trail.
const PUFF: (usize, i32) = (0x8e, 100);
/// Of the fuse, ms.
const CRY: i32 = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missile {
    pub weapon: Weapon,
    /// One of those its burst scattered. +0x150.
    pub cluster: bool,
    /// ms.
    pub fuse: i32,
    /// The player's, for its clusters.
    bounce: i32,
    /// Whose; `None`: from nowhere.
    pub team: Option<usize>,
    /// Its speed as it hit what sets it off: bursts in this tick's update. +0xf8, +0x3b0.
    pub(crate) hit: Option<[i32; 2]>,
    /// Told to burst: as `hit`.
    pub(crate) due: bool,
    /// If its shell walks.
    pub animal: Option<Animal>,
    /// If its shell seeks.
    pub homing: Option<Homing>,
    /// ms left of `Shell::rest`. +0x38c.
    rest: i32,
    /// Puffs due, puffs a tick. Looks only. +0x120, +0x124.
    smoke: [i32; 2],
}

impl Missile {
    pub fn shell(&self) -> &'static Shell {
        let row = self.weapon.row();
        let clusters = row.clusters.as_ref().filter(|_| self.cluster);
        clusters.map(|c| &c.shell).or(row.shell()).expect("guns have no missiles")
    }

    /// The engine's id of its sprite, what that shows. 0x411510.
    pub fn looks(&self) -> (usize, Faces) {
        let shell = self.shell();
        match &shell.seek {
            Some(seek) if self.steers() => (seek.sprite, seek.faces),
            _ => (shell.sprite, shell.faces),
        }
    }

    /// Puffs a second; their sprite and its speed, percent.
    pub fn trail(&self) -> (i32, (usize, i32)) {
        let shell = self.shell();
        match &shell.seek {
            Some(seek) if self.steers() => (seek.trail, seek.puff),
            _ => (shell.trail, PUFF),
        }
    }

    /// Hit something at `speed`. 0x412c50.
    pub(crate) fn knocked(&mut self, speed: [i32; 2]) {
        if self.shell().collides & SMOKES != 0 {
            self.smoke[1] += (speed[0].abs() + speed[1].abs()) / 2;
        }
    }

    /// How many puffs now. 0x412960.
    fn puffs(&mut self) -> i32 {
        let [due, rate] = &mut self.smoke;
        *due += *rate;
        *rate = (*rate - 0xccc).clamp(0, ONE);
        let count = *due >> 16;
        *due &= 0xffff;
        count
    }

    fn steers(&self) -> bool {
        self.homing.is_some_and(|h| h.steers())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Throw {
    pub weapon: Weapon,
    pub at: [i32; 2],
    pub angle: i32,
    /// 0..=1.0.
    pub power: i32,
    /// ms; the player's.
    pub fuse: i32,
    /// Percent, the player's; the game has 30 and 60.
    pub bounce: i32,
    /// For those that seek.
    pub target: [i32; 2],
}

/// 0x421f20. `direction`: a unit vector; `fuse`, `bounce`: the player's.
pub(crate) fn thrown(
    weapon: Weapon,
    at: [i32; 2],
    direction: [i32; 2],
    power: i32,
    fuse: i32,
    bounce: i32,
    team: Option<usize>,
) -> Body {
    let missile = Missile { weapon, cluster: false, fuse, bounce, team, hit: None, due: false, animal: None, homing: None, rest: 0, smoke: [0; 2] };
    flying(missile, at, direction.map(|d| mul(d, power) * SPEED))
}

/// Steers there if it can.
pub(crate) fn aimed(mut body: Body, target: [i32; 2]) -> Body {
    if let Kind::Missile(missile) = &mut body.kind {
        missile.homing = missile.shell().seek.as_ref().map(|seek| Homing::new(seek, target));
    }
    body
}

/// `missile.fuse` is the player's.
fn flying(missile: Missile, at: [i32; 2], speed: [i32; 2]) -> Body {
    let shell = missile.shell();
    let or = |own: i32, players: i32| if own == 0 { players } else { own };
    let animal = shell.walk.as_ref().map(|_| Animal::new(at, speed, missile.animal.and_then(|a| a.by)));
    Body {
        collides: shell.triggers | shell.collides,
        wind: shell.wind * ONE / 100,
        bounce: [0x9999, if animal.is_some() { 0 } else { or(shell.bounce, missile.bounce) * ONE / 100 }],
        friction: FRICTION * shell.friction / 100,
        at,
        speed,
        immune: shell.wind == 0,
        kind: Kind::Missile(Missile { fuse: or(shell.fuse, missile.fuse), animal, rest: shell.rest, smoke: [0; 2], ..missile }),
        ..Body::new(layer::MISSILE, shape::MISSILE)
    }
}

impl World {
    /// Nothing if it is a gun.
    pub(crate) fn throw(&mut self, throw: &Throw) {
        if throw.weapon.row().shell().is_none() {
            return;
        }
        let direction = [sin(throw.angle), -cos(throw.angle)];
        let Throw { weapon, at, power, fuse, bounce, target, .. } = *throw;
        self.launch(aimed(thrown(weapon, at, direction, power, fuse, bounce, None), target), None);
    }

    /// `by`: its thrower, which does not set it off here; after that it does not while they overlap. 0x420120.
    pub(crate) fn launch(&mut self, body: Body, by: Option<u32>) {
        let Kind::Missile(missile) = &body.kind else { return };
        // What sets it off, and land.
        let shape = &self.shapes[body.shape];
        let triggers = missile.shell().triggers;
        let hit = |b: &Body| {
            !b.gone && Some(b.id) != by && triggers & 1 << b.layer != 0 && shape.touches(body.at, &self.shapes[b.shape], b.at)
        };
        if self.land.touches(&shape.mask, shape.origin, body.at) || self.bodies.iter().any(hit) {
            self.marked = None;
            self.burst(body.at, body.speed, missile);
        } else {
            self.spawn(body);
        }
    }

    /// Message 3: once a tick, after the step.
    pub(crate) fn update_missile(&mut self, i: usize) {
        self.stir();
        let body = &self.bodies[i];
        let (at, in_water, moving) = (body.at, body.in_water, body.moving());
        if moving && !in_water {
            // Jitter, which none here has (row +0x80 = 0).
            self.random();
            self.random();
        }
        let depth = self.depth();
        let Kind::Missile(missile) = &mut self.bodies[i].kind else { return };
        let mut burst = missile.hit.is_some() || missile.due || !RANGE.contains(&at[0]);
        let count = missile.puffs();
        let mut cries = false;
        if !in_water {
            if missile.fuse == 0 {
                burst |= missile.rest == 0;
                if !moving {
                    missile.rest = (missile.rest - TICK_MS).max(0);
                }
            }
            let before = missile.fuse;
            missile.fuse = (before - TICK_MS).max(0);
            cries = missile.weapon.row().cries && !missile.cluster && before >= CRY && missile.fuse < CRY;
        }
        let missile = missile.clone();
        if count > 0 {
            self.events.push(Event::Smoke { at, puff: Puff::Rising, count });
        }
        if cries {
            // What it says.
            self.random();
        }
        if at[1] >> 16 >= depth + if missile.steers() { STEERED } else { 0 } {
            self.bodies[i].gone = true;
            return;
        }
        let missile = if missile.animal.is_some() {
            // (Bursts where it was before.)
            self.update_animal(i);
            let Kind::Missile(missile) = &self.bodies[i].kind else { return };
            missile.clone()
        } else {
            self.update_homing(i);
            missile
        };
        if burst {
            self.bodies[i].gone = true;
            self.burst(at, self.bodies[i].speed, &missile);
        } else if in_water {
            // Sinks through everything.
            self.bodies[i].collides = WATER;
        }
    }

    /// 0x413c40.
    fn burst(&mut self, at: [i32; 2], speed: [i32; 2], missile: &Missile) {
        // How much the size varies, which is 0 (0x43f870, row +0x54).
        self.random();
        let shell = missile.shell();
        let [x, y] = at;
        if shell.size != 0 {
            self.blast([x, y + shell.lower * shell.size / 200 * ONE], shell.size, shell.strength, shell.most);
        }
        if let Some(clusters) = &missile.weapon.row().clusters
            && !missile.cluster
        {
            self.scatter(at, speed, missile, clusters);
        }
        // 0x411ac0.
        if let Some(fuel) = shell.fire {
            self.light(at, [0, 4 * ONE], 0, fuel);
        }
    }

    /// 0x4139d0.
    fn scatter(&mut self, [x, y]: [i32; 2], of: [i32; 2], from: &Missile, clusters: &Clusters) {
        let middle = clusters.angle.unwrap_or_else(|| {
            let [vx, vy] = from.hit.unwrap_or_default();
            match (vy.abs() > vx.abs(), vx < 0, vy < 0) {
                (true, _, true) => 180,
                (true, ..) => 0,
                (_, true, _) => 90,
                _ => 270,
            }
        });
        let middle = middle * ONE / 360;
        let fastest = clusters.speed * ONE / 100;
        let slower = clusters.slower * fastest / 100;
        for _ in 0..clusters.count {
            let speed = fastest - slower + mul(slower, (self.random() & 0xffff) as i32);
            let angle = middle + clusters.spread * ((self.random() & 0xffff) as i32 - 0x8000) / 360;
            let direction = [sin(angle), -cos(angle)];
            let start = [x + direction[0] * 8, y + direction[1] * 20];
            let missile = Missile { cluster: true, hit: None, due: false, ..from.clone() };
            let cluster = match &from.animal {
                // Goes on as it was; by its speed it knows which way.
                Some(animal) => {
                    let vx = if of[0] == 0 { animal.facing.min(0) } else { of[0] };
                    flying(missile, [x, y], [vx, of[1]])
                }
                None => flying(missile, start, direction.map(|d| mul(d, speed) * SPEED)),
            };
            self.launch(cluster, None);
        }
    }
}
