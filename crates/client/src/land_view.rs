//! A map to blow craters in. Left click: explode, 1..9 and 0: size 10..90 and 100, N/P: map, T: theme,
//! B: indestructible borders, R: reset, M: show the solid mask, right drag or arrows: pan, wheel: zoom.

use std::io;
use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use land::{Borders, Land, Rect as Area};
use loader::img;
use loader::theme::Theme;

use crate::view;

const TILE: i32 = 128;
const MAX_ZOOM: f32 = 16.0;
/// Physical pixels a second.
const PAN: f32 = 1500.0;
const SIZES: [(KeyCode, i32); 10] = [
    (KeyCode::Digit1, 10),
    (KeyCode::Digit2, 20),
    (KeyCode::Digit3, 30),
    (KeyCode::Digit4, 40),
    (KeyCode::Digit5, 50),
    (KeyCode::Digit6, 60),
    (KeyCode::Digit7, 70),
    (KeyCode::Digit8, 80),
    (KeyCode::Digit9, 90),
    (KeyCode::Digit0, 100),
];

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

pub fn find() -> io::Result<Maps> {
    let data = crate::paths::game().join("data");
    let images = list(&data.join("Image"), |p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")))?;
    let themes = list(&data.join("Custom"), |p| p.join("Level.dir").exists())?;
    if images.is_empty() || themes.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no map images or no themes"));
    }
    Ok(Maps { images, themes, image: 0, theme: 0, borders: false })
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
struct Shown {
    land: Land,
    /// By row; their entities are only ever despawned with `MapRoot`.
    tiles: Vec<Handle<Image>>,
    /// Not uploaded yet.
    dirty: Vec<Area>,
}

#[derive(Resource)]
struct Controls {
    size: i32,
    mask: bool,
    /// Physical pixels to a game pixel; 0 until the first map is up.
    zoom: f32,
    /// World.
    center: Vec2,
}

#[derive(Component)]
struct MapRoot;

pub fn plugin(maps: Maps) -> impl Fn(&mut App) + Send + Sync + 'static {
    let maps = std::sync::Mutex::new(Some(maps));
    move |app| {
        app.insert_resource(maps.lock().unwrap().take().expect("the plugin is built once"))
            .insert_resource(Controls { size: 50, mask: false, zoom: 0.0, center: Vec2::ZERO })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Camera2d);
            })
            // Chained: `Shown` of a new map is there, its old one gone, before `explode` and `upload`.
            // Only `show` despawns, and nothing queries what it does.
            .add_systems(
                Update,
                (
                    choose,
                    show.run_if(resource_changed::<Maps>),
                    look,
                    (explode, upload).run_if(resource_exists::<Shown>).chain(),
                    title,
                )
                    .chain(),
            );
    }
}

fn choose(keys: Res<ButtonInput<KeyCode>>, mut maps: ResMut<Maps>, mut controls: ResMut<Controls>) {
    let step = |index: usize, by: isize, len: usize| (index as isize + by).rem_euclid(len as isize) as usize;
    for key in keys.get_just_pressed() {
        match key {
            KeyCode::KeyN => maps.image = step(maps.image, 1, maps.images.len()),
            KeyCode::KeyP => maps.image = step(maps.image, -1, maps.images.len()),
            KeyCode::KeyT => maps.theme = step(maps.theme, 1, maps.themes.len()),
            KeyCode::KeyB => maps.borders = !maps.borders,
            KeyCode::KeyR => maps.set_changed(),
            KeyCode::KeyM => controls.mask = !controls.mask,
            _ => {}
        }
        if let Some(&(_, size)) = SIZES.iter().find(|(k, _)| k == key) {
            controls.size = size;
        }
    }
}

fn show(mut commands: Commands, maps: Res<Maps>, old: Query<Entity, With<MapRoot>>, mut images: ResMut<Assets<Image>>) {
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
    commands.insert_resource(Shown { land, tiles, dirty: vec![map] });
}

fn look(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    shown: Option<Res<Shown>>,
    window: Single<&Window>,
    mut camera: Single<(&mut Projection, &mut Transform), With<Camera2d>>,
    mut controls: ResMut<Controls>,
    mut dragged: Local<Option<Vec2>>,
    mut scrolled: Local<f32>,
) {
    let Some(shown) = shown else { return };
    if controls.zoom == 0.0 {
        let map = shown.land.bounds();
        let size = Vec2::new(map.x1 as f32, map.y1 as f32);
        controls.zoom = (window.physical_size().as_vec2() / size).min_element().floor().clamp(1.0, MAX_ZOOM);
        controls.center = Vec2::new(size.x, -size.y) / 2.0;
    }

    let axis = |plus, minus| keys.pressed(plus) as i32 as f32 - keys.pressed(minus) as i32 as f32;
    let arrows = Vec2::new(axis(KeyCode::ArrowRight, KeyCode::ArrowLeft), axis(KeyCode::ArrowUp, KeyCode::ArrowDown));
    let mut by = arrows * PAN * time.delta_secs();
    let cursor = view::cursor(&window);
    let drag = cursor.filter(|_| buttons.pressed(MouseButton::Right));
    if let (Some(from), Some(to)) = (*dragged, drag) {
        by += from - to;
    }
    *dragged = drag;
    let zoom = controls.zoom;
    controls.center += by / zoom;

    *scrolled += match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    let steps = scrolled.trunc();
    *scrolled -= steps;
    controls.zoom = (zoom + steps).clamp(1.0, MAX_ZOOM);
    // What is under the cursor stays there.
    let at = cursor.unwrap_or_default();
    let new = controls.zoom;
    controls.center += at / zoom - at / new;

    let (projection, transform) = &mut *camera;
    view::aim(&window, new, controls.center, projection, transform);
}

fn explode(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    // `look` just set it, unlike its `GlobalTransform`.
    camera: Single<&Transform, With<Camera2d>>,
    controls: Res<Controls>,
    mut shown: ResMut<Shown>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(cursor) = view::cursor(&window) else { return };
    let at = camera.translation.truncate() + cursor / controls.zoom;
    let changed = shown.land.explode(controls.size, at.x.floor() as i32, (-at.y).floor() as i32);
    shown.dirty.extend(changed);
}

/// Re-uploads the tiles that changed.
fn upload(controls: Res<Controls>, mut shown: ResMut<Shown>, mut images: ResMut<Assets<Image>>, mut mask: Local<bool>) {
    let map = shown.land.bounds();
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
                let color = shown.land.color(x, y);
                data.extend(if *mask && shown.land.solid(x, y) { tint(color) } else { color });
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

fn title(maps: Res<Maps>, controls: Res<Controls>, mut window: Single<&mut Window>) {
    if maps.is_changed() || controls.is_changed() {
        let name = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let title = format!(
            "wwp-rs: {} ({} of {}), {}, size {}",
            name(&maps.images[maps.image]),
            maps.image + 1,
            maps.images.len(),
            name(&maps.themes[maps.theme]),
            controls.size,
        );
        // `look` touches `controls` every frame.
        if window.title != title {
            window.title = title;
        }
    }
}

fn rgba(width: usize, height: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
