//! Gas, 0x44cc30 case 4, and the green of sick worms (`sick.wesl`, a quad over each). Pools, never despawned.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::sprite::Anchor;
use physics::body::Body;

use crate::land_view::{Controls, Shown};
use crate::play::{Art, Looks, Play};
use crate::setup::{MAX_TEAMS, MAX_WORMS};
use crate::ui::look;

/// Before the worms and their labels, behind missiles; later ones further back. Order 0x90000 + tick.
const Z: f32 = 1.9;
const APART: f32 = 1e-4;
/// Three skunks' (one a tick, 67 ticks at most).
const MOST: usize = 201;
/// Just before its worm.
const OVER: f32 = 1e-3;

/// Of `World::gas`, by index.
#[derive(Component)]
pub struct Cloud(usize);

/// As in `sick.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Uniform {
    flip: u32,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Sick {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    frame: Handle<Image>,
}

look!(Sick, Uniform, "sick.wesl");

#[derive(Component)]
pub struct Tint;

pub fn plugin(app: &mut App) {
    app.add_plugins(Sick::plugin).add_systems(Startup, spawn);
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<Sick>>) {
    commands.spawn_batch((0..MOST).map(|n| (Cloud(n), Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden)));
    let mesh = meshes.add(Rectangle::from_size(Vec2::ONE));
    for _ in 0..MAX_TEAMS * MAX_WORMS {
        let material = materials.add(Sick { uniform: Uniform::default(), frame: Handle::default() });
        commands.spawn((Tint, Mesh2d(mesh.clone()), MeshMaterial2d(material), Transform::default(), Visibility::Hidden));
    }
}

/// After the ticks, in `land_view`'s chain.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut clouds: Query<(&Cloud, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let part = time.overstep_fraction();
    let gas = shown.game.world.gas();
    for (cloud, mut sprite, mut transform, mut visibility) in &mut clouds {
        let what = gas.get(cloud.0).and_then(|gas| Some((art.gas.at(gas.phase)?, play.place_gas(gas, part)?)));
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((frame, at)) = what else { continue };
        sprite.image = frame.image.clone();
        sprite.rect = frame.rect;
        let at = (at * controls.zoom).round() / controls.zoom;
        transform.translation = (at + frame.offset).extend(Z - APART * cloud.0 as f32);
    }
}

/// After `play::sync`, which set the sprites. 0x418850.
pub fn tint(
    shown: Res<Shown>,
    mut materials: ResMut<Assets<Sick>>,
    looks: Query<(&Looks, &Sprite, &Transform), Without<Tint>>,
    mut tints: Query<(&MeshMaterial2d<Sick>, &mut Transform, &mut Visibility), With<Tint>>,
) {
    let bodies = shown.game.world.bodies();
    let sick = |id: u32| bodies.iter().find(|b| b.id == id).and_then(Body::worm).is_some_and(|w| w.sick != 0);
    let mut worms = looks.iter().filter(|(looks, ..)| looks.size != Vec2::ZERO && sick(looks.body));
    for (material, mut transform, mut visibility) in &mut tints {
        let what = worms.next();
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((looks, sprite, at)) = what else { continue };
        // The sprite's is its top left.
        transform.translation = at.translation + Vec3::new(looks.size.x / 2.0, -looks.size.y / 2.0, OVER);
        transform.scale = looks.size.extend(1.0);
        let uniform = Uniform { flip: sprite.flip_x as u32 };
        if materials.get(&material.0).is_some_and(|m| m.uniform != uniform || m.frame != sprite.image)
            && let Some(mut look) = materials.get_mut(&material.0)
        {
            look.uniform = uniform;
            look.frame = sprite.image.clone();
        }
    }
}
