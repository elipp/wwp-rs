//! The ninja rope: its line (`rope.wesl`, one quad) and hook. 0x40ac70, 0x41d770. Its entities are never despawned.

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use physics::body::Body;
use physics::fixed::{cos, sin};
use physics::rope::{JOINT, Rope, SHOT};

use crate::land_view::{Controls, Shown};
use crate::play::{Art, Play, world_at};

/// Of 128 joints. As in `rope.wesl`.
const POINTS: usize = 129;
/// Behind the worms.
const LINE_Z: f32 = 0.95;
const HOOK_Z: f32 = 0.96;
/// Before them.
const FLYING_Z: f32 = 2.6;
/// Around the points, for the line's width.
const MARGIN: f32 = 4.0;

/// As in `rope.wesl`.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Uniform {
    line: Vec4,
    border: Vec4,
    count: i32,
    points: [Vec4; POINTS],
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Chain {
    #[uniform(0)]
    uniform: Uniform,
}

impl Material2d for Chain {
    fn fragment_shader() -> ShaderRef {
        "embedded://client/rope.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
pub struct Line;

#[derive(Component)]
pub struct Hook;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "rope.wesl");
    app.add_plugins(Material2dPlugin::<Chain>::default()).add_systems(Startup, spawn);
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<Chain>>) {
    // The engine's colors 9 and 7 (0x47f270).
    let [line, border] = [0xff, 0x9d].map(|c| LinearRgba::from(Color::srgb_u8(c, c, c)).to_vec4());
    let uniform = Uniform { line, border, count: 0, points: [Vec4::ZERO; POINTS] };
    commands.spawn((
        Line,
        Mesh2d(meshes.add(Rectangle::from_size(Vec2::ONE))),
        MeshMaterial2d(materials.add(Chain { uniform })),
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.spawn((Hook, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
}

/// World. All joints, as each is outlined by itself; what is after the last bend goes straight to `end`, which is between
/// two ticks.
fn chain(rope: &Rope, end: Vec2) -> Vec<Vec2> {
    let joints = rope.points();
    let bend = (1..joints.len()).rev().find(|&j| joints[j].1 != joints[j - 1].1).unwrap_or(0);
    let mut points: Vec<Vec2> = joints[..=bend].iter().map(|j| world_at(j.0)).collect();
    let from = points[bend];
    let way = (end - from).normalize_or_zero() * JOINT as f32;
    let more = ((end - from).length() / JOINT as f32).ceil() as usize;
    points.extend((1..more).map(|n| from + way * n as f32));
    points.truncate(POINTS - 1);
    points.push(end);
    points
}

/// After `play::sync`.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut materials: ResMut<Assets<Chain>>,
    mut line: Single<(&MeshMaterial2d<Chain>, &mut Transform, &mut Visibility), (With<Line>, Without<Hook>)>,
    mut hook: Single<(&mut Sprite, &mut Transform, &mut Visibility), With<Hook>>,
) {
    let part = time.overstep_fraction();
    // Points, the hook's frame, where it is.
    let look = |body: &Body| {
        let at = play.place(body, part).0;
        if let Some(rope) = &body.rope {
            let points = chain(rope, at);
            let angle = rope.points().first().map_or(0, |p| p.1);
            let hook = points[0].extend(HOOK_Z);
            return Some((points, art.anchor.at(angle + 0x8100), hook));
        }
        let shot = &body.worm()?.hook;
        shot.flying.then(|| {
            let length = (shot.length as f32 - SHOT as f32 * (1.0 - part)).max(0.0);
            let to = at + world_at([sin(shot.angle), cos(shot.angle)]) * length;
            (vec![at, to], art.hook.at(0x8000 - shot.angle), to.extend(FLYING_Z))
        })
    };
    // Only the selected worm has one.
    let what = shown.game.world.bodies().iter().find_map(look);
    let show = |shown: bool| if shown { Visibility::Inherited } else { Visibility::Hidden };

    let (material, transform, visibility) = &mut *line;
    visibility.set_if_neq(show(what.is_some()));
    let (sprite, place, seen) = &mut *hook;
    let frame = what.as_ref().and_then(|w| w.1);
    seen.set_if_neq(show(frame.is_some()));
    let Some((points, _, at)) = what else { return };

    if let Some(frame) = frame {
        sprite.image = frame.image.clone();
        let round = (at.truncate() * controls.zoom).round() / controls.zoom;
        place.translation = (round + frame.offset).extend(at.z);
    }
    let area = points.iter().fold(Rect::from_corners(points[0], points[0]), |area, &p| area.union_point(p));
    let area = area.inflate(MARGIN);
    transform.translation = area.center().extend(LINE_Z);
    transform.scale = area.size().extend(1.0);
    if let Some(mut material) = materials.get_mut(&material.0) {
        material.uniform.count = points.len() as i32;
        for (to, p) in material.uniform.points.iter_mut().zip(&points) {
            *to = Vec4::new(p.x, -p.y, 0.0, 0.0);
        }
    }
}
