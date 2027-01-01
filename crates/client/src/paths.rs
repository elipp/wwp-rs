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
