//! What the elements fixed to the window are made of: fonts, boxed text, quads with a shader, and their places.
//! An element is an entity with a `Place` and a `Text` or a `Quad`, never despawned; its system sets these, then `text` and
//! `place` bring them to the screen. Worms' labels use `Labels`, too.

use std::collections::HashMap;
use std::io;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::shader::load_shader_library;
use bevy::sprite::Anchor;
use bevy::sprite_render::Material2d;
use loader::archive::Archive;
use loader::font::Font;

use crate::land_view::Controls;
use crate::setup::{self, MAX_TEAMS};
use crate::view;

/// The engine's colors 9 and 7. 0x47f270.
pub const WHITE: [u8; 4] = [255; 4];
pub const GREY: [u8; 4] = [0x9d, 0x9d, 0x9d, 255];

/// For a shader.
pub fn linear([r, g, b, a]: [u8; 4]) -> Vec4 {
    LinearRgba::from(Color::srgba_u8(r, g, b, a)).to_vec4()
}

/// What blinks does so by it: 0, 1, 25 ticks each.
pub fn blink(ticks: i32) -> usize {
    (ticks / 25 & 1) as usize
}

/// `None`: white.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Small,
    Std(Option<setup::Color>),
    Med(Option<setup::Color>),
    Digits,
    /// Digits: white, red.
    Large(bool),
}

#[derive(Resource)]
pub struct Fonts {
    small: Font,
    /// By color, then white.
    std: Vec<Font>,
    med: Vec<Font>,
    digits: Font,
    large: [Font; 2],
}

impl Fonts {
    pub fn load(gfx: &Archive) -> io::Result<Self> {
        let font = |name: &str| Font::parse(gfx.get(name)?);
        let all = |size: &str| {
            let colors = setup::Color::ALL.iter().map(|c| c.font()).chain(["wht"]);
            colors.map(|color| font(&format!("{size}{color}1.fnt"))).collect::<io::Result<Vec<_>>>()
        };
        Ok(Self {
            small: font("smlwht2.fnt")?,
            std: all("std")?,
            med: all("med")?,
            digits: font("digiwht.fnt")?,
            large: [font("lnumwht1.fnt")?, font("lnumred1.fnt")?],
        })
    }

    pub fn get(&self, face: Face) -> &Font {
        let color = |color: Option<setup::Color>| color.map_or(MAX_TEAMS, |c| c as usize);
        match face {
            Face::Small => &self.small,
            Face::Std(c) => &self.std[color(c)],
            Face::Med(c) => &self.med[color(c)],
            Face::Digits => &self.digits,
            Face::Large(red) => &self.large[red as usize],
        }
    }

    /// Text alone into an image's RGBA, clipped.
    pub fn write(&self, to: &mut [u8], width: usize, face: Face, text: &str, [left, top]: [usize; 2]) {
        let font = self.get(face);
        let text = font.draw(&font.encode(text));
        for (y, row) in text.data.chunks_exact(text.width.max(1)).enumerate() {
            for (x, &ink) in row.iter().enumerate().filter(|&(x, &ink)| ink != 0 && left + x < width) {
                let i = ((top + y) * width + left + x) * 4;
                if let Some(pixel) = to.get_mut(i..i + 4) {
                    pixel.copy_from_slice(&font.palette.rgba(ink));
                }
            }
        }
    }

    /// A black box with a rounded border. 0x4068a0.
    fn label(&self, face: Face, text: &str, border: [u8; 4]) -> Image {
        let font = self.get(face);
        let text = font.draw(&font.encode(text));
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
}

#[derive(Resource, Default)]
pub struct Made(HashMap<(Face, String, [u8; 4]), (Handle<Image>, Vec2)>);

/// Boxed texts' images, each made once.
#[derive(SystemParam)]
pub struct Labels<'w> {
    fonts: Res<'w, Fonts>,
    images: ResMut<'w, Assets<Image>>,
    made: ResMut<'w, Made>,
}

impl Labels<'_> {
    /// And its size.
    pub fn get(&mut self, face: Face, text: &str, border: [u8; 4]) -> (Handle<Image>, Vec2) {
        let Self { fonts, images, made } = self;
        let make = || {
            let image = fonts.label(face, text, border);
            let size = image.size_f32();
            (images.add(image), size)
        };
        made.0.entry((face, text.into(), border)).or_insert_with(make).clone()
    }
}

/// The window in the HUD's pixels.
pub struct Screen {
    physical: Vec2,
    /// Physical pixels to one of the HUD's.
    zoom: f32,
    size: Vec2,
    camera: Vec2,
    world_zoom: f32,
}

impl Screen {
    /// Physical pixels to one of the HUD's.
    pub fn zoom(window: &Window) -> f32 {
        (window.physical_size().as_vec2() / Vec2::new(640.0, 480.0)).min_element().floor().max(1.0)
    }

    fn new(window: &Window, camera: &Transform, controls: &Controls) -> Self {
        let physical = window.physical_size().as_vec2();
        let zoom = Self::zoom(window);
        let size = (physical / zoom).floor();
        Self { physical, zoom, size, camera: camera.translation.truncate(), world_zoom: controls.zoom }
    }

    /// Top left at `at`, y down.
    fn place(&self, at: Vec2, z: f32) -> Transform {
        let from_center = at.floor() * self.zoom - self.physical / 2.0;
        let world = self.camera + Vec2::new(from_center.x, -from_center.y) / self.world_zoom;
        let scale = Vec2::splat(self.zoom / self.world_zoom).extend(1.0);
        Transform { translation: world.extend(z), scale, ..default() }
    }
}

/// The HUD's pixels, y down.
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform, Visibility = Visibility::Hidden)]
pub struct Place {
    pub shown: bool,
    /// 0..=1 of the window: its point that `at` is from.
    pub of: Vec2,
    /// 0..=1 of the element: its point that is there.
    pub own: Vec2,
    pub at: Vec2,
    /// A `Text`'s is set by it.
    pub size: Vec2,
    pub z: f32,
}

impl Default for Place {
    fn default() -> Self {
        Self { shown: false, of: Vec2::ZERO, own: Vec2::ZERO, at: Vec2::ZERO, size: Vec2::ZERO, z: 4.0 }
    }
}

impl Place {
    /// The element's point to the window's same one.
    pub fn at(point: Vec2, at: Vec2) -> Self {
        Self { of: point, own: point, at, ..default() }
    }
}

/// In a box.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place, Sprite, Anchor = Anchor::TOP_LEFT)]
pub struct Text {
    pub face: Face,
    pub text: String,
    pub border: [u8; 4],
}

impl Default for Text {
    fn default() -> Self {
        Self { face: Face::Std(None), text: String::new(), border: WHITE }
    }
}

/// With a shader (see `look!`), over all of its place.
#[derive(Component, Default)]
#[require(Place)]
pub struct Quad;

/// 1 x 1, for all of them.
#[derive(Resource, Clone)]
pub struct QuadMesh(Handle<Mesh>);

impl QuadMesh {
    pub fn with<M: Material2d>(&self, material: Handle<M>) -> impl Bundle {
        (Quad, Mesh2d(self.0.clone()), MeshMaterial2d(material))
    }
}

/// A `Material2d` with a field `uniform`.
pub trait Look: Material2d {
    type Uniform: PartialEq;
    fn uniform(&self) -> &Self::Uniform;
    fn uniform_mut(&mut self) -> &mut Self::Uniform;
}

/// `look!(Type, Uniform, "file.wesl")`: `Type` is drawn by this shader, blended. `Type::plugin` adds it.
macro_rules! look {
    ($look:ty, $uniform:ty, $file:literal) => {
        impl bevy::sprite_render::Material2d for $look {
            fn fragment_shader() -> bevy::shader::ShaderRef {
                concat!("embedded://client/", $file).into()
            }

            fn alpha_mode(&self) -> bevy::sprite_render::AlphaMode2d {
                bevy::sprite_render::AlphaMode2d::Blend
            }
        }

        impl $crate::ui::Look for $look {
            type Uniform = $uniform;

            fn uniform(&self) -> &$uniform {
                &self.uniform
            }

            fn uniform_mut(&mut self) -> &mut $uniform {
                &mut self.uniform
            }
        }

        impl $look {
            fn plugin(app: &mut bevy::prelude::App) {
                bevy::asset::embedded_asset!(app, $file);
                app.add_plugins(bevy::sprite_render::Material2dPlugin::<$look>::default());
            }
        }
    };
}
pub(crate) use look;

/// Uploads it only if it changed.
pub fn set<M: Look>(materials: &mut Assets<M>, material: &MeshMaterial2d<M>, uniform: M::Uniform) {
    if materials.get(&material.0).is_some_and(|m| *m.uniform() != uniform)
        && let Some(mut look) = materials.get_mut(&material.0)
    {
        *look.uniform_mut() = uniform;
    }
}

/// `text` and `place` are in `land_view`'s chain, after all elements' systems.
pub fn plugin(fonts: Fonts) -> impl Fn(&mut App) + Send + Sync + 'static {
    let fonts = std::sync::Mutex::new(Some(fonts));
    move |app| {
        load_shader_library!(app, "ui.wesl");
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Rectangle::from_size(Vec2::ONE));
        app.insert_resource(QuadMesh(mesh))
            .insert_resource(fonts.lock().unwrap().take().expect("the plugin is built once"))
            .init_resource::<Made>();
    }
}

pub fn text(mut labels: Labels, mut texts: Query<(&Text, &mut Sprite, &mut Place), Changed<Text>>) {
    for (text, mut sprite, mut place) in &mut texts {
        (sprite.image, place.size) = labels.get(text.face, &text.text, text.border);
    }
}

/// After the camera moved.
pub fn place(
    controls: Res<Controls>,
    window: Single<&Window>,
    camera: Single<&Transform, (With<Camera2d>, Without<Place>)>,
    mut places: Query<(&Place, Has<Quad>, &mut Transform, &mut Visibility)>,
) {
    let screen = Screen::new(&window, &camera, &controls);
    for (place, quad, mut transform, mut visibility) in &mut places {
        visibility.set_if_neq(if place.shown { Visibility::Inherited } else { Visibility::Hidden });
        if !place.shown {
            continue;
        }
        *transform = screen.place(screen.size * place.of + place.at - place.size * place.own, place.z);
        if quad {
            // A mesh's origin is its center.
            let to_center = Vec2::new(place.size.x, -place.size.y) / 2.0 * transform.scale.x;
            transform.translation += to_center.extend(0.0);
            transform.scale *= place.size.extend(1.0);
        }
    }
}
