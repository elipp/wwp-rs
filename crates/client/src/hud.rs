//! What is fixed to the window: the clocks, the wind, the teams' bars, a line of text. Made of `ui.rs`'s parts.

use std::io;

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use loader::archive::Archive;
use loader::img::{self, Img};
use physics::fixed::ONE;
use physics::gas::COMMENTS;
use physics::supply::{Goods, Sort};
use physics::turn::{HEALTH_COMMENTS, Message, UTILITY_COMMENTS, WEAPON_COMMENTS};
use physics::weapon::Weapon;

use crate::land_view::Shown;
use crate::setup::MAX_TEAMS;
use crate::ui::{self, Face, GREY, Place, QuadMesh, Text, WHITE, linear, look};
use crate::view;

const GAUGE: Vec2 = Vec2::new(181.0, 17.0);
/// Of the gauge, a tick. 0x40fac0.
const WIND_STEP: i32 = 0x147;
const EDGE: f32 = 6.0;
const ROW: f32 = 19.0;
/// The largest team's at the start, and with its frame.
const BAR: i32 = 100;
const BAR_HEIGHT: f32 = 17.0;
/// The frames overlap.
const BAR_ROW: f32 = 16.0;
/// From the middle to a bar and a name. (The original has the flag there: 12.)
const BAR_GAP: f32 = 1.0;
/// Not in a usual match.
const SHOW_TOTALS: bool = false;
/// The hot-seat pause's middle, from the top.
const PAUSE: f32 = 54.0;
/// Of the line of text, in or out. s.
const FADE: f32 = 0.18;

const BOTTOM_LEFT: Vec2 = Vec2::new(0.0, 1.0);

pub struct Files {
    /// `windl.img`, `windr.img`.
    wind: [Img; 2],
}

pub fn load(gfx: &Archive) -> io::Result<Files> {
    Ok(Files { wind: [img::parse(gfx.get("windl.img")?)?, img::parse(gfx.get("windr.img")?)?] })
}

/// As in `wind.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Uniform {
    size: Vec2,
    wind: f32,
    offset: f32,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Gauge {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    left: Handle<Image>,
    #[texture(2)]
    right: Handle<Image>,
}

look!(Gauge, Uniform, "wind.wesl");

/// As in `team_bar.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct BarUniform {
    fill: Vec4,
    border: Vec4,
    size: Vec2,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct BarLook {
    #[uniform(0)]
    uniform: BarUniform,
}

look!(BarLook, BarUniform, "team_bar.wesl");

#[derive(Component)]
pub enum Clock {
    Turn,
    Round,
    /// The hot-seat pause. 0x44ef90.
    Pause,
}

/// By team; its text, if it is one.
#[derive(Component)]
pub enum TeamRow {
    Name(usize),
    Bar(usize),
    Total(usize),
}

/// The line of text. 0..=1; own timing, not the queue's phase (2-3 ticks); kept when the text changes.
#[derive(Component, Default)]
pub struct Line(f32);

/// What the wind's gauge shows; runs after the world's.
#[derive(Resource, Default)]
pub struct Wind {
    shown: i32,
    phase: i32,
}

impl Wind {
    pub fn shown(&self) -> i32 {
        self.shown
    }

    pub fn follow(&mut self, wind: i32) {
        let way = wind - self.shown;
        self.shown += way.clamp(-WIND_STEP, WIND_STEP);
        self.phase = self.phase.wrapping_add(self.shown.abs() / 3 + 0x51e);
    }
}

pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    move |app| {
        let wind = files.wind.each_ref().map(|i| view::rgba(i.pixels.width, i.pixels.height, i.pixels.rgba(&i.palette)));
        app.add_plugins((Gauge::plugin, BarLook::plugin)).init_resource::<Wind>().add_systems(
            Startup,
            move |mut commands: Commands,
                  quad: Res<QuadMesh>,
                  mut images: ResMut<Assets<Image>>,
                  mut gauges: ResMut<Assets<Gauge>>,
                  mut bars: ResMut<Assets<BarLook>>| {
                commands.spawn((Clock::Turn, Text::default()));
                commands.spawn((Clock::Round, Text::default(), Place::at(BOTTOM_LEFT, Vec2::new(EDGE, -EDGE))));
                let pause = Place { of: Vec2::new(0.5, 0.0), own: Vec2::splat(0.5), at: Vec2::new(0.0, PAUSE), ..default() };
                commands.spawn((Clock::Pause, Text::default(), pause));
                for team in 0..MAX_TEAMS {
                    commands.spawn((TeamRow::Name(team), Text::default()));
                    commands.spawn((TeamRow::Total(team), Text::default()));
                    commands.spawn((TeamRow::Bar(team), quad.with(bars.add(BarLook { uniform: default() }))));
                }
                commands.spawn((Line::default(), Text::default(), Place::at(Vec2::new(0.5, 0.0), Vec2::new(0.0, 4.0))));
                let [left, right] = wind.clone().map(|i| images.add(i));
                let gauge = gauges.add(Gauge { uniform: default(), left, right });
                let place = Place { shown: true, size: GAUGE, ..Place::at(Vec2::ONE, Vec2::splat(-EDGE)) };
                commands.spawn((quad.with(gauge), place));
            },
        );
    }
}

pub fn name(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Bazooka => "Bazooka",
        Weapon::HomingMissile => "Homing Missile",
        Weapon::Mortar => "Mortar",
        Weapon::HomingPigeon => "Homing Pigeon",
        Weapon::Grenade => "Grenade",
        Weapon::ClusterBomb => "Cluster Bomb",
        Weapon::BananaBomb => "Banana Bomb",
        Weapon::BattleAxe => "Battle Axe",
        Weapon::Shotgun => "Shotgun",
        Weapon::Handgun => "Handgun",
        Weapon::Uzi => "Uzi",
        Weapon::Minigun => "Minigun",
        Weapon::FirePunch => "Fire Punch",
        Weapon::DragonBall => "Dragon Ball",
        Weapon::SuicideBomber => "Suicide Bomber",
        Weapon::Prod => "Prod",
        Weapon::Dynamite => "Dynamite",
        Weapon::Mine => "Mine",
        Weapon::Sheep => "Sheep",
        Weapon::BlowTorch => "Blow Torch",
        Weapon::PneumaticDrill => "Pneumatic Drill",
        Weapon::BaseballBat => "Baseball Bat",
        Weapon::NinjaRope => "Ninja Rope",
        Weapon::Bungee => "Bungee",
        Weapon::Parachute => "Parachute",
        Weapon::HolyHandGrenade => "Holy Hand Grenade",
        Weapon::PetrolBomb => "Petrol Bomb",
        Weapon::Skunk => "Skunk",
        Weapon::JetPack => "Jet Pack",
        Weapon::LowGravity => "Low Gravity",
        Weapon::FastWalk => "Fast Walk",
    }
}

/// `left`: see `Stock::of`; `fuse`, `bounce`: the worm's; only shown if the weapon takes them. 0x415a60.
fn weapon(weapon: Weapon, left: i32, fuse: i32, bounce: i32) -> String {
    let mut text = name(weapon).to_string();
    if left > 0 {
        text += &format!(" ({left})");
    }
    if weapon.row().takes_fuse() {
        text += &format!(", {} Sec", fuse / 1000);
    }
    if weapon.row().takes_bounce() {
        text += if bounce > 30 { ", MAX Bounce" } else { ", MIN Bounce" };
    }
    text
}

/// 0x927d70.
const SICK: [&str; COMMENTS] = [
    "{} is bug ridden.",
    "{} feels under the weather.",
    "{} has a fever.",
    "{} is a bio-hazard.",
    "{} is sick.",
    "{} is stricken.",
    "{} is poorly.",
    "{} is ill.",
    "{} needs medicine.",
    "{} is feeling a bit dodgy.",
    "{} has a virus.",
    "{} needs to see a doctor.",
    "{} is suffering.",
    "{} needs medical attention",
    "{} needs nursing.",
    "{} has the dreaded lurgie.",
    "{} is feeling ropey.",
];

/// 0x927838.
const WEAPON_CRATE: [&str; WEAPON_COMMENTS] = [
    "A weapon crate!",
    "A jewel from the heavens!",
    "A gift from the Gods!",
    "Party time!",
    "This ain't no packed lunch!",
    "I wonder what it contains?",
    "What's in the box?",
    "Quick! A weapon drop!",
    "First come, first served",
    "Lucky, lucky, lucky!",
    "Christmas comes early!",
    "Is it your birthday?",
    "How fortunate!",
    "Cool things come in small packages",
    "Someone likes you...",
    "Collect and destroy!",
    "Gift wrapped and ready to rock!",
    "It`s raining weapons!",
    "Can we tempt you with this?",
];

/// 0x927d48.
const HEALTH_CRATE: [&str; HEALTH_COMMENTS] = [
    "Certainly a healthy option...",
    "Dr Davidson's cure-all.",
    "Grab it while you can.",
    "Collect or save, the choice is yours.",
    "Energy bundle!",
    "This might save your bacon...",
    "Red cross, worm happy.",
    "Energy boost!",
    "Very tempting...",
];

/// 0x927d1c.
const UTILITY_CRATE: [&str; UTILITY_COMMENTS] = [
    "Tools for fools.",
    "DIY supplement.",
    "Utility dispensed.",
    "Special tools ahoy!",
    "Coo! That looks useful!",
    "Spanner Mana.",
    "Interesting...",
    "You might find this useful.",
    "Top tools...",
    "Collect or conquer?",
];

/// 0x464320, 0x464330, 0x464340.
fn shots(left: i32) -> String {
    match left {
        0 => "*** NO Shots Remaining ***".into(),
        1 => "1 Shot Remaining".into(),
        n => format!("{n} Shots Remaining"),
    }
}

/// 0x44b580.
pub fn line(time: Res<Time>, shown: Res<Shown>, line: Single<(&mut Line, &mut Text, &mut Place, &mut Sprite)>) {
    let game = &shown.game;
    let (mut line, mut label, mut place, mut sprite) = line.into_inner();
    // Once it is over, who won stays.
    let message = game.message().filter(|_| game.ended()).or(game.text().map(|t| t.0));
    let step = time.delta_secs() / FADE;
    line.0 = (line.0 + if message.is_some() { step } else { -step }).clamp(0.0, 1.0);
    if let Some(message) = message {
        let (team, text) = match message {
            Message::Turn { team, worm } => (Some(team), format!("{}'s turn", shown.name(team, worm))),
            Message::Weapon { weapon: which, left, fuse, bounce } => (None, weapon(which, left, fuse, bounce)),
            Message::Shots { team, left } => (Some(team), shots(left)),
            Message::Sick { team, worm, comment } => (None, SICK[comment].replace("{}", shown.name(team, worm))),
            Message::Crate { sort, comment } => {
                let text = match sort {
                    Sort::Weapon => WEAPON_CRATE[comment],
                    Sort::Health => HEALTH_CRATE[comment],
                    Sort::Utility => UTILITY_CRATE[comment],
                };
                (None, text.into())
            }
            Message::Took { team, goods: Goods::Weapon { weapon, count } } => (Some(team), format!("{count}x {}", name(weapon))),
            Message::Took { team, goods: Goods::Health(health) } => (Some(team), format!("+{health}")),
            Message::SuddenDeath => (None, "Sudden death!".into()),
            Message::Won(team) => (Some(team), format!("{} wins!", shown.teams[team].name)),
            Message::Draw => (None, "Draw".into()),
        };
        label.set_if_neq(Text { face: Face::Med(team.map(|t| shown.color(t))), text, border: WHITE });
    }
    place.shown = line.0 > 0.0;
    sprite.color = Color::WHITE.with_alpha(line.0);
}

pub fn clocks(shown: Res<Shown>, mut clocks: Query<(&Clock, &mut Text, &mut Place)>) {
    let game = &shown.game;
    let show_round = game.scheme.show_round;
    let team = game.active().map(|a| a.team);
    for (clock, mut text, mut place) in &mut clocks {
        place.shown = team.is_some()
            && match clock {
                Clock::Turn => true,
                Clock::Round => show_round,
                Clock::Pause => game.pause() > 0,
            };
        let Some(team) = team.filter(|_| place.shown) else { continue };
        text.set_if_neq(match clock {
            Clock::Turn => {
                *place = Place { shown: true, size: place.size, ..Place::at(BOTTOM_LEFT, Vec2::new(EDGE, -EDGE - if show_round { ROW } else { 0.0 })) };
                let ms = game.clock();
                let red = ms == 0 || ms <= 5000 && ms / 250 % 2 == 1;
                Text { face: Face::Large(red), text: ((ms + 999) / 1000).to_string(), border: shown.color(team).rgba() }
            }
            Clock::Round => {
                let s = (game.round() + 999) / 1000;
                Text { face: Face::Digits, text: format!("{:02}:{:02}", s / 60, s % 60), border: WHITE }
            }
            Clock::Pause => {
                let color = (ui::blink(game.world.ticks()) != 0).then(|| shown.color(team));
                let text = format!("{} : {} Sec", shown.teams[team].name, (game.pause() + 999) / 1000);
                Text { face: Face::Med(color), text, border: GREY }
            }
        });
    }
}

/// 0x4390d0.
pub fn teams(
    shown: Res<Shown>,
    mut looks: ResMut<Assets<BarLook>>,
    mut rows: Query<(&TeamRow, &mut Place, Option<&mut Text>, Option<&MeshMaterial2d<BarLook>>)>,
) {
    let game = &shown.game;
    let bars = game.bars() as f32 / ONE as f32;
    for (row, mut place, text, material) in &mut rows {
        let &(TeamRow::Name(n) | TeamRow::Bar(n) | TeamRow::Total(n)) = row;
        // One that is out is gone.
        let team = game.teams.get(n).filter(|t| bars > 0.0 && t.bar > 0);
        place.shown = team.is_some() && (SHOW_TOTALS || !matches!(row, TeamRow::Total(_)));
        let Some(team) = team.filter(|_| place.shown) else { continue };

        // Name and bar of the one whose turn it is are white half of the time.
        let flash = game.active().is_some_and(|a| a.team == n) && ui::blink(game.world.ticks()) != 0;
        let color = shown.color(n);
        let length = (team.bar * BAR >> 16) as f32 + 4.0;
        // From the middle; right of it, or left.
        let (x, own) = match row {
            TeamRow::Name(_) => (-BAR_GAP, 1.0),
            TeamRow::Bar(_) => (BAR_GAP, 0.0),
            TeamRow::Total(_) => (BAR_GAP + length + 2.0, 0.0),
        };
        let up = EDGE + BAR_HEIGHT + BAR_ROW * (game.teams.len() - 1 - n) as f32;
        place.of = Vec2::new(0.5, 1.0);
        place.own = Vec2::new(own, 0.0);
        place.at = Vec2::new(x, -bars * up);
        if let Some(mut text) = text {
            text.set_if_neq(match row {
                TeamRow::Total(_) => Text { face: Face::Digits, text: team.health().to_string(), border: color.rgba() },
                _ => Text { face: Face::Std((!flash).then_some(color)), text: shown.teams[n].name.clone(), border: GREY },
            });
        }
        if let Some(material) = material {
            place.size = Vec2::new(length, BAR_HEIGHT);
            let fill = linear(if flash { WHITE } else { color.bar() });
            ui::set(&mut looks, material, BarUniform { fill, border: linear(GREY), size: place.size });
        }
    }
}

pub fn gauge(wind: Res<Wind>, mut gauges: ResMut<Assets<Gauge>>, gauge: Single<&MeshMaterial2d<Gauge>>) {
    let uniform = Uniform {
        size: GAUGE,
        wind: (wind.shown * 3).clamp(-ONE, ONE) as f32 / ONE as f32,
        offset: (wind.phase.wrapping_mul(8) >> 16 & 7) as f32,
    };
    ui::set(&mut gauges, *gauge, uniform);
}
