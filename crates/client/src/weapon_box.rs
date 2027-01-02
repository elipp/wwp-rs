//! The chosen weapon in a box beside the worm on the rope (`weapon_box.wesl`, one quad). 0x415330. Never despawned.

use std::sync::Mutex;

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use loader::img::Img;
use physics::fixed::{ONE, mul};
use physics::weapon::Weapon;
use physics::worm::{State, Worm};

use crate::land_view::{Controls, Shown};
use crate::play::Play;
use crate::ui::{self, GREY, WHITE, linear, look};
use crate::view;

/// Of a weapon in `iconhi.img`, which are below each other; without 2 px on each side. 0x432f70.
pub const ICON: usize = 32;
const INNER: i32 = 28;
/// Px from the worm, with the scale; and always.
const AWAY: f32 = 20.0;
const UP: f32 = 8.0;
/// Behind the worms, before the rope.
const Z: f32 = 0.98;

/// As in `weapon_box.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Uniform {
    border: Vec4,
    size: i32,
    row: i32,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Icon {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    sheet: Handle<Image>,
}

look!(Icon, Uniform, "weapon_box.wesl");

#[derive(Component)]
pub struct WeaponBox;

/// 16.16, a tick at a time.
pub struct Grow {
    weapon: Option<Weapon>,
    /// +0x370.
    scale: i32,
    /// +0x1c0.
    facing: i32,
}

/// By a part of the rest.
pub fn ease(from: i32, to: i32, part: i32, least: i32) -> i32 {
    let step = mul(to - from, part).abs().max(least);
    from + (to - from).clamp(-step, step)
}

impl Grow {
    pub fn new(worm: &Worm) -> Self {
        Self { weapon: None, scale: 0, facing: worm.facing * ONE }
    }

    /// 0x41a3f0, 0x4152b0.
    pub fn follow(&mut self, worm: &Worm) {
        self.facing = ease(self.facing, worm.facing * ONE, 0x1999, 0x28f);
        let weapon = worm.shows_weapon().then_some(worm.weapon);
        if self.weapon != weapon {
            (self.weapon, self.scale) = (weapon, 0);
        }
        if weapon.is_some() {
            // Farther from it, not bigger.
            let to = if matches!(worm.state, State::Gliding | State::Jetting) { 2 * ONE } else { ONE };
            self.scale = ease(self.scale, to, 0x1999, 0x1999);
        }
    }
}

pub fn plugin(sheet: Img) -> impl Fn(&mut App) + Send + Sync + 'static {
    let sheet = Mutex::new(Some(sheet));
    move |app| {
        let sheet = sheet.lock().unwrap().take().expect("the plugin is built once");
        app.add_plugins(Icon::plugin).add_systems(
            Startup,
            move |mut commands: Commands,
                  mut images: ResMut<Assets<Image>>,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<Icon>>| {
                let Img { palette, pixels } = &sheet;
                let sheet = images.add(view::rgba(pixels.width, pixels.height, pixels.rgba(palette)));
                commands.spawn((
                    WeaponBox,
                    Mesh2d(meshes.add(Rectangle::from_size(Vec2::ONE))),
                    MeshMaterial2d(materials.add(Icon { uniform: Uniform::default(), sheet })),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            },
        );
    }
}

/// After `play::sync`.
pub fn draw(
    time: Res<Time<Fixed>>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut materials: ResMut<Assets<Icon>>,
    mut quad: Single<(&MeshMaterial2d<Icon>, &mut Transform, &mut Visibility), With<WeaponBox>>,
) {
    let world = &shown.game.world;
    // Only the selected worm hangs.
    let what = world.bodies().iter().find_map(|body| {
        let grow = play.grown(body.id)?;
        Some((body, grow.weapon?, grow))
    });
    let (material, transform, visibility) = &mut *quad;
    visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((body, weapon, grow)) = what else { return };

    let scale = grow.scale as f32 / ONE as f32;
    let away = Vec2::new(grow.facing as f32 / ONE as f32, 1.0) * AWAY * scale + Vec2::Y * UP;
    let at = play.place(body, time.overstep_fraction()).0 + away;
    // Even, so the center is between pixels.
    let size = (mul(INNER, grow.scale.min(ONE)) & !1) + 2;
    transform.translation = ((at * controls.zoom).round() / controls.zoom).extend(Z);
    transform.scale = Vec2::splat(size as f32).extend(1.0);
    let border = linear([WHITE, GREY][ui::blink(world.ticks())]);
    ui::set(&mut materials, material, Uniform { border, size, row: weapon as i32 - 1 });
}
