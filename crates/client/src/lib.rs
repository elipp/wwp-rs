//! The client: the landscape (`land_view.rs`) and what moves on it (`play.rs`), or with the argument `sprites` the sprite viewer (`viewer.rs`).

#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod hud;
mod land_view;
mod paths;
mod play;
mod rope;
mod view;
mod viewer;
mod water;
mod weapon_box;
mod weapon_panel;

use std::io;

use bevy::prelude::*;

pub fn run() {
    let sprites = std::env::args().skip(1).any(|a| a == "sprites");
    if let Err(e) = start(sprites) {
        eprintln!("could not read the game's files in {} (set WWP_DIR): {e}", paths::game().display());
        std::process::exit(1);
    }
}

fn start(sprites: bool) -> io::Result<()> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window { resolution: (1280, 720).into(), ..default() }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(Color::srgb_u8(0x50, 0x50, 0x70)));
    if sprites {
        app.add_plugins(viewer::plugin(viewer::load()?));
    } else {
        app.add_plugins((land_view::plugin(land_view::find()?), play::plugin(play::load()?)));
    }
    app.run();
    Ok(())
}
