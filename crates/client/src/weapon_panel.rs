//! The weapon panel, `WeaponPanelIcons` (0x45b530): right click. One quad (`weapon_panel.wesl`) and its cursor, never despawned.
//! Made of what the team has left; the rows are the F keys'. Not ported: weapons that are delayed (dithered), the super weapons' frame.

use std::io;
use std::sync::Mutex;

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::sprite::Anchor;
use loader::archive::Archive;
use loader::img::{self, Img};
use physics::fixed::ONE;
use physics::turn::{Active, Game};
use physics::weapon::{Stock, Weapon};

use crate::hud;
use crate::ui::{self, Face, Fonts, GREY, Place, QuadMesh, Screen, WHITE, linear, look};
use crate::land_view::{Controls, Shown};
use crate::play::Art;
use crate::setup;
use crate::view;
use crate::weapon_box::ICON;

/// Util, F1..F12.
const ROWS: usize = 13;
const COLUMNS: usize = 5;
const CELL: i32 = 29;
/// Left and top of the first cell's icon.
const CELLS: IVec2 = IVec2::new(36, 4);
const WIDTH: i32 = 180;
/// The line below the cells.
const TEXT: i32 = 16;
const TEXT_LEFT: usize = 6;
const COUNT_LEFT: usize = 150;
const LABEL_WIDTH: usize = 27;
/// From the window's right and bottom. 0x44e5a0.
const RIGHT: f32 = 4.0;
const BOTTOM: f32 = 25.0;
/// Of the way in, a tick. 0x44e8b0.
const SLIDE: i32 = 0x1333;
/// Px a tick, by the arrow keys.
const KEYS: f32 = 4.0;
/// The cursor's sprite: its center from the tip, its phase.
const TIP: f32 = 10.0;
const POINTS: i32 = 0xa000;
const Z: f32 = 4.5;

pub struct Files {
    /// `iconlo.img`, `iconhi.img`.
    icons: [Img; 2],
}

pub fn load(gfx: &Archive) -> io::Result<Files> {
    let icons = [img::parse(gfx.get("iconlo.img")?)?, img::parse(gfx.get("iconhi.img")?)?];
    if icons.iter().any(|i| i.pixels.width != ICON || i.pixels.height < Weapon::FastWalk as usize * ICON) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "icons are missing"));
    }
    Ok(Files { icons })
}

/// As in `weapon_panel.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Uniform {
    frame: Vec4,
    size: IVec2,
    hovered: IVec2,
    rows: [IVec4; 2 * ROWS],
    count: i32,
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub struct Look {
    #[uniform(0)]
    uniform: Uniform,
    #[texture(1)]
    low: Handle<Image>,
    #[texture(2)]
    high: Handle<Image>,
    #[texture(3)]
    labels: Handle<Image>,
    #[texture(4)]
    caption: Handle<Image>,
}

look!(Look, Uniform, "weapon_panel.wesl");

#[derive(Component)]
pub struct Body;

#[derive(Component)]
pub struct Tip;

/// `Task_Team` +0xd0.. and the panel's own.
#[derive(Resource, Default)]
pub struct Panel {
    /// +0xe0.
    pub up: bool,
    /// Keys and buttons of this frame are its, not the worm's.
    pub takes_input: bool,
    /// Picked, for `play::aim`.
    pub picked: Option<Weapon>,
    /// How far in, 0..=1.0, and before the last tick. +0xd0.
    slide: [i32; 2],
    /// What `rows` were made of.
    of: Option<(Active, Stock)>,
    /// `Team::on`.
    on: u32,
    /// F key and weapons.
    rows: Vec<(usize, Vec<Weapon>)>,
    /// The cursor, px from the top left; +0x30. And its speed until a cell's middle, +0x18.
    at: Vec2,
    glide: Vec2,
}

impl Panel {
    fn size(&self) -> IVec2 {
        IVec2::new(WIDTH, self.rows.len() as i32 * CELL + TEXT + 6)
    }

    /// 0x45bb20.
    fn cell(&self, at: Vec2) -> IVec2 {
        let last = IVec2::new(COLUMNS as i32, self.rows.len().max(1) as i32) - 1;
        ((at.floor().as_ivec2() - CELLS) / CELL).clamp(IVec2::ZERO, last)
    }

    /// Where keys stop. 0x45bba0.
    fn middle(cell: IVec2) -> Vec2 {
        (cell * CELL + CELLS + 20).as_vec2()
    }

    /// 0x45c500.
    fn hovered(&self) -> Option<Weapon> {
        self.under().filter(|w| !w.is_on(self.on))
    }

    /// Also one that is on.
    fn under(&self) -> Option<Weapon> {
        let cell = self.cell(self.at);
        self.rows.get(cell.y as usize)?.1.get(cell.x as usize).copied()
    }

    fn move_to(&mut self, at: Vec2) {
        self.at = at.clamp(Vec2::ZERO, self.size().as_vec2());
    }

    /// 0x45bf90.
    fn fill(&mut self, game: &Game, active: Active) {
        let stock = game.teams[active.team].stock;
        self.on = game.teams[active.team].on;
        if self.of == Some((active, stock)) {
            return;
        }
        self.of = Some((active, stock));
        self.rows = (0..ROWS).map(|n| (n, stock.row(n).take(COLUMNS).collect::<Vec<_>>())).filter(|r| !r.1.is_empty()).collect();
        (self.at, self.glide) = (Self::middle(IVec2::ZERO), Vec2::ZERO);
    }

    /// 0x44e870.
    pub fn close(&mut self) {
        self.up = false;
    }

    /// A tick with arrow keys, -1, 0, 1 each way: `KEYS` while held, then on to the next middle. 0x45bc40, 0x45be00.
    fn steer(&mut self, keys: IVec2) {
        let to = self.cell(self.at) + keys;
        let there = to == to.clamp(IVec2::ZERO, IVec2::new(COLUMNS as i32, self.rows.len() as i32) - 1);
        let keys = if there { keys } else { IVec2::ZERO };
        for axis in 0..2 {
            if keys[axis] != 0 {
                self.glide[axis] = keys[axis] as f32 * KEYS;
            }
        }
        let mut at = self.at;
        for axis in 0..2 {
            let next = at[axis] + self.glide[axis];
            if keys[axis] == 0 && self.glide[axis] != 0.0 {
                let mut there = at;
                there[axis] = next;
                let middle = Self::middle(self.cell(there))[axis];
                let side = |v: f32| if v == middle { 0.0 } else { (v - middle).signum() };
                if side(at[axis]) != side(next) {
                    self.glide[axis] = 0.0;
                    at[axis] = middle;
                    continue;
                }
            }
            at[axis] = next;
        }
        self.move_to(at);
        // At the panel's edge there is no middle to come to.
        for axis in 0..2 {
            if self.at[axis] != at[axis] {
                self.glide[axis] = 0.0;
            }
        }
    }
}

pub fn plugin(files: Files) -> impl Fn(&mut App) + Send + Sync + 'static {
    let files = Mutex::new(Some(files));
    move |app| {
        let Files { icons } = files.lock().unwrap().take().expect("the plugin is built once");
        app.add_plugins(Look::plugin)
            .init_resource::<Panel>()
            .add_systems(
                Startup,
                move |mut commands: Commands,
                      fonts: Res<Fonts>,
                      quad: Res<QuadMesh>,
                      mut images: ResMut<Assets<Image>>,
                      mut materials: ResMut<Assets<Look>>| {
                    let [low, high] =
                        icons.each_ref().map(|i| images.add(view::rgba(i.pixels.width, i.pixels.height, i.pixels.rgba(&i.palette))));
                    let names = (0..ROWS).map(|n| if n == 0 { "Util".into() } else { format!("F{n}") });
                    let mut labels = vec![0; LABEL_WIDTH * ROWS * CELL as usize * 4];
                    for (n, name) in names.enumerate() {
                        fonts.write(&mut labels, LABEL_WIDTH, Face::Small, &name, [0, n * CELL as usize]);
                    }
                    let labels = images.add(view::rgba(LABEL_WIDTH, ROWS * CELL as usize, labels));
                    let caption = images.add(view::rgba(1, 1, vec![0; 4]));
                    let look = materials.add(Look { uniform: Uniform::default(), low, high, labels, caption });
                    commands.spawn((Body, quad.with(look)));
                    commands.spawn((Tip, Place::default(), Sprite::default(), Anchor::TOP_LEFT));
                },
            );
    }
}

/// Before `play::aim`. 0x450750, 0x450650.
pub fn control(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    shown: Res<Shown>,
    controls: Res<Controls>,
    window: Single<&Window>,
    mut panel: ResMut<Panel>,
) {
    let game = &shown.game;
    let may = game.choosing().filter(|_| window.focused && !controls.free);
    let toggled = buttons.just_pressed(MouseButton::Right);
    panel.takes_input = panel.up;
    match may {
        None => panel.close(),
        Some(active) if panel.up => {
            panel.fill(game, active);
            if toggled || keys.any_just_pressed([KeyCode::Enter, KeyCode::Backspace, KeyCode::Tab, KeyCode::Escape]) {
                panel.close();
            } else {
                // Physical px of a pointer that is not held.
                let by = motion.delta * window.scale_factor() / Screen::zoom(&window);
                if by != Vec2::ZERO {
                    let at = panel.at + by;
                    panel.move_to(at);
                    for axis in 0..2 {
                        if by[axis] != 0.0 {
                            panel.glide[axis] = 0.0;
                        }
                    }
                }
                if buttons.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::Space) {
                    panel.picked = panel.hovered();
                }
            }
        }
        Some(active) if toggled => {
            panel.fill(game, active);
            panel.up = !panel.rows.is_empty();
        }
        Some(_) => {}
    }
}

/// In `FixedUpdate`. 0x44e8b0.
pub fn tick(keys: Res<ButtonInput<KeyCode>>, mut panel: ResMut<Panel>) {
    let to = if panel.up { ONE } else { 0 };
    let slide = panel.slide[0];
    panel.slide = [slide + (to - slide).clamp(-SLIDE, SLIDE), slide];
    if panel.up {
        let way = |less, more| keys.pressed(more) as i32 - keys.pressed(less) as i32;
        let way = IVec2::new(way(KeyCode::ArrowLeft, KeyCode::ArrowRight), way(KeyCode::ArrowUp, KeyCode::ArrowDown));
        panel.steer(way);
    }
}

/// 0x44e5a0.
pub fn draw(
    time: Res<Time<Fixed>>,
    art: Res<Art>,
    fonts: Res<Fonts>,
    shown: Res<Shown>,
    panel: Res<Panel>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Look>>,
    mut captioned: Local<Option<(Option<Weapon>, i32)>>,
    mut body: Single<(&MeshMaterial2d<Look>, &mut Place), (With<Body>, Without<Tip>)>,
    mut tip: Single<(&mut Sprite, &mut Place), (With<Tip>, Without<Body>)>,
) {
    let (material, place) = &mut *body;
    let (sprite, tip) = &mut *tip;
    let [slide, before] = panel.slide.map(|s| s as f32 / ONE as f32);
    let slide = before + (slide - before) * time.overstep_fraction();
    let of = panel.of.filter(|_| slide > 0.0);
    place.shown = of.is_some();
    tip.shown = false;
    let Some((active, stock)) = of else { return };

    let size = panel.size().as_vec2();
    let at = Vec2::new(-(size.x + RIGHT) * slide, -BOTTOM - size.y).floor();
    **place = Place { shown: true, of: Vec2::ONE, at, size, z: Z, ..default() };

    let weapon = panel.hovered();
    let mut rows = [IVec4::ZERO; 2 * ROWS];
    for (i, (key, weapons)) in panel.rows.iter().enumerate() {
        for (column, &weapon) in weapons.iter().enumerate() {
            rows[2 * i + column / 4][column % 4] = if weapon.is_on(panel.on) { -(weapon as i32) } else { weapon as i32 };
        }
        rows[2 * i + 1].y = *key as i32;
    }
    let uniform = Uniform {
        frame: linear(match weapon {
            Some(w) if w.utility() => setup::Color::Blue.bar(),
            Some(_) => WHITE,
            None => GREY,
        }),
        size: panel.size(),
        hovered: panel.cell(panel.at),
        rows,
        count: panel.rows.len() as i32,
    };
    ui::set(&mut materials, material, uniform);
    let under = panel.under();
    let caption = Some((under, under.map_or(0, |w| stock.of(w))));
    if *captioned != caption
        && let Some(mut look) = materials.get_mut(&material.0)
    {
        *captioned = caption;
        let mut data = vec![0; (WIDTH * TEXT * 4) as usize];
        if let Some((Some(weapon), left)) = caption {
            let mut write = |text: &str, left| fonts.write(&mut data, WIDTH as usize, Face::Std(None), text, [left, 0]);
            write(hud::name(weapon), TEXT_LEFT);
            if (1..100).contains(&left) {
                write(&format!("x{left}"), COUNT_LEFT);
            }
        }
        // The old one goes with its last handle.
        look.caption = images.add(view::rgba(WIDTH as usize, TEXT as usize, data));
    }

    if let Some(frame) = art.pointers[shown.color(active.team) as usize].at(POINTS).filter(|_| panel.up) {
        sprite.image = frame.image.clone();
        let from_center = Vec2::new(frame.offset.x, -frame.offset.y);
        **tip = Place { shown: true, of: Vec2::ONE, at: at + panel.at.floor() + TIP + from_center, z: Z + 0.1, ..default() };
    }
}

#[cfg(test)]
impl Panel {
    pub fn is_up(&self) -> bool {
        self.up
    }

    pub fn is_out(&self) -> bool {
        self.slide[0] == 0
    }

    pub fn weapons(&self) -> Vec<Vec<Weapon>> {
        self.rows.iter().map(|r| r.1.clone()).collect()
    }

    pub fn pointed(&self) -> Option<Weapon> {
        self.hovered()
    }
}
