//! `needs_game_…`: see `loader/tests/game.rs`.

use std::path::PathBuf;

use land::Land;
use loader::archive::Archive;
use loader::bank::Bank;
use loader::img;
use loader::theme::Theme;
use physics::anim::INFOS;
use physics::fixed::ONE;
use physics::shape::{MISSILE, Shape, TORCHED, WORM};
use physics::turn::{Game, Scheme};
use physics::weapon::Weapon;
use physics::world::{Input, World};
use physics::worm::Act;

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
    assert_eq!(shapes.len(), 18);
    assert_eq!(shapes[MISSILE], Shape::full(7, 5, [3, 2]));
    let worm = &shapes[WORM];
    assert_eq!((worm.mask.width(), worm.mask.height(), worm.origin), (9, 16, [4, 9]));
    // A tunnel is as high as the worm, its floor is under the feet.
    for (n, hole) in shapes[TORCHED..].iter().enumerate() {
        let solid = |dx: i32, dy: i32| hole.mask.get(hole.origin[0] + dx, hole.origin[1] + dy);
        let ahead = if n < 3 { -1 } else { 1 };
        assert!((-9..=3).all(|dy| solid(0, dy)) && solid(12 * ahead, 0) && !solid(-6 * ahead, 0), "{n}");
    }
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

/// Random input on every map: nothing panics, every round ends.
#[test]
fn needs_game_rounds_end() {
    let Some(game) = game() else { return };
    let gfx = Archive::open(&game.join("data/Gfx/Gfx.dir")).unwrap();
    let shapes = Shape::cut(&img::parse(gfx.get("masks.img").unwrap()).unwrap());
    let theme = Theme::open(&game.join("data/Custom/Desert")).unwrap();
    let mut maps: Vec<_> = std::fs::read_dir(game.join("data/Image")).unwrap().map(|e| e.unwrap().path()).collect();
    maps.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")));
    maps.sort();
    for (n, path) in maps.iter().enumerate() {
        let image = img::parse(&std::fs::read(path).unwrap()).unwrap();
        let land = Land::new(&image, &theme.soil, theme.rim);
        let bottom = land.bounds().y1;
        let mut world = World::new(land, shapes.clone(), bottom, n as u32);
        for n in 0..8 {
            world.spawn_mine([(240 * n + 120) * ONE, 20 * ONE], 3000);
        }
        let mut teams = vec![Vec::new(); 2];
        let mut dice = n as u32;
        let mut roll = || {
            dice = dice.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
            (dice >> 16) as i32
        };
        while teams[1].len() < 4 {
            let at = [40 + roll() % 1840, 20 + roll() % (bottom - 60)];
            let Some(id) = world.spawn_worm(at.map(|a| a * ONE)) else { continue };
            let i = teams[0].len() - teams[1].len();
            teams[i].push(id);
        }
        let scheme = Scheme { hot_seat: 0, turn: 6, round: 40, ..Scheme::default() };
        let mut game = Game::new(world, scheme, &teams);
        let (mut held, mut ticks) = (Act::Left, 0);
        while !game.ended() {
            let mut inputs = Vec::new();
            if let Some(active) = game.active() {
                let mut acts = vec![];
                match roll() % 128 {
                    0 => held = Act::Left,
                    1 => held = Act::Right,
                    2 => held = Act::Up,
                    3 => acts.push(Act::Jump),
                    4 => acts.push(Act::JumpUp),
                    5 => acts.push(Act::Fire),
                    6..9 => acts.push(Act::Release),
                    n @ 9..29 => acts.push(Act::Choose(Weapon::ALL[n as usize - 9])),
                    _ => {}
                }
                acts.push(held);
                inputs.extend(acts.into_iter().map(|act| Input::Worm { id: active.worm, act }));
            }
            game.tick(&inputs);
            ticks += 1;
            assert!(ticks < 200_000, "{}", path.display());
        }
    }
    assert_eq!(maps.len(), 62);
}
