//! `needs_game_…`: see `loader/tests/game.rs`.

use std::path::PathBuf;

use loader::archive::Archive;
use loader::bank::Bank;
use loader::img;
use physics::anim::INFOS;
use physics::shape::{GRENADE, Shape, WORM};

fn game() -> Option<PathBuf> {
    let game = std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"));
    if !game.exists() {
        eprintln!("skipping: {} not found (set WWP_DIR)", game.display());
        return None;
    }
    Some(game)
}

#[test]
fn needs_game_shapes_are_cut() {
    let Some(game) = game() else { return };
    let gfx = Archive::open(&game.join("data/Gfx/Gfx.dir")).unwrap();
    let shapes = Shape::cut(&img::parse(gfx.get("masks.img").unwrap()).unwrap());
    assert_eq!(shapes.len(), 10);
    assert_eq!(shapes[GRENADE], Shape::full(7, 5, [3, 2]));
    let worm = &shapes[WORM];
    assert_eq!((worm.mask.width(), worm.mask.height(), worm.origin), (9, 16, [4, 9]));
    let rows: Vec<i32> = (0..16).map(|y| (0..9).filter(|&x| worm.mask.get(x, y)).count() as i32).collect();
    assert_eq!(rows, [7, 7, 7, 7, 9, 9, 9, 9, 9, 9, 7, 7, 7, 5, 5, 5]);
}

#[test]
fn needs_game_animations() {
    let Some(game) = game() else { return };
    let bank = |dir, name| Bank::parse(Archive::open(&game.join(dir)).unwrap().get(name).unwrap()).unwrap();
    let (main, water) = (bank("data/Gfx/Gfx.dir", "mainspr.bnk"), bank("data/Water/Blue/Water.dir", "water.bnk"));
    for info in &INFOS {
        let anim = match info.id {
            ..0x27b => main.anims[info.id as usize - 2],
            id => water.anims[id as usize - 0x27b],
        };
        assert_eq!(
            (anim.speed, anim.count, anim.flags),
            ((info.speed as u32) << 16, info.frames as u16, info.flags),
            "{:#x}",
            info.id
        );
    }
}
