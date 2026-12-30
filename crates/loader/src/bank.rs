//! `.bnk` sprite banks (`BitmapSpriteBank`, 0x405130, 0x405270):
//! ```text
//! "BNK\x1a" u32 size, u16 n, n x rgb, align 4
//! u32 n, n x { u16 flags, w, h, first frame, frames, speed }
//! u32 n, n x { u16 chunk, offset, x0, y0, x1, y1 }
//! u32 n, n x { u32 offset, unpacked size, 0 }, then the packed chunks
//! ```

use std::io;

use crate::anim::{Anim, Cel};
use crate::bytes::{Reader, bad};
use crate::lz;
use crate::pixels::Palette;

struct Frame {
    chunk: u16,
    offset: u16,
    bounds: [i32; 4],
}

pub struct Bank {
    pub palette: Palette,
    pub anims: Vec<Anim>,
    frames: Vec<Frame>,
    chunks: Vec<Vec<u8>>,
}

impl Bank {
    pub fn parse(file: &[u8]) -> io::Result<Self> {
        let mut r = Reader::with_header(file, b"BNK\x1a")?;
        let palette = r.palette()?;
        r.align4();
        let anims = (0..r.u32()?)
            .map(|_| {
                let [flags, width, height, first, count, speed] = words(&mut r)?;
                Ok(Anim { flags, width, height, first, count, speed: (speed as u32) << 8 })
            })
            .collect::<io::Result<Vec<_>>>()?;
        let frames = (0..r.u32()?)
            .map(|_| {
                let [chunk, offset, bounds @ ..] = words(&mut r)?;
                Ok(Frame { chunk, offset, bounds: bounds.map(i32::from) })
            })
            .collect::<io::Result<Vec<_>>>()?;
        // (A count with bit 15 is one tall frame that scrolls; the game has none.)
        if anims.iter().any(|a| a.count & 0x8000 != 0 || a.first as usize + a.count as usize > frames.len()) {
            return Err(bad("a sprite has frames the bank lacks"));
        }
        let table = (0..r.u32()?)
            .map(|_| {
                let entry = (r.u32()? as usize, r.u32()? as usize);
                r.u32()?;
                Ok(entry)
            })
            .collect::<io::Result<Vec<_>>>()?;
        let packed = r.rest();
        let chunks = table
            .into_iter()
            .map(|(at, len)| lz::unpack(packed.get(at..).ok_or_else(|| bad("a chunk is past the end"))?, len))
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Self { palette, anims, frames, chunks })
    }

    /// The frames of `anims[anim]`.
    pub fn cels(&self, anim: usize) -> io::Result<Vec<Cel>> {
        let anim = &self.anims[anim];
        self.frames[anim.first as usize..][..anim.count as usize]
            .iter()
            .map(|f| {
                let chunk = self.chunks.get(f.chunk as usize).ok_or_else(|| bad("a frame has no chunk"))?;
                Cel::cut(chunk, f.offset as usize, f.bounds)
            })
            .collect()
    }
}

fn words(r: &mut Reader) -> io::Result<[u16; 6]> {
    let mut out = [0; 6];
    for word in &mut out {
        *word = r.u16()?;
    }
    Ok(out)
}
