//! `.fnt` (`BitmapFont`, 0x405620, 0x405ad0):
//! ```text
//! "FNT\x1a" u32 size, u16 flags, u16 n, n x rgb
//! 256 x u8 glyph + 1 of a character (0 = none), u16 height, u16 n, align 4
//! n x { u16 ?, y, w, h, u32 offset }, then the pixels
//! ```

use std::io;

use crate::anim::Cel;
use crate::bytes::Reader;
use crate::pixels::{Palette, Pixels};

#[derive(Clone)]
pub struct Font {
    pub palette: Palette,
    pub height: usize,
    chars: [u8; 256],
    glyphs: Vec<Cel>,
}

impl Font {
    pub fn parse(file: &[u8]) -> io::Result<Self> {
        let mut r = Reader::with_header(file, b"FNT\x1a")?;
        r.u16()?;
        let palette = r.palette()?;
        let chars = r.take(256)?.try_into().unwrap();
        let (height, count) = (r.u16()? as usize, r.u16()?);
        r.align4();
        let table = (0..count)
            .map(|_| {
                r.u16()?;
                let (y, w, h) = (r.u16()? as i32, r.u16()? as i32, r.u16()? as i32);
                Ok((r.u32()? as usize, [0, y, w, y + h]))
            })
            .collect::<io::Result<Vec<_>>>()?;
        let glyphs = table
            .into_iter()
            .map(|(offset, bounds)| Cel::cut(r.rest(), offset, bounds))
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Self { palette, height, chars, glyphs })
    }

    pub fn glyph(&self, char: u8) -> Option<&Cel> {
        self.glyphs.get((self.chars[char as usize] as usize).checked_sub(1)?)
    }

    fn advance(&self, char: u8) -> usize {
        self.glyph(char).map_or(self.height / 5, |g| g.pixels.width) + 1
    }

    /// In the game's encoding (CP1252, of which the fonts have Latin-1's letters); `?` for what they don't have.
    pub fn encode(&self, text: &str) -> Vec<u8> {
        let byte = |c: char| match c {
            ' ' => Some(b' '),
            'Ÿ' => Some(0x9f),
            _ => u8::try_from(c).ok().filter(|&b| self.glyph(b).is_some()),
        };
        text.chars().map(|c| byte(c).unwrap_or(b'?')).collect()
    }

    /// `text` in the game's encoding, on one line.
    pub fn draw(&self, text: &[u8]) -> Pixels {
        let mut out = Pixels::new(text.iter().map(|&c| self.advance(c)).sum(), self.height);
        let mut x = 0;
        for &c in text {
            if let Some(Cel { y, pixels, .. }) = self.glyph(c) {
                for row in 0..pixels.height.min(self.height.saturating_sub(*y as usize)) {
                    let at = (*y as usize + row) * out.width + x;
                    out.data[at..at + pixels.width].copy_from_slice(&pixels.data[row * pixels.width..][..pixels.width]);
                }
            }
            x += self.advance(c);
        }
        out
    }
}
