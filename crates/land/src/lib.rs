//! The destructible landscape (`PC_Landscape`, 0x492a70). Addresses are `w2.exe` functions (see `scripts/re`).
//!
//! Deviations: the picture is RGBA, not indices into the engine's merged palette; `Landgen.exe` may also stamp
//! platforms on a map with too few places for its 18 objects (0x4865f0), which is left out.

pub mod circle;
pub mod mask;

use circle::Crater;
use loader::img::Img;
use mask::Mask;

/// Width of an indestructible border.
const BORDER: i32 = 8;
/// A flame's holes: side and the pixel that is at the flame, both axes. 0x4916f0.
const BURNS: [(i32, i32); 4] = [(6, 3), (5, 2), (4, 2), (3, 1)];
/// The rim's width, of `carve`, too. 0x491460.
const BURN_RIM: i32 = 5;
/// Its stripes, 0x47f270.
const STRIPES: [[u8; 4]; 2] = [[255, 128, 128, 255], [255, 255, 128, 255]];
const SKY: [u8; 4] = [0; 4];

/// `x1` and `y1` are exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn intersect(self, other: Rect) -> Option<Rect> {
        let r = Rect {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        };
        (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
    }
}

/// Which borders are indestructible. The engine has all, or only the top one in a cavern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Borders {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

pub struct Land {
    picture: Vec<[u8; 4]>,
    solid: Mask,
    /// Where dug-out ground shows soil instead of sky.
    soil_mask: Mask,
    /// 256x256, tiled.
    soil: Vec<[u8; 4]>,
    rim: [u8; 4],
    /// Craters don't change the picture or `solid` outside.
    clip: Rect,
    pub indestructible: bool,
}

impl Land {
    /// From a map image; index 0 is air (0x4859e0, as `Landgen.exe /custom`). `soil` must be 256x256.
    pub fn new(image: &Img, soil: &Img, rim: [u8; 4]) -> Self {
        let (width, height) = (image.pixels.width, image.pixels.height);
        assert_eq!((soil.pixels.width, soil.pixels.height), (256, 256));
        let mut solid = Mask::new(width, height);
        for (i, _) in image.pixels.data.iter().enumerate().filter(|&(_, &index)| index != 0) {
            solid.set((i % width) as i32, (i / width) as i32, true);
        }
        let colors = |img: &Img| img.pixels.data.iter().map(|&i| img.palette.rgba(i)).collect();
        Self {
            picture: colors(image),
            soil_mask: solid.clone(),
            solid,
            soil: colors(soil),
            rim,
            clip: Rect { x0: 0, y0: 0, x1: width as i32, y1: height as i32 },
            indestructible: false,
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect { x0: 0, y0: 0, x1: self.solid.width(), y1: self.solid.height() }
    }

    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.solid.width() as usize + x as usize
    }

    /// RGBA, transparent where it is sky. (`x`, `y`) must be on the map.
    pub fn color(&self, x: i32, y: i32) -> [u8; 4] {
        self.picture[self.index(x, y)]
    }

    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.solid.get(x, y)
    }

    /// vf6, 0x492800.
    pub fn add_borders(&mut self, borders: Borders) {
        let all = self.bounds();
        let Rect { x1, y1, .. } = all;
        for (on, strip) in [
            (borders.left, Rect { x1: BORDER, ..all }),
            (borders.right, Rect { x0: x1 - BORDER, ..all }),
            (borders.top, Rect { y1: BORDER, ..all }),
            (borders.bottom, Rect { y0: y1 - BORDER, ..all }),
        ] {
            let Some(strip) = strip.intersect(all).filter(|_| on) else { continue };
            for y in strip.y0..strip.y1 {
                for x in strip.x0..strip.x1 {
                    let i = self.index(x, y);
                    self.solid.set(x, y, true);
                    self.picture[i] = STRIPES[(x - y + 4 >> 3 & 1) as usize];
                }
            }
        }
        if borders.left {
            self.clip.x0 = BORDER;
        }
        if borders.right {
            self.clip.x1 = x1 - BORDER;
        }
        if borders.top {
            self.clip.y0 = BORDER;
        }
        if borders.bottom {
            self.clip.y1 = y1 - BORDER;
        }
    }

    /// Blows a crater; `size` 0..=100. Returns the area that may have changed. vf2, 0x492ff0.
    pub fn explode(&mut self, size: i32, x: i32, y: i32) -> Option<Rect> {
        if self.indestructible {
            return None;
        }
        let size = size.clamp(0, 100);
        if size > 74 {
            // 0x491de0. The soil mask is not clipped.
            for (x, y) in Crater::new(size * 15 / 130).hole.pixels(x, y, self.bounds()) {
                self.soil_mask.set(x, y, false);
                self.paint(x, y, SKY);
            }
        }
        // 0x491ba0.
        let Crater { hole, rim } = Crater::new(size * 15 / 100);
        for (x, y) in hole.pixels(x, y, self.clip) {
            self.dig(x, y);
        }
        for (px, py) in rim.pixels(x, y, self.clip) {
            if !hole.contains(px - x, py - y) && self.solid.get(px, py) {
                self.paint(px, py, self.rim);
            }
        }
        let r = rim.0;
        Rect { x0: x - r, y0: y - r, x1: x + r + 1, y1: y + r + 1 }.intersect(self.clip)
    }

    /// A flame's hole, `n` of `BURNS`. vf3, 0x493170, shapes 0xc..=0xf.
    pub fn burn(&mut self, n: usize, x: i32, y: i32) -> Option<Rect> {
        if self.indestructible {
            return None;
        }
        let (side, origin) = BURNS[n];
        let (x0, y0) = (x - origin, y - origin);
        // A square without its corner pixels, `by` px larger each way.
        let pixels = |by: i32, clip: Rect| {
            let all = Rect { x0: x0 - by, y0: y0 - by, x1: x0 + side + by, y1: y0 + side + by };
            let corner = move |x, y| (x == all.x0 || x == all.x1 - 1) && (y == all.y0 || y == all.y1 - 1);
            let part = all.intersect(clip)?;
            Some((part, (part.y0..part.y1).flat_map(move |y| (part.x0..part.x1).map(move |x| (x, y))).filter(move |&(x, y)| !corner(x, y))))
        };
        for (x, y) in pixels(0, self.clip).into_iter().flat_map(|p| p.1) {
            self.dig(x, y);
        }
        let (part, rim) = pixels(BURN_RIM, self.clip)?;
        for (x, y) in rim {
            if self.solid.get(x, y) {
                self.paint(x, y, self.rim);
            }
        }
        Some(part)
    }

    /// A hole shaped as `shape`, its pixel `origin` at (`x`, `y`). vf3, 0x493170; the rim: 0x491460.
    pub fn carve(&mut self, shape: &Mask, origin: [i32; 2], x: i32, y: i32) -> Option<Rect> {
        if self.indestructible {
            return None;
        }
        let (x0, y0) = (x - origin[0], y - origin[1]);
        let all = Rect { x0: x0 - BURN_RIM, y0: y0 - BURN_RIM, x1: x0 + shape.width() + BURN_RIM, y1: y0 + shape.height() + BURN_RIM };
        let part = all.intersect(self.clip)?;
        let pixels = || (part.y0..part.y1).flat_map(move |y| (part.x0..part.x1).map(move |x| (x, y)));
        for (x, y) in pixels().filter(|&(x, y)| shape.get(x - x0, y - y0)) {
            self.dig(x, y);
        }
        let near = |x: i32, y: i32| (-BURN_RIM..=BURN_RIM).any(|dy| (-BURN_RIM..=BURN_RIM).any(|dx| shape.get(x - x0 + dx, y - y0 + dy)));
        for (x, y) in pixels() {
            if self.solid.get(x, y) && near(x, y) {
                self.paint(x, y, self.rim);
            }
        }
        Some(part)
    }

    /// Takes a pixel out; even where it is dug out already. Of 0x491ba0.
    fn dig(&mut self, x: i32, y: i32) {
        if self.soil_mask.get(x, y) {
            self.paint(x, y, self.soil[((y & 255) << 8 | x & 255) as usize]);
        } else {
            self.paint(x, y, SKY);
        }
        self.solid.set(x, y, false);
    }

    /// The water takes these rows, borders too. Returns what changed. vf8, 0x493270.
    pub fn flood(&mut self, rows: std::ops::Range<i32>) -> Option<Rect> {
        let r = Rect { y0: rows.start, y1: rows.end, ..self.bounds() }.intersect(self.bounds())?;
        let (from, to) = (self.index(0, r.y0), self.index(0, r.y1));
        self.picture[from..to].fill(SKY);
        self.solid.clear_rows(r.y0..r.y1);
        self.soil_mask.clear_rows(r.y0..r.y1);
        Some(r)
    }

    fn paint(&mut self, x: i32, y: i32, color: [u8; 4]) {
        let Rect { x0, y0, x1, y1 } = self.clip;
        if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
            let i = self.index(x, y);
            self.picture[i] = color;
        }
    }

    /// Steps from pixel (`x`, `y`) by the 16.16 `step`, at most `steps` times; the step that is on solid. vf9, 0x492270.
    pub fn ray(&self, x: i32, y: i32, step: [i32; 2], steps: i32) -> Option<i32> {
        let (mut x, mut y) = (x << 16, y << 16);
        for i in 0..=steps {
            if self.solid.get(x >> 16, y >> 16) {
                return Some(i);
            }
            x = x.wrapping_add(step[0]);
            y = y.wrapping_add(step[1]);
        }
        None
    }

    /// Whether `shape` touches solid when its pixel `origin` is at the 16.16 position `at`. 0x493940.
    pub fn touches(&self, shape: &Mask, origin: [i32; 2], at: [i32; 2]) -> bool {
        self.solid.overlaps(shape, (at[0] >> 16) - origin[0], (at[1] >> 16) - origin[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loader::pixels::{Palette, Pixels};

    const RIM: [u8; 4] = [0, 0, 9, 255];
    const GROUND: [u8; 4] = [0, 9, 0, 255];

    /// 300x300, ground from row `top` down; soil that tells its position.
    fn land(top: usize) -> Land {
        let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(300, 300) };
        image.pixels.data[300 * top..].fill(1);
        let mut soil = Img { palette: Palette((1..=255).map(|i| [i, 0, 0]).collect()), pixels: Pixels::new(256, 256) };
        for (i, pixel) in soil.pixels.data.iter_mut().enumerate() {
            *pixel = soil_at((i % 256) as i32, (i / 256) as i32)[0];
        }
        Land::new(&image, &soil, RIM)
    }

    fn soil_at(x: i32, y: i32) -> [u8; 4] {
        [(((x & 255) + 7 * (y & 255)) % 255 + 1) as u8, 0, 0, 255]
    }

    #[test]
    fn small_crater() {
        let mut land = land(0);
        assert_eq!(land.explode(0, 270, 150), Some(Rect { x0: 259, y0: 139, x1: 282, y1: 162 }));
        // Hole -6..6, rim -11..11.
        for (dx, solid, color) in [
            (-12, true, GROUND),
            (-11, true, RIM),
            (-7, true, RIM),
            (-6, false, soil_at(264, 150)),
            (5, false, soil_at(275, 150)),
            (6, true, RIM),
            (10, true, RIM),
            (11, true, GROUND),
        ] {
            assert_eq!((land.solid(270 + dx, 150), land.color(270 + dx, 150)), (solid, color), "{dx}");
        }
    }

    #[test]
    fn a_flame_burns_a_hole() {
        let mut land = land(0);
        assert_eq!(land.burn(0, 270, 150), Some(Rect { x0: 262, y0: 142, x1: 278, y1: 158 }));
        for (dx, solid, color) in [
            (-9, true, GROUND),
            (-8, true, RIM),
            (-4, true, RIM),
            (-3, false, soil_at(267, 150)),
            (2, false, soil_at(272, 150)),
            (3, true, RIM),
            (7, true, RIM),
            (8, true, GROUND),
        ] {
            assert_eq!((land.solid(270 + dx, 150), land.color(270 + dx, 150)), (solid, color), "{dx}");
        }
        assert!(land.solid(267, 147) && !land.solid(268, 147));
        land.burn(3, 100, 100);
        let holes = (98..103).flat_map(|y| (98..103).map(move |x| (x, y))).filter(|&(x, y)| !land.solid(x, y));
        assert_eq!(holes.collect::<Vec<_>>(), [(100, 99), (99, 100), (100, 100), (101, 100), (100, 101)]);
    }

    /// The rim is the shape grown by a square, also round a corner.
    #[test]
    fn a_shape_is_carved() {
        let mut land = land(0);
        let mut shape = Mask::new(4, 3);
        [(1, 0), (0, 1), (1, 1), (2, 1)].iter().for_each(|&(x, y)| shape.set(x, y, true));
        assert_eq!(land.carve(&shape, [1, 1], 100, 100), Some(Rect { x0: 94, y0: 94, x1: 108, y1: 107 }));
        let holes = (90..110).flat_map(|y| (90..110).map(move |x| (x, y))).filter(|&(x, y)| !land.solid(x, y));
        assert_eq!(holes.collect::<Vec<_>>(), [(100, 99), (99, 100), (100, 100), (101, 100)]);
        assert_eq!(land.color(99, 100), soil_at(99, 100));
        for (x, y, color) in [(94, 95, RIM), (94, 94, GROUND), (95, 94, RIM), (105, 94, RIM), (106, 94, GROUND), (106, 95, RIM), (107, 100, GROUND), (100, 106, GROUND)] {
            assert_eq!((land.solid(x, y), land.color(x, y)), (true, color), "{x} {y}");
        }
        land.indestructible = true;
        assert_eq!(land.carve(&shape, [1, 1], 200, 100), None);
    }

    #[test]
    fn sky_stays_sky() {
        let mut land = land(150);
        land.explode(0, 150, 150);
        assert_eq!([148, 149, 150].map(|y| land.color(150, y)), [SKY, SKY, soil_at(150, 150)]);
        // Not solid, so no rim.
        assert_eq!([141, 158].map(|y| land.color(150, y)), [SKY, RIM]);
    }

    #[test]
    fn big_craters_have_sky_inside() {
        let mut land_74 = land(0);
        land_74.explode(74, 150, 150);
        assert_eq!(land_74.color(150, 150), soil_at(150, 150));
        let mut land = land(0);
        land.explode(1000, 150, 150);
        // i = 15: hole 100, rim 105; the inner one i = 11: hole 74.
        assert_eq!([0, 73, 74, 99, 100, 104, 105].map(|dx| land.color(150 + dx, 150)), [
            SKY,
            SKY,
            soil_at(224, 150),
            soil_at(249, 150),
            RIM,
            RIM,
            GROUND
        ]);
        // A second one: soil again where the mask still has it.
        land.explode(0, 224, 150);
        assert_eq!([223, 224].map(|x| land.color(x, 150)), [SKY, soil_at(224, 150)]);
    }

    #[test]
    fn borders_hold() {
        let mut land = land(300);
        land.add_borders(Borders { left: true, bottom: true, ..Default::default() });
        assert!(land.solid(7, 0) && !land.solid(8, 0) && land.solid(100, 292) && !land.solid(100, 291));
        assert!(!land.solid(299, 0));
        assert_eq!([0, 3, 4, 7].map(|x| land.color(x, 0)), [STRIPES[0], STRIPES[0], STRIPES[1], STRIPES[1]]);
        assert_eq!(land.explode(100, 0, 299), Some(Rect { x0: 8, y0: 194, x1: 106, y1: 292 }));
        assert!((0..300).all(|y| (0..8).all(|x| land.solid(x, y) && STRIPES.contains(&land.color(x, y)))));
        assert!((0..300).all(|x| land.solid(x, 292)));
    }

    #[test]
    fn water_takes_rows() {
        let mut land = land(200);
        land.add_borders(Borders { left: true, ..Default::default() });
        assert_eq!(land.flood(298..310), Some(Rect { x0: 0, y0: 298, x1: 300, y1: 300 }));
        assert_eq!([297, 298, 299].map(|y| (land.solid(0, y), land.solid(150, y))), [(true, true), (false, false), (false, false)]);
        assert_eq!((land.color(150, 297), land.color(150, 298)), (GROUND, SKY));
        assert_eq!(land.flood(300..310), None);
    }

    #[test]
    fn edges_and_indestructible() {
        let mut land = land(0);
        assert_eq!(land.explode(0, -12, 5), None);
        assert_eq!(land.explode(0, 0, 0), Some(Rect { x0: 0, y0: 0, x1: 12, y1: 12 }));
        assert!(!land.solid(0, 0));
        land.indestructible = true;
        assert_eq!(land.explode(50, 150, 150), None);
        assert!(land.solid(150, 150));
    }

    #[test]
    fn rays() {
        let land = land(100);
        assert_eq!(land.ray(150, 0, [0, 0x10000], 100), Some(100));
        assert_eq!(land.ray(150, 0, [0, 0x10000], 99), None);
        assert_eq!(land.ray(150, 90, [0x10000, 0x8000], 100), Some(20));
        // From off the map.
        assert_eq!(land.ray(-5, 200, [0x10000, 0], 100), Some(5));
        assert_eq!(land.ray(150, 100, [0, 0], 0), Some(0));
    }

    #[test]
    fn shapes_touch_in_fixed_point() {
        let land = land(100);
        let mut shape = Mask::new(5, 9);
        shape.set(2, 8, true);
        // Its lowest pixel is 4 below the origin.
        let touches = |y| land.touches(&shape, [2, 4], [150 << 16, y]);
        assert!(!touches(95 << 16) && !touches((96 << 16) - 1) && touches(96 << 16));
        assert!(!land.touches(&shape, [2, 4], [-1, 200 << 16]));
        assert!(land.touches(&shape, [2, 4], [0, 200 << 16]));
    }
}
