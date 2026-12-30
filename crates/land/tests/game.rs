//! `needs_game_…`: see `loader/tests/game.rs`.

use std::path::PathBuf;

use land::{Land, Rect};
use loader::img;
use loader::theme::Theme;

#[test]
fn needs_game_every_map_image_becomes_land() {
    let game = std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"));
    if !game.exists() {
        eprintln!("skipping: {} not found (set WWP_DIR)", game.display());
        return;
    }
    let theme = Theme::open(&game.join("data/Custom/Desert")).unwrap();
    let mut count = 0;
    for entry in std::fs::read_dir(game.join("data/Image")).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")) {
            continue;
        }
        let image = img::parse(&std::fs::read(&path).unwrap()).unwrap();
        let mut land = Land::new(&image, &theme.soil, theme.rim);
        assert_eq!(land.bounds(), Rect { x0: 0, y0: 0, x1: 1920, y1: 696 }, "{}", path.display());
        let mut solid = 0;
        for y in 0..696 {
            for x in 0..1920 {
                assert_eq!(land.solid(x, y), land.color(x, y)[3] != 0, "{}: {x} {y}", path.display());
                solid += land.solid(x, y) as usize;
            }
        }
        assert!((1..1920 * 696).contains(&solid), "{}", path.display());
        land.explode(100, 960, 348);
        assert!(!land.solid(960, 348));
        count += 1;
    }
    assert_eq!(count, 62);
}
