//! The missiles against `w2.exe`'s own code: `data/missiles.txt` is written by `scripts/re/py/oracle.py`, which runs it in an
//! emulator. `MISSILES`: another file of its, for longer runs. All bits count.

use land::Land;
use loader::img::Img;
use loader::pixels::{Palette, Pixels};
use physics::body::{Body, Kind};
use physics::fixed::ONE;
use physics::missile::Throw;
use physics::shape::Shape;
use physics::weapon::Weapon;
use physics::world::{Event, Input, World};
use physics::worm::Act;

fn world([width, height]: [usize; 2], rects: &[i64], water: i32, seed: u32) -> World {
    let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(width, height) };
    for r in rects.chunks_exact(4) {
        for y in r[1]..r[3] {
            image.pixels.data[y as usize * width..][r[0] as usize..r[2] as usize].fill(1);
        }
    }
    let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
    let missile = Shape::full(7, 5, [3, 2]);
    let worm = Shape::full(9, 16, [4, 9]);
    World::new(Land::new(&image, &soil, [0; 4]), vec![missile.clone(), missile.clone(), missile, worm], water, seed)
}

fn missile(world: &World) -> Option<&Body> {
    world.bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_)))
}

fn lines() -> String {
    match std::env::var_os("MISSILES") {
        Some(path) => std::fs::read_to_string(path).unwrap(),
        None => include_str!("data/missiles.txt").into(),
    }
}

fn weapon(name: &str) -> Weapon {
    match name {
        "bazooka" => Weapon::Bazooka,
        "grenade" => Weapon::Grenade,
        _ => panic!("{name}"),
    }
}

fn numbers<'a>(words: impl Iterator<Item = &'a str>) -> Vec<i64> {
    words.map(|w| w.parse().unwrap()).collect()
}

/// All angles, both ways: where a missile starts, how fast, and what its row makes of it.
#[test]
fn shots() {
    let text = lines();
    let mut count = 0;
    for line in text.lines() {
        let Some(line) = line.strip_prefix("shot ") else { continue };
        let mut words = line.split(' ');
        let weapon = weapon(words.next().unwrap());
        let [aim, facing, ticks, fuse, bounce, expected @ ..] = &numbers(words)[..] else { panic!("{line}") };
        // Nothing but a line to stand on, too short to be in a shot's way.
        let mut world = world([400, 300], &[194, 200, 207, 201], 10000, 0);
        let id = world.spawn_worm([200 * ONE, 150 * ONE]).unwrap();
        let mut act = |acts: &[Act]| {
            world.tick(&acts.iter().map(|&act| Input::Worm { id, act }).collect::<Vec<_>>());
        };
        act(&[if *facing < 0 { Act::Left } else { Act::Right }]);
        let steps = (aim - 0x8000) / 0x200;
        for _ in 0..steps.abs() {
            act(&[if steps > 0 { Act::Up } else { Act::Down }]);
        }
        act(&[Act::Choose(weapon), Act::Fuse(*fuse as i32 * 1000), Act::Bounce(*bounce as i32), Act::Fire]);
        for _ in 1..*ticks {
            act(&[]);
        }
        act(&[Act::Release]);
        act(&[]);
        let from = world.bodies()[0].at;
        let body = missile(&world).unwrap_or_else(|| panic!("{line}"));
        let Kind::Missile(m) = &body.kind else { unreachable!() };
        let [x, y] = body.at;
        let [vx, vy] = body.speed;
        let ours = [
            x - from[0],
            y - from[1],
            vx,
            vy,
            m.fuse,
            body.bounce[1],
            body.friction,
            body.wind,
            body.collides as i32,
        ];
        assert_eq!(ours.map(i64::from), expected, "{line}");
        count += 1;
    }
    assert!(count > 0);
}

/// Over random land, through wind and water: every tenth tick, and how it ends.
#[test]
fn flights() {
    let text = lines();
    let (mut size, mut rects) = ([0; 2], Vec::new());
    let (mut flight, mut tick, mut count) = ("", 0, 0);
    let mut flying: Option<World> = None;
    // Of the last tick.
    let mut events = Vec::new();
    for line in text.lines() {
        let (what, rest) = line.split_once(' ').unwrap();
        let mut words = rest.split(' ');
        match what {
            "size" => size = numbers(words).try_into().map(|s: [i64; 2]| s.map(|s| s as usize)).unwrap(),
            "land" => rects = numbers(words),
            "flight" => {
                assert!(flying.is_none());
                let weapon = weapon(words.next().unwrap());
                let [x, y, angle, power, fuse, bounce, wind, water, seed] = numbers(words)[..] else { panic!("{line}") };
                let [x, y, angle, power, fuse, bounce, wind, water] =
                    [x, y, angle, power, fuse, bounce, wind, water].map(|n| n as i32);
                let mut new = world(size, &rects, water, seed as u32);
                new.wind = wind;
                let throw = Throw { weapon, at: [x, y], angle, power, fuse, bounce };
                events = new.tick(&[Input::Throw(throw)]);
                (flight, tick) = (line, 1);
                flying = Some(new);
            }
            "at" | "burst" | "sunk" => {
                let world = flying.as_mut().unwrap_or_else(|| panic!("ended early: {flight}\n{line}"));
                let expected = numbers(words);
                while tick < expected[0] {
                    assert_eq!(events, [], "at {tick}: {flight}\n{line}");
                    assert!(missile(world).is_some(), "gone at {tick}: {flight}\n{line}");
                    events = world.tick(&[]);
                    tick += 1;
                }
                let seed = world.seed() as i64;
                if what == "at" {
                    let body = missile(world).unwrap_or_else(|| panic!("gone: {flight}\n{line}"));
                    let ([x, y], [vx, vy]) = (body.at, body.speed);
                    let ours = [x, y, vx, vy, body.angle].map(i64::from);
                    assert_eq!((&ours[..], seed), (&expected[1..6], expected[6]), "{flight}\n{line}");
                    assert_eq!(events, [], "{flight}\n{line}");
                    continue;
                }
                assert!(missile(world).is_none(), "still there: {flight}\n{line}");
                if what == "burst" {
                    let [_, x, y, size, _, end] = expected[..] else { panic!("{line}") };
                    let [Event::Explosion { at, size: ours, .. }] = events[..] else {
                        panic!("{events:?} {flight}\n{line}")
                    };
                    assert_eq!((at.map(i64::from), ours as i64, seed), ([x, y], size, end), "{flight}\n{line}");
                } else {
                    assert_eq!((&events[..], seed), (&[][..], expected[1]), "{flight}\n{line}");
                }
                flying = None;
                count += 1;
            }
            _ => {}
        }
    }
    assert!(flying.is_none() && count > 0);
}
