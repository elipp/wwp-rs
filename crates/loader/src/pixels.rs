/// RGB colors of indices 1.. ; index 0 is transparent and not stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Palette(pub Vec<[u8; 3]>);

impl Palette {
    pub fn rgba(&self, index: u8) -> [u8; 4] {
        match (index as usize).checked_sub(1).and_then(|i| self.0.get(i)) {
            Some(&[r, g, b]) => [r, g, b, 255],
            None => [0; 4],
        }
    }
}

/// 8-bit indexed, rows tightly packed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Pixels {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, data: vec![0; width * height] }
    }

    pub fn rgba(&self, palette: &Palette) -> Vec<u8> {
        self.data.iter().flat_map(|&i| palette.rgba(i)).collect()
    }
}
