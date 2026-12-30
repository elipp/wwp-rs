use std::path::PathBuf;

/// The unpacked game: `WWP_DIR`, else the checkout's `assets/game/app`.
pub fn game() -> PathBuf {
    std::env::var_os("WWP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/game/app"))
}
