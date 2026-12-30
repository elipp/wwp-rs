//! Whole-pixel zoom: a game pixel is a whole number of physical ones, else nearest sampling draws them unevenly.

use bevy::prelude::*;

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
