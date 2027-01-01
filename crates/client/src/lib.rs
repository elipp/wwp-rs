//! The client: the landscape (`land_view.rs`) and what moves on it (`play.rs`), or with the argument `sprites` the sprite viewer (`viewer.rs`).

#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod ball;
mod drift;
mod fire;
mod hud;
mod land_view;
mod paths;
mod play;
mod poison;
mod rope;
mod setup;
mod target;
mod ui;
mod view;
mod viewer;
mod water;
mod weapon_box;
mod weapon_panel;

use std::io;

use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;

pub fn run() {
    let sprites = std::env::args().skip(1).any(|a| a == "sprites");
    if let Err(e) = start(sprites) {
        // (Logged: on Android stderr goes through a thread, which the exit would cut off.)
        error!("could not read the game's files in {} (set WWP_DIR): {e}", paths::game().display());
        std::process::exit(1);
    }
    // Android keeps the process, and would call `android_main` in it again.
    #[cfg(target_os = "android")]
    std::process::exit(0);
}

fn log_filter() -> String {
    if cfg!(target_os = "android") {
        // winit warns of each lifecycle callback that it doesn't pass on.
        format!("{DEFAULT_FILTER},winit::platform_impl::android=error")
    } else {
        DEFAULT_FILTER.into()
    }
}

fn start(sprites: bool) -> io::Result<()> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(LogPlugin { filter: log_filter(), ..default() })
            .set(WindowPlugin {
                primary_window: Some(Window { resolution: (1280, 720).into(), ..default() }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(Color::srgb_u8(0x50, 0x50, 0x70)));
    if sprites {
        app.add_plugins(viewer::plugin(viewer::load()?));
    } else {
        app.add_plugins(setup::plugin);
        let maps = land_view::find(app.world().resource())?;
        app.add_plugins((land_view::plugin(maps), play::plugin(play::load()?)));
    }
    app.run();
    Ok(())
}
