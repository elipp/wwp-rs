use land::Land;
use land::mask::Mask;
use loader::img::Img;
use loader::pixels::{Palette, Pixels};
use physics::body::{Body, layer};
use physics::fixed::ONE;
use physics::missile::Throw;
use physics::shape::Shape;
use physics::weapon::Weapon;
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

/// From `scripts/re/py/worm.py`.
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
    world.tick(&[act(id, Act::Choose(Weapon::Grenade)), Input::Select(id)]);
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
    world.tick(&[act(id, Act::Choose(Weapon::Grenade)), act(id, Act::Fuse(1000)), act(id, Act::Fire)]);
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
    let throw = Throw { weapon: Weapon::Grenade, at: at(450, 590), angle, power: 0x4000, fuse: 5000, bounce: 30, target: [0; 2] };
    world.tick(&[Input::Throw(throw)]);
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
                0 => vec![act(id, Act::Choose(Weapon::Grenade)), Input::Select(id)],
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

fn missiles(world: &World) -> usize {
    world.bodies().iter().filter(|b| b.worm().is_none()).count()
}

#[test]
fn a_bazooka_bursts_on_a_worm_and_does_not_bump_it() {
    let (mut hit, id) = standing(floor, 500);
    let throw =
        Throw { weapon: Weapon::Bazooka, at: at(450, 590), angle: 0x4000, power: 0x4000, fuse: 5000, bounce: 30, target: [0; 2] };
    hit.tick(&[Input::Throw(throw)]);
    let mut ticks = 1;
    let center = loop {
        ticks += 1;
        // The burst is in the tick of the hit: until then it is on its way.
        let x = body(&hit, hit.bodies()[1].id).at[0];
        if let [Event::Explosion { at, size: 50, .. }] = hit.tick(&[])[..] {
            assert!(at[0] > x && at[0] >> 16 == 493, "{at:?}");
            break at;
        }
        assert!(ticks < 20);
    };
    assert_eq!(missiles(&hit), 0);
    // As from the blast alone.
    let (mut blasted, _) = standing(floor, 500);
    for _ in 1..ticks {
        blasted.tick(&[]);
    }
    blasted.tick(&[Input::Explode { at: center, size: 50 }]);
    let [a, b] = [&hit, &blasted].map(|w| (body(w, id).at, body(w, id).speed, worm(w, id).state, worm(w, id).health));
    assert_eq!(a, b);
    assert!(a.3 < HEALTH);
}

/// Fires at once, with next to no power; the events of the shot's tick.
fn fire(world: &mut World, id: u32) -> Vec<Event> {
    world.tick(&[act(id, Act::Fire), act(id, Act::Release)]);
    world.tick(&[])
}

#[test]
fn a_bazooka_starts_14_px_ahead_and_not_in_something() {
    for (aim, by) in [(0, [14, 0]), (64, [0, -14])] {
        let (mut world, id) = standing(floor, 500);
        for _ in 0..aim {
            world.tick(&[act(id, Act::Up)]);
        }
        assert_eq!(fire(&mut world, id), []);
        assert_eq!(world.bodies()[1].at, at(500 + by[0], 593 + by[1]));
    }
    let wall = |x: i32, y: i32| y >= 600 || x >= 512;
    let (mut world, id) = standing(wall, 500);
    assert_eq!((fire(&mut world, id).len(), missiles(&world)), (1, 0));
    assert!(matches!(worm(&world, id).state, State::Tumbling | State::Flying) && worm(&world, id).health < HEALTH);
    // Only land keeps a grenade from starting.
    for (weapon, bursts) in [(Weapon::Bazooka, true), (Weapon::Grenade, false)] {
        let (mut world, id) = standing(floor, 500);
        world.spawn_worm(at(516, 550)).unwrap();
        world.tick(&[act(id, Act::Choose(weapon))]);
        assert_eq!((fire(&mut world, id).len(), missiles(&world)), (bursts as usize, !bursts as usize), "{weapon:?}");
    }
}

#[test]
fn choosing_raises_the_weapon_of_one_that_stands() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[Input::Select(id)]);
    assert_eq!(worm(&world, id).weapon, Weapon::Bazooka);
    for (weapon, raise, hold) in [
        (Weapon::Grenade, 0x145, 0x24c),
        (Weapon::Bazooka, 0x1c0, 0x219),
        (Weapon::ClusterBomb, 0x148, 0x24f),
        (Weapon::BananaBomb, 0x14b, 0x252),
        (Weapon::PetrolBomb, 0x14e, 0x255),
        (Weapon::HolyHandGrenade, 0x151, 0x258),
        (Weapon::HomingMissile, 0x1c6, 0x21f),
        (Weapon::HomingPigeon, 0x1c6, 0x21f),
        (Weapon::Mortar, 0x1c0, 0x219),
        (Weapon::Shotgun, 0x1f7, 0x22b),
        (Weapon::Handgun, 0x200, 0x23a),
        (Weapon::Uzi, 0x1f4, 0x240),
        (Weapon::Minigun, 0x203, 0x246),
    ] {
        // Standing, then with the other in its hand.
        world.tick(&[act(id, Act::Choose(weapon))]);
        assert_eq!((worm(&world, id).state, worm(&world, id).anim.id), (State::Aiming, raise));
        until(&mut world, 30, |w| worm(w, id).anim.id == hold);
    }
    walk(&mut world, id, 10);
    world.tick(&[act(id, Act::Right), act(id, Act::Choose(Weapon::Grenade))]);
    assert_eq!((worm(&world, id).state, worm(&world, id).weapon), (State::Walking, Weapon::Grenade));
    world.tick(&[]);
    assert_eq!(worm(&world, id).state, State::Standing);
}

#[test]
fn the_launcher_stays_in_hand_after_the_shot() {
    let (mut world, id) = standing(floor, 500);
    for _ in 0..20 {
        world.tick(&[act(id, Act::Up)]);
    }
    // Far from it.
    world.tick(&[act(id, Act::Fire)]);
    until(&mut world, 100, |w| missiles(w) == 1);
    assert_eq!((worm(&world, id).state, worm(&world, id).anim.id), (State::Thrown, 0x219));
    // No longer.
    world.tick(&[]);
    assert_eq!(worm(&world, id).state, State::Done);
    world.tick(&[act(id, Act::Choose(Weapon::Grenade))]);
    assert_eq!(worm(&world, id).weapon, Weapon::Bazooka);
    let mut ids = Vec::new();
    for _ in 0..60 {
        world.tick(&[]);
        ids.push(worm(&world, id).anim.id);
    }
    ids.dedup();
    assert_eq!(ids, [0x219, 0x5c0, 0xc4]);
}

/// 0x41eb80, 0x4206e0.
#[test]
fn a_mortar_is_not_aimed_straight_up() {
    let (mut world, id) = standing(floor, 500);
    world.tick(&[Input::Select(id)]);
    for _ in 0..70 {
        world.tick(&[act(id, Act::Up)]);
    }
    assert_eq!(worm(&world, id).aim, ONE);
    world.tick(&[act(id, Act::Choose(Weapon::Mortar))]);
    assert_eq!(worm(&world, id).aim, 0xfc00);
    world.tick(&[act(id, Act::Up)]);
    assert_eq!(worm(&world, id).aim, 0xfc00);
}

/// A mortar's own blast hurts but does not push; its clusters come back from the ground.
#[test]
fn a_mortar_scatters_upward() {
    let (mut world, id) = standing(floor, 500);
    let throw = Throw { weapon: Weapon::Mortar, at: at(520, 560), angle: 0x8000, power: ONE, fuse: 0, bounce: 30, target: [0; 2] };
    world.tick(&[Input::Throw(throw)]);
    until(&mut world, 10, |w| missiles(w) == 5);
    assert!(world.bodies()[1..].iter().all(|b| b.speed[1] < 0));
    let hurt = worm(&world, id);
    assert!(hurt.health < HEALTH && hurt.health >= HEALTH - 15);
    assert_eq!(body(&world, id).speed, [0, 0]);
}

#[test]
fn a_mortar_fires_at_full_power_at_once() {
    for charges in [false, true] {
        let (mut world, id) = standing(floor, 500);
        world.charge_all = charges;
        world.tick(&[Input::Select(id), act(id, Act::Choose(Weapon::Mortar))]);
        world.tick(&[act(id, Act::Fire)]);
        assert_eq!(worm(&world, id).state == State::Charging, charges);
        let ticks = until(&mut world, 100, |w| missiles(w) == 1);
        assert_eq!((ticks == 1, world.bodies()[1].speed), (!charges, [24 * ONE, 0]));
    }
}

/// Under a roof, the rope up, held by it.
fn hanging(x: i32) -> (World, u32) {
    let (mut world, id) = standing(|_, y| y >= 600 || (380..400).contains(&y), x);
    world.tick(&[Input::Select(id), act(id, Act::Choose(Weapon::NinjaRope))]);
    until(&mut world, 60, |w| worm(w, id).anim.id == 0x225);
    for _ in 0..64 {
        world.tick(&[act(id, Act::Up)]);
    }
    assert_eq!(worm(&world, id).aim, ONE);
    world.tick(&[act(id, Act::Fire)]);
    assert_eq!((worm(&world, id).state, worm(&world, id).anim.id), (State::Roping, 0x228));
    // 193 px, 20 a tick.
    assert_eq!(until(&mut world, 30, |w| worm(w, id).state == State::Hanging), 9);
    (world, id)
}

#[test]
fn the_rope_holds_reels_and_swings() {
    let (mut world, id) = hanging(500);
    assert_eq!((body(&world, id).layer, worm(&world, id).anim.id), (layer::ROPED, 0x9e));
    for _ in 0..20 {
        world.tick(&[act(id, Act::Up)]);
    }
    let y = body(&world, id).at[1] >> 16;
    assert!((505..=520).contains(&y), "{y}");
    for _ in 0..5 {
        world.tick(&[act(id, Act::Down)]);
    }
    assert!((19..=21).contains(&((body(&world, id).at[1] >> 16) - y)));
    let mut far = 0;
    for _ in 0..60 {
        world.tick(&[act(id, Act::Right)]);
        far = far.max((body(&world, id).at[0] >> 16) - 500);
        assert_eq!(worm(&world, id).state, State::Hanging);
    }
    assert!(far > 30, "{far}");
}

#[test]
fn it_lets_go_and_shoots_again() {
    let (mut world, id) = hanging(500);
    for _ in 0..25 {
        world.tick(&[act(id, Act::Up)]);
    }
    for _ in 0..15 {
        world.tick(&[act(id, Act::Right)]);
    }
    // Three more are all.
    for _ in 0..3 {
        world.tick(&[act(id, Act::Jump)]);
        assert_eq!(worm(&world, id).state, State::LetGo);
        assert!(body(&world, id).rope.is_none());
        // Of the key that let go.
        world.tick(&[act(id, Act::Release)]);
        assert_eq!(worm(&world, id).state, State::LetGo);
        world.tick(&[act(id, Act::Fire)]);
        until(&mut world, 30, |w| worm(w, id).state == State::Hanging);
    }
    world.tick(&[act(id, Act::Jump)]);
    world.tick(&[act(id, Act::Fire)]);
    assert!(!worm(&world, id).hook.flying);
    until(&mut world, 200, |w| worm(w, id).state != State::LetGo);
    until(&mut world, 400, |w| worm(w, id).state == State::Standing);
}

#[test]
fn a_jumping_worm_shoots_the_rope_and_a_miss_changes_nothing() {
    let (mut world, id) = standing(|_, y| y >= 600 || (380..400).contains(&y), 500);
    world.tick(&[Input::Select(id), act(id, Act::Choose(Weapon::NinjaRope)), act(id, Act::JumpUp)]);
    until(&mut world, 40, |w| worm(w, id).state == State::Jumping);
    // Its lowest aim, level: nothing there.
    world.tick(&[act(id, Act::Fire)]);
    assert!(worm(&world, id).hook.flying && worm(&world, id).state == State::Jumping);
    until(&mut world, 30, |w| !worm(w, id).hook.flying);
    until(&mut world, 200, |w| worm(w, id).state == State::Standing);
}

/// On a cliff `deep` px high, the bungee chosen, walked off to the right.
fn off_a_cliff(deep: i32) -> (World, u32) {
    let mut world = world(move |x, y| y >= 300 + if x < 500 { 0 } else { deep });
    let id = world.spawn_worm(at(480, 280)).unwrap();
    world.tick(&[Input::Select(id), act(id, Act::Choose(Weapon::Bungee))]);
    // Never in hand, and no fire.
    for k in 0..60 {
        let fire = act(id, Act::Fire);
        world.tick(if k == 40 { std::slice::from_ref(&fire) } else { &[] });
        assert_eq!((worm(&world, id).state, worm(&world, id).anim.id), (State::Standing, 0xc4));
    }
    for _ in 0..200 {
        world.tick(&[act(id, Act::Right)]);
        if !matches!(worm(&world, id).state, State::Standing | State::Walking) {
            break;
        }
    }
    (world, id)
}

#[test]
fn the_bungee_springs_off_a_cliff() {
    let (mut world, id) = off_a_cliff(250);
    assert_eq!((worm(&world, id).state, worm(&world, id).anim.id), (State::Bouncing, 0x9d));
    assert_eq!(body(&world, id).layer, layer::ROPED);
    let anchor = body(&world, id).rope.as_ref().unwrap().anchor[1] >> 16;
    let mut lowest = 0;
    for _ in 0..1500 {
        world.tick(&[]);
        lowest = lowest.max((body(&world, id).at[1] >> 16) - anchor);
        assert_eq!((worm(&world, id).state, worm(&world, id).health), (State::Bouncing, HEALTH));
    }
    // 7 / 8 of some 250 px, less 50: below it first, then to rest there.
    let rests = (body(&world, id).at[1] >> 16) - anchor;
    assert!((150..180).contains(&rests) && lowest > rests, "{rests} {lowest}");
    world.tick(&[act(id, Act::Jump)]);
    assert_eq!((worm(&world, id).state, body(&world, id).rope.is_none()), (State::LetGo, true));
    until(&mut world, 400, |w| worm(w, id).state == State::Standing);
}

#[test]
fn a_shallow_drop_needs_no_bungee() {
    let (mut world, id) = off_a_cliff(100);
    assert_eq!((worm(&world, id).state, body(&world, id).rope.is_none()), (State::Falling, true));
    until(&mut world, 200, |w| worm(w, id).state == State::Standing);
}

#[test]
fn a_blast_at_the_rope_cuts_it() {
    let (mut world, id) = hanging(500);
    world.tick(&[Input::Explode { at: at(515, 440), size: 10 }]);
    // Not at the worm.
    assert_eq!((worm(&world, id).state, worm(&world, id).health), (State::LetGo, HEALTH));
    let (mut world, id) = hanging(500);
    world.tick(&[Input::Explode { at: at(560, 440), size: 10 }]);
    assert_eq!(worm(&world, id).state, State::Hanging);
}

#[test]
fn a_missile_leaves_the_rope_as_the_worm_goes() {
    let (mut world, id) = hanging(500);
    for _ in 0..20 {
        world.tick(&[act(id, Act::Up)]);
    }
    for _ in 0..12 {
        world.tick(&[act(id, Act::Right)]);
    }
    world.tick(&[act(id, Act::Choose(Weapon::Grenade))]);
    world.tick(&[act(id, Act::Fire)]);
    assert_eq!((worm(&world, id).state, world.bodies().len()), (State::Hanging, 2));
    let [worm, missile] = [0, 1].map(|i| world.bodies()[i].speed);
    assert!((0..2).all(|k| (worm[k] - missile[k]).abs() < 0x100), "{worm:?} {missile:?}");
}

/// On a cliff 380 px high, the parachute chosen, jumps off to the right; until `done`.
fn off_with_a_parachute(done: impl Fn(&World, u32) -> bool) -> (World, u32) {
    let mut world = world(|x, y| y >= if x < 500 { 220 } else { 600 });
    let id = world.spawn_worm(at(490, 200)).unwrap();
    world.tick(&[Input::Select(id), act(id, Act::Choose(Weapon::Parachute))]);
    // No fire where it stands.
    world.tick(&[act(id, Act::Fire)]);
    assert_eq!(worm(&world, id).state, State::Standing);
    world.tick(&[act(id, Act::Jump)]);
    until(&mut world, 200, |w| done(w, id));
    (world, id)
}

#[test]
fn the_parachute_opens_by_itself_and_lands_softly() {
    let (mut world, id) = off_with_a_parachute(|w, id| worm(w, id).state == State::Gliding);
    assert_eq!((worm(&world, id).anim.id, body(&world, id).layer), (0x12a, layer::WORM));
    world.wind = 0x1000;
    let x = body(&world, id).at[0];
    for _ in 0..60 {
        world.tick(&[]);
    }
    // Gravity against a fifth off a tick.
    assert_eq!((worm(&world, id).anim.id, worm(&world, id).state), (0x12b, State::Gliding));
    let [vx, vy] = body(&world, id).speed;
    assert!((0xe000..0xf800).contains(&vy) && vx > 0x3000 && body(&world, id).at[0] > x, "{vx:#x} {vy:#x}");
    world.tick(&[act(id, Act::Left)]);
    assert!(body(&world, id).speed[0] < vx);
    until(&mut world, 600, |w| worm(w, id).state == State::Landing);
    assert_eq!(worm(&world, id).anim.id, 0x12c);
    until(&mut world, 50, |w| worm(w, id).state == State::Standing);
    assert_eq!((worm(&world, id).health, body(&world, id).wind, body(&world, id).air_drag), (HEALTH, 0, ONE));
}

#[test]
fn the_parachute_opens_by_fire_in_a_jump_and_jump_lets_go() {
    let (mut world, id) = off_with_a_parachute(|w, id| worm(w, id).state == State::Jumping);
    world.tick(&[act(id, Act::Fire)]);
    assert_eq!(worm(&world, id).state, State::Gliding);
    world.tick(&[act(id, Act::Jump)]);
    assert_eq!((worm(&world, id).state, body(&world, id).air_drag), (State::Falling, ONE));
}
