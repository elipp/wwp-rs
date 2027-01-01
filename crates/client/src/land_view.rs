//! A map with worms on it. Arrows: walk, aim, Enter, Backspace: jump (again while crouching: back, backflip),
//! F1: bazooka, mortar, F2: grenade, cluster bomb, banana bomb (again: the next one), Space: power, fire, 1..5: fuse, G: bounce, Tab: next worm (if the scheme lets it),
//! W: put it at the view's center, E: explode there, [ ]: its size, N/P: map, T: theme, B: indestructible
//! borders, R: new round,
//! M: show the solid mask, right click: weapons, mouse: pan (a touch screen: drag), wheel: zoom.

use std::io;
use std::path::{Path, PathBuf};

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::{CursorGrabMode, CursorOptions};
use land::{Borders, Land, Rect as Area};
use loader::img;
use loader::theme::Theme;
use physics::turn::Game;
use physics::world::World as Physics;

use crate::play::{self, Art, Play};
use crate::setup::{Color, Setup, Team};
use crate::view::{self, rgba};
use crate::target::Target;
use crate::weapon_panel::Panel;
use crate::{ball, drift, fire, hud, poison, rope, target, ui, water, weapon_box, weapon_panel};

const TILE: i32 = 128;
const MAX_ZOOM: f32 = 16.0;
/// Of the wheel's steps: the first zoom from the one that shows the whole map.
const CLOSER: f32 = 2.0;
/// How fast the camera follows: 1 / s.
const FOLLOW: f32 = 6.0;
/// s without following after a pan. 0x44bd50.
const HOLD: f32 = 2.0;
/// Panned by dragging, no pointer to hold.
const TOUCH: bool = cfg!(target_os = "android");
/// The view's range below the water, and its least height. 0x432e00.
const BELOW: i32 = 160;
const RANGE: i32 = 0x300;

/// What there is to show.
#[derive(Resource)]
pub struct Maps {
    images: Vec<PathBuf>,
    /// 32-color ones, made to go with an image's 64.
    themes: Vec<PathBuf>,
    image: usize,
    theme: usize,
    borders: bool,
}

/// At the setup's.
pub fn find(setup: &Setup) -> io::Result<Maps> {
    let data = crate::paths::game().join("data");
    let images = list(&data.join("Image"), |p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")))?;
    let themes = list(&data.join("Custom"), |p| p.join("Level.dir").exists())?;
    if images.is_empty() || themes.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no map images or no themes"));
    }
    let index = |paths: &[PathBuf], of: &str| paths.iter().position(|p| name(p).eq_ignore_ascii_case(of)).unwrap_or(0);
    let (image, theme) = (index(&images, &setup.map), index(&themes, &setup.theme));
    Ok(Maps { images, themes, image, theme, borders: setup.borders })
}

fn name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn list(dir: &Path, keep: impl Fn(&Path) -> bool) -> io::Result<Vec<PathBuf>> {
    let mut paths = std::fs::read_dir(dir)?.map(|e| Ok(e?.path())).collect::<io::Result<Vec<_>>>()?;
    paths.retain(|p| keep(p));
    paths.sort_by_key(|p| p.file_name().map(|n| n.to_ascii_lowercase()));
    Ok(paths)
}

impl Maps {
    fn load(&self) -> io::Result<(Land, Theme)> {
        let theme = Theme::open(&self.themes[self.theme])?;
        let image = img::parse(&std::fs::read(&self.images[self.image])?)?;
        let mut land = Land::new(&image, &theme.soil, theme.rim);
        if self.borders {
            land.add_borders(Borders { left: true, right: true, top: true, bottom: true });
        }
        Ok((land, theme))
    }
}

#[derive(Resource)]
pub struct Shown {
    pub game: Game,
    /// By the game's numbers.
    pub teams: Vec<Team>,
    /// By row; their entities are only ever despawned with `MapRoot`.
    tiles: Vec<Handle<Image>>,
    /// Not uploaded yet.
    pub dirty: Vec<Area>,
}

impl Shown {
    pub fn color(&self, team: usize) -> Color {
        self.teams[team].color
    }

    pub fn name(&self, team: usize, worm: u32) -> &str {
        let n = self.game.teams[team].worms.iter().position(|w| w.id == worm);
        n.and_then(|n| self.teams[team].worms.get(n)).map_or("", |name| name)
    }
}

#[derive(Resource)]
pub struct Controls {
    pub size: i32,
    mask: bool,
    /// Physical pixels to a game pixel; 0 until the first map is up.
    pub zoom: f32,
    /// World.
    center: Vec2,
    /// s until it follows again.
    pub hold: f32,
    /// The pointer was let go by Esc, until a click.
    pub free: bool,
}

#[derive(Component)]
struct MapRoot;

pub fn plugin(maps: Maps) -> impl Fn(&mut App) + Send + Sync + 'static {
    let maps = std::sync::Mutex::new(Some(maps));
    move |app| {
        app.insert_resource(maps.lock().unwrap().take().expect("the plugin is built once"))
            .insert_resource(Controls { size: 50, mask: false, zoom: 0.0, center: Vec2::ZERO, hold: 0.0, free: false })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Camera2d);
            })
            // Chained: a new map's `Shown` and `Play` are there before what follows uses them.
            // `show` despawns only `MapRoot`s, which nothing else queries; `play::sync` only bodies, last;
            // effects are despawned in `FixedUpdate`, which is not interleaved with this.
            .add_systems(
                Update,
                (
                    grab,
                    choose,
                    show.run_if(resource_changed::<Maps>),
                    look,
                    (play::happen, upload, play::sync, poison::tint, poison::draw, drift::draw, fire::draw, ball::draw, rope::draw, weapon_box::draw, target::draw, play::point, water::flow, hud::clocks, hud::teams, hud::gauge, hud::line, weapon_panel::draw, ui::text, ui::place).run_if(resource_exists::<Shown>).chain(),
                    title,
                )
                    .chain(),
            );
    }
}

fn choose(keys: Res<ButtonInput<KeyCode>>, mut maps: ResMut<Maps>, mut controls: ResMut<Controls>, mut setup: ResMut<Setup>) {
    let step = |index: usize, by: isize, len: usize| (index as isize + by).rem_euclid(len as isize) as usize;
    for key in keys.get_just_pressed() {
        match key {
            KeyCode::KeyN => maps.image = step(maps.image, 1, maps.images.len()),
            KeyCode::KeyP => maps.image = step(maps.image, -1, maps.images.len()),
            KeyCode::KeyT => maps.theme = step(maps.theme, 1, maps.themes.len()),
            KeyCode::KeyB => maps.borders = !maps.borders,
            KeyCode::KeyR => maps.set_changed(),
            KeyCode::BracketLeft => controls.size = (controls.size - 10).max(10),
            KeyCode::BracketRight => controls.size = (controls.size + 10).min(100),
            KeyCode::KeyM => controls.mask = !controls.mask,
            _ => {}
        }
        if matches!(key, KeyCode::KeyN | KeyCode::KeyP | KeyCode::KeyT | KeyCode::KeyB) {
            setup.map = name(&maps.images[maps.image]);
            setup.theme = name(&maps.themes[maps.theme]);
            setup.borders = maps.borders;
        }
    }
}

fn show(
    mut commands: Commands,
    maps: Res<Maps>,
    setup: Res<Setup>,
    art: Res<Art>,
    old: Query<Entity, With<MapRoot>>,
    mut images: ResMut<Assets<Image>>,
    mut controls: ResMut<Controls>,
    mut rounds: Local<u32>,
) {
    let (land, theme) = match maps.load() {
        Ok(loaded) => loaded,
        Err(e) => {
            error!("{} with {}: {e}", maps.images[maps.image].display(), maps.themes[maps.theme].display());
            return;
        }
    };
    for root in &old {
        commands.entity(root).despawn();
    }
    let map = land.bounds();
    let mut tiles = Vec::new();
    commands.spawn((MapRoot, Transform::default(), Visibility::default())).with_children(|root| {
        // Not the game's placement: both stand on the map's bottom and don't scroll on their own.
        let sky = &theme.gradient;
        let (width, height) = (map.x1 as f32, map.y1 as f32);
        let sky_height = sky.pixels.height as f32;
        root.spawn((
            Sprite {
                image: images.add(rgba(sky.pixels.width, sky.pixels.height, sky.pixels.rgba(&sky.palette))),
                custom_size: Some(Vec2::new(3.0 * width, sky_height)),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(-width, sky_height - height, -2.0),
        ));
        if let Some(cel) = theme.back.cels.first().filter(|c| !c.pixels.data.is_empty()) {
            let (w, h) = (cel.pixels.width, cel.pixels.height);
            let back = images.add(rgba(w, h, cel.pixels.rgba(&theme.back.palette)));
            let count = map.x1 / w as i32;
            for i in -count..2 * count {
                root.spawn((
                    Sprite::from_image(back.clone()),
                    Anchor::TOP_LEFT,
                    Transform::from_xyz((i * w as i32) as f32, h as f32 - height, -1.0),
                ));
            }
        }
        for y in (0..map.y1).step_by(TILE as usize) {
            for x in (0..map.x1).step_by(TILE as usize) {
                // Filled by `upload`.
                let image = images.reserve_handle();
                tiles.push(image.clone());
                root.spawn((
                    Sprite::from_image(image),
                    Anchor::TOP_LEFT,
                    Transform::from_xyz(x as f32, -y as f32, 0.0),
                ));
            }
        }
    });
    // The water line is the map's bottom.
    let mut world = Physics::new(land, art.shapes.clone(), map.y1, *rounds);
    if maps.borders {
        world.top = 2;
    }
    commands.insert_resource(drift::Drift::new(&world, maps.borders, &theme.debris, &mut images));
    let teams = setup.playing();
    let game = play::game(world, &art.shapes, teams.len(), setup.worms, setup.scheme.clone());
    commands.insert_resource(Shown { game, teams, tiles, dirty: vec![map] });
    commands.insert_resource(Play::default());
    controls.hold = 0.0;
    *rounds += 1;
}

/// The mouse moves the view, or the weapon panel's cursor. Again if it failed.
fn grab(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    panel: Res<Panel>,
    window: Single<(&Window, &mut CursorOptions)>,
    mut controls: ResMut<Controls>,
) {
    // (With the panel up, Esc was to close that.)
    if keys.just_pressed(KeyCode::Escape) && !panel.takes_input {
        controls.free = true;
    } else if controls.free && buttons.get_just_pressed().next().is_some() {
        controls.free = false;
    }
    let (window, mut cursor) = window.into_inner();
    let held = window.focused && !controls.free && !TOUCH;
    let mode = if held { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.visible == held || cursor.grab_mode != mode {
        cursor.visible = !held;
        cursor.grab_mode = mode;
    }
}

/// 0x44bc00, 0x44bd50, 0x435ab0.
fn look(
    time: Res<Time>,
    motion: Res<AccumulatedMouseMotion>,
    touches: Res<Touches>,
    (panel, target): (Res<Panel>, Res<Target>),
    scroll: Res<AccumulatedMouseScroll>,
    shown: Option<Res<Shown>>,
    window: Single<&Window>,
    mut camera: Single<(&mut Projection, &mut Transform), With<Camera2d>>,
    mut controls: ResMut<Controls>,
    mut active: Local<Option<u32>>,
    mut scrolled: Local<f32>,
) {
    let Some(shown) = shown else { return };
    let map = shown.game.world.land.bounds();
    let size = Vec2::new(map.x1 as f32, map.y1 as f32);
    if controls.zoom == 0.0 {
        controls.zoom = ((window.physical_size().as_vec2() / size).min_element().floor().max(1.0) + CLOSER).min(MAX_ZOOM);
        controls.center = Vec2::new(size.x, -size.y) / 2.0;
    }

    let zoom = controls.zoom;
    let now = shown.game.active().map(|a| a.worm);
    if now.is_some() && now != *active {
        controls.hold = 0.0;
    }
    *active = now.or(*active);
    // Logical px, y down.
    let pan = if TOUCH {
        let mut fingers = touches.iter();
        fingers.next().filter(|_| fingers.next().is_none()).map_or(Vec2::ZERO, |f| -f.delta())
    } else if panel.takes_input || panel.up || target.cursor().is_some() || controls.free || !window.focused {
        Vec2::ZERO
    } else {
        motion.delta
    };
    controls.hold = (controls.hold - time.delta_secs()).max(0.0);
    if pan != Vec2::ZERO {
        controls.center += pan * Vec2::new(1.0, -1.0) * window.scale_factor() / zoom;
        controls.hold = HOLD;
    }
    if controls.hold == 0.0
        && let Some(at) = target.cursor().or_else(|| play::focus(&shown.game))
    {
        // Not past the map's sides and bottom; along an axis that fits not at all.
        let half = window.physical_size().as_vec2() / zoom / 2.0;
        let part = 1.0 - (-FOLLOW * time.delta_secs()).exp();
        if 2.0 * half.x < size.x {
            controls.center.x += (at.x.clamp(half.x, size.x - half.x) - controls.center.x) * part;
        }
        if 2.0 * half.y < size.y {
            controls.center.y += (at.y.max(half.y - size.y) - controls.center.y) * part;
        }
    }

    *scrolled += match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    let steps = scrolled.trunc();
    *scrolled -= steps;
    controls.zoom = (zoom + steps).clamp(1.0, MAX_ZOOM);
    let new = controls.zoom;

    // Square but for the bottom: `top` is as far out as the sides.
    let world = &shown.game.world;
    let bottom = (world.water + BELOW).max(world.top + RANGE);
    let min = Vec2::new(world.top as f32, -bottom as f32);
    let max = Vec2::new((map.x1 - world.top) as f32, -world.top as f32);
    let half = (window.physical_size().as_vec2() / new / 2.0).min((max - min) / 2.0);
    controls.center = controls.center.clamp(min + half, max - half);

    let (projection, transform) = &mut *camera;
    view::aim(&window, new, controls.center, projection, transform);
}

/// Re-uploads the tiles that changed.
fn upload(controls: Res<Controls>, mut shown: ResMut<Shown>, mut images: ResMut<Assets<Image>>, mut mask: Local<bool>) {
    let map = shown.game.world.land.bounds();
    if *mask != controls.mask {
        *mask = controls.mask;
        shown.dirty.push(map);
    }
    if shown.dirty.is_empty() {
        return;
    }
    let dirty = std::mem::take(&mut shown.dirty);
    let columns = (map.x1 + TILE - 1) / TILE;
    for (i, handle) in shown.tiles.iter().enumerate() {
        let (x, y) = (i as i32 % columns * TILE, i as i32 / columns * TILE);
        let Some(tile) = (Area { x0: x, y0: y, x1: x + TILE, y1: y + TILE }).intersect(map) else { continue };
        if dirty.iter().all(|d| d.intersect(tile).is_none()) {
            continue;
        }
        let mut data = Vec::with_capacity((TILE * TILE * 4) as usize);
        for y in tile.y0..tile.y1 {
            for x in tile.x0..tile.x1 {
                let color = shown.game.world.land.color(x, y);
                data.extend(if *mask && shown.game.world.land.solid(x, y) { tint(color) } else { color });
            }
        }
        let image = rgba((tile.x1 - tile.x0) as usize, (tile.y1 - tile.y0) as usize, data);
        if let Err(e) = images.insert(handle.id(), image) {
            error!("tile {i}: {e}");
        }
    }
}

/// Of solid pixels when the mask is shown.
fn tint([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    [r / 3 + 170, g / 3, b / 3 + 170, 255]
}

fn title(maps: Res<Maps>, controls: Res<Controls>, arm: Res<play::Arm>, mut window: Single<&mut Window>) {
    if maps.is_changed() || controls.is_changed() || arm.is_changed() {
        let title = format!(
            "wwp-rs: {} ({} of {}), {}, {}, fuse {} s, bounce {} %, E: size {}",
            name(&maps.images[maps.image]),
            maps.image + 1,
            maps.images.len(),
            name(&maps.themes[maps.theme]),
            hud::name(arm.weapon),
            arm.fuse,
            arm.bounce,
            controls.size,
        );
        // `look` touches `controls` every frame.
        if window.title != title {
            window.title = title;
        }
    }
}
