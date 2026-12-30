//! The client. For now only the sprite viewer (`viewer.rs`).

#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod paths;
mod viewer;

use bevy::prelude::*;

pub fn run() {
    let items = match viewer::load() {
        Ok(items) => items,
        Err(e) => {
            eprintln!("could not read the game's files in {} (set WWP_DIR): {e}", paths::game().display());
            std::process::exit(1);
        }
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window { resolution: (1280, 720).into(), ..default() }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb_u8(0x50, 0x50, 0x70)))
        .add_plugins(viewer::plugin(items))
        .run();
}
