use std::io;

use crate::bytes::bad;
use crate::pixels::Pixels;

/// A sprite's animation; its frames are drawn by phase, 0..=0xffff over the whole of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anim {
    pub flags: u16,
    pub width: u16,
    pub height: u16,
    pub first: u16,
    pub count: u16,
    /// Raw; the bank's u16 is shifted left 8 as in 0x405400. Unit not worked out.
    pub speed: u32,
}

impl Anim {
    pub const LOOP: u16 = 1;
    pub const PING_PONG: u16 = 2;

    /// Frame (relative to `first`) at `phase` (0x405270). `count` must not be 0.
    pub fn frame(&self, phase: i32) -> u16 {
        let mut phase = if self.flags & Self::LOOP != 0 { phase & 0xffff } else { phase.clamp(0, 0xffff) } as u32;
        if self.flags & Self::PING_PONG != 0 {
            phase *= 2;
            if phase > 0xffff {
                phase = 0x1fffe - phase;
            }
        }
        (self.count as u32 * phase >> 16) as u16
    }
}

/// One frame, cropped: `pixels` go at (`x`, `y`) of the sprite's box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cel {
    pub x: i32,
    pub y: i32,
    pub pixels: Pixels,
}

impl Cel {
    pub(crate) fn cut(data: &[u8], offset: usize, [x0, y0, x1, y1]: [i32; 4]) -> io::Result<Self> {
        let (Ok(width), Ok(height)) = (usize::try_from(x1 - x0), usize::try_from(y1 - y0)) else {
            return Err(bad("a frame has a negative size"));
        };
        let data = data
            .get(offset..)
            .and_then(|d| d.get(..width * height))
            .ok_or_else(|| bad("a frame is past the end of its pixels"))?
            .to_vec();
        Ok(Self { x: x0, y: y0, pixels: Pixels { width, height, data } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_to_frame() {
        let anim = |flags| Anim { flags, width: 0, height: 0, first: 0, count: 4, speed: 0 };
        assert_eq!([0, 0x4000, 0xffff, 0x10000, -1].map(|p| anim(0).frame(p)), [0, 1, 3, 3, 0]);
        assert_eq!([0x10000, -1].map(|p| anim(Anim::LOOP).frame(p)), [0, 3]);
        assert_eq!([0, 0x7fff, 0x8000, 0xffff].map(|p| anim(Anim::PING_PONG).frame(p)), [0, 3, 3, 0]);
    }
}
