//! Pages through everything in `Gfx.dir`, animated. Left/Right: page, Up/Down: 10 pages.

use std::io;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use loader::anim::{Anim, Cel};
use loader::archive::Archive;
use loader::bank::Bank;
use loader::font::Font;
use loader::pixels::{Palette, Pixels};
use loader::{img, sprite};

/// In game pixels.
const VIEW: Vec2 = Vec2::new(640.0, 360.0);
const LABEL: f32 = 8.0;
const GAP: f32 = 4.0;
/// Not the game's timing: `Anim::speed` is not worked out.
const FPS: f32 = 20.0;

pub struct Item {
    label: String,
    anim: Anim,
    palette: Arc<Palette>,
    cels: Vec<Cel>,
}

pub fn load() -> io::Result<Vec<Item>> {
    let gfx = Archive::open(&crate::paths::game().join("data/Gfx/Gfx.dir"))?;
    let mut items = Vec::new();
    let bank = Bank::parse(gfx.get("mainspr.bnk")?)?;
    let palette = Arc::new(bank.palette.clone());
    for (i, &anim) in bank.anims.iter().enumerate() {
        items.push(Item { label: i.to_string(), anim, palette: palette.clone(), cels: bank.cels(i)? });
    }
    for (name, file) in gfx.iter() {
        let label = name.to_string();
        match name.rsplit('.').next() {
            Some("spr") => {
                let s = sprite::parse(file)?;
                items.push(Item { label, anim: s.anim, palette: Arc::new(s.palette), cels: s.cels });
            }
            Some("img") => {
                let i = img::parse(file)?;
                items.push(still(label, i.palette, i.pixels));
            }
            Some("fnt") => {
                let f = Font::parse(file)?;
                let pixels = f.draw(b"Worms World Party 0123456789");
                items.push(still(label, f.palette, pixels));
            }
            _ => {}
        }
    }
    items.retain(|i| !i.cels.is_empty());
    Ok(items)
}

fn still(label: String, palette: Palette, pixels: Pixels) -> Item {
    let (width, height) = (pixels.width as u16, pixels.height as u16);
    Item {
        label,
        anim: Anim { flags: 0, width, height, first: 0, count: 1, speed: 0 },
        palette: Arc::new(palette),
        cels: vec![Cel { x: 0, y: 0, pixels }],
    }
}

struct Placed {
    item: usize,
    /// Top left, y down.
    at: Vec2,
    scale: f32,
}

#[derive(Resource)]
struct Viewer {
    items: Vec<Item>,
    pages: Vec<Vec<Placed>>,
    page: usize,
}

#[derive(Component)]
struct PageRoot;

/// A shown item. `frames` is `None` where a frame is empty.
#[derive(Component)]
struct Shown {
    anim: Anim,
    at: Vec2,
    scale: f32,
    frames: Vec<Option<(Handle<Image>, Vec2)>>,
}

pub fn plugin(items: Vec<Item>) -> impl Fn(&mut App) + Send + Sync + 'static {
    let items = std::sync::Mutex::new(Some(items));
    move |app| {
        let items = items.lock().unwrap().take().expect("the plugin is built once");
        let pages = lay_out(&items);
        app.insert_resource(Viewer { items, pages, page: 0 })
            .add_systems(Startup, camera)
            // (`show` also runs on the first update: the resource is new.) Chained: it despawns the old page, applied before `animate` queries it.
            .add_systems(Update, (fit, turn, show.run_if(resource_changed::<Viewer>), animate).chain());
    }
}

/// Rows, left to right.
fn lay_out(items: &[Item]) -> Vec<Vec<Placed>> {
    let mut pages = vec![Vec::new()];
    let (mut at, mut row) = (Vec2::ZERO, 0.0f32);
    for (item, i) in items.iter().enumerate() {
        let size = Vec2::new(i.anim.width as f32, i.anim.height as f32).max(Vec2::splat(1.0));
        let scale = ((VIEW - Vec2::new(0.0, LABEL)) / size).min_element().min(1.0);
        // At least as wide as its label.
        let cell = (size * scale).max(Vec2::new(i.label.len() as f32 * 4.0, 0.0)) + Vec2::new(0.0, LABEL);
        if at.x > 0.0 && at.x + cell.x > VIEW.x {
            at = Vec2::new(0.0, at.y + row + GAP);
            row = 0.0;
        }
        if at.y > 0.0 && at.y + cell.y > VIEW.y {
            pages.push(Vec::new());
            (at, row) = (Vec2::ZERO, 0.0);
        }
        pages.last_mut().unwrap().push(Placed { item, at, scale });
        at.x += cell.x + GAP;
        row = row.max(cell.y);
    }
    pages
}

fn camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

/// A game pixel is a whole number of physical ones, else nearest sampling draws them unevenly.
fn fit(
    window: Single<&Window>,
    mut camera: Single<(&mut Projection, &mut Transform), With<Camera2d>>,
) {
    let size = window.physical_size();
    let pixels = (size.as_vec2() / VIEW).min_element().floor().max(1.0);
    let (projection, transform) = &mut *camera;
    if let Projection::Orthographic(ortho) = &mut **projection {
        // `ScalingMode::WindowSize`: a world unit is a logical pixel at scale 1.
        ortho.scale = window.scale_factor() / pixels;
    }
    // An odd size has its center in the middle of a physical pixel.
    transform.translation.x = (size.x % 2) as f32 * 0.5 / pixels;
    transform.translation.y = (size.y % 2) as f32 * 0.5 / pixels;
}

fn turn(keys: Res<ButtonInput<KeyCode>>, mut viewer: ResMut<Viewer>) {
    let by = [
        (KeyCode::ArrowRight, 1),
        (KeyCode::ArrowLeft, -1),
        (KeyCode::ArrowDown, 10),
        (KeyCode::ArrowUp, -10),
    ]
    .into_iter()
    .filter(|&(key, _)| keys.just_pressed(key))
    .map(|(_, by)| by)
    .sum::<isize>();
    if by != 0 {
        viewer.page = (viewer.page as isize + by).rem_euclid(viewer.pages.len() as isize) as usize;
    }
}

/// y down from the view's top left to world.
fn world(at: Vec2) -> Vec3 {
    Vec3::new(at.x - VIEW.x / 2.0, VIEW.y / 2.0 - at.y, 0.0)
}

fn show(
    mut commands: Commands,
    viewer: Res<Viewer>,
    old: Query<Entity, With<PageRoot>>,
    mut images: ResMut<Assets<Image>>,
    mut window: Single<&mut Window>,
) {
    for root in &old {
        commands.entity(root).despawn();
    }
    window.title = format!("wwp-rs: Gfx.dir, page {} of {}", viewer.page + 1, viewer.pages.len());
    commands.spawn((PageRoot, Transform::default(), Visibility::default())).with_children(|page| {
        for placed in &viewer.pages[viewer.page] {
            let item = &viewer.items[placed.item];
            let frames = item
                .cels
                .iter()
                .map(|cel| {
                    let image = image(&cel.pixels, &item.palette)?;
                    Some((images.add(image), Vec2::new(cel.x as f32, cel.y as f32)))
                })
                .collect();
            page.spawn((
                Sprite::default(),
                Anchor::TOP_LEFT,
                Transform::from_scale(Vec3::splat(placed.scale)),
                Visibility::Hidden,
                Shown { anim: item.anim, at: placed.at, scale: placed.scale, frames },
            ));
            let below = placed.at + Vec2::new(0.0, item.anim.height as f32 * placed.scale);
            page.spawn((
                Text2d::new(&item.label),
                TextFont::from_font_size(12.0),
                Anchor::TOP_LEFT,
                Transform::from_translation(world(below)).with_scale(Vec3::splat(0.5)),
            ));
        }
    });
}

/// `None` if it has no pixels, which a texture can't be.
fn image(pixels: &Pixels, palette: &Palette) -> Option<Image> {
    let size = Extent3d {
        width: pixels.width as u32,
        height: pixels.height as u32,
        depth_or_array_layers: 1,
    };
    (!pixels.data.is_empty()).then(|| {
        Image::new(
            size,
            TextureDimension::D2,
            pixels.rgba(palette),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    })
}

fn animate(time: Res<Time>, mut shown: Query<(&Shown, &mut Sprite, &mut Transform, &mut Visibility)>) {
    for (shown, mut sprite, mut transform, mut visibility) in &mut shown {
        // Non-looping ones restart too, to be seen.
        let turns = time.elapsed_secs() * FPS / shown.frames.len() as f32;
        let phase = (turns.fract() * 65536.0) as i32;
        let frame = shown.frames.get(shown.anim.frame(phase) as usize).and_then(Option::as_ref);
        visibility.set_if_neq(if frame.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((image, offset)) = frame
            && sprite.image != *image
        {
            sprite.image = image.clone();
            transform.translation = world(shown.at + *offset * shown.scale);
        }
    }
}
