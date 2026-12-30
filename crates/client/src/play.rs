//! What moves on the map: throwing, the world's ticks, sprites of bodies, explosions' looks.
//! Bodies live in the world only; `sync` makes the entities follow.

use std::collections::HashMap;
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
use land::Land;
use physics::anim::{INFOS, REVERSED};
use physics::body::{Body, Kind};
use physics::fixed::{ONE, cos, mul, sin};
use physics::grenade::Throw;
use physics::shape::{self, Shape};
use physics::world::{Event, Input, World as Physics};
use physics::worm::{Act, HEALTH, State, Worm};

use crate::land_view::{Controls, Shown};
use crate::view;

/// Indices in `mainspr.bnk`: the engine's ids less 2.
const GRENADE: usize = 0x3c;
const POW: usize = 0x25e;
const BLAST: usize = 0x262;
const FLASH: usize = 0x266;
const SMOKE: usize = 0x26b;
/// First of the teams' colors.
const SIGHT: usize = 0;
const ARROW: usize = 0x12;
const POWER: usize = 0x275;
/// In `water.bnk`.
const SUNK_GRENADE: usize = 30;
/// Of the power, a tick.
const CHARGE: i32 = 0x369;
/// Game pixels at full power.
const BAR: f32 = 64.0;
/// Top left of the fuse's, from the body: the center is at (-18, 18).
const LABEL: Vec2 = Vec2::new(-25.0, 26.0);
/// Center of a worm's health above it.
const HEALTH_UP: f32 = 25.0;
const ARROW_UP: f32 = 80.0;
/// As in `Play::held`.
const ARROWS: [KeyCode; 4] = [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::ArrowUp, KeyCode::ArrowDown];
const FUSES: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
const WHITE: [u8; 4] = [255; 4];
const WORMS: i32 = 4;
/// Dots at full power.
const DOTS: i32 = 16;
/// Ids of three sprites: level, uphill, downhill. 0x416090.
const LEANING: [u32; 14] =
    [0x94, 0xc4, 0xc7, 0x118, 0x11b, 0x11e, 0x130, 0x133, 0x136, 0x145, 0x1b7, 0x20d, 0x24c, 0x25b];
const WALK: u32 = 0x94;
const FLY: u32 = 0xa0;
/// Ids from here on are in `water.bnk`.
const WATER_IDS: u32 = 0x27b;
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
    if files.main.anims.len() <= POWER || files.water.anims.len() <= SUNK_GRENADE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "sprites are missing"));
    }
    Ok(files)
}

/// `None` where a frame is empty.
#[derive(Clone)]
struct Reel {
    anim: Anim,
    frames: Arc<[Option<Frame>]>,
}

#[derive(Clone)]
struct Frame {
    image: Handle<Image>,
    /// Its top left from the sprite's center, y up.
    offset: Vec2,
    /// The same if mirrored.
    mirrored: Vec2,
}

impl Reel {
    fn new(bank: &Bank, index: usize, images: &mut Assets<Image>) -> Self {
        let anim = bank.anims[index];
        let center = Vec2::new((anim.width / 2) as f32, (anim.height / 2) as f32);
        let mut frame = |cel: &Cel, palette: &Palette| {
            let image = images.add(view::image(&cel.pixels, palette)?);
            let offset = Vec2::new(cel.x as f32 - center.x, center.y - cel.y as f32);
            let mirrored = Vec2::new(-offset.x - cel.pixels.width as f32, offset.y);
            Some(Frame { image, offset, mirrored })
        };
        // (`load` parsed the bank, a bad frame shows as an empty one.)
        let frames = bank.cels(index).unwrap_or_default().iter().map(|cel| frame(cel, &bank.palette)).collect();
        Self { anim, frames }
    }

    fn at(&self, phase: i32) -> Option<&Frame> {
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
    /// By the engine's id.
    worm: HashMap<u32, Reel>,
    sight: Reel,
    arrow: Reel,
    power: Reel,
    /// By number, with their widths.
    health: Vec<(Handle<Image>, f32)>,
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
    selected: u32,
    /// Over the selected one until it is told to do something.
    arrow: bool,
    /// Left, right, up, down; also a press that is over before the next tick.
    held: [bool; 4],
    tapped: [bool; 4],
    gauges: HashMap<u32, Gauge>,
}

/// What is drawn of a worm and runs after its real value. 16.16.
struct Gauge {
    health: i32,
    /// How far out the crosshair is. +0x280.
    sight: i32,
    /// +0x284.
    aim: i32,
}

impl Gauge {
    /// 0x417170, 0x41ea90.
    fn follow(&mut self, worm: &Worm) {
        let health = worm.health * ONE;
        self.health = mul(health, 0x1999) + mul(self.health, 0xe666);
        if (health - self.health).abs() < ONE {
            self.health = health;
        }
        self.sight = if aims(worm) { mul(0xcccc, self.sight) + 0x3333 } else { 0 };
        self.aim = mul(0xcccc, self.aim) + mul(0x3333, worm.aim);
    }
}

/// The crosshair is up.
fn aims(worm: &Worm) -> bool {
    matches!(worm.state, State::Aiming | State::Charging | State::Firing | State::Thrown | State::Done)
}

impl Play {
    /// Puts worms on a new map: not the game's places.
    pub fn new(world: &mut Physics, shapes: &[Shape]) -> Self {
        let width = world.land.bounds().x1;
        for n in 0..WORMS {
            let middle = width * (2 * n + 1) / (2 * WORMS);
            // From there outward, up to halfway to the next one.
            let columns = (0..width / (2 * WORMS)).step_by(4).flat_map(|d| [middle + d, middle - d]);
            for x in columns {
                let ground = ground(&world.land, &shapes[shape::WORM], x, world.water);
                if ground.is_some_and(|y| world.spawn_worm([x * ONE, y * ONE]).is_some()) {
                    break;
                }
            }
        }
        let mut play = Self::default();
        if let Some(first) = world.bodies().first() {
            play.select(first.id);
        }
        play
    }

    fn select(&mut self, id: u32) {
        self.selected = id;
        self.arrow = true;
        self.inputs.push(Input::Select(id));
    }

    /// The one after `selected`, or itself.
    fn next(&self, world: &Physics) -> Option<u32> {
        let worms = || world.bodies().iter().filter(|b| b.worm().is_some_and(|w| w.state != State::Drowning));
        worms().find(|b| b.id > self.selected).or_else(|| worms().next()).map(|b| b.id)
    }

    /// What the camera follows, world.
    pub fn focus(&self, world: &Physics) -> Option<Vec2> {
        let bodies = world.bodies();
        let selected = bodies.iter().find(|b| b.id == self.selected);
        let body = bodies
            .iter()
            .rfind(|b| b.worm().is_none())
            .or(selected.filter(|b| b.moving()))
            .or_else(|| bodies.iter().find(|b| b.moving()))
            .or(selected)?;
        Some(Vec2::new(body.at[0] as f32, -body.at[1] as f32) / 65536.0)
    }
}

/// Highest place to stand in a column, a little above the water.
fn ground(land: &Land, shape: &Shape, x: i32, water: i32) -> Option<i32> {
    let free = |y: i32| !land.touches(&shape.mask, shape.origin, [x * ONE, y * ONE]);
    (shape.origin[1]..water - 20).find(|&y| free(y) && !free(y + 1))
}

#[derive(Component)]
pub struct Looks {
    body: u32,
    /// The sprite's from the body.
    offset: Vec2,
}

/// A child of `Looks`: a fuse or a worm's health.
#[derive(Component)]
pub struct Label;

/// Of the selected worm; always there, hidden if not needed.
#[derive(Component)]
pub enum Hud {
    Sight,
    Arrow,
    Dot(i32),
}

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
                for hud in [Hud::Sight, Hud::Arrow].into_iter().chain((0..DOTS).map(Hud::Dot)) {
                    commands.spawn((hud, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
                }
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
        .map(|(font, border)| (b'1'..=b'5').map(|digit| images.add(label(font, &[digit], border))).collect());
    let health = (0..=HEALTH).map(|n| {
        let image = label(red, n.to_string().as_bytes(), WHITE);
        let width = image.width() as f32;
        (images.add(image), width)
    });
    let health = health.collect();
    let more = LEANING.iter().chain(&[FLY]).flat_map(|id| [id + 1, id + 2]);
    let worm = INFOS.iter().map(|i| i.id).chain(more).map(|id| {
        let reel = match id {
            ..WATER_IDS => Reel::new(&files.main, id as usize - 2, images),
            _ => Reel::new(&files.water, (id - WATER_IDS) as usize, images),
        };
        (id, reel)
    });
    let worm = worm.collect();
    let [sight, arrow, power] = [SIGHT, ARROW, POWER].map(|i| Reel::new(&files.main, i, images));
    Art {
        shapes: files.shapes.clone(),
        grenade,
        sunk,
        pow,
        blast,
        flash,
        smoke,
        labels,
        worm,
        sight,
        arrow,
        power,
        health,
    }
}

/// A black box with a rounded border. 0x4068a0.
fn label(font: &Font, text: &[u8], border: [u8; 4]) -> Image {
    let text = font.draw(text);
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
    shown: Res<Shown>,
    mut controls: ResMut<Controls>,
    mut arm: ResMut<Arm>,
    mut play: ResMut<Play>,
) {
    for (i, key) in FUSES.into_iter().enumerate() {
        if keys.just_pressed(key) {
            arm.fuse = i as i32 + 1;
        }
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
    command(&keys, cursor, &arm, &shown.world, &mut controls, &mut play);
    if let Some(charge) = &mut play.charge {
        charge.to = cursor.unwrap_or(charge.to);
        charge.released |= !buttons.pressed(MouseButton::Left);
    }
}

/// The selected worm's keys.
fn command(
    keys: &ButtonInput<KeyCode>,
    cursor: Option<Vec2>,
    arm: &Arm,
    world: &Physics,
    controls: &mut Controls,
    play: &mut Play,
) {
    let gone = !world.bodies().iter().any(|b| b.id == play.selected);
    if (gone || keys.just_pressed(KeyCode::Tab))
        && let Some(id) = play.next(world)
    {
        play.select(id);
        controls.follow = true;
    }
    let mut acts = Vec::new();
    if keys.just_pressed(KeyCode::Enter) {
        acts.push(Act::Jump);
    }
    if keys.just_pressed(KeyCode::Backspace) {
        acts.push(Act::JumpUp);
    }
    if keys.just_pressed(KeyCode::Space) {
        acts.extend([Act::Fuse(arm.fuse * 1000), Act::Bounce(arm.bounce), Act::Fire]);
    }
    if keys.just_released(KeyCode::Space) {
        acts.push(Act::Release);
    }
    if keys.just_pressed(KeyCode::KeyW)
        && let Some(at) = cursor
    {
        acts.push(Act::Place(to_game(at)));
    }
    play.held = ARROWS.map(|key| keys.pressed(key));
    let tapped = ARROWS.map(|key| keys.just_pressed(key));
    for (old, new) in play.tapped.iter_mut().zip(tapped) {
        *old |= new;
    }
    if !acts.is_empty() || play.held.contains(&true) || tapped.contains(&true) {
        play.arrow = false;
        controls.follow = true;
    }
    let id = play.selected;
    play.inputs.extend(acts.into_iter().map(|act| Input::Worm { id, act }));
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
    let tapped = std::mem::take(&mut play.tapped);
    for (k, act) in [Act::Left, Act::Right, Act::Up, Act::Down].into_iter().enumerate() {
        if play.held[k] || tapped[k] {
            play.inputs.push(Input::Worm { id: play.selected, act });
        }
    }
    play.before.clear();
    play.before.extend(shown.world.bodies().iter().map(|b| (b.id, b.at, b.angle)));
    let events = shown.world.tick(&play.inputs);
    play.inputs.clear();
    play.events.extend(events);
    for body in shown.world.bodies() {
        if let Some(worm) = body.worm() {
            let new = Gauge { health: worm.health * ONE, sight: 0, aim: worm.aim };
            play.gauges.entry(body.id).or_insert(new).follow(worm);
        }
    }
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
        if let Some(Frame { image, offset, .. }) = frame {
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

/// Of a worm: the sprite, whether it is mirrored and where it is, if not at the body. 0x416090.
fn pose<'a>(art: &'a Art, body: &Body, worm: &Worm) -> (Option<&'a Frame>, bool, Option<[i32; 2]>) {
    let mut id = worm.anim.id & !REVERSED;
    let mut phase = worm.anim.phase;
    if worm.anim.id & REVERSED != 0 {
        phase = 0xffff - phase.min(0xffff);
    }
    let at = (worm.state == State::Walking && id == WALK).then_some([worm.base, body.at[1]]);
    if LEANING.contains(&id) {
        id += match worm.hill {
            1 => 1,
            -1 => 2,
            _ => 0,
        };
    } else if id == FLY {
        let [x, y] = body.at;
        id += match ((x + y) >> 16) / 20 & 3 {
            3 => 1,
            n => n as u32,
        };
        // 0: up, 1.0: down.
        let [vx, vy] = body.speed.map(|v| v as f32);
        phase = (vx.abs().atan2(-vy) / std::f32::consts::PI * 65535.0) as i32;
    }
    (art.worm.get(&id).and_then(|reel| reel.at(phase)), worm.facing > 0, at)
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
    mut looks: Query<
        (Entity, &mut Looks, &mut Sprite, &mut Transform),
        (Without<Label>, Without<PowerBar>, Without<Hud>),
    >,
    mut labels: Query<
        (&ChildOf, &mut Sprite, &mut Transform, &mut Visibility),
        (With<Label>, Without<PowerBar>, Without<Hud>),
    >,
    mut bar: Single<(&mut Sprite, &mut Transform, &mut Visibility), (With<PowerBar>, Without<Hud>)>,
    mut hud: Query<(&Hud, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let bodies = shown.world.bodies();
    let ticks = shown.world.ticks();
    // The original does not draw between ticks.
    let part = time.overstep_fraction();
    // To whole physical pixels, like the camera.
    let round = |at: Vec2| (at * controls.zoom).round() / controls.zoom;
    let place = |body: &Body| {
        let (from, angle) =
            play.before.iter().find(|b| b.0 == body.id).map_or((body.at, body.angle), |&(_, at, angle)| (at, angle));
        let mix = |a: i32, b: i32| a as f32 + (b as f32 - a as f32) * part;
        let at = Vec2::new(mix(from[0], body.at[0]), -mix(from[1], body.at[1])) / 65536.0;
        (round(at), mix(angle, body.angle) as i32)
    };
    let look = |body: &Body| {
        let (at, angle) = place(body);
        let (frame, flip, drawn) = match body.worm() {
            Some(worm) => pose(&art, body, worm),
            None if body.in_water => (art.sunk.at(0), false, None),
            None => (art.grenade.at(angle), false, None),
        };
        let (image, offset) =
            frame.map(|f| (f.image.clone(), if flip { f.mirrored } else { f.offset })).unwrap_or_default();
        // (Not between two ticks: its way is in the frames.)
        let drawn = drawn.map_or(at, |[x, y]| round(Vec2::new(x as f32, -y as f32) / 65536.0));
        (image, flip, Transform::from_translation((drawn + offset).extend(1.0)), drawn + offset - at)
    };

    let mut seen = Vec::new();
    for (entity, mut old, mut sprite, mut transform) in &mut looks {
        let Some(body) = bodies.iter().find(|b| b.id == old.body) else {
            // With its label.
            commands.entity(entity).despawn();
            continue;
        };
        seen.push(old.body);
        (sprite.image, sprite.flip_x, *transform, old.offset) = look(body);
    }
    for body in bodies.iter().filter(|b| !seen.contains(&b.id)) {
        let (image, flip_x, transform, offset) = look(body);
        commands
            .spawn((Looks { body: body.id, offset }, Sprite { image, flip_x, ..default() }, Anchor::TOP_LEFT, transform))
            .with_child((Label, Sprite::default(), Visibility::Hidden, Anchor::TOP_LEFT, Transform::default()));
    }
    for (parent, mut sprite, mut transform, mut visibility) in &mut labels {
        let Ok((_, looks, ..)) = looks.get(parent.parent()) else { continue };
        let body = bodies.iter().find(|b| b.id == looks.body);
        let mut at = LABEL;
        let image = match body {
            Some(Body { kind: Kind::Grenade(g), in_water: false, .. }) => {
                let kind = if g.fuse >= 3000 { 0 } else { 1 + (ticks / 25 & 1) as usize };
                ((g.fuse + 999) / 1000 - 1).try_into().ok().and_then(|i: usize| art.labels[kind].get(i))
            }
            Some(Body { kind: Kind::Worm(worm), in_water: false, .. }) => {
                let health = play.gauges.get(&looks.body).map_or(worm.health, |g| g.health >> 16);
                let (image, width) = &art.health[health.clamp(0, HEALTH) as usize];
                at = Vec2::new(-(width / 2.0).floor(), HEALTH_UP + 8.0);
                Some(image)
            }
            _ => None,
        };
        transform.translation = (at - looks.offset).extend(0.5);
        visibility.set_if_neq(if image.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(image) = image {
            sprite.image = image.clone();
        }
    }

    let selected = bodies.iter().find_map(|b| (b.id == play.selected).then_some((b, b.worm()?, play.gauges.get(&b.id)?)));
    for (hud, mut sprite, mut transform, mut visibility) in &mut hud {
        // Reel, phase, mirrored, from the worm, z.
        let what = selected.and_then(|(_, worm, gauge)| {
            let way = Vec2::from(worm.direction(gauge.aim).map(|d| d as f32 / 65536.0)) * Vec2::new(1.0, -1.0);
            let out = gauge.sight as f32 / 65536.0 * 80.0;
            match *hud {
                Hud::Sight if aims(worm) => {
                    let phase = gauge.aim + (0x10100 - gauge.sight) * 2;
                    Some((&art.sight, phase, worm.facing > 0, way * (14.0 + out), 3.0))
                }
                // 0x41e970.
                Hud::Dot(n) if worm.state == State::Charging && n < worm.power >> 12 => {
                    let part = (n * 0x10ccc / 16 + (worm.power & 0xfff)) as f32 / 65536.0;
                    Some((&art.power, n * ONE / 16, false, way * (14.0 + out * part), 2.8 + n as f32 / 100.0))
                }
                Hud::Arrow if play.arrow => Some((&art.arrow, ticks * ONE / 50, false, Vec2::Y * ARROW_UP, 3.0)),
                _ => None,
            }
        });
        let shown = selected.zip(what).and_then(|((body, ..), (reel, phase, flip, by, z))| {
            let frame = reel.at(phase)?;
            Some((frame, flip, round(place(body).0 + by), z))
        });
        visibility.set_if_neq(if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((frame, flip, at, z)) = shown {
            sprite.image = frame.image.clone();
            sprite.flip_x = flip;
            transform.translation = (at + if flip { frame.mirrored } else { frame.offset }).extend(z);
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

    fn press(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
        let logical_key = Key::Character("".into());
        app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
    }

    fn updates(app: &mut App, count: usize) {
        for _ in 0..count {
            app.update();
        }
    }

    /// No window or rendering.
    fn app() -> Option<(App, Entity)> {
        if !crate::paths::game().exists() {
            eprintln!("skipping: {} not found (set WWP_DIR)", crate::paths::game().display());
            return None;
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
        updates(&mut app, 2);
        Some((app, window))
    }

    fn physics(app: &App) -> &Physics {
        &app.world().resource::<Shown>().world
    }

    fn grenades(app: &App) -> usize {
        physics(app).bodies().iter().filter(|b| b.worm().is_none()).count()
    }

    /// The entities are those of the bodies.
    fn assert_synced(app: &mut App) {
        let mut shown: Vec<u32> = app.world_mut().query::<&Looks>().iter(app.world()).map(|l| l.body).collect();
        shown.sort();
        let bodies: Vec<u32> = physics(app).bodies().iter().map(|b| b.id).collect();
        assert_eq!(shown, bodies);
        assert_eq!(count::<Label>(app), bodies.len());
    }

    /// That the systems get along, and entities follow the world's bodies.
    #[test]
    fn needs_game_throws_are_shown_and_cleaned_up() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;

        click(app, window, ButtonState::Pressed);
        updates(app, 10);
        assert_eq!((grenades(app), app.world().resource::<Play>().charge.is_some()), (0, true));
        click(app, window, ButtonState::Released);
        updates(app, 2);
        assert_eq!(grenades(app), 1);
        assert_synced(app);
        let mut effects = 0;
        for _ in 0..160 {
            app.update();
            effects = effects.max(count::<Effect>(app));
        }
        assert_eq!(grenades(app), 0);
        assert_synced(app);
        // Size 50: two rings of 8 puffs, blast, flash, pow.
        assert_eq!(effects, 19);
        updates(app, 70);
        assert_eq!(count::<Effect>(app), 0);

        // The map changes while one flies and another explodes.
        click(app, window, ButtonState::Pressed);
        app.update();
        click(app, window, ButtonState::Released);
        app.update();
        key(app, window, KeyCode::KeyE);
        assert_eq!(grenades(app), 1);
        key(app, window, KeyCode::KeyN);
        app.update();
        assert_eq!(grenades(app), 0);
        assert_synced(app);
        updates(app, 100);
        assert_eq!(count::<Effect>(app), 0);
    }

    fn selected(app: &App) -> &Body {
        let id = app.world().resource::<Play>().selected;
        physics(app).bodies().iter().find(|b| b.id == id).unwrap()
    }

    fn state(app: &App) -> State {
        selected(app).worm().unwrap().state
    }

    #[test]
    fn needs_game_worms_do_as_told() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        assert_eq!(physics(app).bodies().len(), WORMS as usize);
        assert_synced(app);

        let from = selected(app).at[0];
        press(app, window, KeyCode::ArrowRight, ButtonState::Pressed);
        updates(app, 5);
        assert_eq!(state(app), State::Walking);
        updates(app, 20);
        press(app, window, KeyCode::ArrowRight, ButtonState::Released);
        updates(app, 2);
        assert_ne!(state(app), State::Walking);
        assert!(selected(app).at[0] > from);

        key(app, window, KeyCode::Enter);
        assert_eq!(state(app), State::Crouching);
        updates(app, 25);
        assert_eq!(state(app), State::Jumping);
        // Wherever it lands.
        for _ in 0..1000 {
            app.update();
            if state(app) == State::Aiming {
                break;
            }
        }

        let hud = |app: &mut App| {
            let mut query = app.world_mut().query::<(&Hud, &Visibility)>();
            query.iter(app.world()).filter(|(_, v)| **v != Visibility::Hidden).count()
        };
        // By itself, once it stood for a while.
        assert_eq!((state(app), hud(app)), (State::Aiming, 1));
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 20);
        assert_eq!(state(app), State::Charging);
        // 20 * 0x369 / 0x1000 dots.
        assert!((4..=6).contains(&hud(app)), "{}", hud(app));
        press(app, window, KeyCode::Space, ButtonState::Released);
        updates(app, 4);
        assert_eq!(grenades(app), 1);
        assert_synced(app);

        // In flight.
        key(app, window, KeyCode::KeyN);
        updates(app, 2);
        assert_eq!((grenades(app), physics(app).bodies().len()), (0, WORMS as usize));
        assert_synced(app);
        let first = selected(app).id;
        key(app, window, KeyCode::Tab);
        assert_ne!(selected(app).id, first);
        for _ in 0..WORMS - 1 {
            key(app, window, KeyCode::Tab);
        }
        assert_eq!(selected(app).id, first);
    }

    /// Every map has room for them.
    #[test]
    fn needs_game_all_maps_have_worms() {
        let Some((mut app, window)) = app() else { return };
        for map in 0..62 {
            let bodies = physics(&app).bodies();
            assert_eq!(bodies.len(), WORMS as usize, "{map}");
            assert!(bodies.iter().all(|b| b.worm().unwrap().state != State::Falling), "{map}");
            key(&mut app, window, KeyCode::KeyN);
            app.update();
        }
    }
}
