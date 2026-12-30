//! `.dir` archives (`FileArchive`, 0x4597b0):
//! ```text
//! "DIR\x1a" u32 size, u32 directory
//! directory: u32 0xa, 1024 x u32 bucket; an entry (at directory + bucket, 0 = none):
//!     u32 next, u32 offset, u32 len, name NUL
//! ```

use std::collections::BTreeMap;
use std::io;
use std::ops::Range;
use std::path::Path;

use crate::bytes::{Reader, bad};

const BUCKETS: usize = 1024;

pub struct Archive {
    data: Vec<u8>,
    entries: BTreeMap<String, Range<usize>>,
}

impl Archive {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::parse(std::fs::read(path)?)
    }

    pub fn parse(data: Vec<u8>) -> io::Result<Self> {
        let directory = Reader::with_header(&data, b"DIR\x1a")?.u32()? as usize;
        let mut buckets = Reader::at(&data, directory);
        buckets.u32()?;
        let mut entries = BTreeMap::new();
        for _ in 0..BUCKETS {
            let mut at = buckets.u32()? as usize;
            while at != 0 {
                let mut r = Reader::at(&data, directory + at);
                at = r.u32()? as usize;
                let (offset, len) = (r.u32()? as usize, r.u32()? as usize);
                let name = r.rest().split(|&b| b == 0).next().unwrap_or_default();
                let name = String::from_utf8_lossy(name).to_ascii_lowercase();
                let range = offset..offset.saturating_add(len);
                if data.get(range.clone()).is_none() {
                    return Err(bad(format!("{name} is past the end of the archive")));
                }
                // Also what stops a chain that loops.
                if entries.insert(name.clone(), range).is_some() {
                    return Err(bad(format!("{name} is in the archive twice")));
                }
            }
        }
        Ok(Self { data, entries })
    }

    pub fn get(&self, name: &str) -> io::Result<&[u8]> {
        self.entries
            .get(&name.to_ascii_lowercase())
            .map(|range| &self.data[range.clone()])
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} is not in the archive")))
    }

    /// By name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.entries.iter().map(|(name, range)| (name.as_str(), &self.data[range.clone()]))
    }
}
