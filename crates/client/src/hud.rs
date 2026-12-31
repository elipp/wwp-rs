//! What is fixed to the window: the clocks, the wind, the teams' totals, a line of text. Its entities are never
//! despawned.

use std::io;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use loader::archive::Archive;
use loader::font::Font;
use loader::img::{self, Img};
use physics::fixed::ONE;
use physics::turn::Message;
use physics::weapon::Weapon;

use crate::land_view::{Controls, Shown};
use crate::play::{self, TEAMS};
use crate::view;

const GAUGE: Vec2 = Vec2::new(181.0, 17.0);
/// Of the gauge, a tick. 0x40fac0.
const WIND_STEP: i32 = 0x147;
const EDGE: f32 = 6.0;
const ROW: f32 = 19.0;
const BAR: f32 = 100.0;
const NAMES: [&str; TEAMS] = ["Red", "Blue"];
const WHITE: [u8; 4] = [255; 4];

pub struct Files {
    /// Large digits: white, red.
    large: [Font; 2],
    digits: Font,
    text: Font,
    /// By team.
    teams: [Font; TEAMS],
    /// `windl.img`, `windr.img`.
    wind: [Img; 2],
}

pub fn load(gfx: &Archive) -> io::Result<Files> {
    let font = |name| Font::parse(gfx.get(name)?);
    Ok(Files {
        large: [font("lnumwht1.fnt")?, font("lnumred1.fnt")?],
        digits: font("digiwht.fnt")?,
        text: font("medwht1.fnt")?,
        teams: [font("medred1.fnt")?, font("medblu1.fnt")?],
        wind: [img::parse(gfx.get("windl.img")?)?, img::parse(gfx.get("windr.img")?)?],
    })
}

/// As in `wind.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct Uniform {
    size: Vec2,
    wind: f32,
    offset: f32,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Gauge {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    left: Handle<Image>,
    #[texture(2)]
    right: Handle<Image>,
}

impl Material2d for Gauge {
    fn fragment_shader() -> ShaderRef {
        "embedded://client/wind.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// As in `dissolve.wesl`.
#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Dissolve {
    #[uniform(0)]
    phase: UVec4,
    #[texture(1)]
    label: Handle<Image>,
}

impl Material2d for Dissolve {
    fn fragment_shader() -> ShaderRef {
        "embedded://client/dissolve.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The line of text; what its image was made of, and its size.
#[derive(Component, Default)]
pub struct Line(Option<(Option<usize>, String, Vec2)>);

#[cfg(test)]
impl Line {
    pub fn text(&self) -> Option<&str> {
        self.0.as_ref().map(|l| l.1.as_str())
    }
}

/// What the wind's gauge shows; runs after the world's.
#[derive(Resource, Default)]
pub struct Wind {
    shown: i32,
    phase: i32,
}

impl Wind {
    pub fn follow(&mut self, wind: i32) {
        let way = wind - self.shown;
        self.shown += way.clamp(-WIND_STEP, WIND_STEP);
        self.phase = self.phase.wrapping_add(self.shown.abs() / 3 + 0x51e);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Large(bool),
    Digits,
}

#[derive(Component, Clone, Copy)]
pub enum Item {
    Clock,
    Round,
    Name(usize),
    Bar(usize),
}

/// What its image was made of.
#[derive(Component, Default)]
pub struct Drawn(Option<(Face, String, [u8; 4], Vec2)>);

#[derive(Resource)]
pub struct Fonts(Files);

pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    let files = std::sync::Mutex::new(Some(files));
    move |app| {
        embedded_asset!(app, "wind.wesl");
        embedded_asset!(app, "dissolve.wesl");
        app.add_plugins((Material2dPlugin::<Gauge>::default(), Material2dPlugin::<Dissolve>::default()))
            .init_resource::<Wind>()
            .insert_resource(Fonts(files.lock().unwrap().take().expect("the plugin is built once")))
            .add_systems(Startup, spawn);
    }
}

fn spawn(
    mut commands: Commands,
    fonts: Res<Fonts>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Gauge>>,
    mut dissolves: ResMut<Assets<Dissolve>>,
) {
    let teams = (0..TEAMS).flat_map(|t| [Item::Name(t), Item::Bar(t)]);
    for item in [Item::Clock, Item::Round].into_iter().chain(teams) {
        commands.spawn((item, Drawn::default(), Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
    }
    let [left, right] = [0, 1].map(|i| {
        let Img { palette, pixels } = &fonts.0.wind[i];
        images.add(view::rgba(pixels.width, pixels.height, pixels.rgba(palette)))
    });
    let label = images.add(view::rgba(1, 1, vec![0; 4]));
    commands.spawn((
        Line::default(),
        Mesh2d(meshes.add(Rectangle::from_size(Vec2::ONE))),
        MeshMaterial2d(dissolves.add(Dissolve { phase: UVec4::ZERO, label })),
        Transform::default(),
        Visibility::Hidden,
    ));
    let uniform = Uniform { size: GAUGE, ..default() };
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::from_size(GAUGE))),
        MeshMaterial2d(materials.add(Gauge { uniform, left, right })),
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn name(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Bazooka => "Bazooka",
        Weapon::Mortar => "Mortar",
        Weapon::Grenade => "Grenade",
        Weapon::ClusterBomb => "Cluster Bomb",
        Weapon::BananaBomb => "Banana Bomb",
        Weapon::Shotgun => "Shotgun",
        Weapon::Handgun => "Handgun",
        Weapon::Uzi => "Uzi",
        Weapon::Minigun => "Minigun",
        Weapon::Dynamite => "Dynamite",
        Weapon::Mine => "Mine",
        Weapon::NinjaRope => "Ninja Rope",
    }
}

/// `left`: see `Stock::of`; `fuse`, `bounce`: the worm's; only shown if the weapon takes them. 0x415a60.
fn weapon(weapon: Weapon, left: i32, fuse: i32, bounce: i32) -> String {
    let mut text = name(weapon).to_string();
    if left > 0 {
        text += &format!(" ({left})");
    }
    if weapon.row().takes_fuse() {
        text += &format!(", {} Sec", fuse / 1000);
    }
    if weapon.row().takes_bounce() {
        text += if bounce > 30 { ", MAX Bounce" } else { ", MIN Bounce" };
    }
    text
}

/// 0x464320, 0x464330, 0x464340.
fn shots(left: i32) -> String {
    match left {
        0 => "*** NO Shots Remaining ***".into(),
        1 => "1 Shot Remaining".into(),
        n => format!("{n} Shots Remaining"),
    }
}

/// The window in the HUD's pixels.
pub struct Screen {
    physical: Vec2,
    /// Physical pixels to one of the HUD's.
    zoom: f32,
    pub size: Vec2,
    camera: Vec2,
    world_zoom: f32,
}

impl Screen {
    /// Physical pixels to one of the HUD's.
    pub fn zoom(window: &Window) -> f32 {
        (window.physical_size().as_vec2() / Vec2::new(640.0, 480.0)).min_element().floor().max(1.0)
    }

    pub fn new(window: &Window, camera: &Transform, controls: &Controls) -> Self {
        let physical = window.physical_size().as_vec2();
        let zoom = Self::zoom(window);
        let size = (physical / zoom).floor();
        Self { physical, zoom, size, camera: camera.translation.truncate(), world_zoom: controls.zoom }
    }

    /// Top left at `at`, y down.
    pub fn place(&self, at: Vec2, z: f32) -> Transform {
        let from_center = at.floor() * self.zoom - self.physical / 2.0;
        let world = self.camera + Vec2::new(from_center.x, -from_center.y) / self.world_zoom;
        let scale = Vec2::splat(self.zoom / self.world_zoom).extend(1.0);
        Transform { translation: world.extend(z), scale, ..default() }
    }
}

/// 0x44b580. After the camera moved.
pub fn line(
    fonts: Res<Fonts>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    window: Single<&Window>,
    camera: Single<&Transform, (With<Camera2d>, Without<Line>)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Dissolve>>,
    line: Single<(&mut Line, &MeshMaterial2d<Dissolve>, &mut Transform, &mut Visibility)>,
) {
    let game = &shown.game;
    let (mut line, material, mut transform, mut visibility) = line.into_inner();
    // Once it is over, who won stays.
    let last = game.message().filter(|_| game.ended()).map(|m| (m, ONE));
    let Some((message, phase)) = last.or(game.text()).filter(|&(_, phase)| phase > 0) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let (team, text) = match message {
        Message::Turn { team, .. } => (Some(team), format!("{}'s turn", NAMES[team])),
        Message::Weapon { weapon: which, left, fuse, bounce } => (None, weapon(which, left, fuse, bounce)),
        Message::Shots { team, left } => (Some(team), shots(left)),
        Message::SuddenDeath => (None, "Sudden death!".into()),
        Message::Won(team) => (Some(team), format!("{} wins!", NAMES[team])),
        Message::Draw => (None, "Draw".into()),
    };
    let phase = UVec4::splat(phase as u32);
    let same = line.0.as_ref().is_some_and(|l| (l.0, &l.1) == (team, &text));
    if (!same || materials.get(&material.0).is_some_and(|m| m.phase != phase))
        && let Some(mut material) = materials.get_mut(&material.0)
    {
        material.phase = phase;
        if !same {
            let font = team.map_or(&fonts.0.text, |team| &fonts.0.teams[team]);
            let image = play::label(font, text.as_bytes(), WHITE);
            line.0 = Some((team, text, image.size_f32()));
            // The old one goes with its last handle.
            material.label = images.add(image);
        }
    }
    let size = line.0.as_ref().map_or(Vec2::ONE, |l| l.2);
    let screen = Screen::new(&window, &camera, &controls);
    let corner = screen.place(Vec2::new((screen.size.x - size.x) / 2.0, 4.0), 4.0);
    // (A mesh's origin is its center.)
    let to_center = Vec2::new(size.x, -size.y) / 2.0 * corner.scale.x;
    *transform = Transform {
        translation: corner.translation + to_center.extend(0.0),
        scale: corner.scale * size.extend(1.0),
        ..corner
    };
    visibility.set_if_neq(Visibility::Inherited);
}

/// After the camera moved.
pub fn update(
    fonts: Res<Fonts>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    wind: Res<Wind>,
    window: Single<&Window>,
    camera: Single<&Transform, (With<Camera2d>, Without<Item>, Without<MeshMaterial2d<Gauge>>)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Gauge>>,
    mut items: Query<(&Item, &mut Drawn, &mut Sprite, &mut Transform, &mut Visibility)>,
    mut gauge: Single<(&MeshMaterial2d<Gauge>, &mut Transform, &mut Visibility), Without<Item>>,
) {
    let game = &shown.game;
    let screen = Screen::new(&window, &camera, &controls);
    let size = screen.size;
    let place = |at, z| screen.place(at, z);

    let color = |team: usize| play::COLORS[team];
    let team = game.active().map(|a| a.team);
    let clock = game.clock();
    let bars = game.bars() as f32 / ONE as f32;
    let row = |team: usize| size.y + 4.0 - bars * (EDGE + 4.0 + ROW * (TEAMS - team) as f32);
    for (item, mut drawn, mut sprite, mut transform, mut visibility) in &mut items {
        let label = match *item {
            Item::Clock => team.map(|team| {
                let red = clock == 0 || clock <= 5000 && clock / 250 % 2 == 1;
                (Face::Large(red), ((clock + 999) / 1000).to_string(), color(team))
            }),
            Item::Round => team.filter(|_| game.scheme.show_round).map(|_| {
                let s = (game.round() + 999) / 1000;
                (Face::Digits, format!("{:02}:{:02}", s / 60, s % 60), WHITE)
            }),
            Item::Name(team) => Some((Face::Digits, game.teams[team].shown.to_string(), color(team))),
            Item::Bar(team) => {
                let full = game.scheme.health * game.teams[team].worms.len() as i32;
                let part = game.teams[team].shown as f32 / full.max(1) as f32;
                sprite.color = Color::srgba_u8(color(team)[0], color(team)[1], color(team)[2], 255);
                sprite.custom_size = Some(Vec2::new((BAR * part).ceil(), ROW - 6.0));
                *transform = place(Vec2::new(size.x / 2.0, row(team) + 2.0), 4.0);
                let up = part > 0.0 && bars > 0.0;
                visibility.set_if_neq(if up { Visibility::Inherited } else { Visibility::Hidden });
                continue;
            }
        };
        let hidden = matches!(item, Item::Name(_)) && bars == 0.0;
        let Some((face, text, border)) = label.filter(|_| !hidden) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        if !drawn.0.as_ref().is_some_and(|d| (d.0, d.1.as_str(), d.2) == (face, text.as_str(), border)) {
            let font = match face {
                Face::Large(red) => &fonts.0.large[red as usize],
                Face::Digits => &fonts.0.digits,
            };
            let image = play::label(font, text.as_bytes(), border);
            let size = image.size_f32();
            // The old one goes with its last handle.
            sprite.image = images.add(image);
            drawn.0 = Some((face, text, border, size));
        }
        let own = drawn.0.as_ref().map_or(Vec2::ZERO, |d| d.3);
        let round = if game.scheme.show_round { ROW } else { 0.0 };
        let at = match *item {
            Item::Clock => Vec2::new(EDGE, size.y - EDGE - round - own.y),
            Item::Round => Vec2::new(EDGE, size.y - EDGE - own.y),
            Item::Name(team) | Item::Bar(team) => Vec2::new(size.x / 2.0 - own.x - 4.0, row(team)),
        };
        *transform = place(at, 4.0);
        visibility.set_if_neq(Visibility::Inherited);
    }

    let (material, transform, visibility) = &mut *gauge;
    // (A mesh's origin is its center.)
    let corner = place(size - EDGE - GAUGE, 4.0);
    let to_center = Vec2::new(GAUGE.x, -GAUGE.y) / 2.0 * corner.scale.x;
    **transform = Transform { translation: corner.translation + to_center.extend(0.0), ..corner };
    visibility.set_if_neq(Visibility::Inherited);
    if let Some(mut gauge) = materials.get_mut(&material.0) {
        gauge.uniform.wind = (wind.shown * 3).clamp(-ONE, ONE) as f32 / ONE as f32;
        gauge.uniform.offset = (wind.phase.wrapping_mul(8) >> 16 & 7) as f32;
    }
}
