//! Whole-pixel zoom: a game pixel is a whole number of physical ones, else nearest sampling draws them unevenly.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use loader::pixels::{Palette, Pixels};

/// Aims the 2D camera at `center` (world), `zoom` physical pixels to a game pixel.
pub fn aim(window: &Window, zoom: f32, center: Vec2, projection: &mut Projection, transform: &mut Transform) {
    if let Projection::Orthographic(ortho) = projection {
        // `ScalingMode::WindowSize`: a world unit is a logical pixel at scale 1.
        ortho.scale = window.scale_factor() / zoom;
    }
    // An odd size has its center in the middle of a physical pixel.
    let size = window.physical_size();
    let odd = Vec2::new((size.x % 2) as f32, (size.y % 2) as f32) * 0.5;
    transform.translation = (((center * zoom).round() + odd) / zoom).extend(transform.translation.z);
}

/// The cursor from the window's center in physical pixels, y up.
pub fn cursor(window: &Window) -> Option<Vec2> {
    let at = window.physical_cursor_position()? - window.physical_size().as_vec2() / 2.0;
    Some(Vec2::new(at.x, -at.y))
}

pub fn rgba(width: usize, height: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// `None` if it has no pixels, which a texture can't be.
pub fn image(pixels: &Pixels, palette: &Palette) -> Option<Image> {
    (!pixels.data.is_empty()).then(|| rgba(pixels.width, pixels.height, pixels.rgba(palette)))
}
