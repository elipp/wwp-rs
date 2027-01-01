//! Flames, 0x4488e0 case 4. One sheet with their smoke (`play::Reel::sheet`): sprites of one image, next to each other in z, are
//! one instanced draw. The entities are a pool, never despawned.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use physics::fixed::ONE;
use physics::flame::{Flame, MOST};

use crate::land_view::{Controls, Shown};
use crate::play::{Art, Play};

/// Behind bodies and their smoke; later ones further back. Order 0x130000 + n.
const Z: f32 = 0.75;
const APART: f32 = 1e-4;

/// Of `World::flames`, by index.
#[derive(Component)]
pub struct Fire(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn_batch((0..MOST).map(|n| (Fire(n), Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden)));
    });
}

/// After the ticks, in `land_view`'s chain.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut fires: Query<(&Fire, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let part = time.overstep_fraction();
    let flames = shown.game.world.flames();
    for (fire, mut sprite, mut transform, mut visibility) in &mut fires {
        let what = flames.get(fire.0).and_then(|flame| Some((look(&art, flame)?, play.place_flame(flame, part))));
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((frame, at)) = what else { continue };
        sprite.image = frame.image.clone();
        sprite.rect = frame.rect;
        let at = (at * controls.zoom).round() / controls.zoom;
        transform.translation = (at + frame.offset).extend(Z - APART * fire.0 as f32);
    }
}

fn look<'a>(art: &'a Art, flame: &Flame) -> Option<&'a crate::play::Frame> {
    if !flame.flying {
        return art.fires.get((flame.power * 4 >> 16) as usize)?.at(flame.phase);
    }
    let [vx, vy] = flame.speed;
    let fast = ((vx.abs() + vy.abs()) / 3).clamp(0, 3 * ONE) >> 16;
    let way = (vx as f32).atan2(-vy as f32) / std::f32::consts::TAU * 65536.0;
    art.sparks[fast as usize].at(way as i32)
}
