//! What the wind blows about behind the land (the theme's `debris.spr`: leaves, snow; skulls in sudden death) and the clouds over
//! the map. Visual only. `Task_Land`'s 0x40f240, 0x40f460, 0x40f540, 0x40f670; `Task_Cloud` 0x44a8d0, 0x4406c0.
//! One sheet each: one instanced draw. The entities are a pool, never despawned.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use loader::sprite::Sprite as Spr;
use physics::fixed::{ONE, div, mul, normalize};
use physics::world::World as Physics;

use crate::hud::Wind;
use crate::land_view::{Controls, Shown};
use crate::play::{Art, Play, Reel, world_at};

/// On an open map, on a bordered one.
const DEBRIS: [usize; 2] = [200, 66];
/// None on a bordered map.
const CLOUDS: usize = 32;
/// Between the sky and `back.spr`, later ones nearer. Order 0x1bebff - n.
const DEBRIS_Z: f32 = -1.5;
/// Before the water, worms. Order 0x20000 - n.
const CLOUD_Z: f32 = 2.8;
const APART: f32 = 1e-4;
/// Debris comes back this far over the map, px.
const ABOVE: i32 = 256;
/// Clouds turn up this far outside the range.
const MARGIN: i32 = 128 * ONE;
/// Of a cloud's animation a tick, by size.
const PUFFING: [i32; 3] = [0x200, 0x166, 0xcc];

struct Leaf {
    /// Before the last tick; `at` after a jump.
    before: [i32; 2],
    at: [i32; 2],
    speed: [i32; 2],
    /// Of `speed[0]`: 1/3, 2/3, 1.
    near: i32,
    phase: i32,
    /// Of `phase` a tick; also the weight.
    step: i32,
}

struct Cloud {
    before: i32,
    at: [i32; 2],
    speed: i32,
    size: usize,
    phase: i32,
}

/// New with each map.
#[derive(Resource)]
pub struct Drift {
    reel: Option<Reel>,
    leaves: Vec<Leaf>,
    clouds: Vec<Cloud>,
    /// Game+0x578c, 0x5790.
    range: [i32; 2],
    /// Land+0x1740; there bubbles draw from it, too.
    seed: u32,
}

fn roll(seed: &mut u32) {
    *seed = seed.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
}

fn low(seed: u32) -> i32 {
    (seed & 0xffff) as i32
}

impl Drift {
    pub fn new(world: &Physics, bordered: bool, debris: &Spr, images: &mut Assets<Image>) -> Self {
        let reel = Reel::pack(&debris.palette, &[(debris.anim, &debris.cels)], images).pop();
        let range = [world.top, world.land.bounds().x1 - world.top];
        Self { reel, ..Self::scatter(range, world.water, bordered) }
    }

    /// `range` in px.
    fn scatter([left, right]: [i32; 2], water: i32, bordered: bool) -> Self {
        let width = right - left;
        let mut seed = 0x87654321u32;
        let count = DEBRIS[bordered as usize] as i32;
        let leaves = (0..count)
            .map(|n| {
                let at = [(width * n / count + left) * ONE, ((seed & 0xfff) as i32 % (water + ABOVE) - ABOVE) * ONE];
                roll(&mut seed);
                let step = low(seed) / 200 + 0x106;
                roll(&mut seed);
                Leaf { before: at, at, speed: [0; 2], near: (n % 3 + 1) * ONE / 3, phase: 0, step }
            })
            .collect();
        let count = if bordered { 0 } else { CLOUDS as i32 };
        let mut dice = 0x12345678u32;
        let clouds = (0..count)
            .map(|n| {
                let x = (low(dice) % width + left) * ONE;
                roll(&mut dice);
                let speed = low(dice) + 0x8000;
                roll(&mut dice);
                let speed = if dice & 0x10000 != 0 { -speed } else { speed };
                roll(&mut dice);
                let y = (n * 69 / count - 213) * ONE;
                Cloud { before: x, at: [x, y], speed, size: (2 - n * 3 / count) as usize, phase: 0 }
            })
            .collect();
        Self { reel: None, leaves, clouds, range: [left * ONE, right * ONE], seed }
    }

    /// 0x40f460.
    fn blow(&mut self, at: [i32; 2], size: i32) {
        let reach = size * 10 * ONE;
        for leaf in &mut self.leaves {
            let mut way = [leaf.at[0] - at[0], leaf.at[1] - at[1]];
            let far = way[0].saturating_abs().saturating_add(way[1].saturating_abs());
            if far == 0 || far > reach {
                continue;
            }
            // Whole px a tick.
            let push = mul(size, div(reach - far, reach));
            normalize(&mut way);
            for (speed, way) in leaf.speed.iter_mut().zip(way) {
                *speed += way * push / 2;
            }
        }
    }

    fn step(&mut self, wind: i32, water: i32) {
        let [left, right] = self.range;
        // 0x40f540.
        for leaf in &mut self.leaves {
            leaf.before = leaf.at;
            leaf.at[0] += mul(leaf.speed[0], leaf.near);
            leaf.at[1] += leaf.speed[1];
            leaf.speed[0] += wind * 10 + low(self.seed) - 0x8000;
            roll(&mut self.seed);
            leaf.speed[1] += leaf.step * 50 + low(self.seed) - 0x8000;
            roll(&mut self.seed);
            leaf.speed = leaf.speed.map(|v| mul(v, 0xcccc));
            let flown = leaf.at;
            if leaf.at[1] >> 16 >= water {
                leaf.at[1] = -ABOVE * ONE;
            }
            if leaf.at[0] < left {
                leaf.at[0] += right - left;
            }
            if leaf.at[0] > right {
                leaf.at[0] -= right - left;
            }
            if leaf.at != flown {
                leaf.before = leaf.at;
            }
            leaf.phase = (leaf.phase + leaf.step) & 0xffff;
        }
        // 0x4406c0.
        for cloud in &mut self.clouds {
            cloud.phase = (cloud.phase + PUFFING[cloud.size]) & 0xffff;
            cloud.before = cloud.at[0];
            cloud.at[0] += cloud.speed + wind * 10;
            let jump = if cloud.at[0] < left - MARGIN {
                right + MARGIN
            } else if cloud.at[0] > right + MARGIN {
                left - MARGIN
            } else {
                continue;
            };
            (cloud.before, cloud.at[0]) = (jump, jump);
        }
    }
}

/// Of `Drift`, by index.
#[derive(Component)]
pub enum Blown {
    Leaf(usize),
    Cloud(usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        let all = (0..DEBRIS[0]).map(Blown::Leaf).chain((0..CLOUDS).map(Blown::Cloud));
        commands.spawn_batch(
            all.map(|blown| (blown, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden)).collect::<Vec<_>>(),
        );
    });
}

/// After `play::tick`.
pub fn tick(shown: Res<Shown>, play: Res<Play>, wind: Res<Wind>, mut drift: ResMut<Drift>) {
    for (at, size) in play.blasts() {
        drift.blow(at, size);
    }
    drift.step(wind.shown(), shown.game.world.water);
}

/// In `land_view`'s chain.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    drift: Res<Drift>,
    mut sprites: Query<(&Blown, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let part = time.overstep_fraction();
    let reel = if shown.game.sudden() { Some(&art.doom) } else { drift.reel.as_ref() };
    for (blown, mut sprite, mut transform, mut visibility) in &mut sprites {
        let what = match *blown {
            Blown::Leaf(n) => drift.leaves.get(n).and_then(|leaf| {
                let at = world_at(leaf.before).lerp(world_at(leaf.at), part);
                Some((reel?.at(leaf.phase)?, at, DEBRIS_Z + APART * n as f32))
            }),
            Blown::Cloud(n) => drift.clouds.get(n).and_then(|cloud| {
                let at = world_at([cloud.before, cloud.at[1]]).lerp(world_at(cloud.at), part);
                Some((art.clouds[cloud.size].at(cloud.phase)?, at, CLOUD_Z + APART * n as f32))
            }),
        };
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((frame, at, z)) = what else { continue };
        sprite.image = frame.image.clone();
        sprite.rect = frame.rect;
        let at = (at * controls.zoom).round() / controls.zoom;
        transform.translation = (at + frame.offset).extend(z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blown_about_within_the_range() {
        for (bordered, range) in [(false, [-2046, 3966]), (true, [2, 1918])] {
            let mut drift = Drift::scatter(range, 696, bordered);
            assert_eq!((drift.leaves.len(), drift.clouds.len()), if bordered { (66, 0) } else { (200, 32) });
            let [left, right] = range.map(|x| x * ONE);
            for n in 0..3000 {
                if n % 100 == 0 {
                    drift.blow([960 * ONE, 300 * ONE], 100);
                }
                drift.step(if n < 1500 { 0x5555 } else { -0x5555 }, 696);
                assert!(drift.leaves.iter().all(|l| (left..=right).contains(&l.at[0]) && l.at[1] >> 16 < 696));
                assert!(drift.clouds.iter().all(|c| (left - MARGIN..=right + MARGIN).contains(&c.at[0])));
            }
            // With the wind.
            assert!(drift.leaves.iter().all(|l| l.speed[0] < 0));
        }
    }

    #[test]
    fn a_blast_pushes_away() {
        let mut drift = Drift::scatter([-2046, 3966], 696, false);
        let leaf = &mut drift.leaves[0];
        leaf.at = [100 * ONE, 0];
        drift.blow([0, 0], 50);
        // (1 - 100 / 500) * 50 / 2, whole px before the half.
        assert!((drift.leaves[0].speed[0] - 39 * ONE / 2).abs() <= ONE / 2, "{}", drift.leaves[0].speed[0]);
        assert_eq!(drift.leaves[0].speed[1], 0);
    }
}
