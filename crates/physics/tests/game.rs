//! `needs_game_…`: see `loader/tests/game.rs`.

use std::path::PathBuf;

use loader::archive::Archive;
use loader::img;
use physics::shape::{GRENADE, Shape};

#[test]
fn needs_game_shapes_are_cut() {
    let game = std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"));
    if !game.exists() {
        eprintln!("skipping: {} not found (set WWP_DIR)", game.display());
        return;
    }
    let gfx = Archive::open(&game.join("data/Gfx/Gfx.dir")).unwrap();
    let shapes = Shape::cut(&img::parse(gfx.get("masks.img").unwrap()).unwrap());
    assert_eq!(shapes.len(), 10);
    assert_eq!(shapes[GRENADE], Shape::full(7, 5, [3, 2]));
}
