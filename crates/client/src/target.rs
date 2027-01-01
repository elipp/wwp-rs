//! Where a homing missile or a pigeon is to go: a cursor, which takes the keys until a click, then a marker. 0x450ca0, 0x44ea00.
//! Both sprites are never despawned.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use physics::fixed::ONE;
use physics::turn::{Active, Game};

use crate::land_view::{Controls, Shown};
use crate::play::{Art, world_at};
use crate::weapon_panel::Panel;

/// Before the missiles. Order 0x60001, 0x5f800.
const MARKER_Z: f32 = 1.96;
const CURSOR_Z: f32 = 1.97;
/// Px over the worm where it starts.
const UP: f32 = 32.0;
/// Of its sprite: the center from the tip, the phase it turns to.
const TIP: f32 = 16.0;
const POINTS: f32 = 0xa000 as f32;
/// Px from the right, over the water, over an open map.
const RIGHT: f32 = 8.0;
const ABOVE_WATER: f32 = 24.0;
const OVER: f32 = 256.0;
/// Px a tick, by the arrow keys.
const KEYS: f32 = 4.0;
/// Of the marker, a tick.
const SPIN: i32 = 0xccc;

#[derive(Component)]
pub enum Sign {
    Cursor,
    Marker,
}

#[derive(Resource, Default)]
pub struct Target {
    /// Whose cursor is up. `Team` +0xa8.
    of: Option<Active>,
    /// World.
    at: Vec2,
    /// +0xac.
    phase: f32,
    /// Keys and buttons of this frame are its, not the worm's.
    pub takes_input: bool,
    /// Clicked, for `play::aim`.
    pub picked: Option<Vec2>,
}

impl Target {
    /// World, while it is up. The view follows it.
    pub fn cursor(&self) -> Option<Vec2> {
        self.of.map(|_| self.at)
    }

    fn move_by(&mut self, by: Vec2, game: &Game) {
        let world = &game.world;
        let (side, water) = (world.top as f32, world.water as f32);
        let open = world.top < 0;
        let min = Vec2::new(side, ABOVE_WATER - water);
        let max = Vec2::new(world.land.bounds().x1 as f32 - side - RIGHT, if open { OVER } else { 0.0 });
        self.at = (self.at + by).clamp(min, max.max(min));
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Target>().add_systems(Startup, |mut commands: Commands| {
        for sign in [Sign::Cursor, Sign::Marker] {
            commands.spawn((sign, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
        }
    });
}

/// After `weapon_panel::control`, before `play::aim`.
pub fn control(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    shown: Res<Shown>,
    controls: Res<Controls>,
    panel: Res<Panel>,
    window: Single<&Window>,
    mut target: ResMut<Target>,
) {
    let game = &shown.game;
    let of = game.targeting();
    if of != target.of {
        target.of = of;
        target.phase = 0.0;
        let worm = of.and_then(|a| game.world.bodies().iter().find(|b| b.id == a.worm));
        if let Some(worm) = worm {
            target.at = world_at(worm.at) + Vec2::Y * UP;
            target.move_by(Vec2::ZERO, game);
        }
    }
    target.takes_input = of.is_some();
    if of.is_none() || panel.takes_input || panel.up || controls.free || !window.focused {
        return;
    }
    let by = motion.delta * Vec2::new(1.0, -1.0) * window.scale_factor() / controls.zoom.max(1.0);
    target.move_by(by, game);
    if buttons.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::Space) {
        target.picked = Some(target.at);
    }
}

/// In `FixedUpdate`.
pub fn tick(keys: Res<ButtonInput<KeyCode>>, panel: Res<Panel>, shown: Res<Shown>, mut target: ResMut<Target>) {
    if target.of.is_none() {
        return;
    }
    target.phase += (POINTS - target.phase) * 0.2;
    if !panel.up {
        let way = |less, more| (keys.pressed(more) as i32 - keys.pressed(less) as i32) as f32;
        let way = Vec2::new(way(KeyCode::ArrowLeft, KeyCode::ArrowRight), way(KeyCode::ArrowDown, KeyCode::ArrowUp));
        target.move_by(way * KEYS, &shown.game);
    }
}

pub fn draw(
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    target: Res<Target>,
    mut signs: Query<(&Sign, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let game = &shown.game;
    for (sign, mut sprite, mut transform, mut visibility) in &mut signs {
        let what = match sign {
            Sign::Cursor => target.of.and_then(|of| {
                let phase = target.phase as i32;
                let (sin, cos) = (target.phase / 65536.0 * std::f32::consts::TAU).sin_cos();
                let frame = art.pointers[shown.color(of.team) as usize].at(phase)?;
                Some((frame, target.at - Vec2::new(sin, cos) * TIP, CURSOR_Z))
            }),
            Sign::Marker => game.target().and_then(|(team, at)| {
                let phase = game.world.ticks().wrapping_mul(SPIN) & (ONE - 1);
                Some((art.markers[shown.color(team) as usize].at(phase)?, world_at(at), MARKER_Z))
            }),
        };
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((frame, at, z)) = what else { continue };
        sprite.image = frame.image.clone();
        transform.translation = ((at * controls.zoom).round() / controls.zoom + frame.offset).extend(z);
    }
}
