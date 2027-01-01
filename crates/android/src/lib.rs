//! `#[bevy_main]` makes the `android_main` that GameActivity calls. Empty elsewhere, so that the workspace builds on the desktop.
#![cfg(target_os = "android")]

#[bevy::prelude::bevy_main]
fn main() {
    client::run();
}
