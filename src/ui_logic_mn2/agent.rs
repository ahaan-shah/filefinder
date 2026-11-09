//! Open in Agent (the background menu row and the A key): opens Claude Code in a terminal in the folder through `xdg-terminal-exec claude`, spawned directly and detached with the folder as its working directory, with no shell interpolation anywhere.

// The stored id Settings > Menus hides by; shipped off, as the board draws its switch unticked.
pub const ID: &str = "openAgent";
pub const LABEL_KEY: &str = "actions.row.open_agent";
// Lucide's bot.
pub const GLYPH: &str = "bot";

// Pressing A in the listing does the same with no menu.
pub const KEY: &str = "A";

// The argv the launcher runs in the background menu's folder.
pub fn argv() -> Vec<String> {
    vec!["xdg-terminal-exec".into(), "claude".into()]
}

// The spawn pair the join hands to its own detached spawn (the same pair as `tui::launch::agent`): argv with no shell interpolation, and the folder as its working directory; the spawn itself stays with the join because the core crate keeps zero dependencies and no process handles.
pub fn spawn(folder: &str) -> (&str, Vec<String>) {
    (folder, argv())
}
