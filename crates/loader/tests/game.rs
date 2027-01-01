//! Every graphics file of the installed game parses. Tests that need the game's files are named
//! `needs_game_…` (cf. ctr-rs `needs_disc_`): `cargo test -- --skip needs_game`.

use std::path::{Path, PathBuf};

use loader::archive::Archive;
use loader::bank::Bank;
use loader::font::Font;
use loader::theme::Theme;
use loader::{img, sprite};

/// `WWP_DIR` overrides the default of `<repo>/assets/game/app`.
fn game() -> Option<PathBuf> {
    let dir = std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"));
    if !dir.exists() {
        eprintln!("skipping: {} not found (set WWP_DIR)", dir.display());
        return None;
    }
    Some(dir)
}

fn files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)) {
            out.push(path);
        }
    }
}

#[test]
fn needs_game_gfx_dir_is_read() {
    let Some(game) = game() else { return };
    let gfx = Archive::open(&game.join("data/Gfx/Gfx.dir")).unwrap();
    assert_eq!(gfx.iter().count(), 89);
    let bank = Bank::parse(gfx.get("MainSpr.bnk").unwrap()).unwrap();
    assert_eq!((bank.anims.len(), bank.palette.0.len()), (630, 96));
}

#[test]
fn needs_game_everything_in_the_archives_parses() {
    let Some(game) = game() else { return };
    let mut paths = Vec::new();
    files(&game, "dir", &mut paths);
    let [mut imgs, mut banks, mut sprites, mut fonts] = [0; 4];
    for path in paths {
        let archive = Archive::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (name, file) in archive.iter() {
            let failed = |e| panic!("{}: {name}: {e}", path.display());
            match name.rsplit('.').next().unwrap() {
                "img" => {
                    img::parse(file).unwrap_or_else(failed);
                    imgs += 1;
                }
                "bnk" => {
                    let bank = Bank::parse(file).unwrap_or_else(|e| panic!("{name}: {e}"));
                    for i in 0..bank.anims.len() {
                        bank.cels(i).unwrap_or_else(|e| panic!("{name} {i}: {e}"));
                    }
                    banks += 1;
                }
                "spr" => {
                    sprite::parse(file).unwrap_or_else(|e| panic!("{name}: {e}"));
                    sprites += 1;
                }
                "fnt" => {
                    Font::parse(file).unwrap_or_else(|e| panic!("{name}: {e}"));
                    fonts += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!([imgs, banks, sprites, fonts], [969, 7, 131, 28]);
}

#[test]
fn needs_game_loose_images_parse() {
    let Some(game) = game() else { return };
    let mut paths = Vec::new();
    files(&game, "img", &mut paths);
    assert_eq!(paths.len(), 332);
    for path in paths {
        img::parse(&std::fs::read(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

#[test]
fn needs_game_every_theme_loads() {
    let Some(game) = game() else { return };
    for set in ["Custom", "Level"] {
        let mut count = 0;
        for entry in std::fs::read_dir(game.join("data").join(set)).unwrap() {
            let path = entry.unwrap().path();
            if !path.is_dir() {
                continue;
            }
            let theme = Theme::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(theme.rim[3], 255, "{}", path.display());
            assert_eq!(theme.gradient.pixels.width, 8);
            assert_eq!((theme.back.anim.width, theme.back.anim.height, theme.back.cels.len()), (640, 160, 1));
            assert_eq!((theme.debris.anim.width, theme.debris.anim.height, theme.debris.cels.len()), (60, 60, 128));
            count += 1;
        }
        assert_eq!(count, 31);
    }
}
