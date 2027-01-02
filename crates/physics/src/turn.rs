//! `Task_TurnGame` (0x454160, update 0x455610): whose turn it is, the clocks, and what is settled between turns.
//! Left out: comments (0x454b50), crates with super weapons, the nuclear strike's looks, cheering.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::bag::Bag;
use crate::body::{Body, Kind};
use crate::fixed::{ONE, div};
use crate::missile::TICK_MS;
use crate::supply::{Goods, Sort, Taken};
use crate::weapon::{FAST_WALK, LOW_GRAVITY, Stock, Weapon};
use crate::world::{Event, GRAVITY, Input, World};
use crate::worm::{Act, FALL_DAMAGE, HEALTH, Worm};

/// The teams' bars slide by it, a tick. 0x44b000.
const SLIDE: i32 = 0xccc;
/// Ticks from a turn's first action until they leave.
const BARS: i32 = 50;
/// Of a bar's length, a tick: 1 px.
const BAR_STEP: i32 = 0x28f;
/// Of a nuclear strike. Scheme +0x5466.
const FALLOUT: i32 = 5;
/// At a time.
const CRATES: usize = 5;
/// Of a team's utilities, those that end as its next turn starts. 0x4544d0.
const PASSING: u32 = 0x17;
/// Comments on a new crate: weapon, health, utility. 0x927838, 0x927d48, 0x927d1c.
pub const WEAPON_COMMENTS: usize = 19;
pub const HEALTH_COMMENTS: usize = 9;
pub const UTILITY_COMMENTS: usize = 10;

/// What a turn's ticket is for. 0x453b20.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ticket {
    Nothing,
    Weapon,
    Health,
    Utility,
}

/// 100 tickets. Percent, each over how many of the three there are. Scheme +0x545f..+0x5461, 0x4c1640.
fn tickets(scheme: &Scheme) -> Bag<Ticket> {
    let kinds = [(Ticket::Weapon, scheme.weapon_crates), (Ticket::Health, scheme.health_crates), (Ticket::Utility, scheme.utility_crates)];
    let some = kinds.iter().filter(|k| k.1 > 0).count().max(1);
    let mut all: Vec<_> = kinds.iter().flat_map(|&(t, percent)| vec![t; percent.clamp(0, 100) as usize / some]).collect();
    all.resize(100, Ticket::Nothing);
    Bag::new(all)
}

/// Scheme byte 0x0f.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sudden {
    /// The round is over instead.
    End,
    Nuclear,
    /// All worms' health to 1.
    Weak,
    Water,
}

/// Of the bytes from 5 on; the default is `w2.exe`'s resource 195.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scheme {
    /// s.
    pub hot_seat: i32,
    pub retreat: i32,
    /// At least this once it was on the rope.
    pub rope_retreat: i32,
    pub show_round: bool,
    pub fall_damage: bool,
    /// On the map from the start; whoever makes the world puts them there. +0x545b. (Byte 0x16 = 5: 8 objects, each other
    /// one an oil drum.)
    pub mines: i32,
    pub drums: i32,
    /// s. Byte 0x17.
    pub mine_fuse: i32,
    /// Some of them are. Byte 0x18.
    pub duds: bool,
    /// The mortar's power by holding fire, too. Not in the game.
    pub charge_all: bool,
    /// May switch worms before the first action.
    pub select: bool,
    pub sudden: Sudden,
    /// 0..=3.
    pub water: i32,
    pub health: i32,
    /// s.
    pub turn: i32,
    pub round: i32,
    /// Percent.
    pub wind: i32,
    /// Percent of the turns. Bytes 0x11, 0x13, 0x15.
    pub weapon_crates: i32,
    pub health_crates: i32,
    pub utility_crates: i32,
    /// Byte 0x14.
    pub crate_health: i32,
    /// Each team's at the start.
    pub stock: Stock,
}

impl Default for Scheme {
    fn default() -> Self {
        Self {
            hot_seat: 5,
            retreat: 3,
            rope_retreat: 5,
            show_round: false,
            fall_damage: true,
            mines: 4,
            drums: 4,
            mine_fuse: 3,
            duds: true,
            charge_all: false,
            select: false,
            sudden: Sudden::Weak,
            water: 2,
            health: HEALTH,
            turn: 45,
            round: 15 * 60,
            wind: 100,
            weapon_crates: 20,
            health_crates: 10,
            utility_crates: 10,
            crate_health: 25,
            stock: Stock::default(),
        }
    }
}

/// Outlives the body. `game + 0x2254`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: u32,
    pub health: i32,
    pub gone: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub ally: usize,
    pub worms: Vec<Record>,
    /// Whose turn was the last. +0x44.
    last: Option<usize>,
    /// Its bar: of the largest team's health at the start, 16.16; runs after `health`. Game +0x221c.
    pub bar: i32,
    pub stock: Stock,
    /// Its utilities in use, by bit: `Weapon::is_on`. Records +8.
    pub on: u32,
}

impl Team {
    pub fn health(&self) -> i32 {
        self.worms.iter().map(|w| w.health).sum()
    }

    /// 0x44e530.
    fn next(&self) -> Option<usize> {
        let n = self.worms.len();
        let first = self.last.map_or(0, |last| last + 1);
        (first..first + n).map(|w| w % n).find(|&w| self.worms[w].health > 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Turn { team: usize, worm: u32 },
    /// ms, percent: the worm's, whether or not the weapon's row has its own; `left`: see `Stock::of`. 0x415a60.
    Weapon { weapon: Weapon, left: i32, fuse: i32, bounce: i32 },
    /// The ninja rope's shots left, at each hold. 0x41dcd0.
    Shots { team: usize, left: i32 },
    /// By gas; `comment`: index below `gas::COMMENTS`. 0x41b310, case 0x52.
    Sick { team: usize, worm: u32, comment: usize },
    /// A crate comes down; `comment`: below `WEAPON_COMMENTS`, `HEALTH_COMMENTS` or `UTILITY_COMMENTS`.
    Crate { sort: Sort, comment: usize },
    /// Out of a crate. 0x40b490.
    Took { team: usize, goods: Goods },
    SuddenDeath,
    Won(usize),
    Draw,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    New,
    In,
    /// ms so far.
    Up(i32),
    Out,
}

/// The line of text: one after another. game + 0x8b34.
#[derive(Debug, Default)]
struct Texts {
    queue: VecDeque<Message>,
    stage: Stage,
    /// Of the first, 0..=1.0.
    phase: i32,
}

impl Texts {
    /// 0x44b260.
    fn push(&mut self, message: Message) {
        if self.queue.len() < 19 {
            self.queue.push_back(message);
        }
    }

    /// Instead of all others: the original's text starts with `!`.
    fn replace(&mut self, message: Message) {
        *self = Self { queue: [message].into(), ..Self::default() };
    }

    /// 0x44b6b0.
    fn update(&mut self) {
        let (hold, step) = match self.queue.len() {
            0 => return,
            1 => (1000, 0x9998),
            2 => (875, 0x7332),
            _ => (750, 0xe664),
        };
        match &mut self.stage {
            Stage::New => self.stage = Stage::In,
            Stage::In => {
                self.phase = (self.phase + step).min(ONE);
                if self.phase == ONE {
                    self.stage = Stage::Up(0);
                }
            }
            Stage::Up(ms) => {
                *ms += TICK_MS;
                if *ms > hold {
                    self.stage = Stage::Out;
                }
            }
            Stage::Out => {
                self.phase -= step;
                if self.phase <= 0 {
                    (self.phase, self.stage) = (0, Stage::New);
                    self.queue.pop_front();
                }
            }
        }
    }
}

/// +0x120, +0x124.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub team: usize,
    pub worm: u32,
}

pub struct Game {
    pub world: World,
    pub scheme: Scheme,
    pub teams: Vec<Team>,
    active: Option<Active>,
    /// ms. +0x184, +0x17c, +0x174, +0x170.
    clock: i32,
    round: i32,
    retreat: i32,
    retreat_left: i32,
    /// The hot-seat pause. ms.
    pause: i32,
    acted: bool,
    /// +0x16c.
    shot: bool,
    /// Fired, but not yet taken from the stock: once its last pull is out or the turn ends. `Task_Team` +0x48.
    unspent: Option<Weapon>,
    /// Only the team's missiles are waited for. +0x168.
    retreated: bool,
    /// +0x148.
    paused: bool,
    /// +0x144.
    turn_over: bool,
    /// Turns until it begins; 0: not known. +0x14c.
    sudden_in: i32,
    /// +0x150.
    sudden: bool,
    /// +0x154.
    water_due: bool,
    /// +0x158.
    poison_due: bool,
    /// +0x134.
    /// The largest team's health at the start. Game +0x608.
    most: i32,
    begun: bool,
    /// Percent. Game +0x604.
    gravity: i32,
    /// None came since the last turn. +0x194.
    crate_due: bool,
    /// One is on its way: it can be hurried. +0x198.
    crate_comes: bool,
    tickets: Bag<Ticket>,
    /// Whose turn it is: the alliance's (+0xe0), and in each its team's (+0xe4).
    ally: usize,
    next: Vec<usize>,
    /// The next to win, once the round is over. +0x140.
    winner: Option<usize>,
    /// +0x13c.
    ended: bool,
    /// 0: out, 1.0: up. +0x6c.
    bars: i32,
    bars_up: bool,
    /// Ticks until they leave; 0: they stay. +0x74.
    bars_leave: i32,
    texts: Texts,
    /// The last `say` said.
    said: Option<Message>,
}

impl Game {
    /// `teams`: ids of their worms, each team its own alliance.
    pub fn new(mut world: World, scheme: Scheme, teams: &[Vec<u32>]) -> Self {
        world.fall_damage = if scheme.fall_damage { FALL_DAMAGE } else { 0 };
        world.charge_all = scheme.charge_all;
        world.duds = scheme.duds;
        for (id, worm) in world.worms_mut() {
            if let Some(team) = teams.iter().position(|t| t.contains(&id)) {
                worm.team = team;
                worm.grave = team as i32 % 6 + 1;
            }
            worm.health = scheme.health;
            worm.shown = scheme.health;
        }
        let mut teams: Vec<Team> = teams
            .iter()
            .enumerate()
            .map(|(ally, ids)| {
                let worms: Vec<_> = ids.iter().map(|&id| Record { id, health: scheme.health, gone: false }).collect();
                Team { ally, last: None, bar: ONE, worms, stock: scheme.stock, on: 0 }
            })
            .collect();
        let most = teams.iter().map(Team::health).max().unwrap_or(0).max(1);
        teams.iter_mut().for_each(|t| t.bar = div(t.health(), most));
        Self {
            world,
            active: None,
            clock: 0,
            round: scheme.round * 1000,
            retreat: 0,
            retreat_left: 0,
            pause: 0,
            acted: false,
            shot: false,
            unspent: None,
            retreated: false,
            paused: false,
            turn_over: true,
            sudden_in: (scheme.round == 0 && scheme.sudden != Sudden::End) as i32,
            sudden: false,
            water_due: false,
            poison_due: false,
            most,
            begun: false,
            gravity: 100,
            crate_due: true,
            crate_comes: false,
            tickets: tickets(&scheme),
            ally: 0,
            next: vec![0; teams.len()],
            winner: None,
            ended: false,
            bars: 0,
            bars_up: false,
            bars_leave: 0,
            texts: Texts::default(),
            said: None,
            scheme,
            teams,
        }
    }

    pub fn active(&self) -> Option<Active> {
        self.active
    }

    /// ms.
    pub fn clock(&self) -> i32 {
        self.clock
    }

    /// Left of the hot-seat pause. ms. `Task_Team` +0x74.
    pub fn pause(&self) -> i32 {
        self.pause
    }

    pub fn round(&self) -> i32 {
        self.round
    }

    pub fn retreat(&self) -> i32 {
        self.retreat_left
    }

    pub fn sudden(&self) -> bool {
        self.sudden
    }

    /// The active worm was told something.
    pub fn acted(&self) -> bool {
        self.acted
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    /// The teams' bars: 0: out, 1.0: up.
    pub fn bars(&self) -> i32 {
        self.bars
    }

    /// The line of text and how much of it is there, 0..=1.0.
    pub fn text(&self) -> Option<(Message, i32)> {
        self.texts.queue.front().map(|&m| (m, self.texts.phase))
    }

    /// The last one on the game's course, up or not.
    pub fn message(&self) -> Option<Message> {
        self.said
    }

    fn body(&self, id: u32) -> Option<(&Body, &Worm)> {
        let body = &self.world.bodies[self.world.find(id)?];
        Some((body, body.worm()?))
    }

    fn worms(&self) -> impl Iterator<Item = &Worm> {
        self.world.bodies.iter().filter_map(Body::worm)
    }

    /// What `Input::Select` may be given, if anything.
    pub fn switch(&self) -> Option<u32> {
        let active = self.active.filter(|_| self.scheme.select && !self.acted)?;
        let team = &self.teams[active.team];
        team.next().map(|w| team.worms[w].id).filter(|&id| id != active.worm)
    }

    /// `Worm` only reaches the active one while it has control, `Select` only does what `switch` says; the others are
    /// not the game's and always work.
    pub fn tick(&mut self, inputs: &[Input]) -> Vec<Event> {
        let mut passed = Vec::with_capacity(inputs.len());
        // Whose text of its weapon comes up.
        let mut set = None;
        let mut chosen = None;
        for input in inputs {
            match input {
                Input::Worm { act: Act::Place(_), .. } | Input::Throw(_) | Input::Explode { .. } | Input::SetOff(_) => {}
                // 0x452e20.
                Input::Hurry if !self.crate_comes => continue,
                Input::Hurry => {}
                Input::Crate => {
                    self.force_crate();
                    continue;
                }
                // Also once the worm is out of control. 0x4513b0.
                &Input::Worm { id, act: Act::Fire }
                    if let Some(active) = self.active.filter(|a| a.worm == id && self.world.obeys(Some(a.team))) =>
                {
                    passed.push(Input::SetOff(Some(active.team)));
                    continue;
                }
                &Input::Worm { id, act } => {
                    let active = self.active.is_some_and(|a| a.worm == id);
                    if !active || !self.body(id).is_some_and(|(_, w)| w.control) {
                        continue;
                    }
                    if let Act::Choose(weapon) = act
                        && !self.active.map(|a| &self.teams[a.team]).is_some_and(|t| t.stock.has(weapon) && !weapon.is_on(t.on))
                    {
                        continue;
                    }
                    if let Some((_, worm)) = self.body(id).filter(|(_, w)| w.sets()) {
                        if let Act::Choose(weapon) = act
                            && worm.chooses()
                        {
                            chosen = Some((id, weapon));
                        }
                        let row = chosen.filter(|c| c.0 == id).map_or(worm.weapon, |c| c.1).row();
                        let shows = match act {
                            Act::Choose(_) => worm.chooses(),
                            Act::Fuse(_) => row.takes_fuse(),
                            Act::Bounce(_) => row.takes_bounce(),
                            _ => false,
                        };
                        if shows {
                            set = Some(id);
                        }
                    }
                    // Message 0x48.
                    self.acted = true;
                    self.pause = 0;
                    if self.bars_leave == 0 {
                        self.bars_leave = BARS;
                    }
                }
                &Input::Select(id) => {
                    if self.switch() != Some(id) {
                        continue;
                    }
                    if let Some(active) = &mut self.active {
                        active.worm = id;
                        let team = &mut self.teams[active.team];
                        team.last = team.worms.iter().position(|w| w.id == id);
                        self.rearm();
                    }
                }
            }
            passed.push(input.clone());
        }
        self.world.fast_walk = self.active.is_some_and(|a| self.teams[a.team].on & FAST_WALK != 0);
        let events = self.world.tick(&passed);
        // 0x418920, 0x4189b0: also if it was so before.
        if let Some((_, worm)) = set.and_then(|id| self.body(id)) {
            let left = self.active.map_or(Stock::UNLIMITED, |a| self.teams[a.team].stock.of(worm.weapon));
            let weapon = Message::Weapon { weapon: worm.weapon, left, fuse: worm.fuse, bounce: worm.bounce };
            self.texts.replace(weapon);
        }
        if let (Some(left), Some(active)) = (self.world.held.take(), self.active) {
            self.texts.replace(Message::Shots { team: active.team, left });
        }
        if let Some(weapon) = self.world.fired.take() {
            self.unspent = Some(weapon);
            // 0x41fc60.
            if let (Some(bit), Some(active)) = (weapon.row().utility(), self.active) {
                self.teams[active.team].on |= bit;
            }
            // It is not the turn's shot.
            if matches!(weapon, Weapon::NinjaRope | Weapon::Bungee | Weapon::Parachute) {
                self.spend();
                self.rearm();
            }
        }
        if self.world.shot {
            let free = self.unspent.is_some_and(Weapon::utility);
            self.spend();
            // Row +0x14 = 0: the turn goes on.
            if free {
                self.world.shot = false;
                self.rearm();
            }
        }
        for (worm, comment) in std::mem::take(&mut self.world.sickened) {
            if let Some(team) = self.body(worm).map(|(_, w)| w.team) {
                self.texts.push(Message::Sick { team, worm, comment });
            }
        }
        for Taken { team, goods } in std::mem::take(&mut self.world.taken) {
            if let Goods::Weapon { weapon, count } = goods {
                self.teams[team].stock.add(weapon, count);
            }
            self.texts.push(Message::Took { team, goods });
        }
        self.record();
        self.most = self.teams.iter().map(Team::health).fold(self.most, i32::max);
        self.slide_bars();
        self.texts.update();
        self.update();
        events
    }

    /// 0x44f290.
    fn spend(&mut self) {
        if let (Some(weapon), Some(active)) = (self.unspent.take(), self.active) {
            self.teams[active.team].stock.spend(weapon);
        }
    }

    /// If the active worm has none left of its weapon, or that would ask for a target at once or open again (+0x08 = 0: never
    /// kept). 0x44f5d0.
    fn rearm(&mut self) {
        let Some(Active { team, worm }) = self.active else { return };
        let stock = self.teams[team].stock;
        if self.body(worm).is_some_and(|(_, w)| !stock.has(w.weapon) || w.weapon.row().seeks() || w.weapon == Weapon::Parachute || w.weapon.utility())
            && let Some(weapon) = stock.first()
        {
            self.world.rearm(worm, weapon);
        }
    }

    /// The active team's weapon panel may be up: its worm can take another weapon. 0x450650.
    pub fn choosing(&self) -> Option<Active> {
        self.active.filter(|a| self.body(a.worm).is_some_and(|(_, w)| w.control && w.chooses()))
    }

    /// Its worm needs a target, and nothing else can be done. `Team` +0xa8, 0x44ec20.
    pub fn targeting(&self) -> Option<Active> {
        self.choosing().filter(|a| self.body(a.worm).is_some_and(|(_, w)| w.weapon.row().seeks() && w.target.is_none()))
    }

    /// Where the active worm or a missile in flight is to go. `Team` +0xf4.
    pub fn target(&self) -> Option<(usize, [i32; 2])> {
        let chosen = self.active.and_then(|a| {
            let (_, worm) = self.body(a.worm)?;
            Some((a.team, worm.target.filter(|_| worm.armed && worm.weapon.row().seeks())?))
        });
        chosen.or_else(|| {
            self.world.bodies.iter().find_map(|b| match &b.kind {
                Kind::Missile(m) => Some((m.team?, m.homing?.target)),
                _ => None,
            })
        })
    }

    fn record(&mut self) {
        for worm in self.teams.iter_mut().flat_map(|t| &mut t.worms).filter(|w| !w.gone) {
            match self.world.find(worm.id).and_then(|i| self.world.bodies[i].worm()) {
                Some(body) => worm.health = body.health,
                None => (worm.health, worm.gone) = (0, true),
            }
        }
    }

    fn slide_bars(&mut self) {
        if self.bars_leave > 0 {
            self.bars_leave -= 1;
            self.bars_up &= self.bars_leave != 0;
        }
        let to = if self.bars_up { ONE } else { 0 };
        // (The last two steps are one.)
        self.bars = if (to - self.bars).abs() < 2 * SLIDE + 2 { to } else { self.bars + (to - self.bars).signum() * SLIDE };
    }

    /// Whether they are up; if not, they come. 0x44b160.
    fn raise_bars(&mut self) -> bool {
        self.bars_up = true;
        self.bars_leave = 0;
        self.bars == ONE
    }

    fn say(&mut self, message: Message) {
        self.said = Some(message);
        self.texts.push(message);
    }

    /// 0x43fb60.
    fn wait(&mut self, seconds: i32) {
        self.world.busy = seconds * 50;
    }

    fn acting(&self) -> bool {
        self.active.and_then(|a| self.body(a.worm)).is_some_and(|(_, w)| w.state.acting())
    }

    /// 0x4532b0.
    fn running(&self) -> bool {
        self.active.is_some()
            && !self.paused
            && !self.shot
            && self.retreat_left == 0
            && self.pause == 0
            && !self.acting()
    }

    fn damaged(&self) -> bool {
        self.worms().any(|w| w.damage != 0)
    }

    /// 0x454a20.
    fn round_over(&self) -> bool {
        if self.scheme.sudden == Sudden::End && self.round == 0 && self.active.is_none() {
            return true;
        }
        let mut allies = self.teams.iter().filter(|t| t.health() > 0).map(|t| t.ally);
        let first = allies.next();
        !allies.any(|ally| Some(ally) != first)
    }

    /// 0x4548f0; `true`: +0x144.
    fn end_turn(&mut self, turn_over: bool) {
        self.spend();
        self.world.select(0);
        self.active = None;
        self.shot = false;
        self.retreat_left = 0;
        self.retreated = false;
        self.paused = false;
        self.pause = 0;
        self.turn_over |= turn_over;
        self.wait(2);
    }

    /// Messages 0x36, 0x37.
    fn set_control(&mut self, id: u32, control: bool) {
        self.world.set_control(id, control);
        self.paused = !control;
    }

    /// 0x455610.
    fn update(&mut self) {
        if self.ended {
            return;
        }
        if self.active.is_some() && std::mem::take(&mut self.world.shot) {
            self.shot = true;
            // 0x452c40.
            let weapon = self.active.and_then(|a| self.body(a.worm)).map(|(_, w)| w.weapon);
            self.retreat = self.retreat.max(weapon.map_or(0, |w| w.row().retreat * 1000));
        }
        // (The team's, which comes first.)
        self.pause = (self.pause - TICK_MS).max(0);
        if self.running() {
            self.clock = (self.clock - TICK_MS).max(0);
            if self.round > 0 {
                self.round = (self.round - TICK_MS).max(0);
                if self.round == 0 && self.scheme.sudden != Sudden::End && !self.sudden {
                    self.sudden_in = (self.world.random() & 0xff) as i32 % self.teams.len() as i32 + 1;
                }
            }
            if self.clock == 0 {
                self.end_turn(true);
                return;
            }
        }
        if self.active.is_some_and(|a| self.teams[a.team].on & LOW_GRAVITY != 0) {
            self.gravity = 50;
        }
        self.world.gravity = self.gravity * GRAVITY / 100;
        // 0x452c40.
        if self.active.and_then(|a| self.body(a.worm)).is_some_and(|(_, w)| w.state.hangs()) {
            self.retreat = self.retreat.max(self.scheme.rope_retreat * 1000);
        }
        if let Some(active) = self.active
            && self.go_on(active)
        {
            return;
        }
        if self.world.busy() {
            return;
        }
        self.crate_comes = false;
        if let Some(active) = self.active {
            if self.round_over() {
                self.end_turn(false);
                return;
            }
            if !self.paused {
                if !self.shot && self.retreat_left == 0 && self.damaged() && !self.acting() {
                    self.set_control(active.worm, false);
                }
                return;
            }
        }
        if self.retreat_left == 0 {
            self.settle();
        }
    }

    /// What may end the turn; `true`: nothing else in this tick.
    fn go_on(&mut self, active: Active) -> bool {
        let Some((_, worm)) = self.body(active.worm) else {
            self.end_turn(true);
            return true;
        };
        if worm.damage != 0 || worm.state.out_of_control() {
            self.end_turn(true);
            return true;
        }
        if self.shot && !worm.state.acting() {
            self.shot = false;
            self.retreated = false;
            self.retreat_left = self.retreat.max(1);
            self.world.disarm(active.worm);
            return true;
        }
        if self.retreat_left > 0 {
            self.retreat_left = (self.retreat_left - TICK_MS).max(0);
            if self.retreat_left == 0 {
                self.set_control(active.worm, false);
                self.retreated = true;
                return true;
            }
        }
        let missile = |b: &Body| matches!(&b.kind, Kind::Missile(m) if m.team == Some(active.team));
        if self.retreated && !self.world.bodies.iter().any(missile) {
            self.end_turn(true);
            return true;
        }
        false
    }

    /// The first that applies.
    fn settle(&mut self) {
        if self.damaged() {
            if self.raise_bars() {
                self.world.worms_mut().for_each(|(_, w)| w.show_damage());
            }
            return;
        }
        // 0x438d20.
        let most = self.most;
        let way = |t: &Team| div(t.health(), most) - t.bar;
        if self.teams.iter().any(|t| way(t) != 0) {
            if self.raise_bars() {
                for team in &mut self.teams {
                    team.bar += way(team).clamp(-BAR_STEP, BAR_STEP);
                }
            }
            return;
        }
        // 0x44ab80.
        let dead = self.world.bodies.iter().filter(|b| b.worm().is_some_and(|w| w.health == 0));
        if let Some(id) = dead.min_by_key(|b| b.at[0]).map(|b| b.id) {
            if self.active.is_none() {
                self.gravity = 100;
            }
            let worm = self.world.worms_mut().find(|&(i, _)| i == id);
            worm.expect("it was just found").1.dying = true;
            return;
        }
        // 0x44b690.
        if !self.texts.queue.is_empty() {
            return;
        }
        if self.round_over() {
            if self.active.is_some() {
                self.end_turn(false);
            } else {
                self.finish();
            }
        } else if self.turn_over {
            self.between_turns();
        } else if let Some(active) = self.active {
            self.set_control(active.worm, true);
        }
    }

    /// One winner after another. 0x452b00.
    fn finish(&mut self) {
        let Some(from) = self.winner else {
            self.winner = Some(0);
            if self.teams.iter().all(|t| t.health() == 0) {
                self.say(Message::Draw);
                self.wait(3);
            }
            return;
        };
        self.world.calm();
        let total = |ally| self.teams.iter().filter(|t| t.ally == ally).map(Team::health).sum::<i32>();
        let best = (0..self.next.len()).max_by_key(|&ally| (total(ally), std::cmp::Reverse(ally)));
        let wins = |t: &Team| t.health() > 0 && (self.scheme.sudden != Sudden::End || Some(t.ally) == best);
        match (from..self.teams.len()).find(|&t| wins(&self.teams[t])) {
            Some(team) => {
                self.winner = Some(team + 1);
                self.say(Message::Won(team));
                self.wait(3);
            }
            None => self.ended = true,
        }
    }

    fn between_turns(&mut self) {
        // Each time it gets here: twice a turn, as poison is due in each, once more if water is.
        self.world.dwindle();
        if std::mem::take(&mut self.poison_due) {
            self.world.worms_mut().for_each(|(_, w)| w.suffer());
            return;
        }
        let by = self.scheme.water.pow(2) * 5;
        if std::mem::take(&mut self.water_due) {
            self.world.raise_water(by, 1);
            return;
        }
        if self.sudden_in > 0 {
            self.sudden_in -= 1;
            if self.sudden_in == 0 {
                self.say(Message::SuddenDeath);
                self.sudden = true;
                self.round = 0;
                match self.scheme.sudden {
                    // 0x453560.
                    Sudden::Nuclear => {
                        self.world.raise_water(by, 8);
                        self.world.worms_mut().for_each(|(_, w)| {
                            w.poison(FALLOUT);
                        });
                    }
                    Sudden::Weak => self.world.worms_mut().for_each(|(_, w)| w.weaken()),
                    Sudden::End | Sudden::Water => {}
                }
                self.water_due = self.scheme.sudden != Sudden::Nuclear;
                self.poison_due = true;
                self.wait(1);
                return;
            }
        }
        // (One that comes makes sudden death come a turn earlier: this runs once more.)
        if self.crate_due && self.drop_crate() {
            self.crate_due = false;
            return;
        }
        if !std::mem::replace(&mut self.begun, true) {
            self.wait(1);
        }
        self.start();
    }

    /// Whether one came. 0x453b20.
    fn drop_crate(&mut self) -> bool {
        let Some(team) = self.upcoming().filter(|_| self.world.crates() < CRATES) else { return false };
        let dice = self.world.random();
        let ticket = self.tickets.draw(dice >> 16);
        if ticket == Ticket::Nothing {
            return false;
        }
        let Some(at) = self.world.find_place() else { return false };
        let goods = match ticket {
            Ticket::Weapon => self.pick_weapon(team, false),
            Ticket::Utility => self.pick_weapon(team, true),
            Ticket::Health if self.sudden_in == 0 && !self.sudden => Some(Goods::Health(self.scheme.crate_health)),
            _ => None,
        };
        let Some(goods) = goods else { return false };
        self.send_crate(at, goods);
        true
    }

    /// `Input::Crate`: weapon, health or utility evenly, also in a turn and above `CRATES`. Nothing if there is no place.
    fn force_crate(&mut self) {
        let Some(team) = self.active.map(|a| a.team).or_else(|| self.upcoming()) else { return };
        let Some(at) = self.world.find_place() else { return };
        let goods = match (self.world.random() >> 8) % 3 {
            0 => None,
            n => self.pick_weapon(team, n == 2),
        };
        self.send_crate(at, goods.unwrap_or(Goods::Health(self.scheme.crate_health)));
    }

    /// For a team, by likelihood: a utility or another. One random.
    fn pick_weapon(&mut self, team: usize, utility: bool) -> Option<Goods> {
        let dice = self.world.random() >> 8 & 0xffff;
        let stock = self.teams[team].stock;
        // Not what it has without limit.
        let odds = || Weapon::ALL.into_iter().map(|w| (w, w.supply())).filter(|&(w, s)| w.utility() == utility && s.0 > 0 && stock.of(w) >= 0);
        let total: i32 = odds().map(|(_, s)| s.0).sum();
        let mut sum = 0;
        // 0x435370.
        let found = odds().find(|(_, s)| {
            sum += s.0;
            (dice as i32) < sum * ONE / total
        });
        found.map(|(weapon, (_, count))| Goods::Weapon { weapon, count })
    }

    /// With its comment.
    fn send_crate(&mut self, at: [i32; 2], goods: Goods) {
        let sort = goods.sort();
        let comments = match sort {
            Sort::Weapon => WEAPON_COMMENTS,
            Sort::Health => HEALTH_COMMENTS,
            Sort::Utility => UTILITY_COMMENTS,
        };
        let comment = (self.world.random() & 0xff) as usize % comments;
        self.texts.push(Message::Crate { sort, comment });
        self.world.spawn_crate(at, goods);
        self.world.stir();
        self.crate_comes = true;
    }

    /// Whose turn is next, without moving on.
    fn upcoming(&mut self) -> Option<usize> {
        let (ally, next) = (self.ally, self.next.clone());
        let team = self.next_team();
        (self.ally, self.next) = (ally, next);
        team
    }

    /// 0x452540.
    fn next_team(&mut self) -> Option<usize> {
        let n = self.teams.len();
        let allies = self.next.len();
        for _ in 0..allies {
            let ally = self.ally;
            self.ally = (ally + 1) % allies;
            for _ in 0..n {
                let team = self.next[ally];
                self.next[ally] = (team + 1) % n;
                if self.teams[team].ally == ally && self.teams[team].health() > 0 {
                    return Some(team);
                }
            }
        }
        None
    }

    /// 0x4544d0.
    fn start(&mut self) {
        let Some(team) = self.next_team() else { return };
        let Some(next) = self.teams[team].next() else { return };
        self.teams[team].last = Some(next);
        let worm = self.teams[team].worms[next].id;
        self.turn_over = false;
        self.active = Some(Active { team, worm });
        self.clock = self.scheme.turn * 1000;
        self.round = (self.round + 999) / 1000 * 1000;
        self.retreat = self.scheme.retreat * 1000;
        self.pause = self.scheme.hot_seat * 1000;
        self.gravity = 100;
        self.teams[team].on &= !PASSING;
        self.acted = false;
        self.world.shot = false;
        self.world.select(worm);
        self.world.fired = None;
        // Message 0x39.
        self.world.worms_mut().for_each(|(_, w)| w.sickened = false);
        self.rearm();
        self.raise_bars();
        if let Some((body, _)) = self.body(worm) {
            self.roll_wind(body.at[0]);
        }
        self.water_due = self.sudden;
        self.poison_due = true;
        self.crate_due = true;
        self.say(Message::Turn { team, worm });
    }

    /// 0x452260.
    fn roll_wind(&mut self, x: i32) {
        let width = self.world.land.bounds().x1;
        let middle = (width / 2 - (x >> 16)) * 15 / width;
        let mut wind = 0;
        // (The random's low byte may repeat itself within a tick.)
        for _ in 0..10 {
            let n = (middle + (self.world.random() & 0xff) as i32 % 21 - 10).clamp(-10, 10);
            wind = n * ONE / 35;
            if (wind - self.world.wind).abs() >= 0xccc {
                break;
            }
        }
        self.world.wind = wind * self.scheme.wind / 100;
    }
}
