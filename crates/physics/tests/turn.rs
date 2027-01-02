use land::Land;
use land::mask::Mask;
use loader::img::Img;
use loader::pixels::{Palette, Pixels};
use physics::body::{Body, Kind};
use physics::fixed::ONE;
use physics::missile::Throw;
use physics::shape::{self, Shape};
use physics::supply::{Crate, Drop, Goods, Sort};
use physics::turn::{Game, Message, Scheme, Sudden};
use physics::weapon::{Stock, Weapon};
use physics::world::{Event, GRAVITY, Input, World};
use physics::worm::{Act, HEALTH, State, Worm};

const WIDTH: usize = 1920;
const HEIGHT: usize = 700;

/// A floor at y 600, water at the map's bottom; every worm is 9x16.
fn game_at(scheme: Scheme, seed: u32, teams: &[&[i32]]) -> Game {
    game_under(0, scheme, seed, teams)
}

/// With a roof of `roof` px from y 400 on, with gaps.
fn game_under(roof: usize, scheme: Scheme, seed: u32, teams: &[&[i32]]) -> Game {
    let mut image = Img { palette: Palette(vec![[0, 9, 0]]), pixels: Pixels::new(WIDTH, HEIGHT) };
    image.pixels.data[600 * WIDTH..].fill(1);
    for (i, pixel) in image.pixels.data[400 * WIDTH..][..roof * WIDTH].iter_mut().enumerate() {
        *pixel = (i % WIDTH % 200 < 160) as u8;
    }
    let soil = Img { palette: Palette::default(), pixels: Pixels::new(256, 256) };
    let grenade = Shape::full(7, 5, [3, 2]);
    let mut worm = Mask::new(9, 16);
    (0..16 * 9).for_each(|i| worm.set(i % 9, i / 9, true));
    let mut shapes = vec![grenade; 18];
    shapes[shape::WORM] = Shape { mask: worm, origin: [4, 9] };
    shapes[shape::PUNCHED] = Shape::full(19, 23, [9, 14]);
    shapes[shape::DRILLED] = Shape::full(19, 26, [9, 11]);
    shapes[shape::TORCHED..].fill(Shape::full(18, 19, [13, 12]));
    shapes[shape::TORCHED + 3..].fill(Shape::full(18, 19, [4, 12]));
    let mut world = World::new(Land::new(&image, &soil, [0; 4]), shapes, HEIGHT as i32, seed);
    let mut spawn = |&x: &i32| world.spawn_worm([x * ONE, 550 * ONE]).unwrap();
    let teams: Vec<Vec<u32>> = teams.iter().map(|t| t.iter().map(&mut spawn).collect()).collect();
    Game::new(world, scheme, &teams)
}

fn game(teams: &[&[i32]]) -> Game {
    game_at(quick(), 0, teams)
}

/// No hot-seat pause, all weapons.
fn quick() -> Scheme {
    Scheme { hot_seat: 0, stock: Stock::unlimited(), ..Scheme::default() }
}

fn body(game: &Game, id: u32) -> Option<&Body> {
    game.world.bodies().iter().find(|b| b.id == id)
}

fn worm(game: &Game, id: u32) -> &Worm {
    body(game, id).unwrap().worm().unwrap()
}

fn active(game: &Game) -> u32 {
    game.active().unwrap().worm
}

fn act(game: &mut Game, act: Act) {
    let id = active(game);
    game.tick(&[Input::Worm { id, act }]);
}

/// Ticks until `done`, that one included.
#[track_caller]
fn until(game: &mut Game, most: i32, done: impl Fn(&Game) -> bool) -> i32 {
    for n in 1..=most {
        game.tick(&[]);
        if done(game) {
            return n;
        }
    }
    panic!("not in {most} ticks: {:?} {:?}", game.active(), game.world.bodies());
}

#[track_caller]
fn begin(game: &mut Game) -> u32 {
    until(game, 4000, |g| g.active().is_some());
    active(game)
}

/// Damages without a turn; `size` at 10 px below its middle.
fn blast(game: &mut Game, id: u32, size: i32) {
    let [x, y] = body(game, id).unwrap().at;
    game.tick(&[Input::Explode { at: [x, y + 10 * ONE], size }]);
}

fn kill(game: &mut Game, id: u32) {
    for _ in 0..4 {
        blast(game, id, 100);
    }
}

fn graves(game: &Game) -> usize {
    game.world.bodies().iter().filter(|b| matches!(b.kind, Kind::Grave(_))).count()
}

#[test]
fn teams_and_worms_in_order() {
    let scheme = Scheme { turn: 1, ..quick() };
    let mut game = game_at(scheme, 0, &[&[200, 1000], &[400, 1200], &[600]]);
    let mut order = Vec::new();
    for _ in 0..8 {
        order.push(begin(&mut game));
        assert!(worm(&game, active(&game)).selected);
        // The first tick is spent waiting.
        assert!((50..=51).contains(&until(&mut game, 400, |g| g.active().is_none())));
    }
    assert_eq!(order, [1, 3, 5, 2, 4, 5, 1, 3]);
}

#[test]
fn dead_ones_are_skipped() {
    let mut game = game_at(Scheme { turn: 1, ..quick() }, 0, &[&[200, 1000], &[600], &[1500]]);
    begin(&mut game);
    kill(&mut game, 2);
    kill(&mut game, 3);
    until(&mut game, 3000, |g| g.teams[0].worms[1].gone && g.teams[1].worms[0].gone);
    let order = [0; 4].map(|_| {
        until(&mut game, 3000, |g| g.active().is_none());
        begin(&mut game)
    });
    assert!(order.windows(2).all(|w| w[0] != w[1]) && order.iter().all(|id| [1, 4].contains(id)), "{order:?}");
}

#[test]
fn only_the_active_one_obeys() {
    let mut game = game(&[&[200], &[600]]);
    let id = begin(&mut game);
    let other = 3 - id;
    let from = [id, other].map(|id| body(&game, id).unwrap().at[0]);
    for _ in 0..20 {
        game.tick(&[id, other].map(|id| Input::Worm { id, act: Act::Right }));
    }
    let to = [id, other].map(|id| body(&game, id).unwrap().at[0]);
    assert!(to[0] > from[0] && to[1] == from[1]);
}

#[test]
fn the_hot_seat_pause_holds_the_clock() {
    let mut game = game_at(Scheme::default(), 0, &[&[200], &[600]]);
    begin(&mut game);
    assert!(game.pause() > 4000);
    assert_eq!(until(&mut game, 400, |g| g.clock() < 45_000), 250);
    assert_eq!(game.pause(), 0);
    let mut game = game_at(Scheme::default(), 0, &[&[200], &[600]]);
    begin(&mut game);
    act(&mut game, Act::Right);
    assert_eq!((game.clock(), game.pause()), (45_000 - 20, 0));
}

/// Throws to the right; the tick after `State::Done`.
fn throw(game: &mut Game, fuse: i32, ticks: usize) {
    act(game, Act::Choose(Weapon::Grenade));
    act(game, Act::Fuse(fuse));
    act(game, Act::Fire);
    for _ in 0..ticks {
        game.tick(&[]);
    }
    act(game, Act::Release);
    until(game, 20, |g| g.retreat() > 0);
}

#[test]
fn the_shot_stops_the_clock_and_leaves_a_retreat() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Grenade));
    act(&mut game, Act::Fuse(5000));
    act(&mut game, Act::Fire);
    let clock = game.clock();
    assert!(clock < 45_000 && worm(&game, id).state == State::Charging);
    for _ in 0..30 {
        game.tick(&[]);
    }
    act(&mut game, Act::Release);
    until(&mut game, 20, |g| g.retreat() > 0);
    assert_eq!((game.clock(), game.retreat()), (clock, 3000));
    // No second one, but it walks.
    act(&mut game, Act::Fire);
    assert_eq!(worm(&game, id).state, State::Standing);
    let from = body(&game, id).unwrap().at[0];
    let mut ticks = 1;
    while game.retreat() > 0 {
        act(&mut game, Act::Left);
        ticks += 1;
    }
    assert_eq!((ticks, game.clock()), (150, clock));
    let to = body(&game, id).unwrap().at[0];
    assert!(to < from);
    // The grenade is waited for, the worm has lost control.
    act(&mut game, Act::Left);
    assert_eq!(body(&game, id).unwrap().at[0], to);
    assert_eq!(active(&game), id);
    until(&mut game, 200, |g| g.active().is_none());
    assert!(!game.world.bodies().iter().any(|b| matches!(b.kind, Kind::Missile(_))));
    assert_ne!(begin(&mut game), id);
}

#[test]
fn being_hit_by_its_own_ends_the_turn() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    for _ in 0..64 {
        act(&mut game, Act::Up);
    }
    throw(&mut game, 1000, 2);
    until(&mut game, 100, |g| worm(g, id).health < HEALTH);
    // In the same tick, in the middle of the retreat.
    assert!(game.active().is_none());
    // The label waits for all to rest.
    assert_eq!(worm(&game, id).shown, HEALTH);
    until(&mut game, 1500, |g| worm(g, id).number.is_some());
    let shown = worm(&game, id);
    assert_eq!((shown.shown, shown.number.unwrap().0), (shown.health, HEALTH - shown.health));
    assert_eq!(until(&mut game, 100, |g| worm(g, id).number.is_none()), 72);
    assert_eq!(begin(&mut game), 3 - id);
    // Of the other team's, which is unhurt.
    let [hurt, full] = [0, 1].map(|t| game.teams[t].health());
    assert_eq!([0, 1].map(|t| game.teams[t].bar), [hurt * 65536 / full, 65536]);
}

#[test]
fn the_clock_does_not_end_a_charge() {
    let mut game = game_at(Scheme { turn: 1, ..quick() }, 0, &[&[200], &[1700]]);
    let id = begin(&mut game);
    until(&mut game, 60, |g| g.clock() == 20);
    act(&mut game, Act::Fire);
    until(&mut game, 100, |g| worm(g, id).state == State::Thrown);
    assert_eq!((active(&game), game.clock()), (id, 20));
    until(&mut game, 20, |g| g.retreat() > 0);
}

#[test]
fn damage_to_others_is_settled_within_the_turn() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    blast(&mut game, 3 - id, 20);
    until(&mut game, 1500, |g| worm(g, 3 - id).number.is_some());
    assert_eq!(active(&game), id);
    let from = body(&game, id).unwrap().at[0];
    act(&mut game, Act::Right);
    assert_eq!(body(&game, id).unwrap().at[0], from);
    let clock = game.clock();
    until(&mut game, 300, |g| g.clock() < clock);
    act(&mut game, Act::Right);
    act(&mut game, Act::Right);
    assert_eq!(worm(&game, id).state, State::Walking);
}

/// Ids in the order they went.
fn gone(game: &mut Game, ticks: usize) -> Vec<u32> {
    let mut gone = Vec::new();
    for _ in 0..ticks {
        game.tick(&[]);
        for w in game.teams.iter().flat_map(|t| &t.worms).filter(|w| w.gone) {
            if !gone.contains(&w.id) {
                gone.push(w.id);
            }
        }
        // One at a time.
        let dying = |b: &&Body| b.worm().is_some_and(|w| w.state == State::Dying);
        assert!(game.world.bodies().iter().filter(dying).count() <= 1);
    }
    gone
}

#[test]
fn the_leftmost_dies_first() {
    let mut game = game_at(Scheme { health: 1, ..quick() }, 0, &[&[200], &[1500], &[600], &[1000]]);
    begin(&mut game);
    for id in [2, 4, 3] {
        blast(&mut game, id, 10);
        assert_eq!(worm(&game, id).health, 0);
    }
    assert_eq!(gone(&mut game, 1500), [3, 4, 2]);
    assert_eq!(graves(&game), 3);
}

#[test]
fn a_death_kills_the_next() {
    let mut game = game_at(Scheme { health: 10, ..quick() }, 0, &[&[200], &[1500], &[1000], &[600]]);
    begin(&mut game);
    for _ in 0..3 {
        blast(&mut game, 4, 14);
    }
    until(&mut game, 1500, |g| worm(g, 4).state == State::Standing);
    // Beside 3, which is unhurt.
    game.tick(&[Input::Worm { id: 4, act: Act::Place([980 * ONE, 590 * ONE]) }]);
    assert_eq!((worm(&game, 3).health, worm(&game, 4).health), (10, 0));
    assert_eq!(gone(&mut game, 1500), [4, 3]);
    assert_eq!((worm(&game, 1).health, worm(&game, 2).health, graves(&game)), (10, 10, 2));
}

#[test]
fn a_turn_starts_when_all_rests() {
    let mut game = game(&[&[200, 500], &[600], &[1700]]);
    begin(&mut game);
    blast(&mut game, 1, 60);
    kill(&mut game, 3);
    assert!(game.active().is_none());
    begin(&mut game);
    let settled = |b: &Body| !b.moving() && b.worm().is_none_or(|w| w.health > 0 && w.damage == 0);
    assert!(game.world.bodies().iter().all(settled));
    assert_eq!((active(&game), graves(&game)), (4, 1));
}

#[test]
fn a_death_takes_its_time_and_the_grave_hops() {
    let mut game = game_at(Scheme { health: 1, ..quick() }, 0, &[&[200], &[1700], &[900]]);
    begin(&mut game);
    blast(&mut game, 3, 20);
    until(&mut game, 1500, |g| worm(g, 3).state == State::Dying);
    let at = body(&game, 3).unwrap().at;
    // The update that turned it into it was the first.
    assert_eq!(until(&mut game, 200, |g| body(g, 3).is_none()), 86);
    let grave = |g: &Game| g.world.bodies().iter().find(|b| matches!(b.kind, Kind::Grave(_))).cloned();
    let up = grave(&game).unwrap();
    assert_eq!((up.at, up.speed), (at, [0, -2 * ONE]));
    let id = up.id;
    let mut top = i32::MAX;
    for _ in 0..400 {
        game.tick(&[]);
        top = top.min(body(&game, id).unwrap().at[1]);
    }
    let down = grave(&game).unwrap();
    assert!(top < at[1] && down.at[1] > at[1] && down.at[0] == at[0] && !down.moving(), "{down:?}");
    // Another blast only lifts it.
    game.tick(&[Input::Explode { at: [at[0] - 20 * ONE, down.at[1] + 5 * ONE], size: 50 }]);
    let hit = body(&game, id).unwrap();
    assert!(hit.speed[0] == 0 && hit.speed[1] < 0, "{hit:?}");
}

#[test]
fn the_active_one_drowns() {
    let mut game = game(&[&[200, 900], &[1700]]);
    let id = begin(&mut game);
    game.tick(&[Input::Worm { id, act: Act::Place([-50 * ONE, 500 * ONE]) }]);
    until(&mut game, 300, |g| worm(g, id).state == State::Drowning);
    assert!(game.active().is_none());
    until(&mut game, 1500, |g| body(g, id).is_none());
    assert_eq!((graves(&game), game.teams[0].health()), (0, HEALTH));
    assert_eq!(begin(&mut game), 3);
}

#[test]
fn switches_before_the_first_action_only() {
    let mut game = game_at(Scheme { select: true, ..quick() }, 0, &[&[200, 900, 1100], &[1700]]);
    begin(&mut game);
    assert_eq!(game.switch(), Some(2));
    game.tick(&[Input::Select(4)]);
    assert_eq!(active(&game), 1);
    game.tick(&[Input::Select(2)]);
    assert!(active(&game) == 2 && worm(&game, 2).selected && !worm(&game, 1).selected);
    act(&mut game, Act::Up);
    assert_eq!(game.switch(), None);
}

/// 16.16 at n = 1.
const N: i32 = ONE / 35;

#[test]
fn wind_blows_toward_the_middle() {
    let sum = |x: i32| {
        let mut sum = 0;
        for seed in 0..200 {
            let mut game = game_at(quick(), seed, &[&[x], &[960]]);
            begin(&mut game);
            let wind = game.world.wind;
            assert!((-10 * ONE / 35..=10 * ONE / 35).contains(&wind));
            sum += wind / N;
        }
        sum
    };
    let sums = [100, 960, 1820].map(sum);
    assert!(sums[0] > 600 && sums[1].abs() < 400 && sums[2] < -600, "{sums:?}");
}

#[test]
fn sudden_death_within_as_many_turns_as_teams() {
    let mut seen = [0; 4];
    for seed in 0..12 {
        let scheme = Scheme { round: 1, turn: 2, sudden: Sudden::Water, ..quick() };
        let mut game = game_at(scheme, seed, &[&[200], &[900], &[1700]]);
        let mut turns = 0;
        while !game.sudden() {
            begin(&mut game);
            turns += 1;
            until(&mut game, 200, |g| g.active().is_none());
            until(&mut game, 600, |g| g.active().is_some() || g.sudden());
        }
        assert_eq!(game.round(), 0);
        seen[turns] += 1;
    }
    assert!(seen[0] == 0 && seen[1..].iter().all(|&n| n > 0), "{seen:?}");
}

#[test]
fn sudden_death_weakens_and_the_water_rises() {
    let mut game = game_at(Scheme { round: 0, turn: 1, ..quick() }, 0, &[&[200], &[1700]]);
    // At once.
    until(&mut game, 10, |g| g.sudden());
    until(&mut game, 200, |g| worm(g, 1).shown == 1 && worm(g, 2).shown == 1);
    assert_eq!(worm(&game, 1).number.unwrap().0, HEALTH - 1);
    let start = game.world.water;
    until(&mut game, 500, |g| g.world.water < start);
    let mut ticks = 1;
    let mut floods = 0;
    while game.world.water > start - 20 {
        for event in game.tick(&[]) {
            let Event::Flood(r) = event else { panic!("{event:?}") };
            assert_eq!((r.x0, r.x1), (0, WIDTH as i32));
            floods += r.y1 - r.y0;
        }
        ticks += 1;
    }
    assert!((45..=50).contains(&ticks), "{ticks}");
    assert!(floods >= 19);
    for _ in 0..20 {
        game.tick(&[]);
    }
    assert_eq!(game.world.water, start - 20);
    assert!(!game.world.land.solid(500, start - 20) && game.world.land.solid(500, start - 21));
    begin(&mut game);
    // 20 a turn; all drown in the end.
    until(&mut game, 200, |g| g.active().is_none());
    begin(&mut game);
    assert_eq!(game.world.water, start - 40);
    until(&mut game, 60_000, Game::ended);
    assert_eq!(game.message().unwrap(), Message::Draw);
}

#[test]
fn the_last_team_wins() {
    let mut game = game(&[&[200], &[1700]]);
    begin(&mut game);
    kill(&mut game, 2);
    until(&mut game, 3000, |g| matches!(g.message(), Some(Message::Won(0))));
    assert!(!game.ended() && body(&game, 2).is_none());
    assert!((150..=152).contains(&until(&mut game, 200, Game::ended)));
}

#[test]
fn without_sudden_death_the_better_team_wins() {
    let scheme = Scheme { round: 1, turn: 1, sudden: Sudden::End, ..quick() };
    let mut game = game_at(scheme, 0, &[&[200], &[1700, 1500]]);
    until(&mut game, 1000, Game::ended);
    assert_eq!(game.message().unwrap(), Message::Won(1));
}

/// Rounds of nonsense: they all end.
#[test]
fn soak() {
    for seed in 0..6u32 {
        let scheme = Scheme { round: 60, turn: 8, ..Scheme::default() };
        let mut game = game_at(scheme, seed, &[&[200, 700, 1200, 1600], &[300, 800, 1300, 1700]]);
        let mut dice = seed;
        let mut held = Act::Left;
        let mut ticks = 0;
        while !game.ended() {
            dice = dice.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
            let roll = dice >> 16;
            let mut inputs = Vec::new();
            if let Some(active) = game.active() {
                let mut act = |act| inputs.push(Input::Worm { id: active.worm, act });
                match roll % 128 {
                    0 => held = Act::Left,
                    1 => held = Act::Right,
                    2 | 3 => held = Act::Up,
                    4 => act(Act::Jump),
                    5 => act(Act::JumpUp),
                    6 => act(Act::Fire),
                    7..10 => act(Act::Release),
                    10 => act(Act::Choose(Weapon::Bazooka)),
                    11 => act(Act::Choose(Weapon::Grenade)),
                    _ => {}
                }
                act(held);
            }
            if roll % 1000 == 999 {
                let at = [(dice % 1920) as i32 * ONE, 100 * ONE];
                let weapon = Weapon::ALL[(roll / 1000 % 2) as usize];
                inputs.push(Input::Throw(Throw { weapon, at, angle: 0, power: 0, fuse: 3000, bounce: 60, target: [0; 2] }));
            }
            game.tick(&inputs);
            ticks += 1;
            assert!(ticks < 200_000, "seed {seed}");
        }
    }
}

#[test]
fn a_changed_fuse_replaces_the_text() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    assert_eq!(game.text(), Some((Message::Turn { team: 0, worm: id }, 0)));
    // One tick to begin, two in, 51 up, two out.
    assert_eq!(until(&mut game, 100, |g| g.text().is_none()), 56);

    act(&mut game, Act::Choose(Weapon::Grenade));
    act(&mut game, Act::Fuse(5000));
    let phases = [0; 3].map(|_| {
        game.tick(&[]);
        game.text().unwrap().1
    });
    assert_eq!(phases, [0x9998, ONE, ONE]);
    act(&mut game, Act::Bounce(60));
    assert_eq!(game.text(), Some((Message::Weapon { weapon: Weapon::Grenade, left: Stock::UNLIMITED, fuse: 5000, bounce: 60 }, 0)));
    assert_eq!(until(&mut game, 100, |g| g.text().is_none()), 55);
    // The same again shows, too.
    act(&mut game, Act::Bounce(60));
    assert!(game.text().is_some());
    until(&mut game, 100, |g| g.text().is_none());

    // Not after the shot.
    act(&mut game, Act::Fire);
    act(&mut game, Act::Release);
    until(&mut game, 20, |g| g.retreat() > 0);
    act(&mut game, Act::Fuse(1000));
    assert_eq!((worm(&game, id).fuse, game.text()), (5000, None));
}

#[test]
fn an_aimed_weapon_is_put_away_when_time_runs_out() {
    for way in [Act::Up, Act::Down] {
        for ticks in [1, 20, 100] {
            let mut game = game_at(Scheme { turn: 4, ..quick() }, 0, &[&[200], &[1700]]);
            let id = begin(&mut game);
            act(&mut game, Act::Choose(Weapon::Grenade));
            for _ in 0..ticks {
                act(&mut game, way);
            }
            until(&mut game, 300, |g| g.active().is_none());
            assert_eq!((worm(&game, id).state, worm(&game, id).anim.id), (State::Standing, 0x24c));
            // Level first, then away; before the next turn.
            until(&mut game, 60, |g| worm(g, id).anim.id == 0xc4);
            assert!(game.active().is_none());
        }
    }
}

#[test]
fn the_text_is_the_weapons() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    until(&mut game, 100, |g| g.text().is_none());
    // The bazooka has neither, but the values are the worm's.
    act(&mut game, Act::Fuse(5000));
    act(&mut game, Act::Bounce(60));
    assert_eq!((worm(&game, id).fuse, worm(&game, id).bounce, game.text()), (5000, 60, None));
    for weapon in [Weapon::Bazooka, Weapon::Grenade] {
        act(&mut game, Act::Choose(weapon));
        assert_eq!(game.text(), Some((Message::Weapon { weapon, left: Stock::UNLIMITED, fuse: 5000, bounce: 60 }, 0)));
    }
    until(&mut game, 100, |g| g.text().is_none());
    // By the weapon it has by then.
    let inputs = [Act::Choose(Weapon::Bazooka), Act::Choose(Weapon::Grenade), Act::Fuse(2000)];
    game.tick(&inputs.map(|act| Input::Worm { id, act }));
    assert_eq!(game.text(), Some((Message::Weapon { weapon: Weapon::Grenade, left: Stock::UNLIMITED, fuse: 2000, bounce: 60 }, 0)));
    until(&mut game, 100, |g| g.text().is_none());

    // Not after the shot, which is far from it.
    act(&mut game, Act::Fire);
    until(&mut game, 100, |g| g.retreat() > 0);
    act(&mut game, Act::Choose(Weapon::Bazooka));
    assert_eq!((worm(&game, id).weapon, worm(&game, 3 - id).weapon), (Weapon::Grenade, Weapon::Bazooka));
    assert_eq!(game.text(), None);
    // Its own, also in its next turn.
    until(&mut game, 1000, |g| g.active().is_none());
    assert_eq!(begin(&mut game), 3 - id);
    assert_eq!(worm(&game, 3 - id).weapon, Weapon::Bazooka);
    until(&mut game, 4000, |g| g.active().is_some_and(|a| a.worm == id));
    assert_eq!((worm(&game, id).weapon, worm(&game, id).state), (Weapon::Grenade, State::Standing));
}

#[test]
fn choosing_ends_the_hot_seat_pause() {
    let mut game = game_at(Scheme::default(), 0, &[&[200], &[600]]);
    begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Bazooka));
    assert_eq!(game.clock(), 45_000 - 20);
}

#[test]
fn a_bazooka_is_waited_for() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    game.world.wind = 0;
    for _ in 0..63 {
        act(&mut game, Act::Up);
    }
    act(&mut game, Act::Fire);
    until(&mut game, 100, |g| g.retreat() > 0);
    until(&mut game, 200, |g| g.retreat() == 0);
    assert_eq!(active(&game), id);
    assert!(game.world.bodies().iter().any(|b| matches!(b.kind, Kind::Missile(_))));
    until(&mut game, 300, |g| g.active().is_none());
    assert!(!game.world.bodies().iter().any(|b| matches!(b.kind, Kind::Missile(_))));
}

#[test]
fn an_unused_launcher_is_put_away() {
    let mut game = game_at(Scheme { turn: 4, ..quick() }, 0, &[&[200], &[1700]]);
    let id = begin(&mut game);
    for _ in 0..20 {
        act(&mut game, Act::Up);
    }
    until(&mut game, 300, |g| g.active().is_none());
    assert_eq!((worm(&game, id).state, worm(&game, id).anim.id), (State::Standing, 0x219));
    until(&mut game, 60, |g| worm(g, id).anim.id == 0xc4);
    assert!(game.active().is_none());
}

/// Shots of the next ticks: when, and whether they hit something.
fn shots(game: &mut Game, ticks: i32) -> Vec<(i32, bool)> {
    let mut shots = Vec::new();
    for n in 1..=ticks {
        for event in game.tick(&[]) {
            if let Event::Shot { impact, .. } = event {
                shots.push((n, impact.is_some()));
            }
        }
    }
    shots
}

/// By hand from 0x4229d0, 0x41d140, 0x41d1a0; the tick of `Act::Fire` is the first update.
#[test]
fn guns_fire_in_their_rhythm() {
    for (weapon, first, every, count) in
        [(Weapon::Handgun, 2, 30, 6), (Weapon::Uzi, 2, 6, 10), (Weapon::Minigun, 2, 4, 20), (Weapon::Shotgun, 46, 0, 1)]
    {
        let mut game = game(&[&[200], &[1700]]);
        let id = begin(&mut game);
        for _ in 0..40 {
            act(&mut game, Act::Up);
        }
        act(&mut game, Act::Choose(weapon));
        act(&mut game, Act::Fire);
        let want: Vec<_> = (0..count).map(|n| (first - 1 + n * every, false)).collect();
        assert_eq!(shots(&mut game, 250), want, "{weapon:?}");
        // The shotgun has another one.
        assert_eq!(game.retreat() == 0 && worm(&game, id).state == State::Aiming, weapon == Weapon::Shotgun, "{weapon:?}");
    }
}

#[test]
fn a_shotgun_fires_twice_and_the_damage_is_shown_between() {
    let mut game = game(&[&[200], &[260]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Shotgun));
    act(&mut game, Act::Fire);
    until(&mut game, 60, |g| worm(g, 3 - id).health < HEALTH);
    assert_eq!((worm(&game, 3 - id).health, worm(&game, 3 - id).state), (HEALTH - 25, State::Sliding));
    until(&mut game, 60, |g| worm(g, id).state == State::Aiming);
    // Not another weapon.
    act(&mut game, Act::Choose(Weapon::Bazooka));
    assert_eq!((worm(&game, id).weapon, game.retreat()), (Weapon::Shotgun, 0));
    until(&mut game, 1000, |g| worm(g, 3 - id).shown == HEALTH - 25 && worm(g, 3 - id).number.is_none());
    // Then it has control again, and may walk first.
    let mut ticks = 0;
    while worm(&game, id).state != State::Walking {
        act(&mut game, Act::Left);
        ticks += 1;
        assert!(ticks < 300, "{:?}", worm(&game, id));
    }
    act(&mut game, Act::Fire);
    assert_eq!(shots(&mut game, 50).len(), 1);
    until(&mut game, 60, |g| g.retreat() > 0);
    act(&mut game, Act::Fire);
    assert_eq!(shots(&mut game, 60), []);
    // The next turn has both again.
    until(&mut game, 1000, |g| g.active().is_none());
    until(&mut game, 4000, |g| g.active().is_some_and(|a| a.worm == id));
    act(&mut game, Act::Fire);
    until(&mut game, 100, |g| worm(g, id).state == State::Aiming);
    assert_eq!(game.retreat(), 0);
}

/// The clock takes the shot that is left.
#[test]
fn half_a_shotgun_is_lost_with_the_turn() {
    let mut game = game_at(Scheme { turn: 3, ..quick() }, 0, &[&[200], &[1700]]);
    let id = begin(&mut game);
    act(&mut game, Act::Up);
    act(&mut game, Act::Choose(Weapon::Shotgun));
    act(&mut game, Act::Fire);
    until(&mut game, 400, |g| g.active().is_none());
    assert_eq!(begin(&mut game), 3 - id);
    until(&mut game, 60, |g| worm(g, id).anim.id == 0xc4);
}

/// Every one in a turn does less: 5, 5 / 2, 5 / 3 ...; the worm is hit once a tick at most.
#[test]
fn a_minigun_hurts_less_and_less() {
    let mut game = game(&[&[200], &[260]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Minigun));
    act(&mut game, Act::Fire);
    shots(&mut game, 100);
    let lost = HEALTH - worm(&game, 3 - id).health;
    assert!((5..=12).contains(&lost), "{lost}");
}

/// Its own: it slides back, and its turn is over.
#[test]
fn a_shot_at_ones_feet_hurts() {
    let mut game = game(&[&[200], &[1700]]);
    let id = begin(&mut game);
    for _ in 0..64 {
        act(&mut game, Act::Down);
    }
    act(&mut game, Act::Choose(Weapon::Shotgun));
    act(&mut game, Act::Fire);
    until(&mut game, 60, |g| g.active().is_none());
    assert!(worm(&game, id).health < HEALTH);
    assert_eq!(begin(&mut game), 3 - id);
}

/// Up and held.
fn rope(game: &mut Game) -> u32 {
    let id = begin(game);
    act(game, Act::Choose(Weapon::NinjaRope));
    until(game, 60, |g| worm(g, id).anim.id == 0x225);
    for _ in 0..64 {
        act(game, Act::Up);
    }
    act(game, Act::Fire);
    until(game, 30, |g| worm(g, id).state == State::Hanging);
    id
}

#[test]
fn the_rope_costs_no_turn_but_lengthens_the_retreat() {
    let mut game = game_under(20, quick(), 0, &[&[300], &[1700]]);
    let id = rope(&mut game);
    let clock = game.clock();
    for _ in 0..50 {
        game.tick(&[]);
    }
    assert_eq!((game.clock(), game.retreat(), active(&game)), (clock - 1000, 0, id));
    // Off, to the ground, and it goes on.
    for _ in 0..12 {
        act(&mut game, Act::Down);
    }
    act(&mut game, Act::Jump);
    until(&mut game, 300, |g| worm(g, id).state.eq(&State::Standing));
    assert_eq!((active(&game), game.retreat()), (id, 0));
    throw(&mut game, 5000, 10);
    assert_eq!(game.retreat(), 5000);
}

/// One is used up, the turn goes on.
#[test]
fn the_bungee_costs_one_but_no_turn() {
    // The roof's edge.
    let scheme = Scheme { stock: Stock::unlimited().with(Weapon::Bungee, 2), ..quick() };
    let mut game = game_under(20, scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Bungee));
    let left = |game: &Game| game.teams[worm(game, id).team].stock.of(Weapon::Bungee);
    assert_eq!(left(&game), 2);
    // No edge here: nothing happens.
    act(&mut game, Act::Fire);
    for _ in 0..50 {
        act(&mut game, Act::Right);
    }
    assert_eq!((left(&game), active(&game), game.retreat()), (2, id, 0));
    act(&mut game, Act::Place([720 * ONE, 390 * ONE]));
    for _ in 0..200 {
        act(&mut game, Act::Right);
        if worm(&game, id).state == State::Bouncing {
            break;
        }
    }
    game.tick(&[]);
    assert_eq!((worm(&game, id).state, left(&game), active(&game)), (State::Bouncing, 1, id));
    act(&mut game, Act::Choose(Weapon::Dynamite));
    act(&mut game, Act::Fire);
    assert!(matches!(game.world.bodies().last().unwrap().kind, Kind::Missile(_)));
    assert_eq!(worm(&game, id).state, State::Bouncing);
}

/// At each hold, at once, instead of what was there.
#[test]
fn the_ropes_shots_left_are_told() {
    let mut game = game_under(20, quick(), 0, &[&[300], &[1700]]);
    let id = rope(&mut game);
    let team = game.active().unwrap().team;
    // Off the ground, or it lands before the next holds.
    for _ in 0..25 {
        act(&mut game, Act::Up);
    }
    for left in (0..=3).rev() {
        assert_eq!(game.text().map(|t| t.0), Some(Message::Shots { team, left }));
        if left > 0 {
            act(&mut game, Act::Jump);
            act(&mut game, Act::Fire);
            until(&mut game, 30, |g| worm(g, id).state == State::Hanging);
        }
    }
    until(&mut game, 100, |g| g.text().is_none());
}

#[test]
fn the_retreats_end_drops_it_off_the_rope() {
    let mut game = game_under(20, quick(), 0, &[&[300], &[1700]]);
    let id = rope(&mut game);
    act(&mut game, Act::Choose(Weapon::Grenade));
    act(&mut game, Act::Fire);
    assert_eq!((game.retreat(), worm(&game, id).state), (5000, State::Hanging));
    // Still reels.
    let y = body(&game, id).unwrap().at[1];
    act(&mut game, Act::Up);
    assert!(body(&game, id).unwrap().at[1] < y);
    // The grenade below it may do so earlier.
    until(&mut game, 260, |g| worm(g, id).state != State::Hanging);
    until(&mut game, 1500, |g| g.active().is_some_and(|a| a.worm != id));
}

#[test]
fn the_clocks_end_drops_it_off_the_rope() {
    let mut game = game_under(20, Scheme { turn: 6, ..quick() }, 0, &[&[300], &[1700]]);
    let id = rope(&mut game);
    until(&mut game, 310, |g| g.active().is_none());
    assert!(body(&game, id).unwrap().rope.is_none());
}

/// Nonsense on ropes: nothing panics, all rounds end.
#[test]
fn soak_on_ropes() {
    std::thread::scope(|scope| {
        for seed in 0..6u32 {
            scope.spawn(move || {
                let scheme = Scheme { round: 60, turn: 12, hot_seat: 0, ..Scheme::default() };
                let mut game = game_under(20, scheme, seed, &[&[200, 700, 1200, 1600], &[300, 800, 1300, 1700]]);
                let (mut dice, mut held, mut ticks, mut hung) = (seed, Act::Left, 0, 0);
                while !game.ended() {
                    dice = dice.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
                    let roll = dice >> 16;
                    let mut inputs = Vec::new();
                    if let Some(active) = game.active() {
                        let mut act = |act| inputs.push(Input::Worm { id: active.worm, act });
                        match roll % 128 {
                            0 => held = Act::Left,
                            1 => held = Act::Right,
                            2 | 3 => held = Act::Up,
                            4 => held = Act::Down,
                            5 => act(Act::Jump),
                            6..10 => act(Act::Fire),
                            10 => act(Act::Release),
                            11..14 => act(Act::Choose(Weapon::NinjaRope)),
                            14 => act(Act::Choose(Weapon::ALL[roll as usize / 128 % Weapon::ALL.len()])),
                            _ => {}
                        }
                        act(held);
                    }
                    game.tick(&inputs);
                    for body in game.world.bodies() {
                        let state = body.worm().map(|w| w.state);
                        assert_eq!(body.rope.is_some(), state.is_some_and(State::roped));
                        hung += body.rope.is_some() as i32;
                    }
                    ticks += 1;
                    assert!(ticks < 200_000, "seed {seed}");
                }
                assert!(hung > 100, "seed {seed}: {hung}");
            });
        }
    });
}

/// Told to lay `weapon` where it stands; ticks until it is out.
fn lay(game: &mut Game, weapon: Weapon) -> u32 {
    let id = begin(game);
    act(game, Act::Choose(weapon));
    for _ in 0..30 {
        game.tick(&[]);
    }
    act(game, Act::Fire);
    let last = game.world.bodies().last().unwrap().id;
    until(game, 5, |g| g.world.bodies().last().unwrap().id > last);
    id
}

fn mines(game: &Game) -> Vec<&Body> {
    game.world.bodies().iter().filter(|b| matches!(b.kind, Kind::Mine(_))).collect()
}

/// It falls just ahead, the retreat is 5 s, the turn ends with the burst.
#[test]
fn dynamite_leaves_time_to_run() {
    let mut game = game(&[&[600], &[1500]]);
    let id = lay(&mut game, Weapon::Dynamite);
    let ahead = |g: &Game| {
        let missile = g.world.bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_)));
        missile.map(|m| (m.at[0] - body(g, id).unwrap().at[0]) >> 16)
    };
    until(&mut game, 30, |g| g.retreat() > 0);
    assert_eq!(game.retreat(), 5000);
    for _ in 0..50 {
        game.tick(&[]);
    }
    assert!((1..20).contains(&ahead(&game).unwrap()), "{:?}", ahead(&game));
    act(&mut game, Act::Place([300 * ONE, 590 * ONE]));
    until(&mut game, 300, |g| g.active().is_none());
    assert_eq!((ahead(&game), worm(&game, id).health), (None, HEALTH));
    begin(&mut game);
}

fn animal(game: &Game) -> Option<&Body> {
    game.world.bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_)))
}

/// Walks off while its worm retreats, goes off by fire, also once the worm no longer obeys; the turn waits for it.
#[test]
fn a_sheep_goes_off_by_fire() {
    for wait in [120, 400] {
        let mut game = game(&[&[600], &[1500]]);
        let id = lay(&mut game, Weapon::Sheep);
        until(&mut game, 30, |g| g.retreat() > 0);
        assert_eq!(game.retreat(), 3000);
        for _ in 0..wait {
            game.tick(&[]);
        }
        assert_eq!(worm(&game, id).control, wait < 150);
        let at = animal(&game).unwrap().at;
        assert!(at[0] - 600 * ONE > wait * ONE, "{at:?}");
        let events = game.tick(&[Input::Worm { id, act: Act::Fire }]);
        assert!(events.iter().any(|e| matches!(e, Event::Explosion { size: 75, .. })), "{events:?}");
        assert!(animal(&game).is_none());
        until(&mut game, 300, |g| g.active().is_none());
        assert_eq!(worm(&game, id).health, HEALTH);
    }
}

/// Once its turn is over (its worm was hurt), fire does nothing and it has 3 s left.
#[test]
fn a_sheep_without_a_turn() {
    let mut game = game(&[&[600], &[1500]]);
    let id = lay(&mut game, Weapon::Sheep);
    for _ in 0..60 {
        game.tick(&[]);
    }
    let at = body(&game, id).unwrap().at;
    game.tick(&[Input::Explode { at: [at[0] - 20 * ONE, at[1]], size: 20 }]);
    until(&mut game, 5, |g| g.active().is_none());
    game.tick(&[Input::Worm { id, act: Act::Fire }]);
    assert!(animal(&game).is_some());
    let ticks = until(&mut game, 200, |g| animal(g).is_none());
    assert!((145..155).contains(&ticks), "{ticks}");
}

/// Let go in a jump it hops off higher than the worm throws it.
#[test]
fn a_sheep_from_a_jump() {
    let mut game = game(&[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Sheep));
    act(&mut game, Act::JumpUp);
    until(&mut game, 40, |g| worm(g, id).state == State::Jumping);
    let before = body(&game, id).unwrap().speed[1];
    act(&mut game, Act::Fire);
    let sheep = animal(&game).unwrap().speed;
    assert!(sheep[0] > ONE && sheep[1] < before - ONE, "{sheep:?} {before}");
}

/// 5 s of walking, or less by fire, then gas for 10 s or until fire again. Nothing is blown up in between.
#[test]
fn a_skunk_poisons() {
    let mut game = game(&[&[600], &[1300]]);
    let (id, other) = (lay(&mut game, Weapon::Skunk), 2);
    until(&mut game, 30, |g| g.retreat() > 0);
    act(&mut game, Act::Place([200 * ONE, 590 * ONE]));
    let from = animal(&game).unwrap().id;
    assert!(game.world.gas().is_empty());
    let mut events = Vec::new();
    while animal(&game).is_some_and(|b| b.id == from) {
        events.extend(game.tick(&[]));
    }
    assert!(animal(&game).is_some() && events.is_empty(), "{events:?}");
    until(&mut game, 500, |g| worm(g, other).sick == 5);
    assert!(game.world.gas().len() > 30);
    assert_eq!(worm(&game, other).health, HEALTH);
    let events = game.tick(&[Input::Worm { id, act: Act::Fire }]);
    assert!(events.iter().any(|e| matches!(e, Event::Explosion { size: 30, .. })), "{events:?}");
    assert!(animal(&game).is_none());
}

/// Does not go off in the hand, but where it lands; the turn does not wait for its fire, which burns on, less each turn, and out.
#[test]
fn a_petrol_bomb_burns_for_turns() {
    let mut game = game_at(Scheme { turn: 3, ..quick() }, 0, &[&[600], &[1700]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::PetrolBomb));
    until(&mut game, 30, |g| worm(g, id).anim.id == 0x255);
    for _ in 0..25 {
        act(&mut game, Act::Up);
    }
    act(&mut game, Act::Fire);
    for _ in 0..35 {
        game.tick(&[]);
    }
    act(&mut game, Act::Release);
    until(&mut game, 20, |g| g.world.bodies().iter().any(|b| matches!(b.kind, Kind::Missile(_))));
    assert!(game.world.flames().is_empty());
    until(&mut game, 200, |g| !g.world.flames().is_empty());
    assert!((game.world.flames()[0].at[0] - 600 * ONE).abs() > 100 * ONE);
    let power = |g: &Game| g.world.flames().iter().map(|f| f.power).max().unwrap_or(0);
    until(&mut game, 600, |g| g.active().is_none());
    assert!(game.world.flames().len() > 20);
    let mut last = power(&game);
    for turn in 0.. {
        begin(&mut game);
        let now = power(&game);
        if now <= 0 {
            assert!(turn > 2, "{turn}");
            break;
        }
        assert!(now < last, "{turn}: {now}, {last}");
        last = now;
        until(&mut game, 1000, |g| g.active().is_none());
    }
    assert_eq!(worm(&game, id).health, HEALTH);
}

/// 3 s, then 1.8 s from when it lies still; the turn waits for it.
#[test]
fn a_holy_hand_grenade_lies_still_first() {
    let mut game = game_at(quick(), 0, &[&[600], &[1700]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::HolyHandGrenade));
    until(&mut game, 30, |g| worm(g, id).anim.id == 0x258);
    act(&mut game, Act::Fire);
    for _ in 0..40 {
        game.tick(&[]);
    }
    act(&mut game, Act::Release);
    let holy = |g: &Game| g.world.bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_))).cloned();
    until(&mut game, 20, |g| holy(g).is_some());
    let (mut ticks, mut still) = (0, 0);
    while let Some(body) = holy(&game) {
        assert!(game.active().is_some() && ticks < 1500);
        still = if body.moving() { 0 } else { still + 1 };
        ticks += 1;
        game.tick(&[]);
    }
    assert!(ticks >= 240 && still >= 90, "{ticks}, {still}");
}

/// Arms in 4 s, then goes off 3 s after a worm came near; the next turn does not wait for that.
#[test]
fn a_mine_waits_for_a_worm() {
    let mut game = game(&[&[600], &[1500]]);
    let id = lay(&mut game, Weapon::Mine);
    for _ in 0..100 {
        act(&mut game, Act::Left);
    }
    until(&mut game, 400, |g| g.active().is_none());
    let next = begin(&mut game);
    assert!(next != id && mines(&game).len() == 1);
    let [x, y] = mines(&game)[0].at;
    assert!((600..620).contains(&(x >> 16)));
    let lit = |g: &Game| mines(g).iter().any(|b| matches!(&b.kind, Kind::Mine(m) if m.lit));
    for _ in 0..200 {
        game.tick(&[]);
        assert!(!lit(&game));
    }
    game.tick(&[Input::Worm { id: next, act: Act::Place([x + 40 * ONE, y - 20 * ONE]) }]);
    until(&mut game, 60, lit);
    let ticks = until(&mut game, 200, |g| mines(g).is_empty());
    assert_eq!(ticks, 150);
    assert!(worm(&game, next).health < HEALTH);
}

/// Laid from a jump it goes on up with the worm.
#[test]
fn laid_in_a_jump() {
    for weapon in [Weapon::Dynamite, Weapon::Mine] {
        let mut game = game(&[&[600], &[1500]]);
        let id = begin(&mut game);
        act(&mut game, Act::Choose(weapon));
        act(&mut game, Act::JumpUp);
        until(&mut game, 40, |g| worm(g, id).state == State::Jumping);
        for _ in 0..5 {
            game.tick(&[]);
        }
        let count = game.world.bodies().len();
        // The second one is one too many.
        game.tick(&[Input::Worm { id, act: Act::Fire }, Input::Worm { id, act: Act::Fire }]);
        assert_eq!(game.world.bodies().len(), count + 1);
        let laid = game.world.bodies().last().unwrap();
        assert!(laid.speed[1] < -3 * ONE, "{:?}", laid.speed);
        assert_eq!(worm(&game, id).state, State::Jumping);
        until(&mut game, 100, |g| g.retreat() > 0);
        act(&mut game, Act::Fire);
        assert_eq!(game.world.bodies().len(), count + 1);
    }
}

/// Up and down do nothing to it, it is put away as it came.
#[test]
fn what_is_laid_is_not_aimed() {
    let mut game = game(&[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::Dynamite));
    let aim = worm(&game, id).aim;
    for _ in 0..30 {
        act(&mut game, Act::Up);
    }
    assert_eq!((worm(&game, id).aim, worm(&game, id).anim.id, worm(&game, id).state), (aim, 0x15a, State::Aiming));
    until(&mut game, 3000, |g| g.active().is_none());
    assert_eq!(worm(&game, id).anim.id, 0x55a);
    until(&mut game, 25, |g| worm(g, id).anim.id == 0xc4);
}

/// A shotgun's two pulls are one, so is a rope's whole swing; what is used up can't be chosen and is not in hand the next turn.
#[test]
fn weapons_run_out() {
    let stock = Stock::unlimited().with(Weapon::Shotgun, 1).with(Weapon::Dynamite, 0).with(Weapon::Mortar, 2);
    let mut game = game_at(Scheme { stock, ..quick() }, 0, &[&[200], &[1700]]);
    let id = begin(&mut game);
    let team = game.active().unwrap().team;
    let left = |game: &Game, weapon| game.teams[team].stock.of(weapon);
    act(&mut game, Act::Choose(Weapon::Dynamite));
    assert_eq!((worm(&game, id).weapon, game.text().is_some_and(|t| matches!(t.0, Message::Weapon { .. }))), (Weapon::Bazooka, false));
    act(&mut game, Act::Choose(Weapon::Mortar));
    assert!(matches!(game.text(), Some((Message::Weapon { left: 2, .. }, _))));
    act(&mut game, Act::Choose(Weapon::Shotgun));
    assert!(game.choosing().is_some());
    for _ in 0..50 {
        game.tick(&[]);
    }
    act(&mut game, Act::Fire);
    // The other one is hit: until that is settled.
    for _ in 0..500 {
        game.tick(&[]);
    }
    assert_eq!((left(&game, Weapon::Shotgun), game.choosing()), (1, None));
    act(&mut game, Act::Fire);
    until(&mut game, 400, |g| g.retreat() > 0);
    assert_eq!((left(&game, Weapon::Shotgun), left(&game, Weapon::Mortar)), (0, 2));
    assert_eq!(game.teams[1 - team].stock, stock);
    while game.active().is_none_or(|a| a.worm != id || worm(&game, id).weapon == Weapon::Shotgun) {
        game.tick(&[]);
    }
    assert_eq!(worm(&game, id).weapon, Weapon::Bazooka);
}

/// Fires `weapon` to the right; the other worm, whose id it returns, is `away` px from it.
fn strike(weapon: Weapon, away: i32) -> (Game, u32) {
    let mut game = game(&[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(weapon));
    act(&mut game, Act::Right);
    let [x, y] = body(&game, id).unwrap().at;
    game.tick(&[Input::Worm { id: 3 - id, act: Act::Place([x + away * ONE, y]) }]);
    for _ in 0..60 {
        game.tick(&[]);
    }
    assert_eq!((worm(&game, id).facing, worm(&game, id).state), (1, State::Aiming));
    act(&mut game, Act::Fire);
    (game, 3 - id)
}

#[test]
fn blows_hurt_and_throw() {
    // Damage at the hit, whether it flies forward and up.
    for (weapon, away, damage) in [
        (Weapon::BaseballBat, 20, 30),
        (Weapon::FirePunch, 15, 30),
        (Weapon::DragonBall, 120, 30),
        (Weapon::Prod, 12, 0),
    ] {
        let (mut game, other) = strike(weapon, away);
        until(&mut game, 120, |g| worm(g, other).state == State::Tumbling);
        assert_eq!(worm(&game, other).health, HEALTH - damage, "{weapon:?}");
        let [vx, vy] = body(&game, other).unwrap().speed;
        assert!(vx > ONE && vy <= 0, "{weapon:?} {vx} {vy}");
        until(&mut game, 400, |g| g.retreat() > 0 || g.active().is_none());
        until(&mut game, 3000, |g| g.active().is_some_and(|a| a.worm == other));
        assert!(game.world.balls().is_empty());
    }
}

#[test]
fn blows_miss_what_is_too_far() {
    for (weapon, away) in
        [(Weapon::BaseballBat, 80), (Weapon::FirePunch, 60), (Weapon::DragonBall, 260), (Weapon::Prod, 40), (Weapon::BattleAxe, 80)]
    {
        let (mut game, other) = strike(weapon, away);
        until(&mut game, 300, |g| g.retreat() > 0);
        assert_eq!((worm(&game, other).health, worm(&game, other).state), (HEALTH, State::Standing), "{weapon:?}");
        until(&mut game, 3000, |g| g.active().is_some_and(|a| a.worm == other));
    }
}

/// Half of what it has; into the ground.
#[test]
fn an_axe_halves() {
    let (mut game, other) = strike(Weapon::BattleAxe, 20);
    until(&mut game, 120, |g| worm(g, other).health < HEALTH);
    assert_eq!(worm(&game, other).health, HEALTH / 2);
    until(&mut game, 5, |g| worm(g, other).anim.id == 0x12f);
    until(&mut game, 3000, |g| g.active().is_some_and(|a| a.worm == other));
    assert_eq!(worm(&game, other).health, HEALTH / 2);
}

#[test]
fn an_uppercut_rises_and_comes_down() {
    let (mut game, other) = strike(Weapon::FirePunch, 300);
    let id = 3 - other;
    let from = body(&game, id).unwrap().at;
    until(&mut game, 60, |g| worm(g, id).state == State::Uppercut);
    until(&mut game, 60, |g| body(g, id).unwrap().speed[1] > 0);
    let up = from[1] - body(&game, id).unwrap().at[1] >> 16;
    assert!((65..80).contains(&up), "{up}");
    until(&mut game, 100, |g| g.retreat() > 0);
    assert_eq!((worm(&game, id).health, worm(&game, id).state), (HEALTH, State::Standing));
    let to = body(&game, id).unwrap();
    assert_eq!((to.at[0], to.at[1] >> 16, to.collides & 4), (from[0], from[1] >> 16, 4));
}

/// Out of a cave, 30 px of land above it.
#[test]
fn an_uppercut_goes_through_land() {
    let mut game = game(&[&[600], &[1500]]);
    let id = begin(&mut game);
    let mut cave = Mask::new(100, 50);
    (0..100 * 50).for_each(|i| cave.set(i % 100, i / 100, true));
    game.world.land.carve(&cave, [0, 0], 550, 630);
    act(&mut game, Act::Choose(Weapon::FirePunch));
    game.tick(&[Input::Worm { id, act: Act::Place([600 * ONE, 660 * ONE]) }]);
    for _ in 0..100 {
        game.tick(&[]);
    }
    assert_eq!((worm(&game, id).state, body(&game, id).unwrap().at[1] >> 16), (State::Aiming, 673));
    act(&mut game, Act::Fire);
    until(&mut game, 60, |g| worm(g, id).state == State::Uppercut);
    until(&mut game, 60, |g| body(g, id).unwrap().speed[1] > 0);
    assert!((595..610).contains(&(body(&game, id).unwrap().at[1] >> 16)));
    assert!((600..630).all(|y| !game.world.land.solid(600, y) && game.world.land.solid(620, y)));
    until(&mut game, 200, |g| g.retreat() > 0);
}

/// Fires it with `aims` first.
fn torch(aims: &[Act]) -> (Game, u32) {
    let mut game = game(&[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::BlowTorch));
    act(&mut game, Act::Right);
    act(&mut game, Act::Up);
    act(&mut game, Act::Down);
    for &aim in aims {
        for _ in 0..16 {
            game.tick(&[]);
        }
        act(&mut game, aim);
    }
    for _ in 0..60 {
        game.tick(&[]);
    }
    act(&mut game, Act::Fire);
    until(&mut game, 5, |g| worm(g, id).state == State::Torching);
    (game, id)
}

/// 27 px a second, for 5 s.
#[test]
fn a_blowtorch_digs_down() {
    let (mut game, id) = torch(&[Act::Down]);
    assert_eq!(worm(&game, id).aim, 0x5400);
    let from = body(&game, id).unwrap().at;
    assert_eq!(until(&mut game, 400, |g| worm(g, id).state != State::Torching), 250);
    assert_eq!(worm(&game, id).state, State::Standing);
    let to = body(&game, id).unwrap();
    let [dx, dy] = [0, 1].map(|k| to.at[k] - from[k] >> 16);
    assert!((125..=136).contains(&dx) && (50..90).contains(&dy) && !to.immovable, "{dx} {dy}");
    // There and behind it; above there is a roof.
    let [x, y] = to.at.map(|a| a >> 16);
    assert!(!game.world.land.solid(x, y) && !game.world.land.solid(x - 20, y - 12) && game.world.land.solid(x, y - 25));
    until(&mut game, 5, |g| g.retreat() > 0);
    until(&mut game, 60, |g| worm(g, id).anim.id == 0xc4);
}

/// Level, as it starts; on flat ground it just walks. Turned meanwhile; fire ends it.
#[test]
fn a_blowtorch_is_steered_and_stopped() {
    let (mut game, id) = torch(&[]);
    assert_eq!(worm(&game, id).aim, 0x8000);
    for _ in 0..20 {
        game.tick(&[]);
    }
    let y = body(&game, id).unwrap().at[1];
    assert!(y >> 16 < 600);
    // Held: a step each 16 ticks.
    let steps: Vec<i32> = (0..40).map(|_| {
        act(&mut game, Act::Up);
        worm(&game, id).aim
    }).collect();
    assert_eq!((steps[0], steps[39]), (0xaa00, 0xaa00));
    act(&mut game, Act::Down);
    assert_eq!(worm(&game, id).aim, 0x8000);
    for _ in 0..14 {
        act(&mut game, Act::Down);
    }
    assert_eq!(worm(&game, id).aim, 0x8000);
    act(&mut game, Act::Down);
    act(&mut game, Act::Down);
    assert_eq!(worm(&game, id).aim, 0x5400);
    act(&mut game, Act::Fire);
    assert_ne!(worm(&game, id).state, State::Torching);
    until(&mut game, 60, |g| g.retreat() > 0);
}

#[test]
fn a_blowtorch_hurts() {
    let (mut game, other) = strike(Weapon::BlowTorch, 30);
    until(&mut game, 120, |g| worm(g, other).state == State::Tumbling);
    assert_eq!(worm(&game, other).health, HEALTH - 15);
    let [vx, vy] = body(&game, other).unwrap().speed;
    assert!(vx > 0 && vy < 0);
    until(&mut game, 3000, |g| g.active().is_some_and(|a| a.worm == other));
}

/// For 5 s, or until fire is pressed again.
#[test]
fn a_drill_sinks() {
    for (hard, stop, ticks) in [(true, None, 250), (false, Some(40), 41)] {
        let mut game = game(&[&[600], &[1500]]);
        game.world.land.indestructible = hard;
        let id = begin(&mut game);
        act(&mut game, Act::Choose(Weapon::PneumaticDrill));
        for _ in 0..60 {
            game.tick(&[]);
        }
        let from = body(&game, id).unwrap().at;
        act(&mut game, Act::Fire);
        until(&mut game, 5, |g| worm(g, id).state == State::Drilling);
        let mut n = 0;
        while worm(&game, id).state == State::Drilling {
            act(&mut game, if stop == Some(n) { Act::Fire } else { Act::Left });
            n += 1;
        }
        assert_eq!(n, ticks);
        let to = body(&game, id).unwrap().at;
        let [dx, dy] = [0, 1].map(|k| (to[k] - from[k]) >> 16);
        assert!(dx.abs() < 15 && if hard { dy == 0 } else { dy > 15 }, "{dx} {dy}");
        // A shaft above it, land beside that.
        let [x, y] = to.map(|a| a >> 16);
        assert!(hard || !game.world.land.solid(x, y - 15) && game.world.land.solid(x - 40, y) && game.world.land.solid(x + 40, y));
        until(&mut game, 60, |g| g.retreat() > 0);
        until(&mut game, 100, |g| worm(g, id).anim.id == 0xc4);
    }
}

/// Either way, and up.
#[test]
fn a_drill_hurts() {
    let (mut game, other) = strike(Weapon::PneumaticDrill, 12);
    until(&mut game, 120, |g| worm(g, other).state == State::Tumbling);
    assert_eq!(worm(&game, other).health, HEALTH - 15);
    let [vx, vy] = body(&game, other).unwrap().speed;
    assert!(vx.abs() > 2 * ONE && vy < -ONE, "{vx} {vy}");
}

/// At once: from a jump and off the rope. It falls on.
#[test]
fn a_drill_in_the_air() {
    for hangs in [false, true] {
        let mut game = game_under(20, quick(), 0, &[&[300], &[1700]]);
        let id = if hangs { rope(&mut game) } else { begin(&mut game) };
        act(&mut game, Act::Choose(Weapon::PneumaticDrill));
        if !hangs {
            act(&mut game, Act::JumpUp);
            until(&mut game, 40, |g| worm(g, id).state == State::Jumping);
        }
        act(&mut game, Act::Fire);
        let falls = body(&game, id).unwrap();
        assert_eq!((worm(&game, id).state, falls.rope.is_some(), falls.moving()), (State::Drilling, false, true), "{hangs}");
        // Into the land.
        until(&mut game, 250, |g| body(g, id).unwrap().at[1] >> 16 > 610);
        act(&mut game, Act::Fire);
        assert_ne!(worm(&game, id).state, State::Drilling);
        until(&mut game, 100, |g| g.retreat() > 0);
    }
}

/// From a jump, too: both take the turn's shot.
#[test]
fn punch_and_ball_in_a_jump() {
    for weapon in [Weapon::FirePunch, Weapon::DragonBall, Weapon::Prod] {
        let mut game = game(&[&[600], &[1500]]);
        let id = begin(&mut game);
        act(&mut game, Act::Choose(weapon));
        act(&mut game, Act::JumpUp);
        until(&mut game, 40, |g| worm(g, id).state == State::Jumping);
        act(&mut game, Act::Fire);
        match weapon {
            Weapon::FirePunch => assert_eq!(worm(&game, id).state, State::Uppercut),
            Weapon::DragonBall => assert_eq!((game.world.balls().len(), worm(&game, id).anim.id), (1, 0x18c)),
            _ => {
                until(&mut game, 200, |g| worm(g, id).state == State::Aiming);
                assert_eq!(game.retreat(), 0);
                continue;
            }
        }
        until(&mut game, 200, |g| g.retreat() > 0);
        let balls = game.world.balls().len();
        act(&mut game, Act::Fire);
        assert_eq!(game.world.balls().len(), balls);
    }
}

/// It goes with its blast: the turn is over, no grave.
#[test]
fn a_suicide_bomber_is_gone() {
    let mut game = game(&[&[600, 1000], &[1500]]);
    let id = begin(&mut game);
    let near = if id == 1 { 2 } else { 3 };
    let at = body(&game, id).unwrap().at;
    game.tick(&[Input::Worm { id: near, act: Act::Place([at[0] + 20 * ONE, at[1]]) }]);
    act(&mut game, Act::Choose(Weapon::SuicideBomber));
    assert!(worm(&game, id).shows_weapon());
    act(&mut game, Act::Fire);
    until(&mut game, 120, |g| body(g, id).is_none());
    assert!(worm(&game, near).health < HEALTH && game.active().is_none());
    assert_eq!(graves(&game), 0);
    let record = game.teams[0].worms.iter().find(|w| w.id == id).unwrap();
    assert_eq!((record.health, record.gone), (0, true));
    begin(&mut game);
}

/// Each is put away again when it was not used.
#[test]
fn unused_tools_are_put_away() {
    use Weapon::*;
    for (weapon, hold) in [(BattleAxe, 0x199), (FirePunch, 0x1a5), (SuicideBomber, 0x154), (Prod, 0x176), (BaseballBat, 0x213), (BlowTorch, 0x9a), (PneumaticDrill, 0x172)] {
        let mut game = game_at(Scheme { turn: 3, ..quick() }, 0, &[&[200], &[1700]]);
        let id = begin(&mut game);
        act(&mut game, Act::Choose(weapon));
        until(&mut game, 60, |g| worm(g, id).anim.id == hold);
        until(&mut game, 300, |g| g.active().is_none());
        until(&mut game, 90, |g| worm(g, id).anim.id == 0xc4);
    }
}

/// Once a turn however much gas there is, then 5 a turn, never to death.
#[test]
fn gas_poisons() {
    let mut game = game_at(Scheme { turn: 1, ..quick() }, 0, &[&[600, 200], &[1500, 1000]]);
    let id = begin(&mut game);
    assert_eq!(id, 1);
    act(&mut game, Act::Choose(Weapon::SuicideBomber));
    act(&mut game, Act::Fire);
    until(&mut game, 120, |g| body(g, id).is_none());
    assert_eq!(game.world.gas().len(), 20);
    // Into it, after the blast.
    let at = game.world.gas()[0].at;
    game.tick(&[Input::Worm { id: 3, act: Act::Place([at[0], at[1] - 30 * ONE]) }]);
    until(&mut game, 100, |g| g.world.gas().is_empty());
    assert_eq!([2, 3, 4].map(|id| worm(&game, id).sick), [0, 5, 0]);
    assert!(matches!(game.text(), Some((Message::Sick { team: 1, worm: 3, .. }, _))));
    let before = worm(&game, 3).health;
    begin(&mut game);
    assert_eq!([worm(&game, 3).health, worm(&game, 3).shown], [before - 5; 2]);
    assert_eq!(worm(&game, 2).health, HEALTH);
    for n in 2..30 {
        until(&mut game, 200, |g| g.active().is_none());
        begin(&mut game);
        assert_eq!(worm(&game, 3).health, (before - 5 * n).max(1));
    }
    assert!([0x139, 0xbe].contains(&worm(&game, 3).anim.id) || active(&game) == 3);
}

#[test]
fn a_nuclear_strike_poisons_all() {
    let scheme = Scheme { round: 0, turn: 1, water: 1, sudden: Sudden::Nuclear, ..quick() };
    let mut game = game_at(scheme, 0, &[&[200], &[1700]]);
    until(&mut game, 10, |g| g.sudden());
    assert_eq!([1, 2].map(|id| (worm(&game, id).sick, worm(&game, id).health)), [(5, HEALTH); 2]);
    for n in 1..4 {
        begin(&mut game);
        assert_eq!([1, 2].map(|id| worm(&game, id).health), [HEALTH - 5 * n; 2]);
        until(&mut game, 200, |g| g.active().is_none());
    }
}

/// Asks for a target first and flies there; another weapon is asked for none, and the next turn starts without it.
#[test]
fn homing_missiles_go_where_told() {
    for (weapon, size) in [(Weapon::HomingMissile, 50), (Weapon::HomingPigeon, 75)] {
        let mut game = game(&[&[600], &[1500]]);
        let id = begin(&mut game);
        assert!(game.targeting().is_none());
        act(&mut game, Act::Choose(weapon));
        assert_eq!(game.targeting(), game.active());
        act(&mut game, Act::Choose(Weapon::Grenade));
        assert!(game.targeting().is_none());
        act(&mut game, Act::Choose(weapon));
        let target = [900 * ONE, 600 * ONE];
        act(&mut game, Act::Target(target));
        assert_eq!((game.targeting(), game.target()), (None, Some((0, target))));
        for _ in 0..40 {
            act(&mut game, Act::Up);
        }
        act(&mut game, Act::Fire);
        for _ in 0..25 {
            game.tick(&[]);
        }
        act(&mut game, Act::Release);
        let mut events = Vec::new();
        for _ in 0..400 {
            events.extend(game.tick(&[]));
        }
        let [Event::Explosion { at, size: s, .. }] = events[..] else { panic!("{events:?}") };
        assert!(s == size && (at[0] - target[0]).abs() < 30 * ONE, "{weapon:?} {at:?}");
        assert!(game.target().is_none());
        // Its next turn.
        until(&mut game, 9000, |g| g.active().is_some_and(|a| a.worm == id));
        assert!(game.targeting().is_none() && worm(&game, id).weapon == Weapon::Bazooka);
    }
}

/// One is used up, the turn goes on, another weapon is in hand.
#[test]
fn the_parachute_costs_one_but_no_turn() {
    let scheme = Scheme { stock: Stock::unlimited().with(Weapon::Parachute, 2), ..quick() };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Place([600 * ONE, 100 * ONE]));
    act(&mut game, Act::Choose(Weapon::Parachute));
    until(&mut game, 60, |g| worm(g, id).state == State::Gliding);
    let team = game.active().unwrap().team;
    assert_eq!((game.teams[team].stock.of(Weapon::Parachute), worm(&game, id).weapon), (1, Weapon::Bazooka));
    act(&mut game, Act::Choose(Weapon::Grenade));
    act(&mut game, Act::Fire);
    assert!(matches!(game.world.bodies().last().unwrap().kind, Kind::Missile(_)));
    assert_eq!((worm(&game, id).state, active(&game)), (State::Gliding, id));
}

/// It costs no turn, halves gravity from then on, cannot be taken again, and ends with the next turn.
#[test]
fn low_gravity_lasts_a_turn() {
    let scheme = Scheme { stock: Stock::default().with(Weapon::LowGravity, 3), turn: 10, ..no_crates() };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    let team = game.active().unwrap().team;
    act(&mut game, Act::Choose(Weapon::LowGravity));
    until(&mut game, 60, |g| worm(g, id).state == State::Aiming);
    assert!(worm(&game, id).shows_weapon());
    act(&mut game, Act::Fire);
    until(&mut game, 20, |g| worm(g, id).state == State::Standing);
    assert_eq!((game.teams[team].stock.of(Weapon::LowGravity), game.world.gravity), (2, GRAVITY / 2));
    assert!(Weapon::LowGravity.is_on(game.teams[team].on));
    assert_eq!((worm(&game, id).weapon, active(&game), game.retreat()), (Weapon::Bazooka, id, 0));
    act(&mut game, Act::Choose(Weapon::LowGravity));
    assert_eq!(worm(&game, id).weapon, Weapon::Bazooka);

    act(&mut game, Act::JumpUp);
    until(&mut game, 60, |g| worm(g, id).state == State::Jumping);
    let vy = |g: &Game| body(g, id).unwrap().speed[1];
    let before = vy(&game);
    game.tick(&[]);
    assert_eq!(vy(&game) - before, GRAVITY / 2);

    until(&mut game, 2000, |g| g.active().is_some_and(|a| a.worm != id));
    game.tick(&[]);
    assert_eq!(game.world.gravity, GRAVITY);
    until(&mut game, 4000, |g| g.active().is_some_and(|a| a.worm == id));
    game.tick(&[]);
    assert_eq!((game.teams[team].on, game.world.gravity), (0, GRAVITY));
}

/// It stays in its jump, and the turn goes on.
#[test]
fn low_gravity_in_a_jump() {
    let scheme = Scheme { stock: Stock::default().with(Weapon::LowGravity, 1), ..no_crates() };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::LowGravity));
    act(&mut game, Act::JumpUp);
    until(&mut game, 60, |g| worm(g, id).state == State::Jumping);
    act(&mut game, Act::Fire);
    assert_eq!((worm(&game, id).state, worm(&game, id).weapon), (State::Jumping, Weapon::Bazooka));
    assert_eq!((game.world.gravity, game.retreat(), active(&game)), (GRAVITY / 2, 0, id));
    until(&mut game, 200, |g| worm(g, id).state == State::Standing);
    act(&mut game, Act::Fire);
    assert_eq!(worm(&game, id).state, State::Charging);
}

/// Steps of a walk run up from 1 a tick to 2 in 33 ticks, anew after each stop; until its next turn.
#[test]
fn fast_walk_lasts_a_turn() {
    let scheme = Scheme { stock: Stock::default().with(Weapon::FastWalk, 1), turn: 20, ..no_crates() };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    let team = game.active().unwrap().team;
    // Px, by ticks 1..=60, 61..=120.
    let stroll = |game: &mut Game, by: Act| {
        let way = [0; 2].map(|_| {
            let from = body(game, id).unwrap().at[0];
            (0..60).for_each(|_| act(game, by.clone()));
            (body(game, id).unwrap().at[0] - from).abs() >> 16
        });
        until(game, 10, |g| worm(g, id).state == State::Standing);
        way
    };
    let [_, slow] = stroll(&mut game, Act::Right);
    act(&mut game, Act::Choose(Weapon::FastWalk));
    until(&mut game, 60, |g| worm(g, id).state == State::Aiming);
    act(&mut game, Act::Fire);
    until(&mut game, 20, |g| worm(g, id).state == State::Standing);
    assert!(Weapon::FastWalk.is_on(game.teams[team].on));
    assert_eq!((game.teams[team].stock.of(Weapon::FastWalk), active(&game), game.retreat()), (0, id, 0));
    for by in [Act::Left, Act::Right] {
        let [first, fast] = stroll(&mut game, by);
        assert!((fast - 2 * slow).abs() <= 9 && first > slow && first < fast, "{slow} {first} {fast}");
    }

    until(&mut game, 4000, |g| g.active().is_some_and(|a| a.worm != id));
    until(&mut game, 4000, |g| g.active().is_some_and(|a| a.worm == id));
    assert_eq!(game.teams[team].on, 0);
    let [_, after] = stroll(&mut game, Act::Left);
    assert!((after - slow).abs() <= 9, "{slow} {after}");
}

/// On the jet pack, on the ground.
fn jetting(more: Scheme) -> (Game, u32) {
    let scheme = Scheme { stock: more.stock.with(Weapon::JetPack, 1), ..more };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    act(&mut game, Act::Choose(Weapon::JetPack));
    until(&mut game, 60, |g| worm(g, id).state == State::Aiming);
    act(&mut game, Act::Fire);
    until(&mut game, 60, |g| worm(g, id).state == State::Jetting);
    (game, id)
}

/// It costs no turn; up and sideways at most 5 px a tick; burns 0.1 a tick for each flame, then the worm falls.
#[test]
fn the_jet_pack_flies_until_it_is_empty() {
    let (mut game, id) = jetting(no_crates());
    let team = game.active().unwrap().team;
    assert_eq!((game.teams[team].stock.of(Weapon::JetPack), worm(&game, id).weapon, game.retreat()), (0, Weapon::Bazooka, 0));
    let [_, floor] = body(&game, id).unwrap().at;
    for _ in 0..20 {
        game.tick(&[]);
    }
    assert_eq!((worm(&game, id).state, worm(&game, id).jet.fuel), (State::Jetting, 30 * ONE));
    for _ in 0..40 {
        act(&mut game, Act::Up);
    }
    assert!(body(&game, id).unwrap().at[1] < floor - 40 * ONE);
    let fuel = worm(&game, id).jet.fuel;
    for _ in 0..50 {
        act(&mut game, Act::Left);
        assert!(body(&game, id).unwrap().speed.iter().all(|v| v.abs() <= 5 * ONE + GRAVITY));
    }
    let burnt = fuel - worm(&game, id).jet.fuel;
    assert!((4 * ONE..6 * ONE).contains(&burnt), "{burnt:#x}");
    assert!(worm(&game, id).jet.tilt < 0 && worm(&game, id).facing == -1);
    let mut ticks = 0;
    while worm(&game, id).state == State::Jetting {
        act(&mut game, Act::Up);
        ticks += 1;
        assert!(ticks < 300);
    }
    assert_eq!((worm(&game, id).state, worm(&game, id).jet.fuel, active(&game)), (State::Falling, 0, id));
}

/// Jump lets go: it falls straight down, and lands in its turn.
#[test]
fn the_jet_pack_is_let_go() {
    let (mut game, id) = jetting(no_crates());
    for n in 0..40 {
        act(&mut game, if n % 2 == 0 { Act::Up } else { Act::Right });
    }
    act(&mut game, Act::Jump);
    assert_eq!((worm(&game, id).state, body(&game, id).unwrap().speed[0]), (State::Falling, 0));
    until(&mut game, 200, |g| worm(g, id).state == State::Standing);
    assert_eq!((active(&game), worm(&game, id).health, game.retreat()), (id, HEALTH, 0));
}

/// As on the rope: it flies on, for the retreat of ropes at least.
#[test]
fn a_grenade_falls_from_the_jet_pack() {
    let (mut game, id) = jetting(Scheme { retreat: 1, rope_retreat: 4, ..no_crates() });
    act(&mut game, Act::Choose(Weapon::Grenade));
    for _ in 0..30 {
        act(&mut game, Act::Up);
    }
    act(&mut game, Act::Fire);
    assert!(game.world.bodies().iter().any(|b| matches!(b.kind, Kind::Missile(_))));
    assert_eq!(worm(&game, id).state, State::Jetting);
    game.tick(&[]);
    assert!(game.retreat() > 3000, "{}", game.retreat());
}

/// Nor in a jump.
#[test]
fn the_jet_pack_is_not_taken_in_the_air() {
    let scheme = Scheme { stock: Stock::default().with(Weapon::JetPack, 1), ..no_crates() };
    let mut game = game_at(scheme, 0, &[&[600], &[1500]]);
    let id = begin(&mut game);
    let team = game.active().unwrap().team;
    act(&mut game, Act::Choose(Weapon::JetPack));
    act(&mut game, Act::JumpUp);
    until(&mut game, 60, |g| worm(g, id).state == State::Jumping);
    act(&mut game, Act::Fire);
    assert_eq!((worm(&game, id).state, game.teams[team].stock.of(Weapon::JetPack)), (State::Jumping, 1));
}

/// Of their own; nothing else is in them.
#[test]
fn utility_crates_come() {
    let scheme = Scheme { utility_crates: 100, stock: Stock::default(), ..no_crates() };
    let mut game = game_at(scheme, 1, &[&[200], &[1700]]);
    game.tick(&[]);
    until(&mut game, 10, |g| !crates(g).is_empty());
    assert!(matches!(crates(&game)[0].1.goods, Goods::Weapon { weapon, count: 1 } if weapon.utility()));
    assert!(matches!(game.text(), Some((Message::Crate { sort: Sort::Utility, .. }, _))));
}

fn crates<'a>(game: &'a Game) -> Vec<(&'a Body, &'a Crate)> {
    let found = |b: &'a Body| match b {
        Body { kind: Kind::Crate(c), .. } => Some((b, c)),
        _ => None,
    };
    game.world.bodies().iter().filter_map(found).collect()
}

/// It comes before a turn, by parachute, and is at rest when that begins.
#[test]
fn crates_come_between_turns() {
    for seed in 0..12 {
        let healthy = seed % 2 == 0;
        let [health_crates, weapon_crates] = [healthy, !healthy].map(|b| 100 * b as i32);
        let scheme = Scheme { turn: 1, weapon_crates, health_crates, stock: Stock::default(), ..no_crates() };
        let mut game = game_at(scheme, seed, &[&[200], &[1700]]);
        game.tick(&[]);
        until(&mut game, 10, |g| !crates(g).is_empty());
        let (_, c) = crates(&game)[0];
        assert!(matches!(c.drop, Drop::Chute | Drop::Appearing(_)));
        assert_eq!(c.goods == Goods::Health(25), healthy);
        assert!(matches!(game.text(), Some((Message::Crate { .. }, _))));
        begin(&mut game);
        let (body, c) = crates(&game)[0];
        assert!(!body.moving() && c.drop == Drop::Plain, "{body:?}");
        for _ in 0..8 {
            until(&mut game, 4000, |g| g.active().is_none());
            begin(&mut game);
        }
        assert_eq!(crates(&game).len(), 5);
    }
}

#[test]
fn no_crates_if_the_scheme_has_none() {
    let scheme = Scheme { turn: 1, ..no_crates() };
    let mut game = game_at(scheme, 3, &[&[200], &[1700]]);
    for _ in 0..20 {
        begin(&mut game);
        until(&mut game, 400, |g| g.active().is_none());
        assert!(crates(&game).is_empty());
    }
}

fn no_crates() -> Scheme {
    Scheme { weapon_crates: 0, health_crates: 0, utility_crates: 0, ..quick() }
}

/// Each on its own, walked to. The worm stands at 600.
#[test]
fn a_worm_takes_crates() {
    let scheme = Scheme { stock: Stock::default(), ..no_crates() };
    for goods in [Goods::Weapon { weapon: Weapon::BananaBomb, count: 2 }, Goods::Health(25)] {
        let mut game = game_at(scheme.clone(), 0, &[&[600], &[1500]]);
        game.world.spawn_crate([660 * ONE, 580 * ONE], goods);
        let id = begin(&mut game);
        let team = game.active().unwrap().team;
        game.world.spawn_crate([1560 * ONE, 580 * ONE], goods);
        until(&mut game, 200, |g| crates(g).iter().all(|(b, _)| !b.moving()));
        for _ in 0..100 {
            act(&mut game, Act::Right);
            if crates(&game).len() == 1 {
                break;
            }
        }
        assert_eq!(crates(&game).len(), 1);
        assert_eq!(game.active().map(|a| a.worm), Some(id));
        game.tick(&[]);
        match goods {
            Goods::Weapon { weapon, count } => assert_eq!(game.teams[team].stock.of(weapon), count),
            Goods::Health(more) => {
                assert_eq!((worm(&game, id).health, worm(&game, id).shown), (HEALTH + more, HEALTH + more));
                assert_eq!(game.teams[team].health(), HEALTH + more);
            }
        }
        until(&mut game, 200, |g| matches!(g.text(), Some((Message::Took { .. }, _))));
    }
}

/// Who is not at turn does not.
#[test]
fn only_who_was_told_something_takes_a_crate() {
    let mut game = game_at(no_crates(), 0, &[&[600], &[1500]]);
    begin(&mut game);
    for x in [620, 1520] {
        game.world.spawn_crate([x * ONE, 580 * ONE], Goods::Health(25));
    }
    for _ in 0..100 {
        game.tick(&[]);
    }
    assert_eq!(crates(&game).len(), 2);
    act(&mut game, Act::Left);
    assert_eq!(crates(&game).len(), 1);
}

/// With four flames, and a sheep if that was in it.
#[test]
fn a_crate_bursts() {
    for weapon in [Weapon::Mortar, Weapon::Sheep] {
        let mut game = game_at(no_crates(), 0, &[&[200], &[1700]]);
        begin(&mut game);
        game.world.spawn_crate([900 * ONE, 580 * ONE], Goods::Weapon { weapon, count: 1 });
        for _ in 0..100 {
            game.tick(&[]);
        }
        let events = game.tick(&[Input::Explode { at: [930 * ONE, 590 * ONE], size: 20 }]);
        assert!(events.iter().any(|e| matches!(e, Event::Explosion { size: 50, .. })), "{events:?}");
        assert_eq!((crates(&game).len(), game.world.flames().len()), (0, 4));
        assert_eq!(animal(&game).is_some(), weapon == Weapon::Sheep);
    }
}
