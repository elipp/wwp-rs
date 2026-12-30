//! What moves on the map: throwing, the world's ticks, sprites of bodies, explosions' looks.
//! Bodies live in the world only; `sync` makes the entities follow.

use std::io;
use std::sync::{Arc, Mutex};

use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use loader::anim::{Anim, Cel};
use loader::archive::Archive;
use loader::bank::Bank;
use loader::font::Font;
use loader::img;
use loader::pixels::Palette;
use physics::body::{Body, Kind};
use physics::fixed::{ONE, cos, sin};
use physics::grenade::Throw;
use physics::shape::Shape;
use physics::world::{Event, Input};

use crate::land_view::{Controls, Shown};
use crate::view;

/// Indices in `mainspr.bnk`: the engine's ids less 2.
const GRENADE: usize = 0x3c;
const POW: usize = 0x25e;
const BLAST: usize = 0x262;
const FLASH: usize = 0x266;
const SMOKE: usize = 0x26b;
/// In `water.bnk`.
const SUNK_GRENADE: usize = 30;
/// Of the power, a tick.
const CHARGE: i32 = 0x369;
/// Game pixels at full power.
const BAR: f32 = 64.0;
/// Top left of the fuse's, from the body: the center is at (-18, 18).
const LABEL: Vec2 = Vec2::new(-25.0, 26.0);
const WHITE: [u8; 4] = [255; 4];
/// [G] The engine's color 9.
const RED: [u8; 4] = [255, 0, 0, 255];

/// Read before there is an app, so that it can fail.
pub struct Files {
    shapes: Vec<Shape>,
    main: Bank,
    water: Bank,
    /// White, red.
    fonts: [Font; 2],
}

pub fn load() -> io::Result<Files> {
    let data = crate::paths::game().join("data");
    let gfx = Archive::open(&data.join("Gfx/Gfx.dir"))?;
    let water = Archive::open(&data.join("Water/Blue/Water.dir"))?;
    let font = |name| Font::parse(gfx.get(name)?);
    let files = Files {
        shapes: Shape::cut(&img::parse(gfx.get("masks.img")?)?),
        main: Bank::parse(gfx.get("mainspr.bnk")?)?,
        water: Bank::parse(water.get("water.bnk")?)?,
        fonts: [font("stdwht1.fnt")?, font("stdred1.fnt")?],
    };
    if files.main.anims.len() <= SMOKE + 2 || files.water.anims.len() <= SUNK_GRENADE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "sprites are missing"));
    }
    Ok(files)
}

/// `None` where a frame is empty; else also its top left from the sprite's center, y up.
#[derive(Clone)]
struct Reel {
    anim: Anim,
    frames: Arc<[Option<(Handle<Image>, Vec2)>]>,
}

impl Reel {
    fn new(bank: &Bank, index: usize, images: &mut Assets<Image>) -> Self {
        let anim = bank.anims[index];
        let center = Vec2::new((anim.width / 2) as f32, (anim.height / 2) as f32);
        let mut frame = |cel: &Cel, palette: &Palette| {
            let image = images.add(view::image(&cel.pixels, palette)?);
            Some((image, Vec2::new(cel.x as f32 - center.x, center.y - cel.y as f32)))
        };
        // (`load` parsed the bank, a bad frame shows as an empty one.)
        let frames = bank.cels(index).unwrap_or_default().iter().map(|cel| frame(cel, &bank.palette)).collect();
        Self { anim, frames }
    }

    fn at(&self, phase: i32) -> Option<&(Handle<Image>, Vec2)> {
        self.frames.get(self.anim.frame(phase) as usize)?.as_ref()
    }
}

#[derive(Resource)]
pub struct Art {
    pub shapes: Vec<Shape>,
    grenade: Reel,
    sunk: Reel,
    pow: Vec<Reel>,
    blast: Vec<Reel>,
    flash: Vec<Reel>,
    smoke: Vec<Reel>,
    /// By seconds less 1: calm, and the two that blink in the last 3 s.
    labels: [Vec<Handle<Image>>; 3],
}

/// What the next throw is like; stays over maps.
#[derive(Resource)]
pub struct Arm {
    /// s.
    pub fuse: i32,
    pub bounce: i32,
}

struct Charge {
    /// World.
    from: Vec2,
    to: Vec2,
    power: i32,
    released: bool,
}

/// New with each map.
#[derive(Resource, Default)]
pub struct Play {
    charge: Option<Charge>,
    inputs: Vec<Input>,
    events: Vec<Event>,
    /// Id, position and angle of the bodies before the last tick.
    before: Vec<(u32, [i32; 2], i32)>,
}

#[derive(Component)]
pub struct Looks {
    body: u32,
    /// The sprite's from the body.
    offset: Vec2,
}

/// A child of `Looks`.
#[derive(Component)]
pub struct FuseLabel;

#[derive(Component)]
pub struct PowerBar;

/// A sprite that plays once. In game pixels and ticks, y down.
#[derive(Component)]
struct Effect {
    reel: Reel,
    at: Vec2,
    speed: Vec2,
    phase: i32,
    step: i32,
    smoke: bool,
}

/// Visual only, not the world's. 0x4325e0.
#[derive(Resource, Default)]
pub struct Dice(u32);

impl Dice {
    /// 0..=0xffff.
    fn roll(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
        (self.0 & 0xffff) as i32
    }

    /// -0.5..0.5.
    fn jitter(&mut self) -> f32 {
        (self.roll() - 0x8000) as f32 / 65536.0
    }
}

pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    let files = Mutex::new(Some(files));
    move |app| {
        let files = files.lock().unwrap().take().expect("the plugin is built once");
        app.insert_resource(Time::<Fixed>::from_hz(50.0))
            .insert_resource(Arm { fuse: 3, bounce: 30 })
            .init_resource::<Dice>()
            .add_systems(Startup, move |mut commands: Commands, mut images: ResMut<Assets<Image>>| {
                commands.insert_resource(art(&files, &mut images));
                commands.spawn((
                    PowerBar,
                    Sprite::from_color(Color::srgb(1.0, 0.3, 0.1), Vec2::ONE),
                    Anchor::CENTER_LEFT,
                    Transform::from_xyz(0.0, 0.0, 3.0),
                    Visibility::Hidden,
                ));
            })
            .add_systems(
                RunFixedMainLoop,
                aim.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop).run_if(resource_exists::<Shown>),
            )
            // `effects` is the only one to despawn `Effect`s, and only `happen` (in `Update`) spawns them.
            .add_systems(FixedUpdate, (tick.run_if(resource_exists::<Shown>), effects).chain());
        // `happen` and `sync` are in `land_view`'s chain.
    }
}

fn art(files: &Files, images: &mut Assets<Image>) -> Art {
    let mut reels = |from: usize, count: usize| -> Vec<Reel> {
        (from..from + count).map(|i| Reel::new(&files.main, i, images)).collect()
    };
    let (pow, blast, flash, smoke) = (reels(POW, 4), reels(BLAST, 4), reels(FLASH, 4), reels(SMOKE, 3));
    let grenade = Reel::new(&files.main, GRENADE, images);
    let sunk = Reel::new(&files.water, SUNK_GRENADE, images);
    let [white, red] = &files.fonts;
    let labels = [(white, WHITE), (red, WHITE), (red, RED)]
        .map(|(font, border)| (b'1'..=b'5').map(|digit| images.add(label(font, digit, border))).collect());
    Art { shapes: files.shapes.clone(), grenade, sunk, pow, blast, flash, smoke, labels }
}

/// A black box with a rounded border. 0x4068a0.
fn label(font: &Font, digit: u8, border: [u8; 4]) -> Image {
    let text = font.draw(&[digit]);
    let (width, height) = (text.width + 7, text.height + 1);
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            // From the nearest edge.
            let (dx, dy) = (x.min(width - 1 - x), y.min(height - 1 - y));
            let ink = x
                .checked_sub(4)
                .filter(|&x| x < text.width && y < text.height)
                .map(|x| font.palette.rgba(text.data[y * text.width + x]))
                .filter(|c| c[3] != 0);
            data.extend(match (dx, dy) {
                (0, 0) => [0; 4],
                (0, _) | (_, 0) | (1, 1) => border,
                _ => ink.unwrap_or([0, 0, 0, 255]),
            });
        }
    }
    view::rgba(width, height, data)
}

/// World to the game's 16.16.
fn to_game(at: Vec2) -> [i32; 2] {
    [(at.x * 65536.0) as i32, (-at.y * 65536.0) as i32]
}

/// Before the ticks of the frame. The camera is still where the last frame showed it.
fn aim(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    camera: Single<&Transform, With<Camera2d>>,
    controls: Res<Controls>,
    mut arm: ResMut<Arm>,
    mut play: ResMut<Play>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        arm.fuse = arm.fuse % 5 + 1;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        arm.bounce = 90 - arm.bounce;
    }
    let cursor = view::cursor(&window).map(|c| camera.translation.truncate() + c / controls.zoom);
    if let Some(at) = cursor {
        if keys.just_pressed(KeyCode::KeyE) {
            play.inputs.push(Input::Explode { at: to_game(at), size: controls.size });
        }
        if buttons.just_pressed(MouseButton::Left) {
            play.charge = Some(Charge { from: at, to: at, power: 0, released: false });
        }
    }
    if let Some(charge) = &mut play.charge {
        charge.to = cursor.unwrap_or(charge.to);
        charge.released |= !buttons.pressed(MouseButton::Left);
    }
}

fn tick(arm: Res<Arm>, mut shown: ResMut<Shown>, mut play: ResMut<Play>) {
    let play = &mut *play;
    if let Some(charge) = &mut play.charge {
        if !charge.released {
            charge.power = (charge.power + CHARGE).min(ONE);
        }
        // At full power it fires by itself.
        if charge.released || charge.power == ONE {
            let way = charge.to - charge.from;
            play.inputs.push(Input::Throw(Throw {
                at: to_game(charge.from),
                // (atan2(0, 0) = 0: up.)
                angle: (way.x.atan2(way.y) / std::f32::consts::TAU * 65536.0) as i32,
                power: charge.power,
                fuse: arm.fuse * 1000,
                bounce: arm.bounce,
            }));
            play.charge = None;
        }
    }
    play.before.clear();
    play.before.extend(shown.world.bodies().iter().map(|b| (b.id, b.at, b.angle)));
    let events = shown.world.tick(&play.inputs);
    play.inputs.clear();
    play.events.extend(events);
}

/// What the ticks did to the land, and their looks.
pub fn happen(
    mut commands: Commands,
    art: Res<Art>,
    mut dice: ResMut<Dice>,
    mut shown: ResMut<Shown>,
    mut play: ResMut<Play>,
) {
    if play.events.is_empty() {
        return;
    }
    for Event::Explosion { at, size, crater } in std::mem::take(&mut play.events) {
        shown.dirty.extend(crater);
        let at = Vec2::new(at[0] as f32, at[1] as f32) / 65536.0;
        for effect in blast(&art, &mut dice, at, size) {
            commands.spawn((Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden, effect));
        }
    }
}

/// 0x43fea0, kind 1.
fn blast(art: &Art, dice: &mut Dice, at: Vec2, size: i32) -> Vec<Effect> {
    let still = |reel: &Reel, step| Effect { reel: reel.clone(), at, speed: Vec2::ZERO, phase: 0, step, smoke: false };
    let mut effects = Vec::new();
    let puff = match size {
        ..30 => 0,
        30..45 => 1,
        _ => 2,
    };
    let count = size / 10 + 3;
    for (out, speed, step) in [((size + 5) / 60, (size + 5) / 30, 0x666), ((size + 5) / 100, (size + 5) / 15, 0x3d7)] {
        for i in 0..count {
            let angle = (i * ONE + ONE / 2) / count;
            let way = Vec2::new(cos(angle) as f32, sin(angle) as f32) / 65536.0;
            effects.push(Effect {
                at: at + way * out as f32,
                speed: way * speed as f32,
                step: step + dice.roll() / 100,
                smoke: true,
                ..still(&art.smoke[puff], 0)
            });
        }
    }
    let s = match size {
        ..40 => 0,
        40..60 => 1,
        60..80 => 2,
        _ => 3,
    };
    effects.push(still(&art.blast[s], 0x1999));
    effects.push(still(&art.flash[s], 0xccc));
    if size >= 40 {
        // (The engine draws from a bag; the odds are the same.)
        effects.push(still(&art.pow[dice.roll() as usize % art.pow.len()], 0xa3d));
    }
    effects
}

/// Once a tick: shows, moves and removes them.
fn effects(
    mut commands: Commands,
    mut dice: ResMut<Dice>,
    mut query: Query<(Entity, &mut Effect, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    for (entity, mut effect, mut sprite, mut transform, mut visibility) in &mut query {
        if effect.phase >= ONE {
            commands.entity(entity).despawn();
            continue;
        }
        let frame = effect.reel.at(effect.phase);
        visibility.set_if_neq(if frame.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((image, offset)) = frame {
            sprite.image = image.clone();
            let at = effect.at.floor();
            // Flashes over smoke.
            transform.translation = Vec3::new(at.x + offset.x, offset.y - at.y, if effect.smoke { 2.0 } else { 2.5 });
        }
        effect.phase += effect.step;
        if effect.smoke {
            // 0x44d6a0: rises.
            let speed = effect.speed;
            effect.at += speed;
            let push = Vec2::new(dice.jitter(), dice.jitter() - 0.15);
            effect.speed = (speed + push) * 0.95;
        }
    }
}

/// Makes the entities follow the world's bodies; the only one to despawn `Looks`. Its commands run after it, so what
/// it queries is alive.
pub fn sync(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut looks: Query<(Entity, &mut Looks, &mut Sprite, &mut Transform), (Without<FuseLabel>, Without<PowerBar>)>,
    mut labels: Query<(&ChildOf, &mut Sprite, &mut Transform, &mut Visibility), (With<FuseLabel>, Without<PowerBar>)>,
    mut bar: Single<(&mut Sprite, &mut Transform, &mut Visibility), With<PowerBar>>,
) {
    let bodies = shown.world.bodies();
    let ticks = shown.world.ticks();
    // The original does not draw between ticks.
    let part = time.overstep_fraction();
    let place = |body: &Body| {
        let (from, angle) =
            play.before.iter().find(|b| b.0 == body.id).map_or((body.at, body.angle), |&(_, at, angle)| (at, angle));
        let mix = |a: i32, b: i32| a as f32 + (b as f32 - a as f32) * part;
        let at = Vec2::new(mix(from[0], body.at[0]), -mix(from[1], body.at[1])) / 65536.0;
        // To whole physical pixels, like the camera.
        ((at * controls.zoom).round() / controls.zoom, mix(angle, body.angle) as i32)
    };
    let look = |body: &Body| {
        let (at, angle) = place(body);
        let frame = if body.in_water { art.sunk.at(0) } else { art.grenade.at(angle) };
        let (image, offset) = frame.cloned().unwrap_or_default();
        (image, Transform::from_translation((at + offset).extend(1.0)), offset)
    };

    let mut seen = Vec::new();
    for (entity, mut old, mut sprite, mut transform) in &mut looks {
        let Some(body) = bodies.iter().find(|b| b.id == old.body) else {
            // With its label.
            commands.entity(entity).despawn();
            continue;
        };
        seen.push(old.body);
        (sprite.image, *transform, old.offset) = look(body);
    }
    for body in bodies.iter().filter(|b| !seen.contains(&b.id)) {
        let (image, transform, offset) = look(body);
        commands.spawn((Looks { body: body.id, offset }, Sprite::from_image(image), Anchor::TOP_LEFT, transform)).with_child((
            FuseLabel,
            Sprite::default(),
            Visibility::Hidden,
            Anchor::TOP_LEFT,
            Transform::default(),
        ));
    }
    for (parent, mut sprite, mut transform, mut visibility) in &mut labels {
        let Ok((_, looks, ..)) = looks.get(parent.parent()) else { continue };
        transform.translation = (LABEL - looks.offset).extend(0.5);
        let body = bodies.iter().find(|b| b.id == looks.body);
        let fuse = match body {
            Some(Body { kind: Kind::Grenade(g), in_water: false, .. }) => g.fuse,
            _ => 0,
        };
        let kind = if fuse >= 3000 { 0 } else { 1 + (ticks / 25 & 1) as usize };
        let image = ((fuse + 999) / 1000 - 1).try_into().ok().and_then(|i: usize| art.labels[kind].get(i));
        visibility.set_if_neq(if image.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(image) = image {
            sprite.image = image.clone();
        }
    }

    let (sprite, transform, visibility) = &mut *bar;
    visibility.set_if_neq(if play.charge.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(charge) = &play.charge {
        sprite.custom_size = Some(Vec2::new(BAR * charge.power as f32 / 65536.0, 3.0));
        transform.translation = charge.from.extend(3.0);
        transform.rotation = Quat::from_rotation_z((charge.to - charge.from).to_angle());
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::input::ButtonState;
    use bevy::input::InputPlugin;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input::mouse::MouseButtonInput;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;

    use super::*;

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    fn click(app: &mut App, window: Entity, state: ButtonState) {
        app.world_mut().write_message(MouseButtonInput { button: MouseButton::Left, state, window });
    }

    fn key(app: &mut App, window: Entity, key_code: KeyCode) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let logical_key = Key::Character("".into());
            app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
        }
        app.update();
    }

    /// No window or rendering: that the systems get along, and entities follow the world's bodies.
    #[test]
    fn needs_game_throws_are_shown_and_cleaned_up() {
        if !crate::paths::game().exists() {
            eprintln!("skipping: {} not found (set WWP_DIR)", crate::paths::game().display());
            return;
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), InputPlugin))
            .init_asset::<Image>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)))
            .add_plugins((crate::land_view::plugin(crate::land_view::find().unwrap()), plugin(load().unwrap())));
        let mut window = Window { resolution: (1920, 1080).into(), ..default() };
        // Above the map's middle, in the sky.
        window.set_physical_cursor_position(Some((960.0, 200.0).into()));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        app.update();
        app.update();

        click(&mut app, window, ButtonState::Pressed);
        for _ in 0..10 {
            app.update();
        }
        assert_eq!((count::<Looks>(&mut app), app.world().resource::<Play>().charge.is_some()), (0, true));
        click(&mut app, window, ButtonState::Released);
        app.update();
        app.update();
        assert_eq!([count::<Looks>(&mut app), count::<FuseLabel>(&mut app)], [1, 1]);
        let mut effects = 0;
        for _ in 0..160 {
            app.update();
            effects = effects.max(count::<Effect>(&mut app));
        }
        assert_eq!([count::<Looks>(&mut app), count::<FuseLabel>(&mut app)], [0, 0]);
        // Size 50: two rings of 8 puffs, blast, flash, pow.
        assert_eq!(effects, 19);
        for _ in 0..70 {
            app.update();
        }
        assert_eq!(count::<Effect>(&mut app), 0);

        // The map changes while one flies and another explodes.
        click(&mut app, window, ButtonState::Pressed);
        app.update();
        click(&mut app, window, ButtonState::Released);
        app.update();
        key(&mut app, window, KeyCode::KeyE);
        assert_eq!(count::<Looks>(&mut app), 1);
        key(&mut app, window, KeyCode::KeyN);
        app.update();
        assert_eq!(count::<Looks>(&mut app), 0);
        for _ in 0..100 {
            app.update();
        }
        assert_eq!(count::<Effect>(&mut app), 0);
    }
}
