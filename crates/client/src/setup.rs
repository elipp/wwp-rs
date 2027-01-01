//! What a round is made from: teams, scheme, map. Kept in `setup.ron`; a running round has its own copy of the teams
//! (`Shown::teams`), so a change holds from the next one.

use std::io::{self, ErrorKind};
use std::path::Path;

use bevy::prelude::*;
use physics::turn::Scheme;
use physics::weapon::{Stock, Weapon};
use serde::{Deserialize, Serialize};

pub const MAX_TEAMS: usize = 6;
pub const MAX_WORMS: usize = 8;

/// In the order of the game's sprites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    Red,
    Blue,
    Green,
    Yellow,
    Purple,
    Cyan,
}

impl Color {
    pub const ALL: [Color; MAX_TEAMS] = [Color::Red, Color::Blue, Color::Green, Color::Yellow, Color::Purple, Color::Cyan];

    /// Of `stdred1.fnt`, `medred1.fnt`.
    pub fn font(self) -> &'static str {
        ["red", "blu", "grn", "yel", "ppl", "cyn"][self as usize]
    }

    /// The engine's colors 1..=6.
    pub fn bar(self) -> [u8; 4] {
        let rgb = [0xff8080, 0x8080ff, 0x80ff80, 0xffff80, 0xff80ff, 0x80ffff][self as usize];
        [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]
    }

    pub fn rgba(self) -> [u8; 4] {
        match self {
            Color::Red => [255, 64, 64, 255],
            Color::Blue => [96, 128, 255, 255],
            Color::Green => [80, 224, 80, 255],
            Color::Yellow => [240, 240, 80, 255],
            Color::Purple => [240, 104, 240, 255],
            Color::Cyan => [80, 232, 232, 255],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub color: Color,
    /// In the next round.
    pub plays: bool,
    /// The first `Setup::worms` of them play.
    pub worms: [String; MAX_WORMS],
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    /// All there are; those that play do so in this order.
    pub teams: Vec<Team>,
    /// Of each team.
    pub worms: usize,
    /// File names without extension; the first one if there is none such.
    pub map: String,
    pub theme: String,
    /// Indestructible.
    pub borders: bool,
    pub scheme: Scheme,
}

impl Default for Setup {
    fn default() -> Self {
        let names = [
            ("Compost Crew", ["Mulch", "Turnip", "Peat", "Barrow", "Clod", "Sprout", "Trowel", "Humus"]),
            ("Bait Shop", ["Hook", "Sinker", "Bobber", "Tackle", "Lure", "Nibble", "Reel", "Chum"]),
            ("Salad Days", ["Cress", "Radish", "Fennel", "Kale", "Chive", "Rocket", "Endive", "Dill"]),
            ("Loose Screws", ["Ratchet", "Bodge", "Sprocket", "Washer", "Rivet", "Shim", "Gasket", "Cotter"]),
            ("Night Shift", ["Doze", "Yawn", "Snooze", "Lantern", "Moth", "Espresso", "Dusk", "Owl"]),
            ("Cold Front", ["Sleet", "Drizzle", "Gust", "Hail", "Flurry", "Squall", "Frost", "Puddle"]),
        ];
        let teams = names.into_iter().zip(Color::ALL).enumerate().map(|(i, ((name, worms), color))| Team {
            name: name.into(),
            color,
            plays: i < 2,
            worms: worms.map(String::from),
        });
        // Not the scheme's: there are no crates to find these in.
        let stock = Stock::default().with(Weapon::HomingPigeon, 1).with(Weapon::BananaBomb, 1).with(Weapon::Minigun, 1).with(Weapon::SuicideBomber, 1).with(Weapon::HolyHandGrenade, 1);
        Self {
            teams: teams.collect(),
            worms: 4,
            map: String::new(),
            theme: String::new(),
            borders: false,
            scheme: Scheme { stock, ..Scheme::default() },
        }
    }
}

impl Setup {
    pub fn playing(&self) -> Vec<Team> {
        self.teams.iter().filter(|t| t.plays).take(MAX_TEAMS).cloned().collect()
    }

    /// The file can be edited by hand.
    fn clean(mut self) -> Self {
        self.worms = self.worms.clamp(1, MAX_WORMS);
        self.scheme.health = self.scheme.health.max(1);
        if self.teams.len() < 2 {
            self.teams.extend(Self::default().teams.into_iter().take(2));
        }
        while self.teams.iter().filter(|t| t.plays).count() < 2 {
            self.teams.iter_mut().find(|t| !t.plays).expect("there are two").plays = true;
        }
        self
    }

    fn parse(text: &str) -> Result<Self, ron::error::SpannedError> {
        ron::from_str(text).map(Self::clean)
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let text = ron::ser::to_string_pretty(self, default()).map_err(io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Whole or not at all.
        let new = path.with_extension("ron.new");
        std::fs::write(&new, text)?;
        std::fs::rename(new, path)
    }
}

/// Written if there is none, so that there is something to edit. One that can't be parsed is kept as `.bad`.
fn load(path: &Path) -> Setup {
    match std::fs::read_to_string(path) {
        Ok(text) => match Setup::parse(&text) {
            Ok(setup) => return setup,
            Err(e) => {
                let bad = path.with_extension("ron.bad");
                error!("{}: {e}; kept as {}", path.display(), bad.display());
                if let Err(e) = std::fs::rename(path, &bad) {
                    error!("{}: {e}", bad.display());
                }
            }
        },
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => {
            error!("{}: {e}", path.display());
            return Setup::default();
        }
    }
    let setup = Setup::default();
    if let Err(e) = setup.write(path) {
        error!("{}: {e}", path.display());
    }
    setup
}

/// Reads the file, and writes it whenever `Setup` changes. (Tests insert a `Setup` instead.)
pub fn plugin(app: &mut App) {
    let path = crate::paths::config().join("setup.ron");
    info!("teams and scheme: {}", path.display());
    app.insert_resource(load(&path)).add_systems(Last, move |setup: Res<Setup>| {
        if setup.is_changed()
            && !setup.is_added()
            && let Err(e) = setup.write(&path)
        {
            error!("{}: {e}", path.display());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_file() {
        let mut setup = Setup { map: "x".into(), worms: 7, ..default() };
        setup.teams[1].worms[3] = "Yrjö \"Ö\"".into();
        setup.scheme.turn = 20;
        setup.scheme.stock = setup.scheme.stock.with(Weapon::Mine, 9);
        let text = ron::ser::to_string_pretty(&setup, default()).unwrap();
        assert_eq!(Setup::parse(&text).unwrap(), setup);
    }

    #[test]
    fn what_is_missing_or_impossible_is_filled_in() {
        assert_eq!(Setup::parse("()").unwrap(), Setup::default());
        let setup = Setup::parse("(worms: 99, teams: [], scheme: (turn: 7, stock: {Mine: 1}))").unwrap();
        assert_eq!((setup.worms, setup.playing().len(), setup.scheme.turn), (MAX_WORMS, 2, 7));
        assert_eq!(setup.scheme.stock, Stock::default().with(Weapon::Mine, 1));
        assert!(Setup::parse("(worms: many)").is_err());
    }

    #[test]
    fn a_broken_file_is_kept() {
        let dir = std::env::temp_dir().join(format!("wwp-rs-setup-{}", std::process::id()));
        let path = dir.join("setup.ron");
        assert_eq!(load(&path), Setup::default());
        assert_eq!(Setup::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(), Setup::default());
        std::fs::write(&path, "(worms: 3").unwrap();
        assert_eq!(load(&path), Setup::default());
        assert_eq!(std::fs::read_to_string(dir.join("setup.ron.bad")).unwrap(), "(worms: 3");
        std::fs::write(&path, "(worms: 3)").unwrap();
        assert_eq!(load(&path).worms, 3);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
