use std::path::{Path, PathBuf};

/// The one palette file every Filefinder surface (GUI, TUI, previews) reads its colours from.
///
/// `FILEFINDER_COLORS` overrides it; otherwise it is the pywal template output
/// `~/.cache/wal/filefinder-colors.toml`, rendered from `packaging/wal/filefinder-colors.toml`
/// (install it into `~/.config/wal/templates/`). pywal rewrites the file on every
/// `wal` run, and the GUI's file watcher picks the new palette up live.
pub fn colors_file(home: &Path) -> PathBuf {
    if let Some(path) = std::env::var_os("FILEFINDER_COLORS").filter(|v| !v.is_empty()) {
        return PathBuf::from(path);
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"));
    cache.join("wal/filefinder-colors.toml")
}

/// `colors_file` under `$HOME`.
pub fn colors_file_from_env() -> PathBuf {
    colors_file(Path::new(&std::env::var_os("HOME").unwrap_or_default()))
}
