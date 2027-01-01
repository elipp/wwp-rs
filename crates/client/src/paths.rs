use std::path::PathBuf;

/// The unpacked game: `WWP_DIR`, else the checkout's `assets/game/app`.
#[cfg(not(target_os = "android"))]
pub fn game() -> PathBuf {
    std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"))
}

/// TODO: stub. How the files get there is open; the package's folder on shared storage.
#[cfg(target_os = "android")]
pub fn game() -> PathBuf {
    PathBuf::from("/sdcard/Android/data/elipp.wwp_rs/files")
}

/// Where `setup.ron` is: a debug build's in the checkout's `assets`, else the user's.
#[cfg(all(debug_assertions, not(target_os = "android")))]
pub fn config() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

#[cfg(all(not(debug_assertions), not(target_os = "android")))]
pub fn config() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))
    };
    base.map_or_else(|| PathBuf::from("."), |base| base.join("wwp-rs"))
}

#[cfg(target_os = "android")]
pub fn config() -> PathBuf {
    game()
}
