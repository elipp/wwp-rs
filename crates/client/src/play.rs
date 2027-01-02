//! What moves on the map: throwing, the world's ticks, sprites of bodies, explosions' looks.
//! Whose turn it is, is the `Game`'s. Bodies live in its world only; `sync` makes the entities follow.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use loader::anim::{Anim, Cel};
use loader::archive::Archive;
use loader::bank::Bank;
use loader::img::{self, Img};
use loader::pixels::Palette;
use land::Land;
use physics::anim::{INFOS, REVERSED};
use physics::body::{Body, Kind};
use physics::drum::Drum;
use physics::fixed::{ONE, cos, div, mul, sin};
use physics::flame::Flame;
use physics::gas::Gas;
use physics::melee::Ball;
use physics::shape::{self, Shape};
use physics::supply::Drop;
use physics::torch::BURN;
use physics::turn::{Game, Scheme};
use physics::weapon::{Faces, Stock, Weapon};
use physics::world::{Event, GRAVITY, Impact, Input, Puff, World as Physics};
use physics::worm::{Act, State, Worm};

use crate::land_view::{Controls, Shown};
use crate::setup::{Color, MAX_TEAMS};
use crate::ui::{Face, Fonts, Labels, WHITE};
use crate::target::{self, Target};
use crate::weapon_box::{self, Grow, ease};
use crate::weapon_panel::{self, Panel};
use crate::{ball, drift, fire, hud, poison, rope, ui, view, water};

/// Indices in `mainspr.bnk`: the engine's ids less 2.
const TRAIL: usize = 0x8c;
const POW: usize = 0x25e;
const BLAST: usize = 0x262;
const FLASH: usize = 0x266;
const SMOKE: usize = 0x26b;
/// Of a dud, of flames.
const FIZZLE: usize = 0x271;
/// Of a burnt worm.
const SCORCHED: usize = 0x8d;
/// Of flames that lie, by size; that fly, by speed.
const FIRES: [usize; 4] = [0x8a, 0x89, 0x88, 0x87];
const SPARKS: [usize; 4] = [0x84, 0x83, 0x82, 0x81];
/// Of `Kinds::Smoke` and `Haze`; explosions' count, too, but always come. 0x43f750.
const MOST_SMOKE: usize = 48;
/// By heat.
const DRUMS: usize = 0x77;
/// Lying, by parachute, appearing: of a weapon, of health, of a utility. 0x40c7c0.
const CRATES: [usize; 3] = [0x69, 0x6c, 0x74];
/// Small to big; 0x4404d0.
const CLOUDS: [usize; 3] = [0x272, 0x273, 0x274];
const DOOM: usize = 0x73;
/// Dark, and blinking.
const MINES: [usize; 2] = [0x32, 0x2b];
/// Where bullets hit: the shotgun's, the others'.
const HITS: [usize; 2] = [0x7d, 0x7b];
/// Of the shotgun, the others.
const CASINGS: [usize; 2] = [0x7e, 0x7c];
/// Of blows by the engine's id, as in `Event::Struck`; behind an uppercut; the dragon ball.
const STRIKES: [usize; 2] = [0x5a, 0x5c];
const RISING: usize = 0x59;
const BALL: usize = 0x5c;
const GAS: usize = 0x26a;
/// First of the graves' looks.
const GRAVE: usize = 0xc;
/// First of the teams' colors.
const SIGHT: usize = 0;
const ARROW: usize = 0x12;
const POWER: usize = 0x275;
/// The ninja rope's, in flight and holding.
const HOOKS: [usize; 2] = [0x4d, 0x4e];
/// First of the teams' colors.
const POINTER: usize = 0x1e;
/// Of a target, by color.
const MARKER: usize = 0x24;
/// The pigeon's.
const FEATHERS: usize = 0x8f;
/// How many missiles outside the map are pointed at.
const POINTERS: usize = 16;
/// The pointer from the view's edge, its distance's center behind it. 0x411310.
const POINTER_IN: f32 = 48.0;
const DISTANCE_BEHIND: f32 = 32.0;
/// In `water.bnk`; first of four.
const BUBBLE: usize = 0;
/// 0x43f540.
const MOST_BUBBLES: usize = 0x60;
/// In `water.bnk`.
const SUNK_BAZOOKA: usize = 28;
const SUNK_GRENADE: usize = 30;
const SUNK_MORTAR: usize = 31;
const SUNK_CLUSTER_BOMB: usize = 32;
const SUNK_CLUSTER: usize = 33;
const SUNK_BANANA: usize = 50;
const SUNK_PETROL_BOMB: usize = 51;
const SUNK_HOLY: usize = 53;
const SUNK_DYNAMITE: usize = 62;
const SUNK_SHEEP: usize = 36;
const SUNK_SKUNK: usize = 43;
const SUNK_PIGEON: usize = 46;
const SUNK_HOMING: [usize; 2] = [54, 55];
const SUNK_DRUM: usize = 19;
const SUNK_CRATE: usize = 14;
const SUNK_GRAVE: usize = 5;
const GRAVES: usize = 6;
/// Top left of the fuse's, from the body: the center is at (-18, 18).
const LABEL: Vec2 = Vec2::new(-25.0, 26.0);
/// Center of a worm's health above it.
const HEALTH_UP: f32 = 25.0;
/// Its top; on the health.
const NAME_UP: f32 = 50.0;
/// On the name.
const TEAM_UP: f32 = 66.0;
const ARROW_UP: f32 = 80.0;
/// What slides away ends this far above the map's top.
const SLIDE_TOP: f32 = 384.0;
/// Ticks without a command until it is back.
const SLIDE_IDLE: i32 = 500;
/// A damage number's center above the worm, and how far it rises in the first half of its time. 0x415870.
const NUMBER_UP: f32 = 59.0;
const NUMBER_RISE: f32 = 55.0;
/// As in `Play::held`.
const ARROWS: [KeyCode; 4] = [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::ArrowUp, KeyCode::ArrowDown];
/// The panel's rows from 1 on; pressed again: the next one. 0x4518d0.
const WEAPONS: [KeyCode; 10] = [
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
];
const FUSES: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
/// px between a mine or drum and a worm at the start; a mine's range is 48.
const MINE_CLEAR: i32 = 80;
/// Of a puff's animation, a tick.
const PUFF: i32 = 0x147a;
/// Before `poison`'s.
const MISSILE_Z: f32 = 1.95;
/// Before worms, behind their labels. Order 0xd0000 + 2 * slot.
const CRATE_Z: f32 = 1.3;
/// Dots at full power.
const DOTS: i32 = 16;
/// Ids of three sprites: level, uphill, downhill. 0x416090.
const LEANING: [u32; 71] = [
    0x94, 0xbe, 0x139, 0xc4, 0xc7, 0x118, 0x11b, 0x11e, 0x130, 0x133, 0x136, 0x145, 0x148, 0x14b, 0x14e, 0x151, 0x1b7, 0x1c0, 0x1c6, 0x1f4, 0x1f7, 0x200,
    0x203, 0x20d, 0x219, 0x21f, 0x22b, 0x22e, 0x231, 0x23a, 0x23d, 0x240, 0x243, 0x246, 0x249, 0x24c, 0x24f, 0x252, 0x255, 0x258, 0x25b,
    0x1ee, 0x1f1, 0x225, 0x228, 0x15a, 0x190, 0x123, 0x127, 0x154, 0x157, 0x176, 0x179, 0x17c, 0x183, 0x186, 0x189, 0x18d, 0x199,
    0x19c, 0x19f, 0x1a2, 0x1a5, 0x1ba, 0x1bd, 0x213, 0x216, 0x9a, 0x13c, 0x172, 0x12c,
];
const WALK: u32 = 0x94;
/// Sideways, up; 0x416a70.
const FLAMES: [usize; 2] = [0xb4, 0xb5];
const FLY: u32 = 0xa0;
/// Ids from here on are in `water.bnk`.
const WATER_IDS: u32 = 0x27b;
/// [G] The engine's color 9.
const RED: [u8; 4] = [255, 0, 0, 255];

/// Read before there is an app, so that it can fail.
pub struct Files {
    shapes: Vec<Shape>,
    main: Bank,
    water: Bank,
    fonts: Fonts,
    pub hud: hud::Files,
    pub waves: water::Files,
    icons: Img,
    panel: weapon_panel::Files,
}

pub fn load() -> io::Result<Files> {
    let data = crate::paths::game().join("data");
    let gfx = Archive::open(&data.join("Gfx/Gfx.dir"))?;
    let water = Archive::open(&data.join("Water/Blue/Water.dir"))?;
    let files = Files {
        shapes: Shape::cut(&img::parse(gfx.get("masks.img")?)?),
        main: Bank::parse(gfx.get("mainspr.bnk")?)?,
        water: Bank::parse(water.get("water.bnk")?)?,
        fonts: Fonts::load(&gfx)?,
        hud: hud::load(&gfx)?,
        waves: water::load(&water)?,
        icons: img::parse(gfx.get("iconhi.img")?)?,
        panel: weapon_panel::load(&gfx)?,
    };
    if files.main.anims.len() <= POWER || files.water.anims.len() <= SUNK_DYNAMITE || files.icons.pixels.height < Weapon::NinjaRope as usize * weapon_box::ICON {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "sprites are missing"));
    }
    Ok(files)
}

/// `None` where a frame is empty.
#[derive(Clone)]
pub struct Reel {
    anim: Anim,
    frames: Arc<[Option<Frame>]>,
}

#[derive(Clone)]
pub struct Frame {
    pub image: Handle<Image>,
    /// Its part of the image, if that is a sheet.
    pub rect: Option<Rect>,
    /// Its top left from the sprite's center, y up.
    pub offset: Vec2,
    /// The same if mirrored.
    pub mirrored: Vec2,
    pub size: Vec2,
}

impl Reel {
    fn new(bank: &Bank, index: usize, images: &mut Assets<Image>) -> Self {
        let anim = bank.anims[index];
        let center = Vec2::new((anim.width / 2) as f32, (anim.height / 2) as f32);
        let mut frame = |cel: &Cel, palette: &Palette| {
            let image = images.add(view::image(&cel.pixels, palette)?);
            let offset = Vec2::new(cel.x as f32 - center.x, center.y - cel.y as f32);
            let mirrored = Vec2::new(-offset.x - cel.pixels.width as f32, offset.y);
            let size = Vec2::new(cel.pixels.width as f32, cel.pixels.height as f32);
            Some(Frame { image, rect: None, offset, mirrored, size })
        };
        // (`load` parsed the bank, a bad frame shows as an empty one.)
        let frames = bank.cels(index).unwrap_or_default().iter().map(|cel| frame(cel, &bank.palette)).collect();
        Self { anim, frames }
    }

    /// Of one image for all: what is drawn in numbers. Who shows these sets the sprite's `rect`, too.
    fn sheet(bank: &Bank, indices: &[usize], images: &mut Assets<Image>) -> Vec<Self> {
        let cels: Vec<_> = indices.iter().map(|&i| bank.cels(i).unwrap_or_default()).collect();
        let reels: Vec<_> = indices.iter().zip(&cels).map(|(&i, cels)| (bank.anims[i], &cels[..])).collect();
        Self::pack(&bank.palette, &reels, images)
    }

    pub fn pack(palette: &Palette, reels: &[(Anim, &[Cel])], images: &mut Assets<Image>) -> Vec<Self> {
        const WIDTH: usize = 512;
        // Rows, 1 px apart.
        let (mut x, mut y, mut row) = (0, 0, 0);
        let mut place = |cel: &Cel| {
            let (width, height) = (cel.pixels.width, cel.pixels.height);
            if x + width > WIDTH {
                (x, y, row) = (0, y + row + 1, 0);
            }
            let at = (x, y);
            (x, row) = (x + width + 1, row.max(height));
            at
        };
        let places: Vec<Vec<_>> = reels.iter().map(|(_, cels)| cels.iter().map(&mut place).collect()).collect();
        let height = (y + row).max(1);
        let mut data = vec![0; WIDTH * height * 4];
        for (cel, &(x, y)) in reels.iter().flat_map(|(_, cels)| *cels).zip(places.iter().flatten()) {
            let bytes = cel.pixels.width.max(1) * 4;
            for (n, line) in cel.pixels.rgba(palette).chunks_exact(bytes).enumerate() {
                data[((y + n) * WIDTH + x) * 4..][..bytes].copy_from_slice(line);
            }
        }
        let image = images.add(view::rgba(WIDTH, height, data));
        let reel = |(&(anim, cels), places): (&(Anim, &[Cel]), &Vec<(usize, usize)>)| {
            let center = Vec2::new((anim.width / 2) as f32, (anim.height / 2) as f32);
            let frame = |(cel, &(x, y)): (&Cel, &(usize, usize))| {
                let size = Vec2::new(cel.pixels.width as f32, cel.pixels.height as f32);
                let corner = Vec2::new(x as f32, y as f32);
                let offset = Vec2::new(cel.x as f32 - center.x, center.y - cel.y as f32);
                (!cel.pixels.data.is_empty()).then(|| Frame {
                    image: image.clone(),
                    rect: Some(Rect::from_corners(corner, corner + size)),
                    offset,
                    mirrored: Vec2::new(-offset.x - size.x, offset.y),
                    size,
                })
            };
            Self { anim, frames: cels.iter().zip(places).map(frame).collect() }
        };
        reels.iter().zip(&places).map(reel).collect()
    }

    pub fn at(&self, phase: i32) -> Option<&Frame> {
        self.frames.get(self.anim.frame(phase) as usize)?.as_ref()
    }
}

#[derive(Resource)]
pub struct Art {
    pub shapes: Vec<Shape>,
    /// In flight, in water; by `Shell::sprite`.
    missiles: HashMap<usize, [Reel; 2]>,
    /// As `MINES`; also in water.
    mines: [Reel; 2],
    /// As `DRUMS`; in water.
    drums: Vec<Reel>,
    sunk_drum: Reel,
    /// As `CRATES`, in water; each by `Sort`.
    crates: [[Reel; 3]; 4],
    /// Small to big.
    bubbles: Vec<Reel>,
    /// As `FIRES`, `SPARKS`. In one sheet with `smoke`, `fizzle`, `scorched`.
    pub fires: Vec<Reel>,
    pub sparks: Vec<Reel>,
    scorched: Reel,
    fizzle: Reel,
    /// By color.
    pub pointers: Vec<Reel>,
    pub markers: Vec<Reel>,
    /// By the engine's id.
    trails: [(usize, Reel); 2],
    pow: Vec<Reel>,
    blast: Vec<Reel>,
    flash: Vec<Reel>,
    smoke: Vec<Reel>,
    /// As `HITS`, `CASINGS`.
    hits: [Reel; 2],
    casings: [Reel; 2],
    /// As `STRIKES`.
    strikes: [Reel; 2],
    rising: Reel,
    pub ball: Reel,
    pub gas: Reel,
    /// By the engine's id.
    worm: HashMap<u32, Reel>,
    /// By color.
    sight: Vec<Reel>,
    arrow: Vec<Reel>,
    power: Reel,
    /// As `CLOUDS`.
    pub clouds: Vec<Reel>,
    /// What debris turns into in sudden death: skulls.
    pub doom: Reel,
    /// The ninja rope's, in flight.
    pub hook: Reel,
    /// And holding.
    pub anchor: Reel,
    /// By look less 1; in water.
    graves: [Vec<Reel>; 2],
    /// As `FLAMES`.
    jet: [Reel; 2],
}

/// What the next throw is like: as the active worm has it.
#[derive(Resource, Clone, PartialEq)]
pub struct Arm {
    pub weapon: Weapon,
    /// s.
    pub fuse: i32,
    pub bounce: i32,
}

/// New with each map.
#[derive(Resource, Default)]
pub struct Play {
    inputs: Vec<Input>,
    events: Vec<Event>,
    /// Where the last tick's begin.
    fresh: usize,
    /// Id, position and angle of the bodies before the last tick.
    before: Vec<(u32, [i32; 2], i32)>,
    /// Of the flames, ids ascend.
    flames: Vec<(u32, [i32; 2])>,
    balls: Vec<(u32, [i32; 2])>,
    /// Ids ascend.
    gas: Vec<(u32, [i32; 2])>,
    /// Left, right, up, down; also a press that is over before the next tick.
    held: [bool; 4],
    tapped: [bool; 4],
    gauges: HashMap<u32, Gauge>,
    tags: Tags,
}

/// Labels over all worms; Delete: the next. Game+0x562c, 0x42a390, 0x415460.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Tags {
    Team,
    /// As a round starts.
    #[default]
    Name,
    Health,
    None,
}

impl Tags {
    fn next(self) -> Self {
        match self {
            Tags::Team => Tags::Name,
            Tags::Name => Tags::Health,
            Tags::Health => Tags::None,
            Tags::None => Tags::Team,
        }
    }
}

impl Play {
    pub fn grown(&self, worm: u32) -> Option<&Grow> {
        self.gauges.get(&worm).map(|g| &g.grow)
    }

    /// Place and size of the last tick's explosions; before `happen` takes them.
    pub fn blasts(&self) -> impl Iterator<Item = ([i32; 2], i32)> {
        self.events[self.fresh..].iter().filter_map(|event| match *event {
            Event::Explosion { at, size, .. } => Some((at, size)),
            Event::Shot { impact: Some(Impact { at, size, .. }), .. } => Some((at, size)),
            _ => None,
        })
    }

    /// World; the original does not draw between ticks. And its angle.
    pub fn place(&self, body: &Body, part: f32) -> (Vec2, i32) {
        let (from, angle) =
            self.before.iter().find(|b| b.0 == body.id).map_or((body.at, body.angle), |&(_, at, angle)| (at, angle));
        let mix = |a: i32, b: i32| a as f32 + (b as f32 - a as f32) * part;
        (world_at(from).lerp(world_at(body.at), part), mix(angle, body.angle) as i32)
    }

    pub fn place_ball(&self, ball: &Ball, part: f32) -> Vec2 {
        let from = self.balls.iter().find(|b| b.0 == ball.id).map_or(ball.at, |b| b.1);
        world_at(from).lerp(world_at(ball.at), part)
    }

    /// None in its first tick: what it came from is drawn between its last two places, it is not here yet.
    pub fn place_gas(&self, gas: &Gas, part: f32) -> Option<Vec2> {
        let from = self.gas.binary_search_by_key(&gas.id, |g| g.0).ok().map(|i| self.gas[i].1)?;
        Some(world_at(from).lerp(world_at(gas.at), part))
    }

    /// World, shaken if it lies.
    pub fn place_flame(&self, flame: &Flame, part: f32) -> Vec2 {
        let from = self.flames.binary_search_by_key(&flame.id, |f| f.0).map_or(flame.at, |i| self.flames[i].1);
        let shake = if flame.flying { Vec2::ZERO } else { world_at(flame.shake) };
        world_at(from).lerp(world_at(flame.at), part) + shake
    }
}

/// What is drawn of a worm and runs after its real value. 16.16.
struct Gauge {
    health: i32,
    /// How far out the crosshair is. +0x280.
    sight: i32,
    /// +0x284.
    aim: i32,
    grow: Grow,
    /// +0x368.
    labels: Slide,
    /// +0x360.
    arrow: Slide,
    selected: bool,
    /// +0x170.
    idle: i32,
    /// +0x37c.
    tags: Tags,
}

/// 1.0: at the worm, 0: away over the map's top.
struct Slide {
    before: i32,
    now: i32,
    to: i32,
}

impl Slide {
    fn at(now: i32) -> Self {
        Self { before: now, now, to: now }
    }

    /// 0x414ce0, 0x414c40.
    fn step(&mut self) {
        self.before = self.now;
        self.now = ease(self.now, self.to, 0xccc, 0x20c);
    }

    /// Px up from its place by a worm at `y`, world. None: away.
    fn up(&self, y: f32, part: f32) -> Option<f32> {
        let now = self.before as f32 + (self.now - self.before) as f32 * part;
        (now > 0.0).then(|| (SLIDE_TOP - y) * (1.0 - now / 65536.0))
    }
}

impl Gauge {
    fn new(worm: &Worm, tags: Tags) -> Self {
        Self {
            health: worm.shown * ONE,
            sight: 0,
            aim: worm.aim,
            grow: Grow::new(worm),
            labels: Slide::at(ONE),
            arrow: Slide::at(0),
            selected: false,
            idle: 0,
            tags,
        }
    }

    /// `told`: it got a command in this tick. 0x41b310, 0x415ee0.
    fn slide(&mut self, body: &Body, worm: &Worm, told: bool, tags: Tags) {
        if worm.selected && !self.selected {
            (self.labels, self.arrow, self.idle) = (Slide::at(ONE), Slide::at(ONE), 0);
        } else if !worm.selected && self.selected {
            (self.labels.to, self.arrow.to) = (ONE, 0);
        }
        self.selected = worm.selected;
        if told {
            (self.labels.to, self.arrow.to, self.idle) = (0, 0, 0);
        }
        self.labels.step();
        self.arrow.step();
        if !worm.selected {
            return;
        }
        if worm.shows_weapon() {
            self.labels.to = 0;
        }
        if worm.control && worm.armed && !body.moving() {
            self.idle += 1;
        }
        let idle = self.idle >= SLIDE_IDLE;
        if idle || self.tags != tags {
            (self.labels.to, self.arrow.to) = (ONE, ONE);
        }
        if idle {
            self.idle = 0;
        }
        self.tags = tags;
    }

    /// 0x417170, 0x41ea90.
    fn follow(&mut self, worm: &Worm) {
        let health = worm.shown * ONE;
        self.health = mul(health, 0x1999) + mul(self.health, 0xe666);
        if (health - self.health).abs() < ONE {
            self.health = health;
        }
        self.sight = if aims(worm) { mul(0xcccc, self.sight) + 0x3333 } else { 0 };
        self.aim = mul(0xcccc, self.aim) + mul(0x3333, worm.aim);
        self.grow.follow(worm);
    }
}

/// The crosshair is up.
fn aims(worm: &Worm) -> bool {
    worm.weapon.row().aims()
        && matches!(worm.state, State::Aiming | State::Charging | State::Firing | State::Thrown | State::Done)
}

/// A round on a new map, worms of the teams in turn: not the game's places.
pub fn game(mut world: Physics, shapes: &[Shape], teams: usize, worms: usize, scheme: Scheme) -> Game {
    let width = world.land.bounds().x1;
    // Before the teams, as their tasks are.
    let mut things = Vec::new();
    let (mut mines, mut drums) = (scheme.mines.max(0), scheme.drums.max(0));
    let count = mines + drums;
    for n in 0..count {
        // In turn, a drum first. 0x44a4a0.
        let drum = drums > 0 && (n & 1 == 0 || mines == 0);
        *(if drum { &mut drums } else { &mut mines }) -= 1;
        let shape = &shapes[if drum { shape::DRUM } else { shape::MISSILE }];
        let middle = width * (2 * n + 1) / (2 * count);
        let mut columns = (0..width).step_by(4).flat_map(|d| [middle + d, middle - d]);
        if let Some((x, y)) = columns.find_map(|x| Some((x, ground(&world.land, shape, x, world.water)?))) {
            if drum {
                world.spawn_drum([x * ONE, y * ONE]);
            } else {
                world.spawn_mine([x * ONE, y * ONE], scheme.mine_fuse * 1000);
            }
            things.push([x, y]);
        }
    }
    let count = (teams * worms) as i32;
    let mut teams = vec![Vec::new(); teams];
    for n in 0..count {
        let middle = width * (2 * n + 1) / (2 * count);
        // From there outward; beside a mine or drum only if there is no other place.
        let id = [MINE_CLEAR, 0].into_iter().find_map(|clear| {
            let mut columns = (0..width).step_by(4).flat_map(|d| [middle + d, middle - d]);
            columns.find_map(|x| {
                let y = ground(&world.land, &shapes[shape::WORM], x, world.water)?;
                let near = |m: &[i32; 2]| (m[0] - x).pow(2) + (m[1] - y).pow(2) < clear * clear;
                if things.iter().any(near) {
                    return None;
                }
                world.spawn_worm([x * ONE, y * ONE])
            })
        });
        let team = n as usize % teams.len();
        teams[team].extend(id);
    }
    Game::new(world, scheme, &teams)
}

/// What the camera follows, world.
pub fn focus(game: &Game) -> Option<Vec2> {
    let bodies = game.world.bodies();
    let active = game.active().and_then(|a| bodies.iter().find(|b| b.id == a.worm));
    let dying = |b: &&Body| b.worm().is_some_and(|w| w.state == State::Dying);
    // Of all of them.
    let middle = |of: &mut dyn Iterator<Item = [i32; 2]>| {
        let area = of.map(world_at).fold(None, |area: Option<Rect>, at| {
            Some(area.map_or(Rect::from_corners(at, at), |area| area.union_point(at)))
        });
        area.map(|area| area.center())
    };
    let missiles = bodies.iter().filter(|b| matches!(b.kind, Kind::Missile(_))).map(|b| b.at);
    if let Some(at) = middle(&mut missiles.chain(game.world.balls().iter().map(|b| b.at))) {
        return Some(at);
    }
    let first = bodies.iter().find(dying).or(active.filter(|b| b.moving()));
    // Kind 7, before mines and drums. 0x43f8c0.
    if first.is_none()
        && let Some(at) = middle(&mut game.world.flames().iter().filter(|f| !f.lasts()).map(|f| f.at))
    {
        return Some(at);
    }
    let body = first
        .or_else(|| bodies.iter().find(|b| matches!(&b.kind, Kind::Mine(m) if m.lit)))
        .or_else(|| bodies.iter().find(|b| b.moving()))
        .or(active)?;
    Some(world_at(body.at))
}

/// Highest place to stand in a column, a little above the water.
fn ground(land: &Land, shape: &Shape, x: i32, water: i32) -> Option<i32> {
    let free = |y: i32| !land.touches(&shape.mask, shape.origin, [x * ONE, y * ONE]);
    (shape.origin[1]..water - 20).find(|&y| free(y) && !free(y + 1))
}

#[derive(Component)]
pub struct Looks {
    pub body: u32,
    /// The sprite's from the body.
    offset: Vec2,
    /// The sprite's; zero: none.
    pub size: Vec2,
}

/// A child of `Looks`.
#[derive(Component)]
pub enum Label {
    /// A fuse or a worm's health.
    Value,
    /// A worm's.
    Name,
    /// A worm's team's name.
    Team,
    /// Damage that floats up.
    Number,
}

/// Of the active worm; always there, hidden if not needed.
#[derive(Component)]
pub enum Hud {
    Sight,
    Arrow,
    Dot(i32),
    /// Of the jet pack, as `FLAMES`.
    Flame(usize),
}

/// At a missile outside the map, by number; always there, hidden if not needed.
#[derive(Component)]
pub enum Pointer {
    Arrow(usize),
    Distance(usize),
}

/// A sprite that plays once. In game pixels and ticks, y down.
#[derive(Component)]
pub struct Effect {
    reel: Reel,
    at: Vec2,
    speed: Vec2,
    phase: i32,
    step: i32,
    kind: Kinds,
    flip: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kinds {
    Flash,
    /// Of a blast.
    Smoke,
    /// Of a flame: smoke behind the bodies.
    Haze,
    /// Of a missile, of a burnt worm.
    Trail,
    /// Falls through everything, over and over.
    Casing,
    /// 1..=4; until it is at the water line. 0x44d3a0.
    Bubble(u8),
}

impl Kinds {
    fn z(self) -> f32 {
        match self {
            Kinds::Flash | Kinds::Casing => 2.5,
            Kinds::Smoke => 2.0,
            // Behind the bodies.
            Kinds::Trail => 0.9,
            // Between drums and flames. 0x12ff00.
            Kinds::Haze => 0.8,
            // 0x170000.
            Kinds::Bubble(_) => 0.7,
        }
    }

    fn is_smoke(self) -> bool {
        matches!(self, Kinds::Smoke | Kinds::Haze)
    }

    /// Phase at which it is over.
    fn end(self) -> i32 {
        match self {
            Kinds::Casing => 10 * ONE,
            Kinds::Bubble(_) => i32::MAX,
            _ => ONE,
        }
    }
}

/// Visual only, not the world's. 0x4325e0.
#[derive(Resource, Default)]
pub struct Dice(u32);

impl Dice {
    /// 0..=0xffff.
    fn roll(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
        (self.0 & 0xffff) as i32
    }

    /// -0.5..0.5.
    fn jitter(&mut self) -> f32 {
        (self.roll() - 0x8000) as f32 / 65536.0
    }
}

/// With `hud`'s and `water`'s.
pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    let files = Mutex::new(Some(files));
    move |app| {
        let files = files.lock().unwrap().take().expect("the plugin is built once");
        let Files { shapes, main, water, fonts, hud, waves, icons, panel } = files;
        let files = Banks { shapes, main, water };
        app.add_plugins((ui::plugin(fonts), hud::plugin(hud), water::plugin(waves), drift::plugin, fire::plugin, ball::plugin, target::plugin, poison::plugin, rope::plugin, weapon_box::plugin(icons), weapon_panel::plugin(panel)));
        app.insert_resource(Time::<Fixed>::from_hz(50.0))
            .insert_resource(Arm { weapon: Weapon::Bazooka, fuse: 3, bounce: 30 })
            .init_resource::<Dice>()
            .add_systems(Startup, move |mut commands: Commands, mut images: ResMut<Assets<Image>>| {
                commands.insert_resource(art(&files, &mut images));
                for hud in [Hud::Sight, Hud::Arrow].into_iter().chain((0..DOTS).map(Hud::Dot)).chain([0, 1].map(Hud::Flame)) {
                    commands.spawn((hud, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
                }
                for pointer in (0..POINTERS).flat_map(|n| [Pointer::Arrow(n), Pointer::Distance(n)]) {
                    commands.spawn((pointer, Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden));
                }
            })
            .add_systems(
                RunFixedMainLoop,
                (weapon_panel::control, target::control, aim)
                    .chain()
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .run_if(resource_exists::<Shown>),
            )
            // `effects` is the only one to despawn `Effect`s; `trail`, `bubble` spawn them before it, `happen` in `Update`.
            .add_systems(FixedUpdate, ((tick, drift::tick, trail, bubble, weapon_panel::tick, target::tick).chain().run_if(resource_exists::<Shown>), effects).chain());
        // `happen` and `sync` are in `land_view`'s chain.
    }
}

/// What `art` needs.
struct Banks {
    shapes: Vec<Shape>,
    main: Bank,
    water: Bank,
}

fn art(files: &Banks, images: &mut Assets<Image>) -> Art {
    let mut reels = |from: usize, count: usize| -> Vec<Reel> {
        (from..from + count).map(|i| Reel::new(&files.main, i, images)).collect()
    };
    let (pow, blast, flash, drums) = (reels(POW, 4), reels(BLAST, 4), reels(FLASH, 4), reels(DRUMS, 4));
    let (pointers, markers) = (reels(POINTER, MAX_TEAMS), reels(MARKER, MAX_TEAMS));
    let [hits, casings] = [HITS, CASINGS].map(|of| of.map(|i| Reel::new(&files.main, i, images)));
    // 0x458dc0.
    let missiles = [
        (0x3c, SUNK_BAZOOKA),
        (0x3e, SUNK_GRENADE),
        (0x3f, SUNK_BANANA),
        (0x40, SUNK_MORTAR),
        (0x41, SUNK_CLUSTER_BOMB),
        (0x42, SUNK_CLUSTER),
        (0x43, SUNK_PETROL_BOMB),
        (0x44, SUNK_HOLY),
        (0x46, SUNK_HOMING[0]),
        (0x47, SUNK_HOMING[1]),
        (0x59, SUNK_DYNAMITE),
        (0xa4, SUNK_SHEEP),
        (0xb8, SUNK_SKUNK),
        (0xb9, SUNK_SKUNK),
        (0xba, SUNK_PIGEON),
        (0xbb, SUNK_PIGEON + 1),
        (0xbc, SUNK_PIGEON + 2),
        (0xbd, SUNK_PIGEON + 3),
    ]
    .map(|(sprite, sunk)| (sprite, [Reel::new(&files.main, sprite - 2, images), Reel::new(&files.water, sunk, images)]));
    let mines = MINES.map(|i| Reel::new(&files.main, i, images));
    let strikes = STRIKES.map(|id| Reel::new(&files.main, id - 2, images));
    let [rising, ball] = [RISING, BALL].map(|i| Reel::new(&files.main, i, images));
    let crates = CRATES.map(|from| [0, 1, 2].map(|n| Reel::new(&files.main, from + n, images)));
    let sunk_crates = [0, 1, 2].map(|n| Reel::new(&files.water, SUNK_CRATE + n, images));
    let [lying, chute, appearing] = crates;
    let crates = [lying, chute, appearing, sunk_crates];
    let sunk_drum = Reel::new(&files.water, SUNK_DRUM, images);
    let bubbles = Reel::sheet(&files.water, &[0, 1, 2, 3].map(|n| BUBBLE + n), images);
    let burning: Vec<usize> = [FIZZLE, SCORCHED].into_iter().chain(FIRES).chain(SPARKS).chain(SMOKE..SMOKE + 3).collect();
    let mut burning = Reel::sheet(&files.main, &burning, images).into_iter();
    let [fizzle, scorched] = [(); 2].map(|_| burning.next().expect("one each"));
    let [fires, sparks, smoke] = [4, 4, 3].map(|n| burning.by_ref().take(n).collect::<Vec<_>>());
    let trails = [TRAIL, FEATHERS].map(|i| (i + 2, Reel::new(&files.main, i, images)));
    let more = LEANING.iter().chain(&[FLY, BURN]).flat_map(|id| [id + 1, id + 2]);
    let worm = INFOS.iter().map(|i| i.id).chain(more).map(|id| {
        let reel = match id {
            ..WATER_IDS => Reel::new(&files.main, id as usize - 2, images),
            _ => Reel::new(&files.water, (id - WATER_IDS) as usize, images),
        };
        (id, reel)
    });
    let worm = worm.collect();
    let mut reels = |bank: &Bank, from: usize, count: usize| -> Vec<Reel> {
        (from..from + count).map(|i| Reel::new(bank, i, images)).collect()
    };
    let (sight, arrow) = (reels(&files.main, SIGHT, MAX_TEAMS), reels(&files.main, ARROW, MAX_TEAMS));
    let graves = [reels(&files.main, GRAVE, GRAVES), reels(&files.water, SUNK_GRAVE, GRAVES)];
    let power = Reel::new(&files.main, POWER, images);
    let clouds = Reel::sheet(&files.main, &CLOUDS, images);
    let [doom, gas] = [DOOM, GAS].map(|i| Reel::sheet(&files.main, &[i], images).remove(0));
    let [hook, anchor] = HOOKS.map(|i| Reel::new(&files.main, i, images));
    let jet = FLAMES.map(|i| Reel::new(&files.main, i, images));
    Art {
        shapes: files.shapes.clone(),
        missiles: missiles.into(),
        mines,
        drums,
        sunk_drum,
        crates,
        bubbles,
        fires,
        sparks,
        scorched,
        fizzle,
        pointers,
        markers,
        trails,
        pow,
        blast,
        flash,
        smoke,
        hits,
        casings,
        strikes,
        rising,
        ball,
        gas,
        worm,
        sight,
        arrow,
        power,
        clouds,
        doom,
        hook,
        anchor,
        jet,
        graves,
    }
}

/// The game's 16.16 to world.
pub fn world_at(at: [i32; 2]) -> Vec2 {
    Vec2::new(at[0] as f32, -at[1] as f32) / 65536.0
}

/// World to the game's 16.16.
fn to_game(at: Vec2) -> [i32; 2] {
    [(at.x * 65536.0) as i32, (-at.y * 65536.0) as i32]
}

/// Before the ticks of the frame. The camera is still where the last frame showed it.
fn aim(
    keys: Res<ButtonInput<KeyCode>>,
    camera: Single<&Transform, With<Camera2d>>,
    shown: Res<Shown>,
    mut controls: ResMut<Controls>,
    mut arm: ResMut<Arm>,
    mut play: ResMut<Play>,
    (mut panel, mut target): (ResMut<Panel>, ResMut<Target>),
) {
    let mut chosen = panel.picked.take();
    let stock = shown.game.active().map_or(Stock::unlimited(), |a| shown.game.teams[a.team].stock);
    for (i, key) in WEAPONS.into_iter().enumerate() {
        if keys.just_pressed(key) {
            let row: Vec<_> = stock.row(i + 1).collect();
            let next = row.iter().position(|&w| w == arm.weapon).map_or(0, |i| (i + 1) % row.len());
            chosen = row.get(next).copied().or(chosen);
        }
    }
    if let Some(weapon) = chosen {
        arm.weapon = weapon;
        panel.close();
        controls.hold = 0.0;
    }
    for (i, key) in FUSES.into_iter().enumerate() {
        if keys.just_pressed(key) {
            arm.fuse = i as i32 + 1;
        }
    }
    if keys.just_pressed(KeyCode::KeyG) {
        arm.bounce = 90 - arm.bounce;
    }
    // With Shift it is another key: 0x480670.
    if keys.just_pressed(KeyCode::Delete) && !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        play.tags = play.tags.next();
    }
    let center = to_game(camera.translation.truncate());
    if keys.just_pressed(KeyCode::KeyE) {
        play.inputs.push(Input::Explode { at: center, size: controls.size });
    }
    if keys.just_pressed(KeyCode::KeyC) {
        play.inputs.push(Input::Crate);
    }
    let told = (chosen, target.picked.take().map(to_game));
    command(&keys, center, &arm, told, panel.takes_input || target.takes_input, &shown.game, &mut play);
}

/// The active worm's keys.
fn command(
    keys: &ButtonInput<KeyCode>,
    // Of the view.
    center: [i32; 2],
    arm: &Arm,
    // Chosen, and a target.
    (chosen, target): (Option<Weapon>, Option<[i32; 2]>),
    // The panel or the target's cursor is up: only what sets the weapon.
    busy: bool,
    game: &Game,
    play: &mut Play,
) {
    if !busy
        && keys.just_pressed(KeyCode::Tab)
        && let Some(id) = game.switch()
    {
        play.inputs.push(Input::Select(id));
    }
    // 0x452e20.
    if !busy && keys.just_pressed(KeyCode::Space) {
        play.inputs.push(Input::Hurry);
    }
    let mut acts = Vec::new();
    if let Some(weapon) = chosen {
        acts.push(Act::Choose(weapon));
    } else if let Some(at) = target {
        acts.push(Act::Target(at));
    }
    if keys.any_just_pressed(FUSES) {
        acts.push(Act::Fuse(arm.fuse * 1000));
    }
    if keys.just_pressed(KeyCode::KeyG) {
        acts.push(Act::Bounce(arm.bounce));
    }
    // On the rope or under the parachute Space and Enter are swapped. 0x451510.
    let active = game.active().map(|a| a.worm);
    let worm = game.world.bodies().iter().find(|b| Some(b.id) == active).and_then(Body::worm);
    let hangs = worm.is_some_and(|w| w.state.hangs());
    if !busy && keys.just_pressed(KeyCode::Enter) {
        if hangs {
            acts.extend([Act::Fire, Act::Release]);
        } else {
            acts.push(Act::Jump);
        }
    }
    if !busy && keys.just_pressed(KeyCode::Backspace) {
        acts.push(Act::JumpUp);
    }
    if !busy && keys.just_pressed(KeyCode::Space) {
        acts.push(if hangs { Act::Jump } else { Act::Fire });
    }
    if keys.just_released(KeyCode::Space) {
        acts.push(Act::Release);
    }
    if keys.just_pressed(KeyCode::KeyW) {
        acts.push(Act::Place(center));
    }
    play.held = ARROWS.map(|key| !busy && keys.pressed(key));
    let tapped = ARROWS.map(|key| !busy && keys.just_pressed(key));
    for (old, new) in play.tapped.iter_mut().zip(tapped) {
        *old |= new;
    }
    let Some(id) = active else { return };
    play.inputs.extend(acts.into_iter().map(|act| Input::Worm { id, act }));
}

fn tick(mut arm: ResMut<Arm>, mut shown: ResMut<Shown>, mut play: ResMut<Play>, mut wind: ResMut<hud::Wind>) {
    let play = &mut *play;
    let tapped = std::mem::take(&mut play.tapped);
    for (k, act) in [Act::Left, Act::Right, Act::Up, Act::Down].into_iter().enumerate() {
        if (play.held[k] || tapped[k])
            && let Some(active) = shown.game.active()
        {
            play.inputs.push(Input::Worm { id: active.worm, act });
        }
    }
    // Not letting go of Fire, and no aiming once the shot is out. 0x41b4fd.
    let told = shown.game.active().map(|a| a.worm).filter(|&id| {
        let worm = shown.game.world.bodies().iter().find(|b| b.id == id).and_then(Body::worm);
        worm.is_some_and(|worm| {
            worm.control
                && play.inputs.iter().any(|input| match input {
                    Input::Worm { id: to, act } if *to == id => match act {
                        Act::Release | Act::Place(_) => false,
                        Act::Up | Act::Down => worm.armed,
                        _ => true,
                    },
                    _ => false,
                })
        })
    });
    play.before.clear();
    play.before.extend(shown.game.world.bodies().iter().map(|b| (b.id, b.at, b.angle)));
    play.flames.clear();
    play.flames.extend(shown.game.world.flames().iter().map(|f| (f.id, f.at)));
    play.balls.clear();
    play.balls.extend(shown.game.world.balls().iter().map(|b| (b.id, b.at)));
    play.gas.clear();
    play.gas.extend(shown.game.world.gas().iter().map(|g| (g.id, g.at)));
    let events = shown.game.tick(&play.inputs);
    play.inputs.clear();
    play.fresh = play.events.len();
    play.events.extend(events);
    wind.follow(shown.game.world.wind);
    let id = shown.game.active().map(|a| a.worm);
    if let Some(worm) = shown.game.world.bodies().iter().find(|b| Some(b.id) == id).and_then(Body::worm) {
        arm.set_if_neq(Arm { weapon: worm.weapon, fuse: worm.fuse / 1000, bounce: worm.bounce });
    }
    for body in shown.game.world.bodies() {
        if let Some(worm) = body.worm() {
            let gauge = play.gauges.entry(body.id).or_insert_with(|| Gauge::new(worm, play.tags));
            gauge.follow(worm);
            gauge.slide(body, worm, told == Some(body.id), play.tags);
        }
    }
}

/// Puffs of the missiles in air: they keep only a position, never the missile. 0x41433e.
fn trail(mut commands: Commands, art: Res<Art>, shown: Res<Shown>, play: Res<Play>, mut dice: ResMut<Dice>) {
    let world = &shown.game.world;
    let tick = world.ticks();
    for body in world.bodies() {
        let Kind::Missile(missile) = &body.kind else { continue };
        // One that was fired in this tick has had no update yet; a cluster has.
        let new = !missile.cluster && !play.before.iter().any(|b| b.0 == body.id);
        if new || body.in_water || body.at[1] >> 16 >= world.water {
            continue;
        }
        let (rate, (sprite, speed)) = missile.trail();
        let Some((_, reel)) = art.trails.iter().find(|t| t.0 == sprite) else { continue };
        let step = PUFF * speed / 100;
        for _ in (tick - 1) * rate / 25..tick * rate / 25 {
            let effect = Effect {
                reel: reel.clone(),
                at: Vec2::new(body.at[0] as f32, body.at[1] as f32) / 65536.0,
                speed: Vec2::new(dice.jitter(), dice.jitter()),
                // A tick later: `sync` draws the missile between its last two places, it is not here yet.
                phase: -step,
                step,
                kind: Kinds::Trail,
                flip: false,
            };
            commands.spawn((Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden, effect));
        }
    }
}

/// Of what is under water: one in 4 ticks each. 0x417090 (worms), 0x413d10, 0x4106b0, 0x40e4e0, 0x40dab0.
fn bubble(mut commands: Commands, art: Res<Art>, shown: Res<Shown>, mut dice: ResMut<Dice>, old: Query<&Effect>) {
    let world = &shown.game.world;
    let free = MOST_BUBBLES.saturating_sub(old.iter().filter(|e| matches!(e.kind, Kinds::Bubble(_))).count());
    let due = |b: &&Body| b.in_water && (world.ticks() as u32).wrapping_add(b.id) % 4 == 0;
    for body in world.bodies().iter().filter(due).take(free) {
        let mut at = Vec2::new(body.at[0] as f32, body.at[1] as f32) / 65536.0;
        let mut speed = Vec2::ZERO;
        let mut sizes = 4;
        match &body.kind {
            Kind::Worm(worm) => {
                speed.x = worm.facing as f32 * 3.0;
                at += Vec2::new(speed.x, -5.0);
            }
            Kind::Missile(_) => sizes = 3,
            _ => {}
        }
        if (at.y.floor() as i32) < world.water {
            continue;
        }
        // Not the lowest bits: their period is 4.
        let n = (dice.roll() >> 8) % sizes;
        let effect = Effect { speed, phase: -0x189, kind: Kinds::Bubble(n as u8 + 1), ..still(&art.bubbles[n as usize], at, 0x189) };
        commands.spawn((Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden, effect));
    }
}

/// What the ticks did to the land, and their looks.
pub fn happen(
    mut commands: Commands,
    art: Res<Art>,
    mut dice: ResMut<Dice>,
    mut shown: ResMut<Shown>,
    mut play: ResMut<Play>,
    old: Query<&Effect>,
) {
    if play.events.is_empty() {
        return;
    }
    let mut smokes = old.iter().filter(|e| e.kind.is_smoke()).count();
    for event in std::mem::take(&mut play.events) {
        let pixels = |at: [i32; 2]| Vec2::new(at[0] as f32, at[1] as f32) / 65536.0;
        let effects = match event {
            Event::Explosion { at, size, crater } => {
                shown.dirty.extend(crater);
                blast(&art, &mut dice, pixels(at), size)
            }
            Event::Shot { weapon, from, facing, impact } => {
                let mut effects = vec![casing(&art, &mut dice, weapon, pixels(from), facing)];
                if let Some(Impact { at, size, crater }) = impact {
                    shown.dirty.extend(crater);
                    effects.extend(hit(&art, &mut dice, weapon, pixels(at), size));
                }
                effects
            }
            // 0x410600.
            Event::Dud(at) => wisps(&art.fizzle, &mut dice, pixels(at), Kinds::Smoke, 10, smokes),
            // 0x416f30.
            Event::Smoke { at, puff: Puff::Scorched, count } => {
                (0..count).map(|_| Effect { kind: Kinds::Trail, ..still(&art.scorched, pixels(at), 0xa3d) }).collect()
            }
            // 0x4210b0, 0x412960.
            Event::Smoke { at, puff: Puff::Rising, count } => {
                let at = pixels(at);
                let puff = |_| Effect {
                    at: at + Vec2::new(dice.jitter(), dice.jitter()) * 4.0,
                    speed: Vec2::new(dice.jitter(), dice.jitter()),
                    kind: Kinds::Trail,
                    ..still(&art.rising, at, 0x51e)
                };
                (0..count).map(puff).collect()
            }
            Event::Struck { at, sprite } => {
                STRIKES.iter().position(|&s| s == sprite).map(|n| still(&art.strikes[n], pixels(at), 0x1999)).into_iter().collect()
            }
            // 0x448070.
            Event::Smoke { at, puff, count } => {
                let reel = match puff {
                    Puff::Hit => &art.smoke[0],
                    Puff::Doused => &art.smoke[1],
                    Puff::Flame | Puff::Scorched | Puff::Rising => &art.fizzle,
                };
                wisps(reel, &mut dice, pixels(at), Kinds::Haze, count, smokes)
            }
            Event::Flood(rows) | Event::Dug(rows) => {
                shown.dirty.push(rows);
                continue;
            }
        };
        smokes += effects.iter().filter(|e| e.kind.is_smoke()).count();
        for effect in effects {
            commands.spawn((Sprite::default(), Anchor::TOP_LEFT, Transform::default(), Visibility::Hidden, effect));
        }
    }
}

fn still(reel: &Reel, at: Vec2, step: i32) -> Effect {
    Effect { reel: reel.clone(), at, speed: Vec2::ZERO, phase: 0, step, kind: Kinds::Flash, flip: false }
}

/// As many as there may be, with `smokes` there already.
fn wisps(reel: &Reel, dice: &mut Dice, at: Vec2, kind: Kinds, count: i32, smokes: usize) -> Vec<Effect> {
    let wisp = |_| Effect {
        speed: Vec2::new(dice.jitter(), dice.jitter()),
        kind,
        ..still(reel, at, 0x20c + dice.roll() / 200)
    };
    (0..count).take(MOST_SMOKE.saturating_sub(smokes)).map(wisp).collect()
}

/// 0x421f20.
fn casing(art: &Art, dice: &mut Dice, weapon: Weapon, at: Vec2, facing: i32) -> Effect {
    let reel = &art.casings[(weapon != Weapon::Shotgun) as usize];
    let speed = Vec2::new((dice.jitter() - 1.0) * facing as f32, dice.jitter() - 1.0);
    Effect { speed, kind: Kinds::Casing, flip: facing > 0, ..still(reel, at, 0x1999) }
}

/// 0x43fea0, kinds 2 to 5.
fn hit(art: &Art, dice: &mut Dice, weapon: Weapon, at: Vec2, size: i32) -> Vec<Effect> {
    let (n, step) = if weapon == Weapon::Shotgun { (0, 0x51e) } else { (1, 0x1999) };
    let mut effects = puffs(art, dice, at, size);
    effects.push(still(&art.hits[n], at, step));
    effects
}

/// Two rings.
fn puffs(art: &Art, dice: &mut Dice, at: Vec2, size: i32) -> Vec<Effect> {
    let mut effects = Vec::new();
    let puff = match size {
        ..30 => 0,
        30..45 => 1,
        _ => 2,
    };
    let count = size / 10 + 3;
    for (out, speed, step) in [((size + 5) / 60, (size + 5) / 30, 0x666), ((size + 5) / 100, (size + 5) / 15, 0x3d7)] {
        for i in 0..count {
            let angle = (i * ONE + ONE / 2) / count;
            let way = Vec2::new(cos(angle) as f32, sin(angle) as f32) / 65536.0;
            effects.push(Effect {
                at: at + way * out as f32,
                speed: way * speed as f32,
                step: step + dice.roll() / 100,
                kind: Kinds::Smoke,
                ..still(&art.smoke[puff], at, 0)
            });
        }
    }
    effects
}

/// 0x43fea0, kind 1.
fn blast(art: &Art, dice: &mut Dice, at: Vec2, size: i32) -> Vec<Effect> {
    let mut effects = puffs(art, dice, at, size);
    let s = match size {
        ..40 => 0,
        40..60 => 1,
        60..80 => 2,
        _ => 3,
    };
    effects.push(still(&art.blast[s], at, 0x1999));
    effects.push(still(&art.flash[s], at, 0xccc));
    if size >= 40 {
        // (The engine draws from a bag; the odds are the same.)
        effects.push(still(&art.pow[dice.roll() as usize % art.pow.len()], at, 0xa3d));
    }
    effects
}

/// Once a tick: shows, moves and removes them.
fn effects(
    mut commands: Commands,
    mut dice: ResMut<Dice>,
    shown: Option<Res<Shown>>,
    mut query: Query<(Entity, &mut Effect, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    for (entity, mut effect, mut sprite, mut transform, mut visibility) in &mut query {
        let surfaced = matches!(effect.kind, Kinds::Bubble(_)) && shown.as_ref().is_none_or(|s| effect.at.y.floor() as i32 <= s.game.world.water);
        if surfaced || effect.phase >= effect.kind.end() {
            commands.entity(entity).despawn();
            continue;
        }
        // Not yet.
        if effect.phase < 0 {
            effect.phase += effect.step;
            continue;
        }
        let frame = effect.reel.at(effect.phase);
        visibility.set_if_neq(if frame.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(Frame { image, rect, offset, mirrored, .. }) = frame {
            sprite.image = image.clone();
            sprite.rect = *rect;
            sprite.flip_x = effect.flip;
            let offset = if effect.flip { mirrored } else { offset };
            let at = effect.at.floor();
            transform.translation = Vec3::new(at.x + offset.x, offset.y - at.y, effect.kind.z());
        }
        effect.phase += effect.step;
        let speed = effect.speed;
        effect.at += speed;
        if effect.kind.is_smoke() {
            // 0x44d6a0: rises.
            let push = Vec2::new(dice.jitter(), dice.jitter() - 0.15);
            effect.speed = (speed + push) * 0.95;
        }
        if let Kinds::Bubble(n) = effect.kind {
            let push = Vec2::new(dice.jitter(), dice.jitter() - 0.3 * (0.6 * n as f32 + 0.4));
            effect.speed = (speed + push) * 0.8;
        }
        if effect.kind == Kinds::Casing {
            effect.speed.y += shown.as_ref().map_or(GRAVITY, |s| s.game.world.gravity) as f32 / 65536.0;
        }
    }
}

/// Of a worm: the sprite, whether it is mirrored and where it is, if not at the body. 0x416090.
fn pose<'a>(art: &'a Art, body: &Body, worm: &Worm) -> (Option<&'a Frame>, bool, Option<[i32; 2]>) {
    let mut id = worm.anim.id & !REVERSED;
    let mut phase = worm.anim.phase;
    if worm.anim.id & REVERSED != 0 {
        phase = 0xffff - phase.min(0xffff);
    }
    let strides = matches!((worm.state, id), (State::Walking, WALK) | (State::Torching, BURN));
    let at = strides.then_some([worm.base, body.at[1]]);
    if LEANING.contains(&id) {
        id += match worm.hill {
            1 => 1,
            -1 => 2,
            _ => 0,
        };
    } else if id == BURN {
        id += match worm.aim {
            ..0x8000 => 2,
            0x8000 => 0,
            _ => 1,
        };
    } else if id == FLY {
        let [x, y] = body.at;
        id += match ((x + y) >> 16) / 20 & 3 {
            3 => 1,
            n => n as u32,
        };
        // 0: up, 1.0: down.
        let [vx, vy] = body.speed.map(|v| v as f32);
        phase = (vx.abs().atan2(-vy) / std::f32::consts::PI * 65535.0) as i32;
    }
    let flip = if worm.state == State::Jetting { worm.jet.tilt >= 0 } else { worm.facing > 0 };
    (art.worm.get(&id).and_then(|reel| reel.at(phase)), flip, at)
}

/// Makes the entities follow the world's bodies; the only one to despawn `Looks`. Its commands run after it, so what
/// it queries is alive.
pub fn sync(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    mut texts: Labels,
    mut looks: Query<
        (Entity, &mut Looks, &mut Sprite, &mut Transform),
        (Without<Label>, Without<Hud>),
    >,
    mut labels: Query<
        (&ChildOf, &Label, &mut Sprite, &mut Transform, &mut Visibility),
        Without<Hud>,
    >,
    mut hud: Query<(&Hud, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let bodies = shown.game.world.bodies();
    let ticks = shown.game.world.ticks();
    let part = time.overstep_fraction();
    // To whole physical pixels, like the camera.
    let round = |at: Vec2| (at * controls.zoom).round() / controls.zoom;
    let place = |body: &Body| {
        let (at, angle) = play.place(body, part);
        (round(at), angle)
    };
    let look = |body: &Body| {
        let (at, angle) = place(body);
        let (frame, flip, drawn) = match &body.kind {
            Kind::Worm(worm) => pose(&art, body, worm),
            Kind::Grave(grave) => {
                let reel = art.graves[body.in_water as usize].get(grave.look as usize - 1);
                (reel.and_then(|r| r.at(grave.phase)), false, None)
            }
            Kind::Missile(missile) => {
                let shell = missile.shell();
                let walk = shell.walk.as_ref().zip(missile.animal);
                let gas = walk.and_then(|(w, a)| w.gas.filter(|_| a.loose));
                let (sprite, faces) = missile.looks();
                let vx = body.speed[0];
                let flaps = missile.homing.filter(|_| faces == Faces::Flap);
                let sprite = sprite + flaps.map_or(0, |_| (vx.abs() / 2 >> 16).min(3) as usize);
                let [flying, sunk] = &art.missiles[&gas.map_or(sprite, |g| g.1)];
                let frame = match faces {
                    // A turn in 50 ticks.
                    Faces::Walk if body.in_water => sunk.at(ticks % 50 * ONE / 50),
                    Faces::Walk => walk.and_then(|(_, a)| flying.at(a.phase)),
                    _ if body.in_water => sunk.at(0),
                    Faces::Angle => flying.at(angle),
                    Faces::Flap => flaps.and_then(|h| flying.at(h.phase)),
                    Faces::Fuse => flying.at((ONE - div(missile.fuse, shell.fuse)).clamp(0, 0xffff)),
                    // 0: up, clockwise. 0x411510.
                    Faces::Flight => {
                        let [vx, vy] = body.speed.map(|v| v as f32);
                        flying.at((vx.atan2(-vy) / std::f32::consts::TAU * 65536.0) as i32)
                    }
                };
                // (Its sprite looks right.)
                (frame, walk.is_some_and(|(_, a)| a.facing < 0) || flaps.is_some() && vx < 0, None)
            }
            // 0x410380.
            Kind::Mine(mine) => {
                let blinks = mine.lit && mine.fuse * 4 / 1000 & 1 != 0;
                (art.mines[blinks as usize].at(if body.in_water { 0 } else { angle }), false, None)
            }
            // 0x40e430. Turns in 50 ticks; in water it has one frame.
            Kind::Drum(drum) => {
                let hot = (drum.heat * 4 / Drum::MOST).clamp(0, 3) as usize;
                let reel = if body.in_water { &art.sunk_drum } else { &art.drums[hot] };
                (reel.at(ticks % 50 * ONE / 50), false, None)
            }
            Kind::Crate(c) => {
                let (n, phase) = match c.drop {
                    Drop::Plain | Drop::Bursts => (0, c.phase),
                    Drop::Chute => (1, c.phase),
                    Drop::Appearing(shown) => (2, ONE - shown & 0xffff),
                    Drop::Sunk => (3, c.phase),
                };
                (art.crates[n][c.goods.sort() as usize].at(phase), false, None)
            }
            Kind::Plain => (None, false, None),
        };
        let (image, offset, size) =
            frame.map(|f| (f.image.clone(), if flip { f.mirrored } else { f.offset }, f.size)).unwrap_or_default();
        // (Not between two ticks: its way is in the frames.)
        let drawn = drawn.map_or(at, |[x, y]| round(Vec2::new(x as f32, -y as f32) / 65536.0));
        let lift = match &body.kind {
            Kind::Missile(m) if !body.in_water => m.shell().walk.as_ref().map_or(0, |w| w.lift),
            _ => 0,
        };
        let drawn = drawn + Vec2::Y * lift as f32;
        let z = match body.kind {
            // Behind the others. Order 0x120001.
            Kind::Drum(_) => 0.85,
            // Before worms and gas. Order 0x70000 + 2 * slot.
            Kind::Missile(_) => MISSILE_Z,
            Kind::Crate(_) => CRATE_Z,
            _ => 1.0,
        };
        (image, flip, Transform::from_translation((drawn + offset).extend(z)), drawn + offset - at, size)
    };

    let mut seen = Vec::new();
    for (entity, mut old, mut sprite, mut transform) in &mut looks {
        let Some(body) = bodies.iter().find(|b| b.id == old.body) else {
            // With its label.
            commands.entity(entity).despawn();
            continue;
        };
        seen.push(old.body);
        (sprite.image, sprite.flip_x, *transform, old.offset, old.size) = look(body);
    }
    for body in bodies.iter().filter(|b| !seen.contains(&b.id)) {
        let (image, flip_x, transform, offset, size) = look(body);
        commands
            .spawn((Looks { body: body.id, offset, size }, Sprite { image, flip_x, ..default() }, Anchor::TOP_LEFT, transform))
            .with_children(|looks| {
                for label in [Label::Value, Label::Name, Label::Team, Label::Number] {
                    looks.spawn((label, Sprite::default(), Visibility::Hidden, Anchor::TOP_LEFT, Transform::default()));
                }
            });
    }
    for (parent, label, mut sprite, mut transform, mut visibility) in &mut labels {
        let Ok((_, looks, ..)) = looks.get(parent.parent()) else { continue };
        let body = bodies.iter().find(|b| b.id == looks.body);
        let mut at = LABEL;
        // A sick worm's blink green, but the number. 0x415460.
        let ill = !matches!(label, Label::Number) && body.and_then(Body::worm).is_some_and(|w| w.sick != 0);
        let border = if ill && ui::blink(ticks) != 0 { Color::Green.bar() } else { WHITE };
        // Its left end, for the middle over the body.
        let mut text = |team: usize, text: &str| {
            let (image, size) = texts.get(Face::Std(Some(shown.color(team))), text, border);
            (image, -(size.x / 2.0).floor())
        };
        let image = match body {
            _ if matches!(label, Label::Number) => body.and_then(Body::worm).and_then(|worm| {
                let (damage, phase) = worm.number?;
                let (image, left) = text(worm.team, &damage.to_string());
                let up = NUMBER_UP + NUMBER_RISE * (phase as f32 / 32768.0).min(1.0);
                at = Vec2::new(left, up.floor() + 8.0);
                Some(image)
            }),
            Some(Body { id, kind: Kind::Worm(worm), in_water: false, .. }) if matches!(label, Label::Name | Label::Team) => {
                let (name, least, up) = match label {
                    Label::Team => (shown.teams[worm.team].name.as_str(), Tags::Team, TEAM_UP),
                    _ => (shown.name(worm.team, *id), Tags::Name, NAME_UP),
                };
                (play.tags <= least && !name.is_empty()).then(|| {
                    let (image, left) = text(worm.team, name);
                    at = Vec2::new(left, up);
                    image
                })
            }
            _ if matches!(label, Label::Name | Label::Team) => None,
            Some(Body { kind: Kind::Missile(m), in_water: false, .. })
                if m.fuse < m.shell().countdown && m.animal.is_none_or(|a| a.obeys) =>
            {
                // Blinks in the last 3 s.
                let red = Face::Std(Some(Color::Red));
                let (face, border) = if m.fuse >= 3000 { (Face::Std(None), WHITE) } else { (red, [WHITE, RED][ui::blink(ticks)]) };
                (m.fuse > 0).then(|| texts.get(face, &((m.fuse + 999) / 1000).to_string(), border).0)
            }
            // Its fuel, where the health slid away. 0x415460.
            Some(Body { kind: Kind::Worm(worm), .. }) if worm.state == State::Jetting => {
                let (image, left) = text(worm.team, &(worm.jet.fuel >> 16).to_string());
                at = Vec2::new(left, HEALTH_UP + 8.0);
                Some(image)
            }
            Some(Body { kind: Kind::Worm(worm), in_water: false, .. }) if play.tags <= Tags::Health => {
                let health = play.gauges.get(&looks.body).map_or(worm.shown, |g| g.health >> 16);
                let (image, left) = text(worm.team, &health.max(0).to_string());
                at = Vec2::new(left, HEALTH_UP + 8.0);
                Some(image)
            }
            _ => None,
        };
        let fuel = matches!(label, Label::Value) && body.and_then(Body::worm).is_some_and(|w| w.state == State::Jetting);
        let slides = !fuel && !matches!(label, Label::Number) && body.is_some_and(|b| b.worm().is_some());
        let up = match body.zip(play.gauges.get(&looks.body)) {
            Some((body, gauge)) if slides => gauge.labels.up(place(body).0.y, part),
            _ => Some(0.0),
        };
        let image = image.filter(|_| up.is_some());
        at += round(Vec2::Y * up.unwrap_or(0.0));
        transform.translation = (at - looks.offset).extend(if matches!(label, Label::Number) { 0.6 } else { 0.5 });
        visibility.set_if_neq(if image.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(image) = image {
            sprite.image = image;
        }
    }

    let active = shown.game.active().map(|a| a.worm);
    let selected = bodies.iter().find_map(|b| (Some(b.id) == active).then_some((b, b.worm()?, play.gauges.get(&b.id)?)));
    for (hud, mut sprite, mut transform, mut visibility) in &mut hud {
        // Reel, phase, mirrored, from the worm, z.
        let what = selected.and_then(|(body, worm, gauge)| {
            let way = Vec2::from(worm.direction(gauge.aim).map(|d| d as f32 / 65536.0)) * Vec2::new(1.0, -1.0);
            let out = gauge.sight as f32 / 65536.0 * 80.0;
            match *hud {
                Hud::Sight if aims(worm) => {
                    let phase = gauge.aim + (0x10100 - gauge.sight) * 2;
                    Some((&art.sight[shown.color(worm.team) as usize], phase, worm.facing > 0, way * (14.0 + out), 3.0))
                }
                // 0x41e970.
                Hud::Dot(n) if worm.state == State::Charging && n < worm.power >> 12 => {
                    let part = (n * 0x10ccc / 16 + (worm.power & 0xfff)) as f32 / 65536.0;
                    Some((&art.power, n * ONE / 16, false, way * (14.0 + out * part), 2.8 + n as f32 / 100.0))
                }
                // Behind it. 0x4169f0.
                Hud::Flame(n) if worm.state == State::Jetting => {
                    let tilt = worm.jet.tilt as f32 / 65536.0;
                    let by = [Vec2::new(-4.0 * tilt, -3.0), Vec2::new(-2.0 * tilt, -16.0)][n];
                    Some((&art.jet[n], worm.jet.thrust[n], n == 0 && tilt > 0.0, by, 0.99))
                }
                Hud::Arrow => {
                    let up = ARROW_UP + gauge.arrow.up(place(body).0.y, part)?;
                    Some((&art.arrow[shown.color(worm.team) as usize], ticks % 50 * ONE / 50, false, Vec2::Y * up, 3.0))
                }
                _ => None,
            }
        });
        let shown = selected.zip(what).and_then(|((body, ..), (reel, phase, flip, by, z))| {
            let frame = reel.at(phase)?;
            Some((frame, flip, round(place(body).0 + by), z))
        });
        visibility.set_if_neq(if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((frame, flip, at, z)) = shown {
            sprite.image = frame.image.clone();
            sprite.flip_x = flip;
            transform.translation = (at + if flip { frame.mirrored } else { frame.offset }).extend(z);
        }
    }
}

/// Missiles that are over the map's top or beside it, and out of view. After the camera moved. 0x411310.
/// (There the view's edge is the end of the camera's range, 2046 px outside, which a shot up never reaches.)
pub fn point(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    controls: Res<Controls>,
    shown: Res<Shown>,
    play: Res<Play>,
    window: Single<&Window>,
    camera: Single<&Transform, (With<Camera2d>, Without<Pointer>)>,
    mut labels: Labels,
    mut pointers: Query<(&Pointer, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let world = &shown.game.world;
    let width = world.land.bounds().x1 as f32;
    let view = Rect::from_center_size(camera.translation.truncate(), window.physical_size().as_vec2() / controls.zoom);
    let edge = view.inflate(-POINTER_IN.min(view.half_size().min_element()));
    let part = time.overstep_fraction();
    let outside: Vec<_> = world
        .bodies()
        .iter()
        .filter_map(|body| {
            let Kind::Missile(missile) = &body.kind else { return None };
            let at = play.place(body, part).0;
            let out = at.y > 0.0 || at.x < 0.0 || at.x > width;
            (out && !body.in_water && !view.contains(at)).then(|| {
                let way = Vec2::new(body.speed[0] as f32, -body.speed[1] as f32).normalize_or_zero();
                (at, at.clamp(edge.min, edge.max), way, missile.team.unwrap_or(0))
            })
        })
        .take(POINTERS)
        .collect();
    let round = |at: Vec2| (at * controls.zoom).round() / controls.zoom;
    for (pointer, mut sprite, mut transform, mut visibility) in &mut pointers {
        let (Pointer::Arrow(n) | Pointer::Distance(n)) = *pointer;
        let what = outside.get(n).and_then(|&(at, from, way, team)| {
            if let Pointer::Arrow(_) = pointer {
                // Frame 0 points down, then counterclockwise.
                let phase = if way == Vec2::ZERO { 0.0 } else { 0.5 - way.x.atan2(way.y) / std::f32::consts::TAU };
                let frame = art.pointers[shown.color(team) as usize].at((phase * 65536.0) as i32)?;
                return Some((frame.image.clone(), round(from) + frame.offset, 3.6));
            }
            let distance = (at - from).length() as i32 / 10;
            let (image, size) = labels.get(Face::Std(None), &distance.to_string(), WHITE);
            let corner = Vec2::new(-size.x, size.y) / 2.0;
            Some((image, round(from - way * DISTANCE_BEHIND + corner), 3.5))
        });
        visibility.set_if_neq(if what.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((image, at, z)) = what {
            sprite.image = image;
            transform.translation = at.extend(z);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::input::ButtonState;
    use bevy::input::InputPlugin;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input::mouse::MouseButtonInput;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;
    use physics::missile::Throw;
    use physics::supply::Goods;
    use physics::turn::Message;

    use super::*;
    use crate::setup::Setup;

    /// Worms, mines and drums.
    const BODIES: usize = 8 + 4 + 4;

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    fn key(app: &mut App, window: Entity, key_code: KeyCode) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let logical_key = Key::Character("".into());
            app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
        }
        app.update();
    }

    fn press(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
        let logical_key = Key::Character("".into());
        app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
    }

    fn updates(app: &mut App, count: usize) {
        for _ in 0..count {
            app.update();
        }
    }

    /// No window or rendering.
    fn app() -> Option<(App, Entity)> {
        if !crate::paths::game().exists() {
            eprintln!("skipping: {} not found (set WWP_DIR)", crate::paths::game().display());
            return None;
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), InputPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<Shader>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)))
            .insert_resource(Setup::default())
            .add_plugins((crate::land_view::plugin(crate::land_view::find(&Setup::default()).unwrap()), plugin(load().unwrap())));
        let window = Window { resolution: (1920, 1080).into(), ..default() };
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        updates(&mut app, 2);
        Some((app, window))
    }

    fn physics(app: &App) -> &Physics {
        &app.world().resource::<Shown>().game.world
    }

    fn missiles(app: &App) -> usize {
        physics(app).bodies().iter().filter(|b| matches!(b.kind, Kind::Missile(_))).count()
    }

    /// Straight up from the sky, above the view's center.
    fn throw(app: &mut App, weapon: Weapon, fuse: i32, power: i32) {
        let mut camera = app.world_mut().query_filtered::<&Transform, With<Camera2d>>();
        let camera = camera.single(app.world()).unwrap().translation.truncate();
        let at = to_game(camera + Vec2::Y * 340.0);
        let throw = Throw { weapon, at, angle: 0, power, fuse, bounce: 30, target: [0; 2] };
        app.world_mut().resource_mut::<Play>().inputs.push(Input::Throw(throw));
    }

    /// The entities are those of the bodies.
    fn assert_synced(app: &mut App) {
        let mut shown: Vec<u32> = app.world_mut().query::<&Looks>().iter(app.world()).map(|l| l.body).collect();
        shown.sort();
        let bodies: Vec<u32> = physics(app).bodies().iter().map(|b| b.id).collect();
        assert_eq!(shown, bodies);
        assert_eq!(count::<Label>(app), 4 * bodies.len());
    }

    #[test]
    fn needs_game_a_full_house_is_named() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let mut setup = app.world_mut().resource_mut::<Setup>();
        setup.worms = crate::setup::MAX_WORMS;
        setup.teams.iter_mut().for_each(|t| t.plays = true);
        setup.teams.reverse();
        setup.teams[0].worms[0] = "Yrjö".into();
        key(app, window, KeyCode::KeyR);
        // Until they have settled.
        for _ in 0..1000 {
            if app.world().resource::<Shown>().game.active().is_some() {
                break;
            }
            app.update();
        }
        updates(app, 2);
        let shown = app.world().resource::<Shown>();
        assert_eq!(shown.color(0), Color::Cyan);
        assert!(shown.game.teams.iter().all(|t| t.worms.len() == crate::setup::MAX_WORMS));
        assert!(shown.game.teams.iter().all(|t| t.health() == 800), "nobody is hurt by the start");
        assert_eq!(shown.name(0, shown.game.teams[0].worms[0].id), "Yrjö");
        let active = shown.game.active().expect("a turn has begun");
        let turn = format!("{}'s turn", shown.name(active.team, active.worm));
        let text = app.world_mut().query_filtered::<&ui::Text, With<hud::Line>>().single(app.world()).unwrap().text.clone();
        assert_eq!(text, turn);
        // Team, name, health; then Delete, around once.
        let all = MAX_TEAMS * crate::setup::MAX_WORMS;
        for tags in [[0, all, all], [0, 0, all], [0, 0, 0], [all, all, all], [0, all, all]] {
            let mut labels = app.world_mut().query::<(&Label, &Visibility)>();
            let mut seen = [0; 3];
            for (label, _) in labels.iter(app.world()).filter(|(_, v)| **v != Visibility::Hidden) {
                match label {
                    Label::Team => seen[0] += 1,
                    Label::Name => seen[1] += 1,
                    Label::Value => seen[2] += 1,
                    Label::Number => {}
                }
            }
            assert_eq!(seen, tags);
            key(app, window, KeyCode::Delete);
        }
    }

    /// That the systems get along, and entities follow the world's bodies.
    #[test]
    fn needs_game_throws_are_shown_and_cleaned_up() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;

        throw(app, Weapon::Grenade, 3000, 0x2000);
        updates(app, 2);
        assert_eq!(missiles(app), 1);
        assert_synced(app);
        let mut effects = 0;
        for _ in 0..160 {
            app.update();
            effects = effects.max(count::<Effect>(app));
        }
        assert_eq!(missiles(app), 0);
        assert_synced(app);
        // Size 50: two rings of 8 puffs, blast, flash, pow.
        assert_eq!(effects, 19);
        updates(app, 70);
        assert_eq!(count::<Effect>(app), 0);

        // The map changes while one flies and another explodes.
        throw(app, Weapon::Grenade, 3000, 0x369);
        app.update();
        key(app, window, KeyCode::KeyE);
        assert_eq!(missiles(app), 1);
        key(app, window, KeyCode::KeyN);
        app.update();
        assert_eq!(missiles(app), 0);
        assert_synced(app);
        updates(app, 100);
        assert_eq!(count::<Effect>(app), 0);
    }

    /// A drum bursts: its flames are shown, of one image, smoke, burn the land, and end.
    #[test]
    fn needs_game_a_drum_burns() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let drum = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Drum(_))).unwrap();
        let (id, at) = (drum.id, drum.at);
        assert_synced(app);
        app.world_mut().resource_mut::<Play>().inputs.push(Input::Explode { at, size: 30 });
        let (mut most, mut haze) = (0, 0);
        for n in 0..3000 {
            app.update();
            let flames = physics(app).flames().len();
            let mut fires = app.world_mut().query_filtered::<(&Sprite, &Visibility), With<fire::Fire>>();
            let seen: Vec<_> = fires.iter(app.world()).filter(|(_, v)| **v != Visibility::Hidden).map(|(s, _)| s.clone()).collect();
            assert!(seen.len() <= flames && seen.len() * 2 >= flames, "{} of {flames}", seen.len());
            assert!(seen.iter().all(|s| s.image == seen[0].image && s.rect.is_some()));
            let mut effects = app.world_mut().query::<(&Effect, &Sprite)>();
            let smoke: Vec<_> = effects.iter(app.world()).filter(|(e, _)| e.kind == Kinds::Haze).collect();
            haze = haze.max(smoke.len());
            assert!(smoke.len() <= MOST_SMOKE);
            most = most.max(flames);
            if n > 10 && flames == 0 {
                break;
            }
        }
        assert!(physics(app).bodies().iter().all(|b| b.id != id));
        assert!(most > 4 && haze > 0, "{most} {haze}");
        assert!(physics(app).flames().is_empty());
        updates(app, 200);
        assert_eq!(count::<Effect>(app), 0);

        // The map changes while it burns.
        let drum = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Drum(_)));
        let at = drum.map(|b| b.at).expect("one is left");
        app.world_mut().resource_mut::<Play>().inputs.push(Input::Explode { at, size: 30 });
        updates(app, 20);
        assert!(!physics(app).flames().is_empty());
        key(app, window, KeyCode::KeyN);
        updates(app, 2);
        assert!(physics(app).flames().is_empty());
        let mut fires = app.world_mut().query_filtered::<&Visibility, With<fire::Fire>>();
        assert!(fires.iter(app.world()).all(|v| *v == Visibility::Hidden));
        assert_synced(app);
    }

    fn game(app: &App) -> &Game {
        &app.world().resource::<Shown>().game
    }

    fn selected(app: &App) -> &Body {
        let id = game(app).active().unwrap().worm;
        physics(app).bodies().iter().find(|b| b.id == id).unwrap()
    }

    fn state(app: &App) -> State {
        selected(app).worm().unwrap().state
    }

    /// Changes show at once, and are the worm's own.
    #[test]
    fn needs_game_fuse_and_bounce_are_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let line = |app: &mut App| {
            let mut query = app.world_mut().query::<(&hud::Line, &Visibility)>();
            query.iter(app.world()).any(|(_, v)| *v != Visibility::Hidden)
        };
        for _ in 0..500 {
            if game(app).active().is_some() {
                break;
            }
            app.update();
        }
        let first = selected(app).id;
        key(app, window, KeyCode::F2);
        for (code, fuse, bounce) in [(KeyCode::Digit5, 5000, 30), (KeyCode::KeyG, 5000, 60)] {
            key(app, window, code);
            updates(app, 3);
            assert_eq!(game(app).text().unwrap().0, Message::Weapon { weapon: Weapon::Grenade, left: Stock::UNLIMITED, fuse, bounce });
            assert!(line(app));
        }
        updates(app, 75);
        assert!(!line(app));
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 3);
        assert!(!line(app));
        press(app, window, KeyCode::Space, ButtonState::Released);
        updates(app, 4);
        let fuse = physics(app).bodies().iter().find_map(|b| match &b.kind {
            Kind::Missile(g) => Some(g.fuse),
            _ => None,
        });
        assert!((4800..=5000).contains(&fuse.unwrap()));
        for _ in 0..3000 {
            app.update();
            if game(app).active().is_some_and(|a| a.worm != first) {
                break;
            }
        }
        let arm = app.world().resource::<Arm>();
        assert_eq!((arm.weapon, arm.fuse, arm.bounce), (Weapon::Bazooka, 3, 30));
    }

    #[test]
    fn needs_game_a_bazooka_is_chosen_and_leaves_a_trail() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let puffs = |app: &mut App| {
            let mut query = app.world_mut().query::<&Effect>();
            query.iter(app.world()).filter(|e| e.kind == Kinds::Trail).count()
        };
        while game(app).active().is_none() {
            app.update();
        }
        for (code, weapon) in [(KeyCode::F2, Weapon::Grenade), (KeyCode::F1, Weapon::Bazooka)] {
            key(app, window, code);
            updates(app, 2);
            assert_eq!((selected(app).worm().unwrap().weapon, state(app)), (weapon, State::Aiming));
            assert_eq!(app.world().resource::<Arm>().weapon, weapon);
            assert!(matches!(game(app).text(), Some((Message::Weapon { weapon: w, .. }, _)) if w == weapon));
        }
        press(app, window, KeyCode::ArrowUp, ButtonState::Pressed);
        // Straight up and down again: there is a cliff beside it, and the sea.
        app.world_mut().resource_mut::<Shown>().game.world.wind = 0;
        updates(app, 64);
        press(app, window, KeyCode::ArrowUp, ButtonState::Released);
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 30);
        press(app, window, KeyCode::Space, ButtonState::Released);
        while missiles(app) == 0 {
            assert_eq!(puffs(app), 0);
            app.update();
        }
        let (mut most, mut ticks) = (0, 0);
        while missiles(app) == 1 {
            let from = physics(app).bodies().last().unwrap().at;
            app.update();
            // Those that show for the first time are where the missile is drawn from, not ahead of it.
            let mut query = app.world_mut().query::<(&Effect, &Visibility)>();
            for (e, v) in query.iter(app.world()).filter(|(e, _)| e.kind == Kinds::Trail && e.phase <= PUFF) {
                let at = Vec2::new(from[0] as f32, from[1] as f32) / 65536.0;
                assert_eq!(*v != Visibility::Hidden, e.phase == PUFF);
                assert!(e.phase < PUFF || (e.at - at).abs().max_element() <= 0.51, "{} {at}", e.at);
            }
            assert_synced(app);
            most = most.max(puffs(app));
            ticks += 1;
            assert!(ticks < 460);
        }
        assert!(ticks > 14 && (24..=28).contains(&most), "{ticks} {most}");
        updates(app, 12);
        assert!(puffs(app) > 0);
        updates(app, 1);
        assert_eq!(puffs(app), 0);
    }

    /// The next one in the key's row each time, and what a banana bomb scatters is shown.
    #[test]
    fn needs_game_clusters_are_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        while game(app).active().is_none() {
            app.update();
        }
        for (code, weapon) in [
            (KeyCode::F1, Weapon::HomingMissile),
            (KeyCode::F1, Weapon::Mortar),
            (KeyCode::F1, Weapon::HomingPigeon),
            (KeyCode::F1, Weapon::Bazooka),
            (KeyCode::F2, Weapon::Grenade),
            (KeyCode::F2, Weapon::ClusterBomb),
            (KeyCode::F2, Weapon::BananaBomb),
        ] {
            key(app, window, code);
            updates(app, 2);
            assert_eq!(selected(app).worm().unwrap().weapon, weapon);
        }
        throw(app, Weapon::BananaBomb, 1000, 0x2000);
        let mut most = 0;
        for _ in 0..600 {
            app.update();
            assert_synced(app);
            most = most.max(missiles(app));
        }
        assert_eq!((most, missiles(app)), (5, 0));
    }

    /// Thrown from the sky: seen as it flies, its flames where it lands. By F10.
    #[test]
    fn needs_game_a_petrol_bomb_burns() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        selected_when_begun(app);
        key(app, window, KeyCode::F10);
        updates(app, 25);
        assert_eq!(selected(app).worm().unwrap().weapon, Weapon::PetrolBomb);
        throw(app, Weapon::PetrolBomb, 3000, 0);
        let mut flew = false;
        for _ in 0..600 {
            app.update();
            assert_synced(app);
            let missile = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_))).map(|b| b.id);
            let mut looks = app.world_mut().query::<(&Looks, &Sprite)>();
            flew |= looks.iter(app.world()).any(|(l, s)| Some(l.body) == missile && s.custom_size.is_none_or(|s| s.x > 1.0));
            if physics(app).flames().len() > 10 {
                break;
            }
        }
        assert!(flew && missiles(app) == 0 && physics(app).flames().len() > 10);
        let mut fires = app.world_mut().query_filtered::<&Visibility, With<fire::Fire>>();
        assert!(fires.iter(app.world()).filter(|v| **v != Visibility::Hidden).count() > 5);
    }

    /// F3's row; an uzi's casings fall and go.
    #[test]
    fn needs_game_guns_are_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        while game(app).active().is_none() {
            app.update();
        }
        let row = [Weapon::Shotgun, Weapon::Handgun, Weapon::Uzi, Weapon::Minigun];
        for &weapon in row.iter().chain(&row[..3]) {
            key(app, window, KeyCode::F3);
            updates(app, 2);
            assert_eq!((selected(app).worm().unwrap().weapon, app.world().resource::<Arm>().weapon), (weapon, weapon));
        }
        let casings = |app: &mut App| {
            let mut query = app.world_mut().query::<&Effect>();
            query.iter(app.world()).filter(|e| e.kind == Kinds::Casing).count()
        };
        // Level it would hit the slope before it.
        press(app, window, KeyCode::ArrowUp, ButtonState::Pressed);
        updates(app, 40);
        press(app, window, KeyCode::ArrowUp, ButtonState::Released);
        key(app, window, KeyCode::Space);
        let mut most = 0;
        for _ in 0..75 {
            app.update();
            assert_synced(app);
            most = most.max(casings(app));
        }
        assert_eq!(most, 10);
        updates(app, 110);
        assert_eq!((casings(app), missiles(app)), (0, 0));
    }

    /// F5's row: no crosshair; the stick burns down, the mine blinks, a dud smokes.
    #[test]
    fn needs_game_dynamite_and_mines_are_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        while game(app).active().is_none() {
            app.update();
        }
        let sight = |app: &mut App| {
            let mut query = app.world_mut().query::<(&Hud, &Visibility)>();
            query.iter(app.world()).any(|(h, v)| matches!(h, Hud::Sight) && *v != Visibility::Hidden)
        };
        let images = |app: &mut App, what: fn(&Kind) -> bool| {
            let id = physics(app).bodies().iter().rfind(|b| what(&b.kind)).map(|b| b.id)?;
            let mut query = app.world_mut().query::<(&Looks, &Sprite)>();
            query.iter(app.world()).find(|(l, _)| l.body == id).map(|(_, s)| s.image.id())
        };
        for weapon in [Weapon::Dynamite, Weapon::Mine, Weapon::Sheep, Weapon::Dynamite] {
            key(app, window, KeyCode::F5);
            updates(app, 25);
            assert_eq!((selected(app).worm().unwrap().weapon, state(app), sight(app)), (weapon, State::Aiming, false));
        }
        key(app, window, KeyCode::Space);
        updates(app, 5);
        assert_eq!(missiles(app), 1);
        let mut seen = std::collections::HashSet::new();
        while missiles(app) == 1 {
            seen.extend(images(app, |k| matches!(k, Kind::Missile(_))));
            app.update();
            assert_synced(app);
        }
        assert!(seen.len() > 100, "{}", seen.len());

        // Beside one of the map's; whether it goes off or out is the seed's.
        let last = |app: &App| {
            let mine = physics(app).bodies().iter().rfind(|b| matches!(b.kind, Kind::Mine(_)))?;
            let Kind::Mine(m) = &mine.kind else { unreachable!() };
            Some((mine.at, m.lit, m.dud))
        };
        let before = selected_when_begun(app);
        let (at, lit, _) = last(app).unwrap();
        assert!(!lit);
        let act = Act::Place([at[0], at[1] - 30 * ONE]);
        app.world_mut().resource_mut::<Play>().inputs.push(Input::Worm { id: before, act });
        updates(app, 30);
        assert!(last(app).unwrap().1);
        let mut looks = std::collections::HashSet::new();
        let at = last(app).unwrap().0;
        while last(app).is_some_and(|l| l.0 == at && l.1) {
            looks.extend(images(app, |k| matches!(k, Kind::Mine(_))));
            app.update();
            assert_synced(app);
        }
        assert_eq!(looks.len(), 2);

        app.world_mut().resource_mut::<Play>().events.push(Event::Dud(at));
        let count = count::<Effect>(app);
        app.update();
        assert_eq!(self::count::<Effect>(app), count + 10);
    }

    /// Waits for a turn; its worm.
    fn selected_when_begun(app: &mut App) -> u32 {
        while game(app).active().is_none() {
            app.update();
        }
        selected(app).id
    }

    /// F8: shot up in a cave, held, reeled, let go; the line and hook are there just then.
    /// Over each sick worm a green one; the gas itself.
    #[test]
    fn needs_game_poison_is_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let mut setup = app.world_mut().resource_mut::<Setup>();
        (setup.scheme.round, setup.scheme.sudden) = (0, physics::turn::Sudden::Nuclear);
        key(app, window, KeyCode::KeyR);
        let tints = |app: &mut App| {
            let mut tints = app.world_mut().query_filtered::<(&Transform, &Visibility), With<poison::Tint>>();
            tints.iter(app.world()).filter(|t| *t.1 != Visibility::Hidden).map(|t| t.0.scale).collect::<Vec<_>>()
        };
        assert!(tints(app).is_empty());
        for _ in 0..4000 {
            if game(app).active().is_some() {
                break;
            }
            app.update();
        }
        let worms: Vec<_> = physics(app).bodies().iter().filter_map(Body::worm).cloned().collect();
        assert!(worms.iter().all(|w| w.sick == 5));
        let shown = tints(app);
        assert!(shown.len() == worms.len() && shown.iter().all(|s| s.x > 1.0 && s.y > 1.0), "{shown:?}");
        let id = selected(app).id;
        for act in [Act::Choose(Weapon::SuicideBomber), Act::Fire] {
            app.world_mut().resource_mut::<Play>().inputs.push(Input::Worm { id, act });
            app.update();
        }
        for _ in 0..200 {
            if !physics(app).gas().is_empty() {
                break;
            }
            app.update();
        }
        updates(app, 5);
        let mut clouds = app.world_mut().query_filtered::<&Visibility, With<poison::Cloud>>();
        let clouds = clouds.iter(app.world()).filter(|&&v| v != Visibility::Hidden).count();
        assert_eq!((clouds, physics(app).gas().len()), (20, 20));
        assert_eq!(tints(app).len(), worms.len() - 1);
        updates(app, 100);
        assert!(physics(app).gas().is_empty());
    }

    #[test]
    fn needs_game_the_rope_is_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        while game(app).active().is_none() {
            app.update();
        }
        let shown = |app: &mut App| {
            let mut line = app.world_mut().query_filtered::<&Visibility, With<rope::Line>>();
            let line = *line.single(app.world()).unwrap() != Visibility::Hidden;
            let mut hook = app.world_mut().query_filtered::<&Visibility, With<rope::Hook>>();
            assert_eq!(*hook.single(app.world()).unwrap() != Visibility::Hidden, line);
            line
        };
        key(app, window, KeyCode::F8);
        updates(app, 2);
        assert_eq!((selected(app).worm().unwrap().weapon, shown(app)), (Weapon::NinjaRope, false));
        // Under a ceiling 60 to 200 px up.
        let under = {
            let land = &physics(app).land;
            let map = land.bounds();
            let open = |x: i32, y: i32| (-12..=12).all(|dx| (0..60).all(|dy| !land.solid(x + dx, y - dy)));
            let ceiling = |x: i32, y: i32| (60..200).any(|dy| land.solid(x, y - dy));
            let places = (100..map.x1 - 100).step_by(8).flat_map(|x| (300..map.y1 - 100).step_by(8).map(move |y| (x, y)));
            places.into_iter().find(|&(x, y)| open(x, y) && land.solid(x, y + 8) && ceiling(x, y))
        };
        let (x, y) = under.expect("a cave on the first map");
        let id = selected(app).id;
        let act = Act::Place([x * ONE, (y - 12) * ONE]);
        app.world_mut().resource_mut::<Play>().inputs.push(Input::Worm { id, act });
        updates(app, 60);
        assert_eq!(selected(app).id, id);
        press(app, window, KeyCode::ArrowUp, ButtonState::Pressed);
        updates(app, 150);
        press(app, window, KeyCode::ArrowUp, ButtonState::Released);
        updates(app, 2);
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 2);
        press(app, window, KeyCode::Space, ButtonState::Released);
        assert_eq!((state(app), shown(app)), (State::Roping, true));
        while state(app) == State::Roping {
            assert!(shown(app));
            app.update();
        }
        assert_eq!((state(app), shown(app)), (State::Hanging, true));
        let length = |app: &App| {
            let rope = selected(app).rope.as_ref().unwrap();
            (world_at(rope.anchor) - world_at(selected(app).at)).length()
        };
        let before = length(app);
        press(app, window, KeyCode::ArrowUp, ButtonState::Pressed);
        updates(app, 5);
        press(app, window, KeyCode::ArrowUp, ButtonState::Released);
        app.update();
        assert!(shown(app) && length(app) < before - 8.0, "{before} {}", length(app));
        let text = app.world_mut().query_filtered::<&ui::Text, With<hud::Line>>().single(app.world()).unwrap().text.clone();
        assert_eq!(text, "3 Shots Remaining");
        // Boxed: grown by now; anew for another weapon, ahead of the worm.
        let boxed = |app: &mut App| {
            let at = world_at(selected(app).at);
            let mut query = app.world_mut().query_filtered::<(&Transform, &Visibility), With<weapon_box::WeaponBox>>();
            let (transform, visibility) = query.single(app.world()).unwrap();
            (*visibility != Visibility::Hidden).then(|| (transform.scale.x, transform.translation.truncate() - at))
        };
        updates(app, 10);
        assert_eq!(boxed(app).map(|b| b.0), Some(30.0));
        key(app, window, KeyCode::F5);
        updates(app, 3);
        assert_eq!((state(app), selected(app).worm().unwrap().weapon), (State::Hanging, Weapon::Dynamite));
        assert!(boxed(app).is_some_and(|b| b.0 < 20.0), "{:?}", boxed(app));
        updates(app, 15);
        let (size, by) = boxed(app).unwrap();
        assert!(size == 30.0 && by.distance(Vec2::new(20.0 * selected(app).worm().unwrap().facing as f32, 28.0)) < 20.0, "{by}");
        key(app, window, KeyCode::F8);
        updates(app, 2);
        // Swapped on the rope: Enter fires (the rope: nothing), Space lets go, then shoots again.
        key(app, window, KeyCode::Enter);
        app.update();
        assert_eq!(state(app), State::Hanging);
        key(app, window, KeyCode::Space);
        app.update();
        assert_eq!((state(app), shown(app), boxed(app)), (State::LetGo, false, None));
        key(app, window, KeyCode::Space);
        app.update();
        for _ in 0..30 {
            if state(app) != State::LetGo {
                break;
            }
            assert!(shown(app));
            app.update();
        }
        assert_eq!((state(app), shown(app)), (State::Hanging, true));
    }

    /// Straight up from the sky: an arrow at the view's top while it is above, then none.
    #[test]
    fn needs_game_a_missile_above_the_map_is_pointed_at() {
        let Some((mut app, _)) = app() else { return };
        let app = &mut app;
        let shown = |app: &mut App| {
            let mut query = app.world_mut().query::<(&Pointer, &Transform, &Visibility)>();
            let shown = query.iter(app.world()).filter(|(.., v)| **v != Visibility::Hidden);
            shown.map(|(p, t, _)| (matches!(p, Pointer::Arrow(_)), t.translation.truncate())).collect::<Vec<_>>()
        };
        // Closer, the camera keeps up with it for longer.
        app.world_mut().resource_mut::<Controls>().zoom = 1.0;
        app.update();
        app.world_mut().resource_mut::<Shown>().game.world.wind = 0;
        throw(app, Weapon::Bazooka, 3000, ONE);
        while missiles(app) == 0 {
            assert_eq!(shown(app), []);
            app.update();
        }
        let zoom = app.world().resource::<Controls>().zoom;
        let mut pointed = 0;
        while missiles(app) == 1 {
            app.update();
            let mut query = app.world_mut().query_filtered::<&Transform, With<Camera2d>>();
            let top = query.single(app.world()).unwrap().translation.y + 540.0 / zoom;
            let at = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_))).map(|b| world_at(b.at));
            let shown = shown(app);
            // (It is drawn up to a tick behind.)
            let far = at.is_some_and(|at| at.y > top + 25.0);
            let near = at.is_none_or(|at| at.y < top - 25.0);
            assert!((!far || shown.len() == 2) && (!near || shown.is_empty()), "{at:?} {top} {shown:?}");
            for (arrow, place) in &shown {
                // Up to half the sprite off.
                let from = if *arrow { 0.0 } else { 32.0 + 32.0 };
                assert!((place.y - (top - POINTER_IN)).abs() <= 30.0 + from, "{place} {top}");
            }
            pointed += !shown.is_empty() as usize;
        }
        assert!(pointed > 50, "{pointed}");
        updates(app, 2);
        assert_eq!(shown(app), []);
    }

    #[test]
    fn needs_game_worms_do_as_told() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        assert_eq!(physics(app).bodies().len(), BODIES);
        assert_synced(app);

        let from = selected(app).at[0];
        press(app, window, KeyCode::ArrowRight, ButtonState::Pressed);
        updates(app, 5);
        assert_eq!(state(app), State::Walking);
        updates(app, 20);
        press(app, window, KeyCode::ArrowRight, ButtonState::Released);
        updates(app, 2);
        assert_ne!(state(app), State::Walking);
        assert!(selected(app).at[0] > from);

        key(app, window, KeyCode::Enter);
        assert_eq!(state(app), State::Crouching);
        updates(app, 25);
        assert_eq!(state(app), State::Jumping);
        // Wherever it lands; if it tumbled, it is the next one's turn.
        for _ in 0..1000 {
            app.update();
            if game(app).active().is_some() && state(app) == State::Aiming {
                break;
            }
        }

        let hud = |app: &mut App| {
            let mut query = app.world_mut().query::<(&Hud, &Visibility)>();
            query.iter(app.world()).filter(|(h, v)| !matches!(h, Hud::Arrow) && **v != Visibility::Hidden).count()
        };
        // By itself, once it stood for a while: the crosshair.
        assert_eq!((state(app), hud(app)), (State::Aiming, 1));
        key(app, window, KeyCode::F2);
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 20);
        assert_eq!(state(app), State::Charging);
        // 20 * 0x369 / 0x1000 dots.
        assert!((4..=6).contains(&hud(app)), "{}", hud(app));
        press(app, window, KeyCode::Space, ButtonState::Released);
        updates(app, 4);
        assert_eq!(missiles(app), 1);
        assert_synced(app);

        // In flight.
        key(app, window, KeyCode::KeyN);
        updates(app, 2);
        assert_eq!((missiles(app), physics(app).bodies().len()), (0, BODIES));
        assert_synced(app);
    }

    /// The active worm's labels and arrow.
    #[test]
    fn needs_game_labels_slide_away() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        for _ in 0..1000 {
            app.update();
            if game(app).active().is_some() && state(app) == State::Aiming {
                break;
            }
        }
        let slid = |app: &App| {
            let gauge = &app.world().resource::<Play>().gauges[&selected(app).id];
            (gauge.labels.now, gauge.arrow.now)
        };
        // Of the active worm: health and name; the arrow.
        let seen = |app: &mut App| {
            let id = selected(app).id;
            let world = app.world_mut();
            let looks = world.query::<(Entity, &Looks)>().iter(world).find(|(_, l)| l.body == id).unwrap().0;
            let mut labels = world.query::<(&ChildOf, &Visibility)>();
            let labels = labels.iter(world).filter(|(c, v)| c.parent() == looks && **v != Visibility::Hidden).count();
            let mut hud = world.query::<(&Hud, &Visibility)>();
            let arrow = hud.iter(world).any(|(h, v)| matches!(h, Hud::Arrow) && *v != Visibility::Hidden);
            (labels, arrow)
        };
        assert_eq!((slid(app), seen(app)), ((ONE, ONE), (2, true)));
        key(app, window, KeyCode::KeyG);
        updates(app, 10);
        let (labels, arrow) = slid(app);
        assert!(0 < labels && labels < ONE && labels == arrow);
        updates(app, 60);
        assert_eq!((slid(app), seen(app)), ((0, 0), (0, false)));
        // Only the health.
        key(app, window, KeyCode::Delete);
        updates(app, 70);
        assert_eq!((slid(app), seen(app)), ((ONE, ONE), (1, true)));
        key(app, window, KeyCode::KeyG);
        updates(app, 70);
        assert_eq!(slid(app), (0, 0));
        updates(app, SLIDE_IDLE as usize);
        assert_eq!(slid(app), (ONE, ONE));
    }

    /// Two turns pass, a worm dies, and a round ends.
    #[test]
    fn needs_game_a_round_is_shown() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let mut turns = Vec::new();
        let step = |app: &mut App, turns: &mut Vec<u32>| {
            app.update();
            assert_synced(app);
            if let Some(active) = game(app).active()
                && turns.last() != Some(&active.worm)
            {
                turns.push(active.worm);
            }
        };
        let hurt = |app: &mut App, id: u32, size: i32| {
            let body = physics(app).bodies().iter().find(|b| b.id == id).unwrap();
            let at = [body.at[0], body.at[1] + 10 * ONE];
            app.world_mut().resource_mut::<Play>().inputs.push(Input::Explode { at, size });
        };
        let number = |app: &mut App| {
            let mut query = app.world_mut().query::<(&Label, &Visibility)>();
            query.iter(app.world()).any(|(l, v)| matches!(l, Label::Number) && *v != Visibility::Hidden)
        };
        for _ in 0..3 {
            step(app, &mut turns);
        }
        let first = turns[0];
        for _ in 0..4 {
            hurt(app, first, 100);
            step(app, &mut turns);
        }
        let mut numbers = 0;
        while turns.len() < 3 {
            // Past the hot-seat pause and through the clock.
            step(app, &mut turns);
            numbers += number(app) as usize;
            assert!(physics(app).ticks() < 10_000);
        }
        assert!(numbers > 0);
        assert!(game(app).teams[0].worms[0].gone && !physics(app).bodies().iter().any(|b| b.id == first));
        assert_ne!(turns[1], turns[2]);

        // The water takes the rest, land too: a drum under water on land would be busy for ever.
        let world = &mut app.world_mut().resource_mut::<Shown>().game.world;
        world.land.flood(0..world.water);
        world.water = 0;
        while !game(app).ended() {
            step(app, &mut turns);
            assert!(physics(app).ticks() < 20_000);
        }
        key(app, window, KeyCode::KeyR);
        app.update();
        assert!(!game(app).ended() && of_the_map(app) == BODIES);
        assert_synced(app);
    }

    /// Without a crate, which may come before the first turn.
    fn of_the_map(app: &App) -> usize {
        physics(app).bodies().iter().filter(|b| !matches!(b.kind, Kind::Crate(_))).count()
    }

    /// A crate is drawn while it comes down and lies, and is gone once taken.
    #[test]
    fn needs_game_crates_are_shown() {
        let Some((mut app, _)) = app() else { return };
        let app = &mut app;
        while game(app).active().is_none() {
            app.update();
        }
        let worm = selected(app).clone();
        for (up, goods) in [(300, Goods::Health(25)), (300, Goods::Weapon { weapon: Weapon::LowGravity, count: 1 }), (10, Goods::Weapon { weapon: Weapon::Sheep, count: 1 })] {
            let at = [worm.at[0], worm.at[1] - up * ONE];
            let id = app.world_mut().resource_mut::<Shown>().game.world.spawn_crate(at, goods);
            updates(app, 3);
            let mut looks = app.world_mut().query::<&Looks>();
            let looks = looks.iter(app.world()).find(|l| l.body == id).unwrap();
            assert!(looks.size.x > 10.0 && looks.size.y > 10.0, "{:?}", looks.size);
            assert_synced(app);
        }
    }

    /// Every map has room for them.
    #[test]
    fn needs_game_all_maps_have_worms() {
        let Some((mut app, window)) = app() else { return };
        for map in 0..62 {
            let bodies = physics(&app).bodies();
            assert_eq!(of_the_map(&app), BODIES, "{map}");
            assert!(bodies.iter().filter_map(Body::worm).all(|w| w.state != State::Falling), "{map}");
            key(&mut app, window, KeyCode::KeyN);
            app.update();
        }
    }

    /// Up by a right click with what is left, steered by keys and mouse, away by a pick or another right click; the worm gets
    /// none of it.
    #[test]
    fn needs_game_the_weapon_panel_is_used() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        let panel = |app: &App| {
            let panel = app.world().resource::<Panel>();
            (panel.is_up(), panel.pointed())
        };
        let click = |app: &mut App, button| {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                app.world_mut().write_message(MouseButtonInput { button, state, window });
                app.update();
            }
        };
        let hidden = |app: &mut App| {
            let mut query = app.world_mut().query_filtered::<&Visibility, With<weapon_panel::Body>>();
            *query.single(app.world()).unwrap() == Visibility::Hidden
        };
        assert!(!panel(app).0 && hidden(app));
        let id = selected_when_begun(app);
        updates(app, 100);
        let at = selected(app).at;
        click(app, MouseButton::Right);
        assert_eq!((panel(app), hidden(app)), ((true, Some(Weapon::Bazooka)), false));
        let weapons = app.world().resource::<Panel>().weapons();
        assert_eq!(weapons.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4, 4, 4, 3, 3, 3, 1, 2]);

        // One cell with each press, not past the last row.
        for (code, weapon) in [
            (KeyCode::ArrowRight, Some(Weapon::HomingMissile)),
            (KeyCode::ArrowDown, Some(Weapon::ClusterBomb)),
            (KeyCode::ArrowRight, Some(Weapon::BananaBomb)),
            (KeyCode::ArrowRight, Some(Weapon::BattleAxe)),
            (KeyCode::ArrowRight, None),
            (KeyCode::ArrowLeft, Some(Weapon::BattleAxe)),
            (KeyCode::ArrowLeft, Some(Weapon::BananaBomb)),
            (KeyCode::ArrowUp, Some(Weapon::Mortar)),
            (KeyCode::ArrowUp, Some(Weapon::Mortar)),
            (KeyCode::ArrowRight, Some(Weapon::HomingPigeon)),
            (KeyCode::ArrowRight, None),
        ] {
            press(app, window, code, ButtonState::Pressed);
            updates(app, 3);
            press(app, window, code, ButtonState::Released);
            updates(app, 15);
            assert_eq!(panel(app), (true, weapon), "{code:?}");
        }
        // An empty cell: nothing.
        click(app, MouseButton::Left);
        assert!(panel(app).0);
        let move_by = |app: &mut App, x: f32, y: f32| {
            app.world_mut().write_message(bevy::input::mouse::MouseMotion { delta: Vec2::new(x, y) });
            app.update();
        };
        move_by(app, -1000.0, 1000.0);
        assert_eq!(panel(app).1, Some(Weapon::PetrolBomb));
        move_by(app, 0.0, -1000.0);
        // Two physical px to one of the panel's.
        move_by(app, 2.0 * 100.0, 0.0);
        assert_eq!(panel(app).1, Some(Weapon::Mortar));
        key(app, window, KeyCode::Space);
        updates(app, 2);
        assert_eq!((selected(app).id, selected(app).at, state(app)), (id, at, State::Aiming));
        assert_eq!(selected(app).worm().unwrap().weapon, Weapon::Mortar);
        assert!(!panel(app).0 && !hidden(app));
        updates(app, 20);
        assert!(hidden(app) && app.world().resource::<Panel>().is_out());

        click(app, MouseButton::Right);
        assert!(panel(app).0);
        click(app, MouseButton::Right);
        assert!(!panel(app).0);
        // Away with the turn's shot.
        click(app, MouseButton::Right);
        key(app, window, KeyCode::F2);
        updates(app, 2);
        assert_eq!((panel(app).0, selected(app).worm().unwrap().weapon), (false, Weapon::Grenade));
        key(app, window, KeyCode::Space);
        updates(app, 5);
        click(app, MouseButton::Right);
        assert!(!panel(app).0);
    }

    /// Sheep and skunk with the keys: laid, seen in several frames, gone with the next press; the skunk's second one is another.
    #[test]
    fn needs_game_animals_are_let_go() {
        for (code, presses, weapon, bursts) in [(KeyCode::F5, 3, Weapon::Sheep, 1), (KeyCode::F10, 2, Weapon::Skunk, 2)] {
            let Some((mut app, window)) = app() else { return };
            let app = &mut app;
            selected_when_begun(app);
            for _ in 0..presses {
                key(app, window, code);
                updates(app, 25);
            }
            assert_eq!(selected(app).worm().unwrap().weapon, weapon);
            key(app, window, KeyCode::Space);
            updates(app, 5);
            for _ in 0..bursts {
                let id = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_))).unwrap().id;
                let mut seen = std::collections::HashSet::new();
                for _ in 0..25 {
                    app.update();
                    assert_synced(app);
                    let mut query = app.world_mut().query::<(&Looks, &Sprite)>();
                    seen.extend(query.iter(app.world()).find(|(l, _)| l.body == id).map(|(_, s)| s.image.id()));
                }
                assert!(seen.len() > 5, "{weapon:?}: {}", seen.len());
                key(app, window, KeyCode::Space);
                updates(app, 2);
                assert!(!physics(app).bodies().iter().any(|b| b.id == id));
            }
            assert_eq!(missiles(app), 0);
        }
    }

    /// The cursor takes mouse and keys until a click; then a marker stays until the missile is gone, which got there.
    #[test]
    fn needs_game_a_target_is_picked() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        selected_when_begun(app);
        updates(app, 100);
        let signs = |app: &mut App| {
            let mut query = app.world_mut().query::<(&target::Sign, &Visibility)>();
            let mut shown = [false; 2];
            query.iter(app.world()).for_each(|(s, v)| shown[matches!(s, target::Sign::Marker) as usize] = *v != Visibility::Hidden);
            shown
        };
        assert_eq!(signs(app), [false; 2]);
        key(app, window, KeyCode::F1);
        updates(app, 2);
        assert_eq!((selected(app).worm().unwrap().weapon, signs(app)), (Weapon::HomingMissile, [true, false]));
        let from = selected(app).at;
        press(app, window, KeyCode::ArrowRight, ButtonState::Pressed);
        updates(app, 10);
        press(app, window, KeyCode::ArrowRight, ButtonState::Released);
        app.update();
        assert_eq!(selected(app).at, from);
        let zoom = app.world().resource::<Controls>().zoom;
        app.world_mut().write_message(bevy::input::mouse::MouseMotion { delta: Vec2::new(-40.0, -200.0) * zoom });
        app.update();
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(MouseButtonInput { button: MouseButton::Left, state, window });
            app.update();
        }
        updates(app, 2);
        let to = selected(app).worm().unwrap().target.unwrap();
        let by = [0, 1].map(|k| (to[k] - from[k]) as f32 / 65536.0);
        assert!(by[0].abs() < 6.0 && (by[1] + 232.0).abs() < 2.0, "{by:?}");
        assert_eq!((signs(app), state(app), missiles(app)), ([false, true], State::Aiming, 0));
        press(app, window, KeyCode::ArrowUp, ButtonState::Pressed);
        updates(app, 64);
        press(app, window, KeyCode::ArrowUp, ButtonState::Released);
        press(app, window, KeyCode::Space, ButtonState::Pressed);
        updates(app, 30);
        press(app, window, KeyCode::Space, ButtonState::Released);
        updates(app, 5);
        let (mut nearest, mut images) = (f32::MAX, std::collections::HashSet::new());
        while let Some(body) = physics(app).bodies().iter().find(|b| matches!(b.kind, Kind::Missile(_))) {
            nearest = nearest.min(world_at(body.at).distance(world_at(to)));
            let id = body.id;
            assert!(signs(app)[1]);
            let mut query = app.world_mut().query::<(&Looks, &Sprite)>();
            images.extend(query.iter(app.world()).find(|(l, _)| l.body == id).map(|(_, s)| s.image.id()));
            app.update();
            assert_synced(app);
        }
        assert!(nearest < 20.0 && images.len() > 5, "{nearest} {}", images.len());
        updates(app, 60);
        assert_eq!(signs(app), [false; 2]);
    }

    /// By the mouse, in the range; it follows again 2 s later, or with a weapon chosen. Not while the panel is up.
    #[test]
    fn needs_game_the_view_is_panned() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        selected_when_begun(app);
        updates(app, 100);
        let camera = |app: &mut App| {
            let mut query = app.world_mut().query_filtered::<&Transform, With<Camera2d>>();
            query.single(app.world()).unwrap().translation.truncate()
        };
        let move_by = |app: &mut App, x: f32, y: f32| {
            app.world_mut().write_message(bevy::input::mouse::MouseMotion { delta: Vec2::new(x, y) });
            app.update();
        };
        app.world_mut().resource_mut::<Controls>().zoom = 2.0;
        updates(app, 200);
        let from = camera(app);
        move_by(app, 100.0, -60.0);
        assert!((camera(app) - from).distance(Vec2::new(50.0, 30.0)) <= 1.0, "{from} {}", camera(app));
        let panned = camera(app);
        updates(app, 95);
        assert_eq!(camera(app), panned);
        updates(app, 200);
        assert!(camera(app).distance(from) <= 1.0, "{from} {}", camera(app));

        move_by(app, 400.0, 0.0);
        let panned = camera(app);
        key(app, window, KeyCode::F2);
        updates(app, 5);
        assert!(camera(app).distance(from) < panned.distance(from) - 20.0);

        move_by(app, -1e6, -1e6);
        let corner = Vec2::new(-2046.0 + 480.0, 2046.0 - 270.0);
        assert!(camera(app).distance(corner) <= 1.0, "{}", camera(app));

        updates(app, 400);
        let button = MouseButton::Right;
        app.world_mut().write_message(MouseButtonInput { button, state: ButtonState::Pressed, window });
        app.update();
        assert!(app.world().resource::<Panel>().is_up());
        let before = camera(app);
        move_by(app, 100.0, 0.0);
        assert!(camera(app).distance(before) <= 1.0);
    }

    /// Esc closes the panel first; the click that holds the pointer again does nothing else.
    #[test]
    fn needs_game_the_pointer_is_let_go() {
        let Some((mut app, window)) = app() else { return };
        let app = &mut app;
        selected_when_begun(app);
        updates(app, 100);
        let click = |app: &mut App| {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                app.world_mut().write_message(MouseButtonInput { button: MouseButton::Right, state, window });
                app.update();
            }
        };
        let now = |app: &mut App| {
            let mut query = app.world_mut().query::<&bevy::window::CursorOptions>();
            let free = query.single(app.world()).unwrap().visible;
            (free, app.world().resource::<Panel>().is_up())
        };
        click(app);
        assert_eq!(now(app), (false, true));
        key(app, window, KeyCode::Escape);
        assert_eq!(now(app), (false, false));
        key(app, window, KeyCode::Escape);
        assert_eq!(now(app), (true, false));
        app.world_mut().write_message(bevy::input::mouse::MouseMotion { delta: Vec2::new(50.0, 0.0) });
        app.update();
        assert_eq!(app.world().resource::<Controls>().hold, 0.0);
        click(app);
        assert_eq!(now(app), (false, false));
        click(app);
        assert_eq!(now(app), (false, true));
    }
}
