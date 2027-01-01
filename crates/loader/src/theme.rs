//! A theme, `data/Custom/<name>/Level.dir` (32 colors, for map images) or `data/Level/<name>/Level.dir`
//! (96, for generated maps).

use std::io;
use std::path::Path;

use crate::archive::Archive;
use crate::bytes::bad;
use crate::img::{self, Img};
use crate::sprite::{self, Sprite};

pub struct Theme {
    /// 256x256, tiled over the map.
    pub soil: Img,
    /// Of craters; 0x492a70.
    pub rim: [u8; 4],
    /// Sky, 8 wide.
    pub gradient: Img,
    pub back: Sprite,
    /// What the wind blows about: leaves, snow. 60x60, loops.
    pub debris: Sprite,
}

impl Theme {
    /// `dir`: the one with `Level.dir`.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let level = Archive::open(&dir.join("Level.dir"))?;
        let soil = img::parse(level.get("soil.img")?)?;
        if (soil.pixels.width, soil.pixels.height) != (256, 256) {
            return Err(bad("soil.img is not 256x256"));
        }
        let grass = img::parse(level.get("grass.img")?)?;
        if grass.pixels.width <= 128 || grass.pixels.height == 0 {
            return Err(bad("grass.img has no rim color"));
        }
        Ok(Self {
            soil,
            rim: grass.palette.rgba(grass.pixels.data[128]),
            gradient: img::parse(level.get("gradient.img")?)?,
            back: sprite::parse(level.get("back.spr")?)?,
            debris: sprite::parse(level.get("debris.spr")?)?,
        })
    }
}
