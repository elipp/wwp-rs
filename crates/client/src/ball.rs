//! Dragon balls, 0x449100 case 4. The entities are a pool, never despawned.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::land_view::{Controls, Shown};
use crate::play::{Art, Play};

/// Before the bodies and strikes. Order 0x60000.
const Z: f32 = 2.6;
/// At a time; the turn has one.
const MOST: usize = 4;

/// Of `World::balls`, by index.
#[derive(Component)]
pub struct Flying(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn_batch((0..MOST).map(|n| (Flying(n), Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden)));
    });
}

/// After the ticks, in `land_view`'s chain.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut balls: Query<(&Flying, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let part = time.overstep_fraction();
    for (n, mut sprite, mut transform, mut visibility) in &mut balls {
        let what = shown.game.world.balls().get(n.0).and_then(|ball| Some((ball, art.ball.at(ball.phase)?)));
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((ball, frame)) = what else { continue };
        sprite.image = frame.image.clone();
        sprite.flip_x = ball.facing < 0;
        let at = (play.place_ball(ball, part) * controls.zoom).round() / controls.zoom;
        transform.translation = (at + if sprite.flip_x { frame.mirrored } else { frame.offset }).extend(Z);
    }
}
