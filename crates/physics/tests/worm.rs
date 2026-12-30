use land::Land;
use land::mask::Mask;
use loader::img::Img;
use loader::pixels::{Palette, Pixels};
use physics::body::{Body, layer};
use physics::fixed::ONE;
use physics::grenade::Throw;
use physics::shape::Shape;
use physics::world::{Event, Input, World};
use physics::worm::{Act, HEALTH, State, Worm};

const SIZE: [usize; 2] = [1920, 700];

fn worm_shape() -> Shape {
    let mut mask = Mask::new(9, 16);
    for y in 0..16 {
        let margin = match y {
            0..4 | 10..13 => 1,
            4..10 => 0,
            _ => 2,
        };
        for x in margin..9 - margin {
            mask.set(x, y, true);
        }
    }
    Shape { mask, origin: [4, 9] }
}

/// Ground where `solid`, no water.
fn world(solid: impl Fn(i32, i32) -> bool) -> World {
    let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(SIZE[0], SIZE[1]) };
    for (i, pixel) in image.pixels.data.iter_mut().enumerate() {
        *pixel = solid((i % SIZE[0]) as i32, (i / SIZE[0]) as i32) as u8;
    }
    let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
    let grenade = Shape::full(7, 5, [3, 2]);
    let shapes = vec![grenade.clone(), grenade.clone(), grenade, worm_shape()];
    World::new(Land::new(&image, &soil, [0; 4]), shapes, 10000, 0)
}

fn floor(_: i32, y: i32) -> bool {
    y >= 600
}

fn at(x: i32, y: i32) -> [i32; 2] {
    [x * ONE, y * ONE]
}

fn body(world: &World, id: u32) -> &Body {
    world.bodies().iter().find(|b| b.id == id).unwrap()
}

fn worm(world: &World, id: u32) -> &Worm {
    body(world, id).worm().unwrap()
}

fn act(id: u32, act: Act) -> Input {
    Input::Worm { id, act }
}

/// On the floor.
fn standing(solid: impl Fn(i32, i32) -> bool, x: i32) -> (World, u32) {
    let mut world = world(solid);
    let id = world.spawn_worm(at(x, 550)).unwrap();
    (world, id)
}

/// Ticks until `done`, that one included.
fn until(world: &mut World, most: i32, done: impl Fn(&World) -> bool) -> i32 {
    for n in 1..=most {
        world.tick(&[]);
        if done(world) {
            return n;
        }
    }
    panic!("not in {most} ticks: {:?}", world.bodies());
}

#[test]
fn starts_on_the_ground() {
    let (mut world, id) = standing(floor, 500);
    assert_eq!((body(&world, id).at, worm(&world, id).facing), (at(500, 593), 1));
    for _ in 0..60 {
        world.tick(&[]);
    }
    assert_eq!((body(&world, id).at, worm(&world, id).state), (at(500, 593), State::Standing));
    assert!(body(&world, id).asleep);
    // On top of the other; no room in it or in the land.
    let top = world.spawn_worm(at(500, 500)).unwrap();
    assert_eq!(body(&world, top).at, at(500, 577));
    assert_eq!([world.spawn_worm(at(500, 590)), world.spawn_worm(at(800, 610))], [None, None]);
    assert_eq!(world.bodies().len(), 2);
}

/// From `local/re/py/worm.py`.
#[test]
fn reference_jumps() {
    // Impulse, lands on tick, x, vy before the hit, highest y in 1 / 100 px.
    let cases: [(&[Act], [i32; 2], i32, i32, i32, i32); 4] = [
        (&[Act::Jump], [0x2400d, -0x3e598], 32, 0x23aceaf, 0x3c868, 56329),
        (&[Act::JumpUp], [0, -0x48000], 37, 0x1f40000, 0x46130, 55304),
        (&[Act::Jump, Act::Jump], [-0xc81c, -0x46e79], 37, 0x1d7dc10, 0x472b7, 55427),
        (&[Act::JumpUp, Act::JumpUp], [-0x6c9a, -0x5fced], 50, 0x1df3686, 0x602f3, 52129),
    ];
    for (keys, impulse, lands, x, fast, top) in cases {
        let (mut world, id) = standing(floor, 500);
        for &key in keys {
            world.tick(&[act(id, key)]);
        }
        // The first update was in the tick of the first key.
        for _ in keys.len()..20 {
            assert_eq!(worm(&world, id).state, State::Crouching, "{keys:?}");
            world.tick(&[]);
        }
        assert_eq!(worm(&world, id).state, State::Crouching, "{keys:?}");
        world.tick(&[]);
        assert_eq!((worm(&world, id).state, body(&world, id).speed), (State::Jumping, impulse), "{keys:?}");
        assert_eq!(body(&world, id).layer, layer::JUMPER);
        let mut highest = i32::MAX;
        let mut vy = 0;
        for tick in 1.. {
            // The hit is in the step that gravity made faster.
            vy = if tick == 1 { impulse[1] } else { vy } + 0x3d70;
            world.tick(&[]);
            highest = highest.min(body(&world, id).at[1]);
            if worm(&world, id).state != State::Jumping {
                assert_eq!(tick, lands, "{keys:?}");
                break;
            }
            assert_eq!(body(&world, id).speed[1], vy);
        }
        assert_eq!((worm(&world, id).state, vy), (State::Landing, fast), "{keys:?}");
        assert_eq!((body(&world, id).at, body(&world, id).speed), ([x, 0x251ffff], [0, 0]), "{keys:?}");
        assert_eq!((highest as i64 * 100 + 0x8000 >> 16) as i32, top, "{keys:?}");
        // Its first update was in the tick of the hit.
        let up = until(&mut world, 30, |w| worm(w, id).state == State::Standing);
        assert_eq!(up, if fast < 6 * ONE { 12 } else { 18 }, "{keys:?}");
        assert_eq!((worm(&world, id).health, body(&world, id).layer), (HEALTH, layer::WORM));
    }
}

/// Holds right and returns x after each tick.
fn walk(world: &mut World, id: u32, ticks: usize) -> Vec<i32> {
    let step = |_| {
        world.tick(&[act(id, Act::Right)]);
        body(world, id).at[0]
    };
    (0..ticks).map(step).collect()
}

#[test]
fn reference_walk() {
    let (mut world, id) = standing(floor, 500);
    let x = walk(&mut world, id, 60);
    let expected = [
        (1, 0x1f48000),
        (2, 0x1f48000),
        (3, 0x1f50000),
        (10, 0x1fc8000),
        (18, 0x1fd8000),
        (19, 0x1fe0000),
        (20, 0x1fe8000),
        (40, 0x20a0000),
        (60, 0x2178000),
    ];
    for (tick, at) in expected {
        assert_eq!(x[tick - 1], at, "{tick}");
    }
    assert_eq!(worm(&world, id).state, State::Walking);
    world.tick(&[]);
    assert_eq!(worm(&world, id).state, State::Standing);
    world.tick(&[act(id, Act::Left), act(id, Act::Right)]);
    assert_eq!((worm(&world, id).state, body(&world, id).at[0]), (State::Standing, x[59]));
    world.tick(&[act(id, Act::Left)]);
    assert_eq!((worm(&world, id).facing, body(&world, id).at[0]), (-1, x[59] - 0x8000));
}

#[test]
fn climbs_steps() {
    let step = |height: i32| move |x: i32, y: i32| y >= if x >= 520 { 600 - height } else { 600 };
    let (mut world, id) = standing(step(14), 500);
    walk(&mut world, id, 60);
    assert_eq!(body(&world, id).at[1], at(0, 579)[1]);
    let (mut world, id) = standing(step(15), 500);
    walk(&mut world, id, 26);
    assert_eq!((worm(&world, id).state, body(&world, id).at), (State::Standing, [0x202c000, 593 * ONE]));
    walk(&mut world, id, 60);
    assert_eq!((body(&world, id).at[0] >> 16, body(&world, id).at[1]), (515, 593 * ONE));

    let (mut world, id) = standing(step(-13), 500);
    for _ in 0..60 {
        world.tick(&[act(id, Act::Right)]);
        assert_eq!(worm(&world, id).state, State::Walking);
    }
    assert_eq!(body(&world, id).at[1], at(0, 606)[1]);
    let (mut world, id) = standing(step(-14), 500);
    let x = walk(&mut world, id, 43);
    assert_eq!((worm(&world, id).state, x[42]), (State::Standing, 0x20cc000));
    world.tick(&[act(id, Act::Right)]);
    assert_eq!(worm(&world, id).state, State::Falling);
    until(&mut world, 60, |w| worm(w, id).state == State::Landing);
}

#[test]
fn a_fall_costs_health() {
    // Off a cliff of 400 px.
    let (mut world, id) = standing(|x, y| y >= if x < 510 { 200 } else { 600 }, 600);
    world.tick(&[act(id, Act::Place(at(500, 193)))]);
    walk(&mut world, id, 40);
    let mut vy = 0;
    let mut states = vec![State::Walking];
    while worm(&world, id).health == HEALTH {
        vy = body(&world, id).speed[1] + 0x3d70;
        world.tick(&[]);
        states.push(worm(&world, id).state);
    }
    assert!(vy > 13 * ONE, "{vy:#x}");
    assert_eq!(worm(&world, id).health, HEALTH - ((vy - 7 * ONE) * 50 >> 16) / 18);
    assert!(states.contains(&State::Tumbling));
    // Straight down: its head is in the ground.
    let up = until(&mut world, 200, |w| worm(w, id).state == State::Standing);
    assert_eq!((states.last(), up), (Some(&State::GettingUp), 96));
}

#[test]
fn an_explosion_throws_it() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[Input::Explode { at: at(480, 593), size: 50 }]);
    // Radius 104, 20 away: 50 * 84 / 104.
    assert_eq!(worm(&world, id).health, HEALTH - 40);
    let Body { speed, layer, .. } = *body(&world, id);
    assert_eq!((worm(&world, id).state, layer, speed[1]), (State::Flying, layer::BUSY_WORM, 0));
    assert!(speed[0] > 8 * ONE - 0x2000 && speed[0] < 9 * ONE, "{:#x}", speed[0]);
    until(&mut world, 600, |w| worm(w, id).state == State::Standing);
    let Body { at: [x, _], asleep, .. } = *body(&world, id);
    assert!(asleep && x > at(510, 0)[0] && worm(&world, id).health == HEALTH - 40);

    // Never below 0.
    for _ in 0..4 {
        let [x, y] = body(&world, id).at;
        world.tick(&[Input::Explode { at: [x, y + ONE], size: 100 }]);
    }
    assert_eq!(worm(&world, id).health, 0);
}

/// Their masks are as high as a step that is just climbed.
#[test]
fn walks_over_another() {
    let (mut world, a) = standing(floor, 500);
    let b = world.spawn_worm(at(530, 550)).unwrap();
    let mut top = i32::MAX;
    for _ in 0..140 {
        world.tick(&[act(a, Act::Right)]);
        top = top.min(body(&world, a).at[1] >> 16);
    }
    assert_eq!((top, body(&world, b).at), (577, at(530, 593)));
    assert!(body(&world, a).at[0] > at(540, 0)[0]);
}

#[test]
fn a_thrown_worm_takes_another_along() {
    let (mut world, a) = standing(floor, 500);
    let b = world.spawn_worm(at(530, 550)).unwrap();
    world.tick(&[Input::Explode { at: at(465, 593), size: 30 }]);
    assert_eq!([a, b].map(|id| worm(&world, id).state), [State::Tumbling, State::Standing]);
    until(&mut world, 60, |w| body(w, b).speed[0] > 0x8000);
    assert!(matches!(worm(&world, b).state, State::Sliding | State::Tumbling));
    assert_eq!(world.bodies().iter().map(|b| b.id).collect::<Vec<_>>(), [a, b]);
    until(&mut world, 600, |w| [a, b].iter().all(|&id| worm(w, id).state == State::Standing));
    assert_eq!(worm(&world, b).health, HEALTH);
}

#[test]
fn drowns() {
    let (mut world, id) = standing(floor, 500);
    world.water = 580;
    world.tick(&[]);
    assert_eq!((worm(&world, id).state, worm(&world, id).health), (State::Drowning, 0));
    until(&mut world, 1000, |w| w.bodies().is_empty());
}

#[test]
fn aims_in_steps() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[act(id, Act::Up)]);
    assert_eq!((worm(&world, id).state, worm(&world, id).aim), (State::Aiming, 0x8200));
    for _ in 0..100 {
        world.tick(&[act(id, Act::Up)]);
    }
    assert_eq!((worm(&world, id).aim, worm(&world, id).direction(ONE)), (ONE, [0, -ONE]));
    assert_eq!([0x8000, 0].map(|aim| worm(&world, id).direction(aim)), [[ONE, 0], [0, ONE]]);
    for _ in 0..200 {
        world.tick(&[act(id, Act::Down)]);
    }
    assert_eq!(worm(&world, id).aim, 0);
}

#[test]
fn raises_the_weapon_when_idle() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[Input::Select(id)]);
    assert_eq!(until(&mut world, 60, |w| worm(w, id).state == State::Aiming), 24);
    for _ in 0..40 {
        world.tick(&[]);
    }
    assert_eq!(worm(&world, id).anim.id, 0x24c);
    world.tick(&[Input::Select(0)]);
    assert_eq!(until(&mut world, 60, |w| worm(w, id).anim.id == 0xc4), 21);
}

#[test]
fn throws() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[act(id, Act::Fuse(1000)), act(id, Act::Fire)]);
    for _ in 0..9 {
        world.tick(&[]);
    }
    assert_eq!((worm(&world, id).state, worm(&world, id).power), (State::Charging, 10 * 0x369));
    world.tick(&[act(id, Act::Release)]);
    assert_eq!((worm(&world, id).state, world.bodies().len()), (State::Firing, 1));
    world.tick(&[]);
    assert_eq!((worm(&world, id).state, world.bodies().len()), (State::Thrown, 2));
    let grenade = world.bodies()[1].clone();
    assert_eq!((grenade.at, grenade.speed), (at(500, 593), [10 * 0x369 * 24, 0]));
    // It leaves its thrower alone, and its fuse starts a tick later.
    world.tick(&[]);
    assert_eq!(world.bodies()[1].at, [at(500, 0)[0] + grenade.speed[0], 593 * ONE + 0x3d70]);
    assert_eq!(until(&mut world, 10, |w| worm(w, id).state == State::Done), 5);
    let mut events = Vec::new();
    for _ in 0..45 {
        assert_eq!(events, []);
        events = world.tick(&[]);
    }
    let [Event::Explosion { size: 50, .. }] = events[..] else { panic!("{events:?}") };
}

#[test]
fn full_power_fires() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[act(id, Act::Fire)]);
    assert_eq!(until(&mut world, 100, |w| worm(w, id).state == State::Firing), 75);
    assert_eq!(worm(&world, id).power, ONE);
    assert_eq!(until(&mut world, 5, |w| w.bodies().len() == 2), 2);
}

#[test]
fn a_grenade_bounces_off_a_standing_worm() {
    let (mut world, id) = standing(floor, 500);
    let angle = 0x4000;
    world.tick(&[Input::Throw(Throw { at: at(450, 590), angle, power: 0x4000, fuse: 5000, bounce: 30 })]);
    let turned = until(&mut world, 20, |w| w.bodies()[1].speed[0] < 0);
    assert_eq!((turned, world.bodies()[1].at[0] >> 16), (8, 492));
    assert_eq!((worm(&world, id).state, body(&world, id).at), (State::Standing, at(500, 593)));
}

#[test]
fn slides_over_a_bump() {
    for (height, over) in [(1, true), (3, false)] {
        let (mut world, id) = standing(move |x, y| y >= 600 - if (540..600).contains(&x) { height } else { 0 }, 500);
        // Moving low and fast.
        world.tick(&[Input::Explode { at: at(470, 593), size: 30 }]);
        let mut turned = false;
        for _ in 0..200 {
            world.tick(&[]);
            turned |= body(&world, id).speed[0] < 0;
        }
        assert_eq!((turned, body(&world, id).at[0] > at(545, 0)[0]), (!over, over), "{height}");
    }
}

#[test]
fn the_same_input_gives_the_same_state() {
    let run = || {
        let mut world = world(|x, y| y >= 600 + x % 97 / 20);
        let ids: Vec<u32> = (0..4).map(|n| world.spawn_worm(at(400 + 60 * n, 550)).unwrap()).collect();
        for tick in 0..3000 {
            let id = ids[tick / 300 % 4];
            let key = match tick % 300 {
                0 => vec![Input::Select(id)],
                1..60 => vec![act(id, Act::Right)],
                60 => vec![act(id, Act::Jump)],
                130..140 => vec![act(id, Act::Up)],
                150 => vec![act(id, Act::Fuse(2000)), act(id, Act::Fire)],
                165 => vec![act(id, Act::Release)],
                _ => vec![],
            };
            world.tick(&key);
        }
        (world.bodies().to_vec(), world.seed())
    };
    let (a, b) = (run(), run());
    assert!(a.0.iter().any(|b| b.worm().is_some_and(|w| w.health < HEALTH)));
    assert_eq!(a, b);
}
