use std::ops::Range;

/// 1 bpp, bit 0 of a word is its leftmost pixel. Outside is 0, writes there are ignored (0x404110, 0x404160).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    width: i32,
    height: i32,
    /// Words in a row.
    stride: usize,
    /// Bits past `width` are 0.
    words: Vec<u64>,
}

impl Mask {
    pub fn new(width: usize, height: usize) -> Self {
        let stride = width.div_ceil(64);
        Self { width: width as i32, height: height as i32, stride, words: vec![0; stride * height] }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    fn at(&self, x: i32, y: i32) -> Option<(usize, u64)> {
        ((0..self.width).contains(&x) && (0..self.height).contains(&y))
            .then(|| (y as usize * self.stride + x as usize / 64, 1 << (x % 64)))
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        self.at(x, y).is_some_and(|(word, bit)| self.words[word] & bit != 0)
    }

    pub fn set(&mut self, x: i32, y: i32, on: bool) {
        if let Some((word, bit)) = self.at(x, y) {
            if on {
                self.words[word] |= bit;
            } else {
                self.words[word] &= !bit;
            }
        }
    }

    pub fn clear_rows(&mut self, rows: Range<i32>) {
        let (from, to) = (rows.start.clamp(0, self.height), rows.end.clamp(0, self.height));
        if from < to {
            self.words[from as usize * self.stride..to as usize * self.stride].fill(0);
        }
    }

    /// 64 pixels of a valid row, from any `x`.
    fn bits(&self, x: i32, y: i32) -> u64 {
        let word = |i: i32| match usize::try_from(i) {
            Ok(i) if i < self.stride => self.words[y as usize * self.stride + i],
            _ => 0,
        };
        let (i, shift) = (x.div_euclid(64), x.rem_euclid(64));
        if shift == 0 { word(i) } else { word(i) >> shift | word(i + 1) << (64 - shift) }
    }

    /// Whether a pixel is set in both, with `other`'s top left at (`x`, `y`) of `self`. Same answer as 0x4936a0.
    pub fn overlaps(&self, other: &Mask, x: i32, y: i32) -> bool {
        let (x0, x1) = (x.max(0), x.saturating_add(other.width).min(self.width));
        let (y0, y1) = (y.max(0), y.saturating_add(other.height).min(self.height));
        x0 < x1
            && (y0..y1).any(|row| {
                (x0 / 64..=(x1 - 1) / 64)
                    .any(|i| self.words[row as usize * self.stride + i as usize] & other.bits(i * 64 - x, row - y) != 0)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(width: usize, height: usize, one_in: u32, mut seed: u32) -> Mask {
        let mut mask = Mask::new(width, height);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                seed = seed.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
                mask.set(x, y, (seed >> 16) % one_in == 0);
            }
        }
        mask
    }

    #[test]
    fn outside_is_empty() {
        let mut mask = Mask::new(70, 3);
        for (x, y) in [(-1, 0), (70, 0), (0, -1), (0, 3)] {
            mask.set(x, y, true);
            assert!(!mask.get(x, y));
        }
        assert_eq!(mask, Mask::new(70, 3));
        mask.set(69, 2, true);
        assert!(mask.get(69, 2) && !mask.get(68, 2) && !mask.get(69, 1));
    }

    #[test]
    fn rows_are_cleared() {
        let mut mask = noise(70, 6, 1, 0);
        mask.clear_rows(4..100);
        mask.clear_rows(-5..1);
        assert_eq!([0, 1, 2, 3, 4, 5].map(|y| mask.get(69, y)), [false, true, true, true, false, false]);
    }

    #[test]
    fn overlap_is_the_per_pixel_one() {
        let (a, b) = (noise(130, 5, 12, 1), noise(70, 4, 12, 2));
        let mut hits = [0; 2];
        for y in -5..=6 {
            for x in -72..=132 {
                let naive = (0..4).any(|by| (0..70).any(|bx| b.get(bx, by) && a.get(bx + x, by + y)));
                assert_eq!(a.overlaps(&b, x, y), naive, "{x} {y}");
                assert_eq!(b.overlaps(&a, -x, -y), naive, "{x} {y}");
                hits[naive as usize] += 1;
            }
        }
        // Both answers occur.
        assert!(hits.iter().all(|&n| n > 100), "{hits:?}");
    }
}
