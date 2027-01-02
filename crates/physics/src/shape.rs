//! Collision masks, cut from `masks.img` (0x4933c0; the list is in 0x47e460).

use land::mask::Mask;
use loader::img::Img;

pub const MISSILE: usize = 2;
pub const WORM: usize = 3;
pub const CRATE: usize = 5;
pub const DRUM: usize = 9;
/// Holes, no bodies: an uppercut's (land shape 3), a drill's (2), a blowtorch's (6..=11): up, level, down to the left, then to the right.
/// 0x4916f0.
pub const PUNCHED: usize = 10;
pub const DRILLED: usize = 11;
pub const TORCHED: usize = 12;

/// Ids 2..=14: x0, y0, x1, y1 (exclusive) and the pixel that is at the body's position.
const CUTS: [[i32; 6]; 13] = [
    [0x2d, 0x07, 0x34, 0x0c, 0x30, 0x09],
    [0x0d, 0x0a, 0x16, 0x1a, 0x11, 0x13],
    [0x2e, 0x24, 0x41, 0x37, 0x37, 0x2d],
    [0x00, 0x20, 0x18, 0x3d, 0x0c, 0x33],
    [0x00, 0x00, 0x01, 0x01, 0x00, 0x00],
    [0x2d, 0x07, 0x2e, 0x08, 0x2d, 0x07],
    [0x173, 0x09, 0x1d8, 0x1b, 0x1a2, 0x03],
    [0x1e5, 0x07, 0x1f9, 0x26, 0x1ef, 0x16],
    [0xc8, 0x03, 0xdb, 0x1a, 0xd1, 0x11],
    [0x68, 0x08, 0x7b, 0x22, 0x71, 0x13],
    [0x140, 0x00, 0x160, 0x20, 0x151, 0x13],
    [0x100, 0x00, 0x120, 0x20, 0x111, 0x13],
    [0x120, 0x00, 0x140, 0x20, 0x131, 0x13],
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub mask: Mask,
    pub origin: [i32; 2],
}

impl Shape {
    pub fn full(width: usize, height: usize, origin: [i32; 2]) -> Self {
        let mut mask = Mask::new(width, height);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                mask.set(x, y, true);
            }
        }
        Self { mask, origin }
    }

    /// By id; there is nothing at 0 and 1.
    pub fn cut(masks: &Img) -> Vec<Shape> {
        let none = Shape { mask: Mask::new(0, 0), origin: [0, 0] };
        let pixels = &masks.pixels;
        let cuts = CUTS.iter().map(|&[x0, y0, x1, y1, x, y]| {
            let mut mask = Mask::new((x1 - x0) as usize, (y1 - y0) as usize);
            for py in y0..y1 {
                for px in x0..x1 {
                    mask.set(px - x0, py - y0, pixels.data[py as usize * pixels.width + px as usize] != 0);
                }
            }
            Shape { mask, origin: [x - x0, y - y0] }
        });
        let mut shapes: Vec<Shape> = [none.clone(), none].into_iter().chain(cuts).collect();
        let right: Vec<Shape> = shapes[TORCHED..].iter().map(Shape::mirrored).collect();
        shapes.extend(right);
        shapes
    }

    /// Around its origin; what then is left of x 0 is cut off.
    fn mirrored(&self) -> Shape {
        let mut mask = Mask::new(self.mask.width() as usize, self.mask.height() as usize);
        for y in 0..mask.height() {
            for x in 0..mask.width() {
                mask.set(x, y, self.mask.get(2 * self.origin[0] - x, y));
            }
        }
        Shape { mask, origin: self.origin }
    }

    /// Whether they overlap with the bodies at these 16.16 positions. 0x493940.
    pub fn touches(&self, at: [i32; 2], other: &Shape, other_at: [i32; 2]) -> bool {
        let [x, y] = [0, 1].map(|k| ((other_at[k] >> 16) - other.origin[k]) - ((at[k] >> 16) - self.origin[k]));
        self.mask.overlaps(&other.mask, x, y)
    }
}
