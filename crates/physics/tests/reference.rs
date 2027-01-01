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

fn missiles(world: &World) -> impl Iterator<Item = &Body> {
    world.bodies().iter().filter(|b| matches!(b.kind, Kind::Missile(_)))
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
        "mortar" => Weapon::Mortar,
        "grenade" => Weapon::Grenade,
        "cluster" => Weapon::ClusterBomb,
        "banana" => Weapon::BananaBomb,
        "holy" => Weapon::HolyHandGrenade,
        "dynamite" => Weapon::Dynamite,
        "sheep" => Weapon::Sheep,
        "skunk" => Weapon::Skunk,
        "homing" => Weapon::HomingMissile,
        "pigeon" => Weapon::HomingPigeon,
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
        // The file has the mortar at all powers.
        world.charge_all = true;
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
        if weapon.row().aims() {
            act(&[Act::Release]);
        }
        act(&[]);
        let from = world.bodies()[0].at;
        let body = missiles(&world).next().unwrap_or_else(|| panic!("{line}"));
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

/// Over random land, through wind and water, clusters too: all explosions, all missiles every tenth tick and after each
/// explosion, and when the last one is gone.
#[test]
fn flights() {
    fly(&lines());
}

/// Sheep and skunks, also set off by hand, with the gas. `ANIMALS`: another file.
#[test]
fn animals() {
    match std::env::var_os("ANIMALS") {
        Some(path) => fly(&std::fs::read_to_string(path).unwrap()),
        None => fly(include_str!("data/animals.txt")),
    }
}

/// Homing missiles and pigeons to a target, around land, into water. `SEEKERS`: another file.
#[test]
fn seekers() {
    match std::env::var_os("SEEKERS") {
        Some(path) => fly(&std::fs::read_to_string(path).unwrap()),
        None => fly(include_str!("data/seekers.txt")),
    }
}

fn fly(text: &str) {
    let (mut size, mut rects) = ([0; 2], Vec::new());
    let (mut flight, mut tick, mut count) = ("", 0, 0);
    // Of the next flight.
    let mut target = [0; 2];
    let mut flying: Option<World> = None;
    // Of the last tick, those not compared yet.
    let mut events = Vec::new();
    for line in text.lines() {
        let (what, rest) = line.split_once(' ').unwrap();
        let mut words = rest.split(' ');
        match what {
            "size" => size = numbers(words).try_into().map(|s: [i64; 2]| s.map(|s| s as usize)).unwrap(),
            "land" => rects = numbers(words),
            "target" => target = numbers(words).try_into().map(|t: [i64; 2]| t.map(|t| t as i32)).unwrap(),
            "flight" => {
                assert!(flying.is_none());
                let weapon = weapon(words.next().unwrap());
                let [x, y, angle, power, fuse, bounce, wind, water, seed] = numbers(words)[..] else { panic!("{line}") };
                let [x, y, angle, power, fuse, bounce, wind, water] =
                    [x, y, angle, power, fuse, bounce, wind, water].map(|n| n as i32);
                let mut new = world(size, &rects, water, seed as u32);
                new.wind = wind;
                let throw = Throw { weapon, at: [x, y], angle, power, fuse, bounce, target };
                events = new.tick(&[Input::Throw(throw)]);
                events.retain(|e| !matches!(e, Event::Smoke { .. }));
                events.reverse();
                (flight, tick) = (line, 1);
                flying = Some(new);
            }
            "looks" => {
                let ours = missiles(flying.as_ref().unwrap()).flat_map(|b| {
                    let Kind::Missile(m) = &b.kind else { unreachable!() };
                    let a = m.animal.unwrap();
                    [a.facing, a.phase, m.fuse, a.loose as i32].map(i64::from)
                });
                assert_eq!(ours.collect::<Vec<_>>(), numbers(words)[1..], "{flight}\n{line}");
            }
            "gas" => {
                let ours = flying.as_ref().unwrap().gas().iter().flat_map(|g| [g.at[0], g.at[1], g.phase].map(i64::from));
                assert_eq!(ours.collect::<Vec<_>>(), numbers(words)[1..], "{flight}\n{line}");
            }
            "at" | "burst" | "end" | "press" => {
                let world = flying.as_mut().unwrap_or_else(|| panic!("ended early: {flight}\n{line}"));
                let expected = numbers(words);
                let press = what == "press";
                while tick < expected[0] {
                    assert_eq!(events, [], "at {tick}: {flight}\n{line}");
                    assert!(missiles(world).count() > 0, "gone at {tick}: {flight}\n{line}");
                    let inputs: &[Input] = if press && tick + 1 == expected[0] { &[Input::SetOff(None)] } else { &[] };
                    events = world.tick(inputs);
                    events.retain(|e| !matches!(e, Event::Smoke { .. }));
                    events.reverse();
                    tick += 1;
                }
                if press {
                    continue;
                }
                if what == "burst" {
                    let Some(Event::Explosion { at: [x, y], size, .. }) = events.pop() else {
                        panic!("no explosion: {flight}\n{line}")
                    };
                    assert_eq!([x, y, size].map(i64::from), expected[1..4], "{flight}\n{line}");
                    continue;
                }
                assert_eq!(events, [], "{flight}\n{line}");
                let ours = missiles(world).flat_map(|b| [b.at[0], b.at[1], b.speed[0], b.speed[1], b.angle].map(i64::from));
                assert_eq!((ours.collect(), world.seed() as i64), (expected[2..].to_vec(), expected[1]), "{flight}\n{line}");
                if what == "end" {
                    flying = None;
                    count += 1;
                }
            }
            _ => {}
        }
    }
    assert!(flying.is_none() && count > 0);
}
