//! `Task_Worm` (0x4191a0, update 0x41a3f0). Offsets are the original's. Tools: the rope, the bungee (`rope`), the parachute.
//! Not all logic randoms are taken: idle fidgets (0x417500) and blood (0x415d30) are missing.

use crate::anim::Queue;
use crate::body::{Body, Kind, Side, WATER, layer};
use crate::drill::DRILL;
use crate::fixed::{ONE, cos, div, mul, sin};
use crate::jet::Jet;
use crate::missile::{SPEED, TICK_MS, aimed, thrown};
use crate::rope::{Bungee, Hook};
use crate::shape;
use crate::torch;
use crate::weapon::{Load, Weapon};
use crate::world::{Climb, Event, Other, Puff, World};

/// Layers 1, 2, 6, 7, 8, 9, 15 and water.
const COLLIDES: u32 = 0x1083c6;
pub const HEALTH: i32 = 100;
/// Scheme +0x5448: 50 times the file's switch at 10, which is off in one built-in scheme only.
pub const FALL_DAMAGE: i32 = 50;
const SAFE_FALL: i32 = 7 * ONE;
/// Faster than this it tumbles.
const FAST_FALL: i32 = 8 * ONE;
const STILL: i32 = 0x6666;
/// Way of a walking cycle. 0x925434.
const WAY: [i32; 15] = [
    0x8000, 0x10000, 0x18000, 0x20000, 0x38000, 0x54000, 0x6c000, 0x80000, 0x84000, 0x88000, 0x8c000, 0x90000, 0x90000,
    0x90000, 0x90000,
];
pub(crate) const WALK_PHASE: i32 = 0xf5c;
/// By fast walk: a tick more, up to.
const HASTE: i32 = 0x7ae;
const FASTEST: i32 = 2 * ONE;
const CLIMB: i32 = 8;
const JUMP: i32 = 0x48000;
const AIM_STEP: i32 = 0x200;
/// The blowtorch's: up, down, and the ticks from one to the next.
const NOTCHES: [i32; 2] = [0x3333, -0x2aaa];
const NOTCHED: i32 = 0x10;
/// Of the power, a tick.
const CHARGE: i32 = 0x369;
/// Updates: the shotgun's cocking, and from then to the shot. 0x420c60, 0x4229d0.
const COCK: i32 = 20;
const COCKED: i32 = 25;
/// Of what is put down, fixed. 0x41e6b0.
const AHEAD: i32 = 0xcccc;
/// Ticks it stands still before it raises the weapon.
const IDLE: i32 = 24;
/// Under the parachute. 0x417bd0.
const CHUTE_DRAG: i32 = 0xcccc;
/// Percent of the wind. Row +0x34.
const CHUTE_WIND: i32 = 100;
/// Of a floating damage number, a tick.
const FLOAT: i32 = 0x395;
/// Of a dying worm's blast.
const DEATH_SIZE: i32 = 30;

mod anim {
    pub const WALK: u32 = 0x94;
    pub const BOUNCE: u32 = 0x9d;
    pub const HANG: u32 = 0x9e;
    pub const TUMBLE: u32 = 0x9f;
    pub const UPPERCUT: [u32; 2] = [0x20c, 0x126];
    pub const BURST: u32 = 0x183;
    /// A dragon ball thrown in a jump, and landing with that.
    pub const BALL_JUMP: [u32; 2] = [0x18c, 0x18d];
    /// Lifting the axe, striking, after it.
    pub const CHOP: [u32; 3] = [0x19c, 0x19f, 0x1a2];
    pub const FLY: u32 = 0xa0;
    pub const STAND: u32 = 0xc4;
    pub const STAND_WEAK: u32 = 0xc7;
    /// Falling ill, being it.
    pub const STAND_SICK: [u32; 2] = [0x139, 0xbe];
    pub const CROUCH: u32 = 0x118;
    pub const LAND: u32 = 0x11b;
    pub const LAND_HARD: u32 = 0x11e;
    /// Opening, open, landing with it. 0x41df50.
    pub const PARACHUTE: [u32; 3] = [0x12a, 0x12b, 0x12c];
    pub const TURN_OVER: u32 = 0x121;
    pub const BACKFLIP: u32 = 0x122;
    pub const STUCK: [u32; 2] = [0x12f, 0x130];
    pub const GET_UP: u32 = 0x133;
    pub const GET_UP_HURT: u32 = 0x136;
    pub const DIE: u32 = 0x206;
    pub const RISE: u32 = 0x208;
    pub const SINK: u32 = 0x209;
    pub const FALL: u32 = 0x20a;
    pub const SLIDE: u32 = 0x20d;
    pub const DROWN: u32 = 0x28d;
}

/// +0xf8, with its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Standing = 2,
    Walking = 3,
    Aiming = 4,
    Charging = 5,
    Firing = 6,
    Thrown = 7,
    Done = 8,
    Uppercut = 9,
    /// The pneumatic drill.
    Drilling = 0xb,
    /// The first shot of the rope is out.
    Roping = 0xd,
    /// The blowtorch.
    Torching = 0xe,
    /// The battle axe.
    Chopping = 0xf,
    /// Off the rope, until it hits something.
    LetGo = 0x10,
    /// The suicide bomber.
    Bursting = 0x12,
    GettingUp = 0x13,
    Crouching = 0x14,
    /// On the jet pack.
    Jetting = 0x15,
    Jumping = 0x16,
    Landing = 0x17,
    /// On the rope.
    Hanging = 0x18,
    /// On the bungee.
    Bouncing = 0x19,
    /// Under the parachute.
    Gliding = 0x1a,
    Falling = 0x1b,
    Sliding = 0x1c,
    Tumbling = 0x1d,
    Flying = 0x1e,
    Dying = 0x1f,
    Drowning = 0x22,
}

impl State {
    /// 0x417bd0.
    fn layer(self) -> u32 {
        use State::*;
        match self {
            Standing | Walking | Aiming | Crouching | Landing | Gliding => layer::WORM,
            Jetting | Jumping => layer::JUMPER,
            LetGo | Hanging | Bouncing => layer::ROPED,
            _ => layer::BUSY_WORM,
        }
    }

    /// Can walk, jump and fire.
    fn ready(self) -> bool {
        matches!(self, State::Standing | State::Walking | State::Aiming)
    }

    /// Using the weapon. 0x414df0.
    pub(crate) fn acting(self) -> bool {
        use State::*;
        matches!(self, Charging | Firing | Thrown | Done | Uppercut | Drilling | Roping | Torching | Chopping | Bursting)
    }

    /// On the rope or the bungee.
    pub fn roped(self) -> bool {
        matches!(self, State::Hanging | State::Bouncing)
    }

    /// Hangs: Space and Enter are swapped, weapons are let fall. 0x4594e0.
    pub fn hangs(self) -> bool {
        self.roped() || matches!(self, State::Gliding | State::Jetting)
    }

    /// Ends its turn. 0x458960.
    pub(crate) fn out_of_control(self) -> bool {
        matches!(self, State::Tumbling | State::Flying | State::Dying | State::Drowning)
    }

    fn thrown_about(self) -> bool {
        matches!(self, State::Sliding | State::Tumbling | State::Flying)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    Forward,
    Up,
    Back,
    Backflip,
}

/// What a worm is told to do: messages 0x1f..=0x34.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Each tick while held.
    Left,
    Right,
    Up,
    Down,
    /// 0x25.
    Jump,
    /// 0x26.
    JumpUp,
    Fire,
    Release,
    /// 0x34.
    Choose(Weapon),
    /// ms.
    Fuse(i32),
    /// Percent.
    Bounce(i32),
    /// For a weapon that seeks. 0x33.
    Target([i32; 2]),
    /// Not in the game: puts it there if there is room.
    Place([i32; 2]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worm {
    pub state: State,
    pub anim: Queue,
    /// -1: left. +0x1b8.
    pub facing: i32,
    /// 0: down, 1.0: up. +0x260.
    pub aim: i32,
    /// +0x25c.
    pub power: i32,
    pub health: i32,
    /// As its label has it, until the damage is shown. +0x188.
    pub shown: i32,
    /// Not shown yet.
    pub damage: i32,
    /// Of it, by blasts that have a limit. +0x21c.
    limited: i32,
    /// The damage that floats up, and its phase. +0x18c, +0x190.
    pub number: Option<(i32, i32)>,
    /// Poison: damage a turn, 0: well. +0x154.
    pub sick: i32,
    /// Took some this turn. +0x150.
    pub(crate) sickened: bool,
    /// Index of `Game::teams`.
    pub team: usize,
    /// 1..=6.
    pub grave: i32,
    /// Told to, once it stands. +0x294.
    pub(crate) dying: bool,
    /// The retreat is not over. (+0x108.)
    pub control: bool,
    /// May use the weapon. +0x2a0.
    pub armed: bool,
    /// How it stands: 1 uphill, -1 downhill. (-(+0x1bc).)
    pub hill: i32,
    /// Where the walking cycle began: it is drawn there, the frames have the way. +0x204.
    pub base: i32,
    /// +0x1fc, +0x200.
    pub(crate) cycle: i32,
    pub(crate) phase: i32,
    /// Steps a tick and those due, 16.16. +0x208, +0x20c.
    pace: i32,
    due: i32,
    /// ms the blowtorch or the drill has left. +0x290.
    pub(crate) gas: i32,
    pub jet: Jet,
    /// Ticks until it aims up, down by another step: the blowtorch's. +0x1c4, +0x1c8.
    notched: [i32; 2],
    /// +0x2b0, +0x2b4.
    jump: Jump,
    /// It is its turn. +0x104.
    pub selected: bool,
    /// +0x17c.
    pub weapon: Weapon,
    /// ms.
    pub fuse: i32,
    pub bounce: i32,
    /// Where its weapon is to seek; `None`: not chosen yet. +0x2f4.
    pub target: Option<[i32; 2]>,
    /// Left, right, up, down. +0x1ec, +0x1f0, +0x1e4, +0x1e8.
    held: [bool; 4],
    /// Of the hits since it last stood. +0x254, +0x258.
    worst: [i32; 2],
    /// 0 since it last stood, unless it fell by itself: what an explosion throws is not hurt by its first landing. +0x168.
    pub(crate) fall_damage: i32,
    /// +0x250.
    stuck: bool,
    /// Tick. +0x1b4.
    turned: i32,
    /// Ticks. +0x170.
    idle: i32,
    /// Of `Firing`, `Thrown`. +0x2b8.
    countdown: i32,
    /// Times it fired this turn. +0x298.
    used: i32,
    /// Shot of a gun's pull, from 1. +0x2a4.
    pub(crate) round: i32,
    /// ms until the next one. +0x2ac.
    pause: i32,
    /// A bullet hit it since its last update: others do nothing. +0x16c.
    pub(crate) struck: bool,
    /// The minigun's, this turn. +0x2c4.
    pub(crate) hits: i32,
    /// Tick of its last cry at a bullet. +0x2c0.
    pub(crate) cried: i32,
    /// Ticks until its next cry. +0x1ac.
    quiet: i32,
    /// How much it smokes, from 1.0, and since the last puff. Looks only. +0x22c, +0x228.
    pub(crate) scorch: i32,
    smoke: i32,
    pub hook: Hook,
    pub(crate) bungee: Bungee,
    /// Takes crates: once it was told something in its turn. +0x160.
    pub(crate) takes: bool,
    /// +0x1a4, and whether it is to be measured: +0x1a8.
    slope: i32,
    pub(crate) measure: bool,
}

impl Worm {
    /// The weapon, its fuse and bounce can be changed: until the shot. (+0x358, +0x2e0, +0x298.)
    pub(crate) fn sets(&self) -> bool {
        self.armed && !matches!(self.state, State::Thrown | State::Done)
    }

    /// Another weapon: not once it fired. 0x41e100.
    pub(crate) fn chooses(&self) -> bool {
        self.sets() && self.used == 0 && !self.hook.flying
    }

    /// In a box beside it: on the rope or under the parachute any, while it can be used; aiming, what is not seen in its hand. 0x415330.
    pub fn shows_weapon(&self) -> bool {
        self.armed && (self.state.hangs() || self.state == State::Aiming && matches!(self.weapon.row().load, Load::Bomber { .. } | Load::Utility(_) | Load::JetPack { .. }))
    }

    /// At its aim, which the rope has a lowest one for. 0x41dbe0, 0x423100.
    fn shoot_rope(&mut self, shots: i32) {
        self.aim = self.aim.max(self.weapon.row().lowest);
        self.hook.shoot(if self.facing < 0 { 2 * ONE - self.aim } else { self.aim } / 2, shots);
    }

    /// Unit vector, y down. 0x41e6b0.
    pub fn direction(&self, aim: i32) -> [i32; 2] {
        let angle = if self.facing < 0 { 2 * ONE - aim } else { aim } / 2;
        [sin(angle), cos(angle)]
    }

    /// By a health crate. 0x41b310, case 8.
    pub(crate) fn cure(&mut self) {
        (self.sick, self.sickened) = (0, false);
    }

    /// Not below 0.
    pub(crate) fn hurt(&mut self, damage: i32) {
        let health = (self.health - damage).max(0);
        self.damage += self.health - health;
        self.health = health;
    }

    /// Message 0x3c.
    pub(crate) fn weaken(&mut self) {
        self.hurt((self.health - 1).max(0));
    }

    /// 0x417170.
    fn float(&mut self) -> bool {
        if let Some((_, phase)) = &mut self.number {
            *phase += FLOAT;
            if *phase >= ONE {
                self.number = None;
            }
            true
        } else {
            self.shown = self.shown.max(self.health);
            false
        }
    }

    /// Message 0x45. 0x415c80.
    pub(crate) fn show_damage(&mut self) {
        self.limited = 0;
        if self.damage != 0 {
            self.shown = self.health;
            self.number = Some((std::mem::take(&mut self.damage), 0));
        }
    }

    /// Into `state`. 0x4206e0.
    fn raise(&mut self, from: State) {
        self.power = 0;
        self.aim = self.aim.min(self.weapon.row().highest);
        if let Load::Torch(_) = self.weapon.row().load {
            self.aim = notch(self.aim);
        }
        if from != State::Done {
            let hand = &self.weapon.row().hand;
            self.anim.clear();
            if from == State::Standing && hand.aims {
                self.aim = self.aim.max(self.weapon.row().lowest);
                self.anim.push(hand.raise);
            }
            if hand.aims {
                self.anim.push_at(hand.hold, 0x8000);
            } else {
                self.anim.push(hand.hold);
            }
        }
    }

    /// 0x41ea90.
    fn follow_aim(&mut self) {
        // (+0x27c.) `stand` levels it to put it away.
        if self.anim.id == self.weapon.row().hand.hold && self.state != State::Standing {
            let phase = self.anim.phase;
            let near = (phase - self.aim).abs() <= 0x16b;
            self.anim.set_phase(if near { self.aim } else { mul(0x4ccc, self.aim) + mul(0xb333, phase) });
        }
    }

    /// Puts the weapon away first. 0x41ce30, 0x41cd10, the tables 0x925488, 0x9255c8.
    fn stand(&mut self) {
        let ids: &[u32] = match self.health {
            _ if self.sick != 0 => &anim::STAND_SICK,
            ..30 => &[anim::STAND_WEAK],
            _ => &[anim::STAND],
        };
        let phase = self.anim.phase;
        let now = self.anim.id;
        // (It may hold another one than it has now.)
        let mut hands = Weapon::ALL.iter().map(|w| &w.row().hand);
        if ids.contains(&now) || phase < ONE && hands.clone().any(|h| h.lowers(now)) {
            return;
        }
        let after = hands.find_map(|h| h.lowered(now));
        if after.is_none() || phase == 0x8000 {
            self.anim.clear();
            after.as_ref().map_or(ids, std::slice::from_ref).iter().for_each(|&id| self.anim.push(id));
        } else {
            let near = (phase - 0x8000).abs() < 0x71c;
            self.anim.set_phase(if near { 0x8000 } else { mul(0xb333, phase) + mul(0x4ccc, 0x8000) });
        }
    }

    /// Of 0x4210b0.
    pub(crate) fn sink_from_uppercut(&mut self) {
        if self.anim.id != anim::UPPERCUT[1] {
            self.anim.clear();
            self.anim.push(anim::UPPERCUT[1]);
        }
    }

    fn face(&mut self, vx: i32) {
        if vx.abs() > STILL {
            self.facing = vx.signum();
        }
    }
}

/// The blowtorch's aim: down, level or up. 0x41eb80, 0x4206e0.
fn notch(aim: i32) -> i32 {
    (aim * 6 + 0x8000 >> 16).clamp(2, 4) * ONE / 6 & !(AIM_STEP - 1)
}

/// Speed. 0x41a3f0, case 0x14.
fn impulse(jump: Jump, facing: i32) -> [i32; 2] {
    let angle = match jump {
        Jump::Forward => 0x2aaa,
        Jump::Up => 0x4000,
        Jump::Back => 0x38e3,
        Jump::Backflip => 0x3d70,
    };
    let [x, y] = [cos(angle), sin(angle)].map(|a| mul(JUMP, a));
    match jump {
        Jump::Forward => [facing * x, -y],
        Jump::Up | Jump::Back => [-facing * x, -y],
        Jump::Backflip => [facing * x * -3 / 2, y * -4 / 3],
    }
}

impl World {
    /// Falls to the ground below. `None` if there is no room.
    pub fn spawn_worm(&mut self, at: [i32; 2]) -> Option<u32> {
        let mut worm = Worm {
            state: State::Standing,
            anim: Queue::default(),
            facing: if at[0] >> 16 < 960 { 1 } else { -1 },
            aim: 0x8000,
            power: 0,
            health: HEALTH,
            shown: HEALTH,
            damage: 0,
            limited: 0,
            number: None,
            sick: 0,
            sickened: false,
            team: 0,
            grave: 1,
            dying: false,
            control: true,
            armed: true,
            hill: 0,
            base: at[0],
            cycle: -1,
            phase: 0,
            pace: ONE,
            due: 0,
            gas: 0,
            jet: Jet::default(),
            notched: [0, 0],
            jump: Jump::Forward,
            selected: false,
            weapon: Weapon::Bazooka,
            fuse: 3000,
            bounce: 30,
            target: None,
            held: [false; 4],
            worst: [0, 0],
            fall_damage: 0,
            stuck: false,
            turned: self.ticks(),
            idle: 0,
            countdown: 0,
            used: 0,
            round: 1,
            pause: 0,
            struck: false,
            hits: 0,
            cried: 0,
            quiet: 0,
            scorch: 0,
            smoke: 0,
            hook: Hook::default(),
            bungee: Bungee::default(),
            takes: false,
            slope: 0,
            measure: true,
        };
        worm.stand();
        let id = self.spawn(Body {
            kind: Kind::Worm(worm),
            collides: COLLIDES,
            slides: true,
            in_water_drag: ((at[0].wrapping_add(at[1]) / 256) & 0xffff) / 20 + 0xc000,
            bounce: [0x9999, 0],
            skim: 2 * ONE,
            ..Body::new(layer::WORM, shape::WORM)
        });
        // From where it is by default: what it overlaps already does not count.
        let i = self.bodies.len() - 1;
        if !self.place(i, at) {
            self.unspawn();
            return None;
        }
        let mut below = at;
        while below[1] >> 16 < self.water && self.place(i, below) {
            below[1] += ONE;
        }
        Some(id)
    }

    /// Panics if body `i` is none.
    pub(crate) fn worm(&mut self, i: usize) -> &mut Worm {
        match &mut self.bodies[i].kind {
            Kind::Worm(worm) => worm,
            _ => panic!("body {i} is no worm"),
        }
    }

    /// 0x417bd0.
    pub(crate) fn set_state(&mut self, i: usize, to: State) {
        let vy = self.bodies[i].speed[1].abs();
        let (fall_damage, shots) = (self.fall_damage, self.line.shots);
        let from = self.worm(i).state;
        if from == State::Torching {
            self.leave_torch(i);
        }
        if from == State::Jumping || to == State::Jumping {
            self.bodies[i].slides = to != State::Jumping;
        }
        self.set_layer(i, to.layer());
        if (from == State::Gliding) != (to == State::Gliding) {
            let body = &mut self.bodies[i];
            (body.wind, body.air_drag) = if to == State::Gliding { (CHUTE_WIND * ONE / 100, CHUTE_DRAG) } else { (0, ONE) };
        }
        // Up through those that stand.
        if to == State::Uppercut {
            self.bodies[i].collides &= !(1 << layer::WORM);
        } else if from == State::Uppercut {
            self.bodies[i].collides |= 1 << layer::WORM;
        }
        if to == State::Bursting {
            let body = &mut self.bodies[i];
            body.collides = WATER;
            body.immovable = true;
            body.immune = true;
        }
        if to == State::GettingUp && self.worm(i).stuck {
            // Its voice.
            self.random();
        }
        if to == State::Drowning {
            let body = &mut self.bodies[i];
            body.collides = WATER;
            body.immune = true;
        }
        if to == State::Dying {
            let body = &mut self.bodies[i];
            body.speed = [0, 0];
            body.immovable = true;
            body.immune = true;
        }
        if !to.roped() && (self.bodies[i].rope.take().is_some() || from == State::Jetting) {
            self.worm(i).fall_damage = fall_damage;
        }
        let worm = self.worm(i);
        worm.state = to;
        worm.takes &= worm.selected || matches!(to, State::Crouching | State::Jumping | State::Landing | State::Falling);
        let Queue { id: before, phase, .. } = worm.anim;
        if !matches!(to, State::Standing | State::Aiming | State::Charging | State::Firing | State::Thrown | State::Done | State::Jetting) {
            worm.anim.clear();
        }
        match to {
            State::Standing => {
                worm.worst = [0, 0];
                worm.fall_damage = 0;
                // 0x41cc50, the table 0x925488.
                if let Some(end) = Weapon::ALL.iter().find_map(|w| w.row().hand.ended(before)) {
                    worm.anim.clear();
                    worm.anim.push(end);
                }
            }
            State::Walking => worm.anim.push(anim::WALK),
            State::Aiming => worm.raise(from),
            State::Charging => {}
            // 0x420f80.
            State::Done => {
                let hand = &worm.weapon.row().hand;
                if hand.aims && hand.lower.is_none() && worm.anim.id != hand.hold {
                    worm.anim.push_at(hand.hold, phase);
                }
            }
            // 0x420c60.
            State::Firing => {
                worm.countdown = 1;
                let row = worm.weapon.row();
                worm.pause = row.gun().map_or(0, |g| g.pause);
                let hold = row.hand.hold;
                if worm.anim.id == hold {
                    // Also if it plays by itself.
                    worm.anim.phase = worm.aim;
                } else {
                    worm.anim.clear();
                    worm.anim.push_at(hold, worm.aim);
                }
                if let Some(cock) = row.hand.cock {
                    worm.anim.push_at(cock, worm.aim);
                    worm.countdown = COCK;
                }
                if let Load::Bomber { .. } = row.load {
                    worm.anim.clear();
                    worm.anim.push(anim::BURST);
                }
                if let Some(swing) = row.hand.swing {
                    // The prod is taken out first.
                    if !matches!(row.load, Load::Blow(_)) {
                        worm.anim.clear();
                    }
                    worm.anim.push(swing);
                }
            }
            // 0x41cfd0.
            State::Thrown => {
                let hand = &worm.weapon.row().hand;
                worm.countdown = hand.wait;
                if let Some(shot) = hand.shot {
                    let phase = if hand.aims {
                        phase
                    } else {
                        worm.anim.clear();
                        0x8000
                    };
                    worm.anim.push_at(shot, phase);
                }
                if let Some(after) = hand.after {
                    worm.anim.push(after);
                }
            }
            State::Uppercut => {
                worm.anim.push(anim::UPPERCUT[0]);
                self.enter_uppercut(i);
            }
            State::Torching => {
                worm.anim.push(torch::BURN);
                self.enter_torch(i);
            }
            // 0x41d240.
            State::Drilling => {
                worm.anim.push(DRILL);
                if let Load::Drill { life, .. } = worm.weapon.row().load {
                    worm.gas = life;
                }
            }
            State::Chopping => worm.anim.push(anim::CHOP[0]),
            State::Bursting => worm.anim.push(anim::BURST),
            State::GettingUp => {
                worm.measure = true;
                if worm.stuck {
                    anim::STUCK.iter().for_each(|&id| worm.anim.push(id));
                } else if from == State::Sliding {
                    worm.anim.push(if worm.worst[1] > FAST_FALL { anim::GET_UP_HURT } else { anim::GET_UP });
                }
            }
            State::Crouching => worm.anim.push(anim::CROUCH),
            State::Jetting => self.enter_jet(i),
            State::Jumping => {
                worm.anim.push(if worm.jump == Jump::Backflip { anim::BACKFLIP } else { anim::RISE });
            }
            State::Landing => {
                worm.measure = true;
                worm.anim.push(match vy {
                    _ if before == anim::BALL_JUMP[0] => anim::BALL_JUMP[1],
                    _ if from == State::Gliding => anim::PARACHUTE[2],
                    ..0x60000 => anim::LAND,
                    _ => anim::LAND_HARD,
                });
            }
            // 0x41dbe0.
            State::Roping => {
                worm.shoot_rope(shots);
                worm.anim.push_at(worm.weapon.row().hand.shot.unwrap_or(anim::STAND), worm.aim);
            }
            State::Hanging => {
                worm.hook.hold();
                worm.anim.push(anim::HANG);
            }
            State::Bouncing => {
                worm.hook.hold();
                worm.anim.push(anim::BOUNCE);
            }
            State::Gliding => anim::PARACHUTE[..2].iter().for_each(|&id| worm.anim.push(id)),
            State::Falling => worm.anim.push(anim::FALL),
            State::Sliding => worm.anim.push(anim::SLIDE),
            State::Tumbling | State::LetGo => worm.anim.push(anim::TUMBLE),
            State::Flying => worm.anim.push(anim::FLY),
            State::Dying => {
                // Whether it cried.
                worm.countdown = 0;
                worm.anim.push(anim::DIE);
            }
            State::Drowning => {
                worm.hurt(worm.health);
                worm.anim.push(anim::DROWN);
            }
        }
        let worm = self.worm(i);
        if to != State::GettingUp {
            worm.stuck = false;
        }
        // Spent, also if it was kept from it.
        if from.acting() && !to.acting() && from != State::Roping && worm.used == worm.weapon.row().uses {
            worm.used = 0;
            self.shot = true;
        }
        if matches!(to, State::Tumbling | State::LetGo) {
            self.bodies[i].angle = 0;
        }
    }

    pub(crate) fn select(&mut self, id: u32) {
        for i in 0..self.bodies.len() {
            let body_id = self.bodies[i].id;
            let Kind::Worm(worm) = &mut self.bodies[i].kind else { continue };
            worm.selected = body_id == id;
            if worm.selected {
                worm.limited = 0;
            }
            worm.control = true;
            worm.armed = true;
            worm.idle = 0;
            worm.used = 0;
            worm.hits = 0;
            worm.hook.drop();
            // 0x38, 0x2c.
            if !worm.selected && (worm.state.acting() || worm.state == State::Aiming) {
                self.set_state(i, State::Standing);
            } else if !worm.selected && worm.state.hangs() {
                let moving = self.bodies[i].moving();
                self.set_state(i, if moving { State::Tumbling } else { State::Standing });
            }
        }
    }

    /// Messages 0x36, 0x37.
    pub(crate) fn set_control(&mut self, id: u32, control: bool) {
        let Some(i) = self.find(id).filter(|&i| self.bodies[i].worm().is_some()) else { return };
        self.worm(i).control = control;
        if !control && self.worm(i).state.hangs() {
            self.set_state(i, State::Falling);
        }
    }

    /// Message 0x47: the shot is out. 0x418830.
    pub(crate) fn disarm(&mut self, id: u32) {
        let Some(i) = self.find(id).filter(|&i| self.bodies[i].worm().is_some()) else { return };
        if self.worm(i).state == State::Aiming {
            self.set_state(i, State::Standing);
        }
        self.worm(i).armed = false;
    }

    /// Another weapon, silently. 0x44f5d0.
    pub(crate) fn rearm(&mut self, id: u32, weapon: Weapon) {
        if let Some((_, worm)) = self.worms_mut().find(|w| w.0 == id) {
            (worm.weapon, worm.target) = (weapon, None);
        }
    }

    pub(crate) fn worms_mut(&mut self) -> impl Iterator<Item = (u32, &mut Worm)> {
        self.bodies.iter_mut().filter_map(|b| match &mut b.kind {
            Kind::Worm(worm) => Some((b.id, worm)),
            _ => None,
        })
    }

    /// 0x41b310.
    pub(crate) fn act(&mut self, id: u32, act: Act) {
        let Some(i) = self.find(id).filter(|&i| self.bodies[i].worm().is_some()) else { return };
        let (shots, fall_damage) = (self.line.shots, self.fall_damage);
        let worm = self.worm(i);
        if !matches!(act, Act::Up | Act::Down | Act::Release) {
            worm.idle = 0;
        }
        let state = worm.state;
        // Message 0x48.
        worm.takes |= !matches!(act, Act::Place(_));
        match act {
            Act::Left => worm.held[0] = true,
            Act::Right => worm.held[1] = true,
            Act::Up => worm.held[2] = true,
            Act::Down => worm.held[3] = true,
            Act::Jump if state == State::Crouching => worm.jump = Jump::Back,
            Act::JumpUp if state == State::Crouching => {
                if worm.jump == Jump::Up {
                    worm.jump = Jump::Backflip;
                }
            }
            Act::Jump if state == State::Hanging => {
                // The next shot goes on the way it swings.
                let angle = self.bodies[i].angle;
                self.set_state(i, State::LetGo);
                self.worm(i).hook.angle = ((angle - 0x8000) & 0xffff).clamp(0x6666, 0x9999);
            }
            Act::Jump if state == State::Bouncing => {
                let rate = worm.bungee.rate;
                self.bodies[i].impulse([0, rate]);
                self.set_state(i, State::LetGo);
            }
            Act::Jump if state == State::Jetting => {
                self.bodies[i].speed[0] = 0;
                self.set_state(i, State::Standing);
            }
            Act::Jump if state == State::Gliding => {
                let moving = self.bodies[i].moving();
                self.worm(i).fall_damage = fall_damage;
                self.set_state(i, if moving { State::Falling } else { State::Standing });
            }
            Act::Jump | Act::JumpUp => {
                if state.ready() {
                    worm.jump = if act == Act::Jump { Jump::Forward } else { Jump::Up };
                    self.set_state(i, State::Crouching);
                }
            }
            // 0x423320.
            Act::Fire => {
                let rope = worm.weapon == Weapon::NinjaRope && worm.armed;
                let laid = worm.weapon.row().laid() && worm.armed;
                let melee = worm.weapon.row().melee();
                let drill = matches!(worm.weapon.row().load, Load::Drill { .. }) && worm.armed;
                let jumps = matches!(state, State::Crouching | State::Jumping | State::Landing | State::Falling);
                let in_air = jumps || state.hangs();
                match state {
                    State::Torching | State::Drilling => {
                        self.set_state(i, State::Standing);
                        return;
                    }
                    // 0x422e00. On the rope, too: 0x423260.
                    _ if in_air && drill => {
                        worm.used += 1;
                        self.fire(i);
                        return;
                    }
                    // 0x423100, 0x423260: it stays in its state.
                    _ if in_air && worm.armed && worm.weapon.row().utility().is_some() => {
                        self.fire(i);
                        self.shot = true;
                        return;
                    }
                    _ if in_air && laid => {
                        // 0x422d20.
                        worm.power = worm.weapon.row().power.unwrap_or(0) * ONE / 100;
                        worm.armed = false;
                        self.fire(i);
                        self.shot = true;
                        return;
                    }
                    _ if state.hangs() => {
                        self.drop_missile(i);
                        return;
                    }
                    State::LetGo => {
                        if worm.hook.used && !worm.hook.flying && worm.hook.shots != 0 {
                            worm.hook.shoot(worm.hook.angle, shots);
                        }
                        return;
                    }
                    // 0x422e00.
                    _ if jumps && melee => {
                        if !worm.armed {
                            return;
                        }
                        match worm.weapon.row().load {
                            Load::Uppercut { .. } => {
                                worm.used += 1;
                                self.fire(i);
                            }
                            Load::Ball(_) => {
                                worm.armed = false;
                                if matches!(state, State::Crouching | State::Jumping) {
                                    worm.anim.clear();
                                    worm.anim.push(anim::BALL_JUMP[0]);
                                }
                                self.fire(i);
                                self.shot = true;
                            }
                            _ => {}
                        }
                        return;
                    }
                    // 0x423100.
                    _ if jumps => {
                        self.open_parachute(i);
                        let worm = self.worm(i);
                        if rope && !worm.hook.flying && !worm.hook.used {
                            worm.shoot_rope(shots);
                        }
                        return;
                    }
                    _ if rope && state.ready() => {
                        worm.power = 0;
                        self.set_state(i, State::Roping);
                        return;
                    }
                    _ => {}
                }
                if state.ready() && worm.armed && worm.weapon.row().held() {
                    if state != State::Aiming {
                        self.set_state(i, State::Aiming);
                    }
                    let worm = self.worm(i);
                    worm.used += 1;
                    worm.round = 1;
                    worm.power = 0;
                    if melee || worm.weapon.row().gun().is_some() {
                        self.set_state(i, State::Firing);
                        return;
                    }
                    if laid {
                        worm.power = worm.weapon.row().power.unwrap_or(0) * ONE / 100;
                        self.set_state(i, State::Firing);
                        return;
                    }
                    // Its voice.
                    self.random();
                    let fixed = self.worm(i).weapon.row().power.filter(|_| !self.charge_all);
                    self.worm(i).power = fixed.unwrap_or(0) * ONE / 100;
                    self.set_state(i, if fixed.is_some() { State::Firing } else { State::Charging });
                }
            }
            Act::Release => {
                if state == State::Charging {
                    self.set_state(i, State::Firing);
                }
            }
            // 0x41e100.
            Act::Choose(weapon) => {
                if worm.chooses() && worm.control {
                    worm.weapon = weapon;
                    worm.target = None;
                    if worm.selected && matches!(state, State::Standing | State::Aiming) {
                        if state == State::Aiming {
                            self.set_state(i, State::Standing);
                        }
                        if weapon.row().held() {
                            self.set_state(i, State::Aiming);
                        }
                    }
                }
            }
            Act::Fuse(ms) if worm.sets() => worm.fuse = ms,
            Act::Bounce(percent) if worm.sets() => worm.bounce = percent,
            Act::Target(at) if worm.sets() => worm.target = Some(at),
            Act::Fuse(_) | Act::Bounce(_) | Act::Target(_) => {}
            Act::Place(at) => {
                if state != State::Drowning && self.place(i, at) {
                    self.bodies[i].speed = [0, 0];
                    self.set_state(i, State::Standing);
                }
            }
        }
    }

    /// 0x416f30.
    fn smolder(&mut self, i: usize) {
        let Body { at: [x, y], in_water, .. } = self.bodies[i];
        let worm = self.worm(i);
        if in_water {
            (worm.scorch, worm.smoke) = (0, 0);
        }
        worm.smoke += worm.scorch / 2;
        let count = worm.smoke >> 16;
        worm.smoke &= 0xffff;
        worm.scorch = (worm.scorch - 0xccc).max(0);
        if count > 0 {
            self.events.push(Event::Smoke { at: [x, y + 8 * ONE], puff: Puff::Scorched, count });
        }
    }

    /// Message 3. 0x41a3f0.
    pub(crate) fn update_worm(&mut self, i: usize) {
        let (depth, fall_damage) = (self.depth(), self.fall_damage);
        let body = &self.bodies[i];
        let (y, vy, in_water, moving) = (body.at[1], body.speed[1], body.in_water, body.moving());
        self.worm(i).struck = false;
        self.smolder(i);
        if self.worm(i).float() {
            self.stir();
        }
        let worm = self.worm(i);
        worm.follow_aim();
        self.hook_flies(i);
        let worm = self.worm(i);
        if worm.selected && worm.control && worm.armed && !worm.state.acting() && !moving {
            worm.idle += 1;
            if worm.idle > IDLE && worm.state == State::Standing && worm.weapon.row().held() {
                self.set_state(i, State::Aiming);
            }
        }
        self.collect(i);
        let worm = self.worm(i);
        if (!worm.selected && worm.state == State::Standing) || worm.damage != 0 {
            worm.takes = false;
        }
        worm.anim.advance();
        worm.quiet = (worm.quiet - 1).max(0);
        if y >> 16 >= depth {
            self.bodies[i].gone = true;
            return;
        }
        if worm.dying && worm.state == State::Standing && !moving {
            self.set_state(i, State::Dying);
        }
        let worm = self.worm(i);
        let (anim, phase) = (worm.anim.id, worm.anim.phase);
        if worm.state == State::Dying {
            self.die(i, phase);
            return;
        }
        if in_water && worm.state != State::Drowning {
            self.set_state(i, State::Drowning);
        }
        let worm = self.worm(i);
        if worm.state != State::Walking {
            (worm.pace, worm.due) = (ONE, 0);
        }
        if matches!(worm.state, State::Uppercut | State::Jumping | State::Falling | State::Sliding) {
            worm.fall_damage = fall_damage;
            if vy >= FAST_FALL && !self.open_parachute(i) {
                self.set_state(i, State::Tumbling);
            }
        }
        self.steer(i);
        self.go_on(i, anim, phase);

        let moving = self.bodies[i].moving();
        match self.worm(i).state {
            State::Hanging | State::Bouncing | State::Jetting | State::Uppercut | State::Drilling | State::Bursting => {}
            State::LetGo
            | State::Gliding
            | State::Jumping
            | State::Falling
            | State::Sliding
            | State::Tumbling
            | State::Flying
            | State::Drowning => {
                if !moving {
                    self.set_state(i, State::Standing);
                }
            }
            _ if moving => self.set_state(i, State::Falling),
            _ => {}
        }
        self.lean(i);
        let state = self.worm(i).state;
        if !state.ready() && (!state.roped() || self.bodies[i].moving()) {
            self.stir();
        }
    }

    fn die(&mut self, i: usize, phase: i32) {
        self.stir();
        let worm = self.worm(i);
        if phase > 0x435d && worm.countdown == 0 {
            worm.countdown = 1;
            // Its voice.
            self.random();
        }
        if phase >= ONE {
            // 0x4167b0.
            let look = self.worm(i).grave;
            let [x, y] = self.bodies[i].at;
            self.bodies[i].gone = true;
            self.explode([x, y + 10 * ONE], DEATH_SIZE, 100);
            self.bury([x, y], look);
        }
    }

    /// What is held. 0x418e90.
    fn steer(&mut self, i: usize) {
        let worm = self.worm(i);
        worm.notched = worm.notched.map(|n| (n - 1).max(0));
        let held = std::mem::take(&mut worm.held);
        let [left, right, up, down] = held;
        let state = worm.state;
        if state.roped() {
            self.pull(i, held);
            return;
        }
        if state == State::Jetting {
            self.steer_jet(i, held);
            return;
        }
        if state == State::Gliding {
            // 0x416d40.
            let by = self.gravity / 2;
            let way = |back: bool, on: bool| (on as i32 - back as i32) * by;
            self.bodies[i].impulse([way(left, right), way(up, down)]);
            return;
        }
        if left != right {
            if state.ready() {
                let worm = self.worm(i);
                worm.due += worm.pace;
                while self.worm(i).due >= ONE {
                    self.walk(i, if left { -1 } else { 1 });
                    let worm = self.worm(i);
                    if worm.state != State::Walking {
                        break;
                    }
                    worm.due -= ONE;
                }
                if self.fast_walk {
                    let worm = self.worm(i);
                    worm.pace = (worm.pace + HASTE).min(FASTEST);
                }
            }
        } else if up != down {
            if state == State::Walking {
                self.set_state(i, State::Standing);
            }
            let row = self.worm(i).weapon.row();
            let turns = row.aims() && !row.melee() || matches!(row.load, Load::Torch(_));
            if (state.ready() && self.worm(i).armed) || state.acting() && state != State::Roping && turns {
                self.aim(i, if up { AIM_STEP } else { -AIM_STEP });
            }
        } else if state == State::Walking {
            self.set_state(i, State::Standing);
        }
    }

    /// 0x41eb80.
    fn aim(&mut self, i: usize, by: i32) {
        let state = self.worm(i).state;
        if !self.worm(i).weapon.row().held() {
            return;
        }
        if !state.acting() && state != State::Aiming {
            self.set_state(i, State::Aiming);
        }
        let worm = self.worm(i);
        if !worm.weapon.row().aims() {
            return;
        }
        if let Load::Torch(_) = worm.weapon.row().load {
            let down = (by < 0) as usize;
            if worm.notched[down] == 0 {
                worm.aim += NOTCHES[down];
                worm.notched[down] = NOTCHED;
            }
            worm.aim = notch(worm.aim);
            return;
        }
        worm.aim = ((worm.aim + by) & !(AIM_STEP - 1)).clamp(worm.weapon.row().lowest, worm.weapon.row().highest);
    }

    /// 0x418c80.
    fn walk(&mut self, i: usize, facing: i32) {
        let at = self.bodies[i].at;
        let worm = self.worm(i);
        let before = worm.anim.id;
        if worm.state != State::Walking || worm.facing != facing {
            worm.base = at[0];
            worm.cycle = -1;
            worm.phase = 0;
        }
        worm.facing = facing;
        let way = WAY[((worm.phase & 0xffff) * 15 >> 16) as usize] * facing + worm.base - at[0];
        let mut to = at;
        let mut result = self.climb(i, &mut to, way, CLIMB);
        if result == Climb::Off {
            to = at;
            if self.climb(i, &mut to, facing * ONE, CLIMB) == Climb::Off {
                // It falls in the next step.
                self.set_state(i, State::Falling);
            } else {
                result = Climb::Step;
            }
        }
        let state = if result == Climb::Step { State::Walking } else { State::Standing };
        if self.worm(i).state != state {
            self.set_state(i, state);
        }
        self.place(i, to);
        let worm = self.worm(i);
        worm.measure = true;
        if result == Climb::Off {
            self.jump_bungee(i);
            return;
        }
        if state == State::Walking && before == anim::WALK {
            worm.phase += WALK_PHASE;
            worm.anim.set_phase(worm.phase);
            // (The original has a short there.)
            let cycle = (worm.phase >> 16) as i16 as i32;
            if cycle != worm.cycle {
                worm.base = to[0];
                worm.cycle = cycle;
            }
        }
    }

    /// Each state's own part. `anim`, `phase`: after this update's advance, before its changes of state.
    fn go_on(&mut self, i: usize, anim: u32, phase: i32) {
        let Body { speed: [vx, vy], angle, .. } = self.bodies[i];
        let moving = self.bodies[i].moving();
        let worm = self.worm(i);
        match worm.state {
            State::Standing => worm.stand(),
            State::Charging => {
                worm.power += CHARGE;
                if worm.power >= ONE {
                    worm.power = ONE;
                    self.set_state(i, State::Firing);
                }
            }
            // 0x4229d0.
            State::Firing => {
                let hand = &worm.weapon.row().hand;
                if hand.swing.is_some() && worm.anim.phase < ONE {
                    return;
                }
                if hand.cock.is_some_and(|cock| worm.anim.id == cock) {
                    worm.countdown -= 1;
                    if worm.countdown >= 0 {
                        return;
                    }
                    let phase = worm.anim.phase;
                    worm.anim.push_at(hand.hold, phase);
                    worm.countdown = COCKED;
                }
                worm.countdown -= 1;
                if worm.countdown < 0 {
                    self.fire(i);
                    // Unless its own burst at once.
                    if self.worm(i).state == State::Firing {
                        self.set_state(i, State::Thrown);
                    }
                }
            }
            State::Thrown => {
                // 0x41d140.
                if worm.weapon.row().hand.after.is_some() && worm.anim.phase < ONE {
                    return;
                }
                worm.countdown -= 1;
                if worm.countdown < 0 {
                    self.set_state(i, State::Done);
                }
            }
            State::Uppercut => self.uppercut(i),
            State::Torching => self.torch(i),
            State::Drilling => self.drill(i),
            State::Jetting => self.jet(i),
            // 0x41e000.
            State::Chopping => match anim::CHOP.iter().position(|&id| id == anim) {
                Some(n @ 0..2) if phase >= ONE => {
                    worm.anim.clear();
                    worm.anim.push(anim::CHOP[n + 1]);
                }
                Some(1) if phase >= 0x4000 => {
                    if let Load::Chop(blow) = &worm.weapon.row().load {
                        self.blow(i, self.bodies[i].at, blow);
                    }
                }
                Some(_) if phase < ONE => {}
                _ => self.set_state(i, State::Standing),
            },
            State::Bursting => {
                if phase >= ONE
                    && let Load::Bomber { size, poison } = worm.weapon.row().load
                {
                    self.burst_worm(i, size, poison);
                }
            }
            // 0x41d1a0.
            State::Done => {
                let row = worm.weapon.row();
                if row.gun().is_some_and(|g| worm.round < g.shots) {
                    worm.pause -= TICK_MS;
                    if worm.pause < 1 {
                        worm.round += 1;
                        self.set_state(i, State::Firing);
                    }
                } else if worm.armed && worm.used < row.uses {
                    self.set_state(i, State::Aiming);
                } else {
                    self.set_state(i, State::Standing);
                }
            }
            State::GettingUp | State::Landing => {
                if phase >= ONE {
                    self.set_state(i, State::Standing);
                }
            }
            State::Crouching => {
                if phase >= ONE {
                    let by = impulse(worm.jump, worm.facing);
                    self.bodies[i].impulse(by);
                    self.set_state(i, State::Jumping);
                }
            }
            State::Jumping => {
                if anim == anim::RISE && vy > 0 {
                    worm.anim.push(anim::TURN_OVER);
                    worm.anim.push(anim::SINK);
                }
            }
            State::Sliding => {
                if !moving {
                    self.set_state(i, State::GettingUp);
                }
            }
            State::Tumbling | State::LetGo => {
                if anim == anim::TUMBLE {
                    worm.anim.set_phase((angle & 0xffff) * worm.facing);
                }
            }
            // 0x41dca0.
            State::Roping => {
                if !worm.hook.flying {
                    self.set_state(i, State::Aiming);
                }
            }
            // 0x41dd90.
            State::Hanging => {
                worm.anim.set_phase((-(worm.facing * angle) & 0xffff) - 0xbe00);
                if !worm.selected || !worm.control {
                    self.set_state(i, State::Standing);
                }
            }
            // 0x41de30.
            State::Bouncing => {
                let rope = (angle - 0x8000 & 0xffff).clamp(0x6000, 0xa000);
                worm.anim.set_phase(worm.facing * (rope * 4 - 0x18000) & 0xffff);
                self.springs(i);
                let worm = self.worm(i);
                if !worm.selected || !worm.control {
                    self.set_state(i, State::Standing);
                }
            }
            // 0x41df90.
            State::Gliding => {
                if !worm.selected || !worm.control {
                    self.set_state(i, State::Standing);
                }
            }
            State::Flying => worm.face(vx),
            State::Walking | State::Aiming | State::Falling | State::Dying | State::Drowning => {}
        }
    }

    /// 0x4229d0.
    fn fire(&mut self, i: usize) {
        let weapon = self.worm(i).weapon;
        self.fired = Some(weapon);
        if weapon.row().laid() {
            self.put_down(i);
            return;
        }
        // 0x420120.
        match &weapon.row().load {
            Load::Blow(blow) => return self.blow(i, self.bodies[i].at, blow),
            Load::Uppercut { .. } => return self.set_state(i, State::Uppercut),
            Load::Torch(_) => return self.set_state(i, State::Torching),
            Load::Drill { .. } => return self.set_state(i, State::Drilling),
            Load::Chop(_) => return self.set_state(i, State::Chopping),
            Load::Bomber { .. } => return self.set_state(i, State::Bursting),
            Load::JetPack { .. } => return self.set_state(i, State::Jetting),
            Load::Ball(ball) => return self.throw_ball(i, ball),
            // `Game` turns it on.
            Load::Utility(_) => return,
            Load::Missile(_) | Load::Gun(_) | Load::Mine | Load::Rope | Load::Bungee | Load::Parachute => {}
        }
        // For the guns' spread.
        let dice = self.random();
        if let Some(gun) = self.worm(i).weapon.row().gun() {
            self.shoot(i, gun, dice);
            return;
        }
        let at = self.bodies[i].at;
        let worm = self.worm(i);
        let (weapon, direction) = (worm.weapon, worm.direction(worm.aim));
        let ahead = weapon.row().ahead;
        let start = [at[0] + direction[0] * ahead, at[1] + direction[1] * ahead];
        let missile = thrown(weapon, start, direction, worm.power, worm.fuse, worm.bounce, Some(worm.team));
        let missile = aimed(missile, worm.target.unwrap_or(at));
        self.launch(missile, Some(self.bodies[i].id));
    }

    /// If it is chosen; `false`: not. The turn goes on. 0x4230c0, 0x422c40.
    fn open_parachute(&mut self, i: usize) -> bool {
        let worm = self.worm(i);
        if worm.weapon != Weapon::Parachute || !worm.selected || !worm.control || !worm.armed {
            return false;
        }
        self.set_state(i, State::Gliding);
        self.fired = Some(Weapon::Parachute);
        true
    }

    /// 0x421f20 with row +0x2c = 2.
    fn put_down(&mut self, i: usize) {
        let Body { id, at, speed: [_, vy], .. } = self.bodies[i];
        let worm = self.worm(i);
        let (row, direction) = (worm.weapon.row(), worm.direction(AHEAD));
        let mut speed = direction.map(|d| mul(d, worm.power) * SPEED);
        // 0x458920.
        if matches!(worm.state, State::Jumping | State::Crouching) {
            speed[1] += vy;
        }
        match row.load {
            Load::Mine => {
                self.lay_mine(at, speed);
            }
            _ => {
                let missile = thrown(worm.weapon, at, direction, worm.power, worm.fuse, worm.bounce, Some(worm.team));
                let mut laid = Body { speed, ..missile };
                if let Kind::Missile(missile) = &mut laid.kind
                    && let Some(animal) = &mut missile.animal
                {
                    animal.by = Some(id);
                }
                self.launch(laid, Some(id));
            }
        }
    }

    /// Which of three sprites; looks only.
    fn lean(&mut self, i: usize) {
        if self.worm(i).measure && !self.bodies[i].moving() {
            let at = self.bodies[i].at;
            let slope = self.slope(i, at, CLIMB);
            let worm = self.worm(i);
            if slope.is_some() {
                worm.measure = false;
            }
            worm.slope = slope.unwrap_or(0);
        }
        let worm = self.worm(i);
        let up = -worm.slope * worm.facing;
        worm.hill = match worm.hill {
            0 if up > 0x547a => 1,
            0 if up < -0x547a => -1,
            1 if up > 0 => 1,
            -1 if up < 0 => -1,
            _ => 0,
        };
    }

    /// Of the land below `from`, y down to the right. vf16, 0x40aad0.
    pub(crate) fn slope(&mut self, i: usize, from: [i32; 2], most: i32) -> Option<i32> {
        let collides = std::mem::replace(&mut self.bodies[i].collides, 1 << layer::LAND);
        let (mut sum, mut steps) = (0, 0);
        if !self.free(i, [from[0], from[1] + ONE]) {
            for side in [-1, 1] {
                let mut at = from;
                for _ in 0..3 {
                    let y = at[1];
                    if self.climb(i, &mut at, side * ONE, most) == Climb::Blocked {
                        break;
                    }
                    sum += side * (at[1] - y);
                    steps += 1;
                }
            }
        }
        self.bodies[i].collides = collides;
        (steps != 0).then(|| sum / steps)
    }

    /// What is in reach, if it may. Of 0x41a3f0.
    fn collect(&mut self, i: usize) -> bool {
        let at = self.bodies[i].at;
        let worm = self.worm(i);
        let team = worm.team;
        worm.takes && self.take_crate(at, team, Some(i))
    }

    /// It takes it: no hit.
    pub(crate) fn runs_into_crate(&mut self, i: usize, layer: u32) -> bool {
        layer == layer::CRATE && self.collect(i)
    }

    /// Worm `i` ran into `other`. vf11, 0x419d90.
    pub(crate) fn worm_hits(&mut self, i: usize, other: Other, side: Side) {
        let Body { at: [x, y], speed: [vx, vy], .. } = self.bodies[i];
        let (ax, ay) = (vx.abs(), vy.abs());
        let layer = self.layer(other);
        if self.runs_into_crate(i, layer) {
            return;
        }
        let worm = self.worm(i);
        worm.hook.drop();
        if worm.state == State::LetGo {
            self.set_state(i, State::Tumbling);
        }
        let worm = self.worm(i);
        match worm.state {
            State::Uppercut | State::Jumping | State::Falling | State::Gliding => {
                if side == Side::Up {
                    if worm.state != State::Jumping || layer != layer::WORM {
                        self.bodies[i].speed = [0, 0];
                        // Its voice.
                        self.random();
                        return;
                    }
                } else if side == Side::Down || vy > -ONE {
                    let lands = worm.state != State::Uppercut;
                    if !self.place(i, [x, y + ONE]) {
                        if lands {
                            self.set_state(i, State::Landing);
                        }
                        self.bodies[i].speed = [0, 0];
                        return;
                    }
                    self.place(i, [x, y]);
                }
            }
            State::Sliding | State::Tumbling | State::Flying => {
                worm.worst = [worm.worst[0].max(ax), worm.worst[1].max(ay)];
                let fall = if side.axis() == 1 && layer != layer::WORM { ay } else { 0 };
                worm.hurt(((fall - SAFE_FALL) * worm.fall_damage >> 16).max(0) / 18);
                if layer == layer::LAND && vy >= FAST_FALL && worm.worst[0] < vy / 20 {
                    worm.stuck = true;
                    self.bodies[i].speed = [0, 0];
                    self.set_state(i, State::GettingUp);
                    return;
                }
                if ax + ay > 3 * ONE && worm.quiet == 0 {
                    worm.quiet = 12;
                    // Its voice, 0x43fe60.
                    self.random();
                }
            }
            _ => {}
        }
        self.meet(i, other, side);

        let tick = self.ticks();
        let vx = self.bodies[i].speed[0];
        let state = self.worm(i).state;
        if state.thrown_about() && side != Side::Up {
            let to = if vx.abs() >= 5 * ONE { State::Tumbling } else { State::Sliding };
            if state != to {
                self.set_state(i, to);
            }
        }
        let worm = self.worm(i);
        if tick - worm.turned > 10 && worm.state != State::Jumping && vx.abs() > STILL {
            worm.turned = tick;
            worm.face(vx);
        }
    }

    /// `by` ran into worm `i`. `false`: it bounces off. vf10, 0x419be0.
    pub(crate) fn worm_is_hit(&mut self, i: usize, by: usize, side: Side) -> bool {
        let Body { layer, at: [x, y], speed: [vx, vy], .. } = self.bodies[by];
        let theirs = self.bodies[by].worm().map(|w| w.state);
        let [dx, dy] = [x - self.bodies[i].at[0], y - self.bodies[i].at[1]];
        match theirs {
            Some(theirs) if theirs.thrown_about() => {
                self.bodies[i].impulse([vx, 0]);
                if self.worm(i).state != theirs {
                    self.set_state(i, theirs);
                }
                // Its voice.
                self.random();
                return true;
            }
            _ if layer == layer::JUMPER && dy > 8 * ONE && div(dx, dy).abs() < ONE => {
                self.set_state(i, State::Tumbling);
                self.bodies[i].speed = [0, vy];
                return true;
            }
            _ => {}
        }
        let state = self.worm(i).state;
        (matches!(state, State::Jumping | State::Falling) || state.thrown_about()) && self.share(i, by, side)
    }

    /// After an explosion's push; `Body::damage` has what it does. 0x41b310, case 0x1d.
    pub(crate) fn worm_is_blasted(&mut self, i: usize, most: i32) {
        let body = &mut self.bodies[i];
        let mut damage = std::mem::take(&mut body.damage);
        let [vx, vy] = body.speed;
        if most != 0 {
            let worm = self.worm(i);
            damage = damage.min(most - worm.limited);
            if damage < 1 {
                return;
            }
            worm.limited += damage;
        }
        self.worm(i).hurt(damage);
        self.set_state(i, if vx.abs() + vy.abs() < 7 * ONE { State::Tumbling } else { State::Flying });
        self.worm(i).face(vx);
    }
}

#[cfg(test)]
mod tests {
    use land::Land;
    use loader::img::Img;
    use loader::pixels::{Palette, Pixels};

    use super::*;
    use crate::shape::Shape;

    /// The limit is for all of them together, until the damage is shown; what has none is not counted.
    #[test]
    fn blasts_with_a_limit() {
        let img = |size| Img { palette: Palette::default(), pixels: Pixels::new(size, size) };
        let shapes = vec![Shape::full(9, 16, [4, 9]); 4];
        let mut world = World::new(Land::new(&img(256), &img(256), [0; 4]), shapes, 10000, 0);
        let at = [100 * ONE, 100 * ONE];
        let id = world.spawn_worm(at).unwrap();
        let mut lost = |most, shown| {
            let i = world.find(id).unwrap();
            if shown {
                world.worm(i).show_damage();
            }
            world.worm(i).health = HEALTH;
            world.bodies[i].at = at;
            world.bodies[i].speed = [0, 0];
            world.blast(at, 20, 100, most);
            (HEALTH - world.worm(i).health, world.bodies[i].speed)
        };
        assert_eq!([lost(50, false), lost(0, false), lost(50, false), lost(50, false)].map(|l| l.0), [20, 20, 20, 10]);
        assert_eq!([lost(50, false), lost(0, false), lost(50, true)].map(|l| l.0), [0, 20, 20]);
    }
}
