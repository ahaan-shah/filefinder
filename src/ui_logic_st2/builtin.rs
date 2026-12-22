//! The features that ship as plugins inside Filefinder's package.
use super::manifest::{self, Manifest};

// Each ships on; Taildrop still shows its row only where Tailscale is installed.
pub const BUILTINS: [(&str, bool); 2] = [
    (r#"{"schemaVersion":1,"id":"filefinder.localsend","name":"LocalSend","version":"0.4.0","author":"Filefinder","license":"MIT",
"description":"Send files to nearby devices with LocalSend.","kinds":["send-target"],
"sendTargets":{"label":"LocalSend","glyph":"localsend"},"access":["selection","network"]}"#, true),
    (r#"{"schemaVersion":1,"id":"filefinder.tailscale","name":"Taildrop","version":"0.4.0","author":"Filefinder","license":"MIT",
"description":"Send files to your devices with Taildrop.","kinds":["send-target"],
"sendTargets":{"label":"Taildrop","glyph":"tailscale"},"access":["selection","network","exec:tailscale"]}"#, true),
];

pub fn manifests() -> Vec<(Manifest, bool)> {
    BUILTINS
        .iter()
        .map(|(text, on)| {
            let mut found = manifest::parse(text, true).expect("a built-in manifest is valid");
            // A built-in comes with Filefinder and updates with it, so it carries Filefinder's own version.
            found.version = env!("CARGO_PKG_VERSION").into();
            (found, *on)
        })
        .collect()
}

pub fn is_builtin(id: &str) -> bool {
    id.starts_with(manifest::RESERVED_PREFIX)
}
