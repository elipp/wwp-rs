use crate::Rect;

/// Filled circle of `BitmapImage::vf14` (0x401ac0). Rows |dy| < radius, columns -half..half: one more to the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Circle(pub i32);

impl Circle {
    fn half(self, dy: i32) -> i32 {
        let dy = dy.abs();
        if dy >= self.0 {
            return 0;
        }
        // The engine's table root (0x483dc0) halves to the same for every radius here.
        let (d, i) = (2 * self.0 + 1, 2 * dy + 1);
        (d * d - i * i).isqrt() / 2
    }

    pub fn contains(self, dx: i32, dy: i32) -> bool {
        let half = self.half(dy);
        (-half..half).contains(&dx)
    }

    /// Its pixels around (`x`, `y`), those in `clip`.
    pub fn pixels(self, x: i32, y: i32, clip: Rect) -> impl Iterator<Item = (i32, i32)> {
        ((y - self.0).max(clip.y0)..(y + self.0).min(clip.y1)).flat_map(move |row| {
            let half = self.half(row - y);
            ((x - half).max(clip.x0)..(x + half).min(clip.x1)).map(move |column| (column, row))
        })
    }
}

/// Crater `i` of 16 (0x492120).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crater {
    pub hole: Circle,
    /// Minus `hole`.
    pub rim: Circle,
}

impl Crater {
    pub fn new(i: i32) -> Self {
        let k = i * 94 / 15;
        Self { hole: Circle(k + 6), rim: Circle(k + 11) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        // floor(sqrt((2r + 1)^2 - (2dy + 1)^2)) / 2, by hand.
        let rows = |r| (0..=r).map(|dy| Circle(r).half(dy)).collect::<Vec<_>>();
        assert_eq!(rows(6), [6, 6, 6, 5, 4, 3, 0]);
        assert_eq!(rows(11), [11, 11, 11, 10, 10, 10, 9, 8, 7, 6, 4, 0]);
        assert_eq!(Circle(6).half(-5), 3);
    }

    #[test]
    fn pixels_are_those_contained() {
        let clip = Rect { x0: 3, y0: 2, x1: 15, y1: 14 };
        let got: Vec<_> = Circle(9).pixels(10, 7, clip).collect();
        let want: Vec<_> = (2..14)
            .flat_map(|y| (3..15).map(move |x| (x, y)))
            .filter(|&(x, y)| Circle(9).contains(x - 10, y - 7))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn crater_sizes() {
        let radii = |i| (Crater::new(i).hole.0, Crater::new(i).rim.0);
        assert_eq!([0, 1, 11, 15].map(radii), [(6, 11), (12, 17), (74, 79), (100, 105)]);
    }
}
