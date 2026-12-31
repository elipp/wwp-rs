//! The water: five strips of waves, three before everything and two behind the land, on a flat fill. 0x40ec60, without
//! its parallax. All in `water.wesl`, one quad for the front and one for the back.

use std::io;
use std::sync::Mutex;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use loader::archive::Archive;
use loader::img;
use loader::sprite::{self, Sprite as Spr};

use crate::land_view::Shown;
use crate::view;

/// Of the waves' phase, a tick.
const STEP: i32 = 0x7ae;
/// Between the phases of neighboring strips.
const APART: i32 = 0x3333;
/// What the front covers, from the line, y down; the back goes from `BACK` to `BOTTOM`.
const FRONT: [f32; 2] = [-28.0, 60.0];
const BACK: f32 = -68.0;
const BOTTOM: f32 = 860.0;

pub struct Files {
    waves: Spr,
    fill: Color,
}

pub fn load(archive: &Archive) -> io::Result<Files> {
    let waves = sprite::parse(archive.get("layer.spr")?)?;
    let fill = img::parse(archive.get("fill.img")?)?;
    let bad = |what| Err(io::Error::new(io::ErrorKind::InvalidData, what));
    if (waves.anim.width, waves.anim.height) != (256, 48) || waves.cels.is_empty() {
        return bad("layer.spr is not 256x48");
    }
    let Some(&index) = fill.pixels.data.first() else { return bad("fill.img is empty") };
    let [r, g, b, _] = fill.palette.rgba(index);
    Ok(Files { waves, fill: Color::srgb_u8(r, g, b) })
}

/// As in `water.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct Uniform {
    fill: Vec4,
    line: f32,
    first: i32,
    last: i32,
    fill_from: f32,
    fill_to: f32,
    frames_a: Vec4,
    frames_b: Vec4,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Water {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    frames: Handle<Image>,
}

impl Material2d for Water {
    fn fragment_shader() -> ShaderRef {
        "embedded://client/water.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Always there.
#[derive(Component)]
pub enum Part {
    Front,
    Back,
}

#[derive(Resource)]
pub struct Waves(loader::anim::Anim);

pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    let files = Mutex::new(Some(files));
    move |app| {
        embedded_asset!(app, "water.wesl");
        let Files { waves, fill } = files.lock().unwrap().take().expect("the plugin is built once");
        app.add_plugins(Material2dPlugin::<Water>::default()).insert_resource(Waves(waves.anim)).add_systems(
            Startup,
            move |mut commands: Commands,
                  mut images: ResMut<Assets<Image>>,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<Water>>| {
                let frames = images.add(atlas(&waves));
                let mesh = meshes.add(Rectangle::new(1.0, 1.0));
                let fill = LinearRgba::from(fill).to_vec4();
                // Before worms and effects; between the land and the sky.
                for (part, z, first, last, fill_from, fill_to) in
                    [(Part::Front, 2.7, -2, 0, -4.0, 40.0), (Part::Back, -0.5, 1, 2, -44.0, BOTTOM)]
                {
                    let uniform = Uniform { fill, first, last, fill_from, fill_to, ..default() };
                    commands.spawn((
                        part,
                        Mesh2d(mesh.clone()),
                        MeshMaterial2d(materials.add(Water { uniform, frames: frames.clone() })),
                        Transform::from_xyz(0.0, 0.0, z),
                    ));
                }
            },
        );
    }
}

/// The frames below each other.
fn atlas(waves: &Spr) -> Image {
    let (width, height) = (waves.anim.width as usize, waves.anim.height as usize);
    let mut data = vec![0; width * height * waves.cels.len() * 4];
    for (n, cel) in waves.cels.iter().enumerate() {
        let rows = cel.pixels.rgba(&waves.palette);
        for (y, row) in rows.chunks_exact(cel.pixels.width.max(1) * 4).enumerate() {
            let at = ((n * height + cel.y as usize + y) * width + cel.x as usize) * 4;
            data[at..at + row.len()].copy_from_slice(row);
        }
    }
    view::rgba(width, height * waves.cels.len(), data)
}

pub fn flow(
    shown: Res<Shown>,
    waves: Res<Waves>,
    mut materials: ResMut<Assets<Water>>,
    mut parts: Query<(&Part, &MeshMaterial2d<Water>, &mut Transform)>,
) {
    let world = &shown.game.world;
    let width = world.land.bounds().x1 as f32;
    let phase = world.ticks().wrapping_mul(STEP);
    let frame = |i: i32| waves.0.frame(phase.wrapping_add(i * APART) & 0xffff) as f32;
    for (part, material, mut transform) in &mut parts {
        let [from, to] = match part {
            Part::Front => FRONT,
            Part::Back => [BACK, BOTTOM],
        };
        let line = world.water as f32;
        // As wide as the sky.
        transform.translation.x = width / 2.0;
        transform.translation.y = -line - (from + to) / 2.0;
        transform.scale = Vec3::new(3.0 * width, to - from, 1.0);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.uniform.line = line;
            material.uniform.frames_a = Vec4::new(frame(-2), frame(-1), frame(0), frame(1));
            material.uniform.frames_b.x = frame(2);
        }
    }
}
