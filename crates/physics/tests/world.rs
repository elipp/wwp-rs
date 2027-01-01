use land::Land;
use loader::img::Img;
use loader::pixels::{Palette, Pixels};
use physics::body::{Body, WATER, layer};
use physics::fixed::{ONE, cos, mul, sin};
use physics::missile::Throw;
use physics::shape::Shape;
use physics::weapon::Weapon;
use physics::world::{Event, Input, World};

const WIDTH: usize = 7000;
const MINE: u32 = 8;
const CRATE: u32 = 9;

/// Ground where `solid`, no water; every shape is the grenade's.
fn world(solid: impl Fn(i32, i32) -> bool) -> World {
    let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(WIDTH, 640) };
    for (i, pixel) in image.pixels.data.iter_mut().enumerate() {
        *pixel = solid((i % WIDTH) as i32, (i / WIDTH) as i32) as u8;
    }
    let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
    let shapes = vec![Shape::full(7, 5, [3, 2]); 3];
    World::new(Land::new(&image, &soil, [0; 4]), shapes, 10000, 0)
}

fn floor(_: i32, y: i32) -> bool {
    y >= 600
}

fn at(x: i32, y: i32) -> [i32; 2] {
    [x * ONE, y * ONE]
}

/// In the air, nothing pulls at it.
fn floating(layer: u32, x: i32, y: i32) -> Body {
    Body { gravity: 0, at: at(x, y), ..Body::new(layer, 2) }
}

fn thrown(x: i32, y: i32, fuse: i32) -> Input {
    Input::Throw(Throw { weapon: Weapon::Grenade, at: at(x, y), angle: 0, power: 0, fuse, bounce: 30, target: [0; 2] })
}

/// From `scripts/re/py/phys.py`, 1000 px further right.
#[test]
fn reference_throws() {
    struct Case {
        power: i32,
        bounce: i32,
        wall: bool,
        /// x, y, vx, vy.
        tick_1: [i32; 4],
        angle: i32,
        tick_50: [i32; 4],
        /// When vx, vy turn.
        turn: [Option<i32>; 2],
        rest: (i32, Option<i32>),
    }
    let half = [0x6c7c30, 0x245c140, 0x87c30, -0x83ec0];
    let far = [0x20c4160, 0x1d7bb70, 0x87c30, 0x383b0];
    let cases = [
        Case { power: 0x8000, bounce: 30, wall: false, tick_1: half, angle: 0x159b, tick_50: far, turn: [None, Some(71)], rest: (175, Some(0x44e8702)) },
        Case { power: 0x8000, bounce: 60, wall: false, tick_1: half, angle: 0x159b, tick_50: far, turn: [None, Some(71)], rest: (246, Some(0x65c0ea4)) },
        Case {
            power: 0x10000,
            bounce: 60,
            wall: false,
            tick_1: [0x74f860, 0x23d4510, 0x10f860, -0x10baf0],
            angle: 0x2b36,
            tick_50: [0x3b482c0, 0x2f7a10, 0x10f860, -0x4f880],
            turn: [None, Some(141)],
            rest: (431, None),
        },
        Case {
            power: 0x8000,
            bounce: 60,
            wall: true,
            tick_1: half,
            angle: 0x159b,
            tick_50: [0xa00c98, 0x1daaa5a, -0x5174a, 0x39f9a],
            turn: [Some(24), Some(71)],
            rest: (246, None),
        },
        Case {
            power: 0xccc,
            bounce: 30,
            wall: false,
            tick_1: [0x64d920, 0x24d6450, 0xd920, -0x9bb0],
            angle: 0x228,
            tick_50: [0x7d784a, 0x255ffff, 0, 0],
            turn: [None, Some(12)],
            rest: (38, Some(0x7d784a)),
        },
    ];
    for (n, case) in cases.into_iter().enumerate() {
        let mut world = world(|x, y| floor(x, y) || case.wall && x >= 1300);
        let speed = [sin(0x2000), -cos(0x2000)].map(|d| mul(d, case.power) * 24);
        world.spawn(Body {
            collides: 1 << layer::LAND,
            bounce: [0x9999, case.bounce * ONE / 100],
            at: at(1100, 590),
            speed,
            ..Body::new(layer::MISSILE, 2)
        });
        let state = |w: &World| {
            let b = &w.bodies()[0];
            [b.at[0] - 1000 * ONE, b.at[1], b.speed[0], b.speed[1]]
        };
        let mut turn = [None; 2];
        let mut before = speed;
        for tick in 1..=case.rest.0 {
            assert!(!world.bodies()[0].asleep, "{n}: {tick}");
            world.tick(&[]);
            let body = &world.bodies()[0];
            if tick == 1 {
                assert_eq!((state(&world), body.angle), (case.tick_1, case.angle), "{n}");
            } else if tick == 50 {
                assert_eq!(state(&world), case.tick_50, "{n}");
            }
            // (The top of the arc is a turn upside down.)
            if turn[0].is_none() && before[0] > 0 && body.speed[0] < 0 {
                turn[0] = Some(tick);
            }
            if turn[1].is_none() && before[1] > 0 && body.speed[1] <= 0 {
                turn[1] = Some(tick);
            }
            before = body.speed;
        }
        assert_eq!(turn, case.turn, "{n}");
        assert!(world.bodies()[0].asleep, "{n}");
        let [x, y, ..] = state(&world);
        assert_eq!(y, 0x255ffff, "{n}");
        if let Some(rest) = case.rest.1 {
            assert_eq!(x, rest, "{n}");
        }
    }
}

#[test]
fn falls_when_its_ground_is_dug_away() {
    let mut world = world(floor);
    world.spawn(Body { collides: 1 << layer::LAND, at: at(500, 590), ..Body::new(MINE, 2) });
    for _ in 0..100 {
        world.tick(&[]);
    }
    assert!(world.bodies()[0].asleep);
    world.land.explode(30, 500, 605);
    for _ in 0..13 {
        world.tick(&[]);
    }
    assert!(!world.bodies()[0].asleep);
    for _ in 0..100 {
        world.tick(&[]);
    }
    assert!(world.bodies()[0].asleep && world.bodies()[0].at[1] >> 16 > 600);
}

#[test]
fn bodies_share_momentum() {
    let mut world = world(floor);
    world.spawn(Body { collides: 1 << MINE, speed: at(4, 0), ..floating(CRATE, 90, 50) });
    world.spawn(floating(MINE, 100, 50));
    world.tick(&[]);
    let [a, b] = world.bodies() else { panic!() };
    // 7 px wide: stopped in the pixel before the overlap; the other has moved in the same tick.
    assert_eq!((a.at, a.speed), ([94 * ONE - 1, 50 * ONE], at(2, 0)));
    assert_eq!((b.at, b.speed), (at(102, 50), at(2, 0)));
}

#[test]
fn what_it_overlaps_already_is_not_hit() {
    let mut world = world(floor);
    world.spawn(Body { collides: 1 << MINE, speed: at(4, 0), ..floating(CRATE, 98, 50) });
    world.spawn(floating(MINE, 100, 50));
    for _ in 0..5 {
        world.tick(&[]);
    }
    assert_eq!([0, 1].map(|i| world.bodies()[i].at), [at(118, 50), at(100, 50)]);
}

#[test]
fn explosions_push_by_distance() {
    let mut world = world(floor);
    // Size 50: radius 104.
    for dx in [0, 52, 104, 200] {
        world.spawn(floating(MINE, 1000 + dx, 100));
    }
    world.explode(at(1000, 100), 50, 100);
    let pushed: Vec<_> = world.bodies().iter().map(|b| (b.damage, b.speed)).collect();
    assert_eq!(pushed, [(50, [0, 0]), (25, at(5, 0)), (0, [0, 0]), (0, [0, 0])]);
}

#[test]
fn a_fuse_of_a_second_ends_on_the_51st_update() {
    let mut world = world(floor);
    let inputs = [thrown(500, 597, 1000), thrown(520, 597, 5000)];
    world.spawn(Body { collides: 1 << layer::LAND, at: at(530, 590), ..Body::new(MINE, 2) });
    for tick in 1..=50 {
        assert_eq!(world.tick(if tick == 1 { &inputs } else { &[] }), [], "{tick}");
    }
    let resting = world.bodies()[2].clone();
    assert!(resting.asleep && world.land.solid(500, 600));
    let events = world.tick(&[]);
    let [Event::Explosion { at: center, size: 50, crater: Some(_) }] = events[..] else { panic!("{events:?}") };
    // 2 px below the grenade.
    assert_eq!(center, at(500, 599));
    assert!(!world.land.solid(500, 600));
    let [mine, grenade] = world.bodies() else { panic!() };
    assert!(mine.damage > 0 && mine.speed[0] > 0);
    // Grenades don't push each other.
    assert_eq!((grenade.at, grenade.speed, grenade.damage), (resting.at, [0, 0], 0));
}

#[test]
fn a_blocked_start_explodes_at_once() {
    let mut world = world(floor);
    assert_eq!(world.tick(&[thrown(500, 599, 5000)]).len(), 1);
    assert!(world.bodies().is_empty());
}

#[test]
fn off_the_map_it_explodes() {
    let mut world = world(floor);
    assert_eq!(world.tick(&[thrown(5921, 100, 5000)]).len(), 1);
    assert!(world.bodies().is_empty());
}

#[test]
fn water_swallows_a_grenade() {
    let mut world = world(floor);
    world.water = 300;
    world.tick(&[thrown(500, 250, 1000)]);
    let mut sank = false;
    for _ in 0..300 {
        assert_eq!(world.tick(&[]), []);
        sank |= world.bodies().first().is_some_and(|b| b.in_water && b.collides == WATER);
    }
    assert!(sank && world.bodies().is_empty());
}

#[test]
fn skims_on_water() {
    let mut world = world(floor);
    world.water = 300;
    world.spawn(Body { collides: WATER, at: at(500, 301), speed: at(8, 1), ..Body::new(MINE, 2) });
    world.tick(&[]);
    let body = &world.bodies()[0];
    assert_eq!((body.speed, body.in_water), ([8 * 0xcccc, 0x3d70 - ONE], false));
}

#[test]
fn the_same_input_gives_the_same_state() {
    let run = || {
        let mut world = world(floor);
        let mut events = Vec::new();
        for tick in 0..600 {
            let weapon = Weapon::Grenade;
            let at = at(500 + tick, 400);
            let throw = Throw { weapon, at, angle: tick * 997, power: tick * 100, fuse: 3000, bounce: 60, target: [0; 2] };
            let input = [Input::Throw(throw)];
            events.extend(world.tick(if tick % 20 == 0 { &input } else { &[] }));
        }
        (events, world.bodies().to_vec(), world.seed())
    };
    let (a, b) = (run(), run());
    assert!(!a.0.is_empty() && !a.1.is_empty());
    assert_eq!(a, b);
}

fn shot(weapon: Weapon, x: i32, y: i32, angle: i32, power: i32) -> Input {
    Input::Throw(Throw { weapon, at: at(x, y), angle, power, fuse: 5000, bounce: 30, target: [0; 2] })
}

/// To the right, half way up.
const UP: i32 = 0x2000;

#[test]
fn a_bazooka_flies_like_a_grenade_and_bursts_on_land() {
    let mut worlds = [Weapon::Bazooka, Weapon::Grenade].map(|weapon| {
        let mut world = world(floor);
        world.tick(&[shot(weapon, 500, 500, UP, 0x8000)]);
        world
    });
    for tick in 1.. {
        let [bazooka, grenade] = worlds.each_mut().map(|w| {
            let events = w.tick(&[]);
            (events, w.bodies().first().map(|b| (b.at, b.speed)))
        });
        if let [Event::Explosion { at: center, size: 50, crater: Some(_) }] = bazooka.0[..] {
            // In the tick in which the grenade bounces, where it touched.
            assert!(grenade.1.unwrap().1[1] < 0 && tick > 50, "{tick}");
            assert_eq!((center[1], bazooka.1), (598 * ONE - 1, None));
            break;
        }
        assert_eq!(bazooka, grenade, "{tick}");
    }
}

#[test]
fn wind_carries_a_bazooka_only() {
    for (weapon, by) in [(Weapon::Bazooka, 1), (Weapon::Grenade, 0)] {
        for wind in [0x1234, -0x1234] {
            let mut world = world(floor);
            world.wind = wind;
            world.tick(&[shot(weapon, 1000, 300, UP, 0x4000)]);
            let start = world.bodies()[0].speed[0];
            for n in 1..=50 {
                world.tick(&[]);
                assert_eq!(world.bodies()[0].speed[0], start + n * wind * by, "{weapon:?} {n}");
            }
        }
    }
}

#[test]
fn an_explosion_pushes_a_bazooka_in_flight() {
    for (weapon, pushed) in [(Weapon::Bazooka, true), (Weapon::Grenade, false)] {
        let mut world = world(floor);
        world.tick(&[shot(weapon, 1000, 300, 0, 0)]);
        assert_eq!(world.tick(&[Input::Explode { at: at(980, 300), size: 50 }]).len(), 1);
        let [body] = world.bodies() else { panic!("{weapon:?}") };
        assert_eq!(body.speed[0] > 0, pushed, "{weapon:?}");
    }
}

#[test]
fn a_bazooka_bursts_by_itself_after_9_s() {
    let mut world = world(floor);
    world.gravity = 0;
    // Its first update is in the same tick.
    for update in 1..=450 {
        let inputs = [shot(Weapon::Bazooka, 500, 300, 0, 0)];
        assert_eq!(world.tick(if update == 1 { &inputs } else { &[] }), [], "{update}");
    }
    assert_eq!(world.tick(&[]).len(), 1);
    assert!(world.bodies().is_empty());
}

#[test]
fn water_swallows_a_bazooka() {
    let mut world = world(floor);
    world.water = 500;
    world.tick(&[shot(Weapon::Bazooka, 500, 450, 0, 0)]);
    let mut deepest = 0;
    for _ in 0..600 {
        assert_eq!(world.tick(&[]), []);
        deepest = world.bodies().first().map_or(deepest, |b| b.at[1] >> 16);
    }
    // Through the land.
    assert!(world.bodies().is_empty() && deepest > 620, "{deepest}");
}
