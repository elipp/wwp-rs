//! `.spr`, a single sprite (`BitmapSprite`, 0x4062c0, 0x4064d0):
//! ```text
//! "SPR\x1a" u32 size, u16 flags, u16 n, n x rgb
//! [PACKED: u16 n, align 4, n x { u32 offset, 0, unpacked size }]
//! u32 speed, u16 flags, w, h, frames, align 4
//! frames x { u32 offset (PACKED: | chunk << 24), i16 x0, y0, x1, y1 }, then the pixels
//! ```

use std::io;

use crate::anim::{Anim, Cel};
use crate::bytes::{Reader, bad};
use crate::lz;
use crate::pixels::Palette;

const PACKED: u16 = 0x4000;

pub struct Sprite {
    pub palette: Palette,
    pub anim: Anim,
    pub cels: Vec<Cel>,
}

pub fn parse(file: &[u8]) -> io::Result<Sprite> {
    let mut r = Reader::with_header(file, b"SPR\x1a")?;
    let packed = r.u16()? & PACKED != 0;
    let palette = r.palette()?;
    let mut table = Vec::new();
    if packed {
        let count = r.u16()?;
        r.align4();
        for _ in 0..count {
            let at = r.u32()? as usize;
            r.u32()?;
            table.push((at, r.u32()? as usize));
        }
    }
    let speed = r.u32()?;
    let (flags, width, height, count) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
    // One tall frame that scrolls; the game has none.
    if count & 0x8000 != 0 {
        return Err(bad("a scrolling sprite"));
    }
    r.align4();
    let frames = (0..count)
        .map(|_| {
            let offset = r.u32()? as usize;
            Ok((offset, [r.i16()?, r.i16()?, r.i16()?, r.i16()?].map(i32::from)))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let data = r.rest();
    let chunks = table
        .into_iter()
        .map(|(at, len)| lz::unpack(data.get(at..).ok_or_else(|| bad("a chunk is past the end"))?, len))
        .collect::<io::Result<Vec<_>>>()?;
    let cels = frames
        .into_iter()
        .map(|(offset, bounds)| {
            if packed {
                let chunk = chunks.get(offset >> 24).ok_or_else(|| bad("a frame has no chunk"))?;
                Cel::cut(chunk, offset & 0xff_ffff, bounds)
            } else {
                Cel::cut(data, offset, bounds)
            }
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Sprite { palette, anim: Anim { flags, width, height, first: 0, count, speed }, cels })
}
