use std::io;

use crate::pixels::Palette;

pub fn bad(what: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Little-endian cursor; `align` is relative to the start of `data`.
pub struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    pub fn at(data: &'a [u8], at: usize) -> Self {
        Self { data, at }
    }

    /// Checks the magic, skips the size after it (`.spr` ones are 15..=21 bytes short of the entry).
    pub fn with_header(data: &'a [u8], magic: &[u8; 4]) -> io::Result<Self> {
        let mut r = Self::new(data);
        if r.take(4)? != magic {
            return Err(bad(format!("not a {} file", magic[..3].escape_ascii())));
        }
        r.u32()?;
        Ok(r)
    }

    pub fn take(&mut self, len: usize) -> io::Result<&'a [u8]> {
        let end = self.at.checked_add(len).ok_or_else(|| bad("length overflows"))?;
        let out = self.data.get(self.at..end).ok_or_else(|| bad("file ends early"))?;
        self.at = end;
        Ok(out)
    }

    pub fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn i16(&mut self) -> io::Result<i16> {
        Ok(self.u16()? as i16)
    }

    pub fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn align4(&mut self) {
        self.at = self.at.next_multiple_of(4);
    }

    pub fn palette(&mut self) -> io::Result<Palette> {
        let count = self.u16()? as usize;
        Ok(Palette(self.take(3 * count)?.as_chunks().0.to_vec()))
    }

    pub fn rest(&self) -> &'a [u8] {
        self.data.get(self.at..).unwrap_or_default()
    }
}
