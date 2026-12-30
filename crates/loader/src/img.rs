//! `.img` (0x4034e0):
//! ```text
//! "IMG\x1a" u32 size, u16 flags | bpp, [PALETTE: u16 n, n x rgb], u16 w, u16 h, align 4, pixels
//! ```
//! Packed rows are padded to 4 bytes, raw ones are not.

use std::io;

use crate::bytes::{Reader, bad};
use crate::lz;
use crate::pixels::{Palette, Pixels};

const PALETTE: u16 = 0x8000;
const PACKED: u16 = 0x4000;

pub struct Img {
    pub palette: Palette,
    pub pixels: Pixels,
}

pub fn parse(file: &[u8]) -> io::Result<Img> {
    let mut r = Reader::with_header(file, b"IMG\x1a")?;
    let flags = r.u16()?;
    // The engine also reads 1 bpp; the game has none.
    if flags & 0xff != 8 {
        return Err(bad(format!("{} bits per pixel", flags & 0xff)));
    }
    let palette = if flags & PALETTE != 0 { r.palette()? } else { Palette::default() };
    let (width, height) = (r.u16()? as usize, r.u16()? as usize);
    r.align4();
    let data = if flags & PACKED != 0 {
        let pitch = width.next_multiple_of(4);
        let mut data = lz::unpack(r.rest(), pitch * height)?;
        if pitch != width {
            for y in 0..height {
                data.copy_within(y * pitch..y * pitch + width, y * width);
            }
            data.truncate(width * height);
        }
        data
    } else {
        r.take(width * height)?.to_vec()
    };
    Ok(Img { palette, pixels: Pixels { width, height, data } })
}
