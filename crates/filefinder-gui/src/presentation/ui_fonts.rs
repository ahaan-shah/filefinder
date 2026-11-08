//! The interface fonts Filefinder bundles (all SIL OFL, see assets/fonts/OFL-LICENSES.txt), and the
//! Settings > Display font choice, stored as `display.font` in ui.json.
use filefinder::jsondoc::Json;
use gpui::App;
use std::borrow::Cow;

pub use filefinder::ui_logic_st1::fonts::{DEFAULT, SYSTEM_MONO};

macro_rules! faces {
    ($($file:literal),* $(,)?) => {
        [$(include_bytes!(concat!("../../assets/fonts/", $file, ".ttf")) as &'static [u8]),*]
    };
}

const FACES: [&[u8]; 24] = faces![
    "Inter-Regular", "Inter-Medium", "Inter-SemiBold",
    "Geist-Regular", "Geist-Medium", "Geist-SemiBold",
    "Onest-Regular", "Onest-Medium", "Onest-SemiBold",
    "PlusJakartaSans-Regular", "PlusJakartaSans-Medium", "PlusJakartaSans-SemiBold",
    "DMSans-Regular", "DMSans-Medium", "DMSans-SemiBold",
    "Figtree-Regular", "Figtree-Medium", "Figtree-SemiBold",
    "Outfit-Regular", "Outfit-Medium", "Outfit-SemiBold",
    "IBMPlexSans-Regular", "IBMPlexSans-Medium", "IBMPlexSans-SemiBold",
];

/// Hands every bundled face to the text system; call once per application before the first window.
pub fn register(cx: &mut App) {
    let faces = FACES.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    if let Err(error) = cx.text_system().add_fonts(faces) {
        eprintln!("filefinder-gui: bundled fonts: {error}");
    }
}

/// The family to draw: the chosen one, or `system` (fontconfig's monospace) for System monospace.
pub fn family(settings: &Json, system: &str) -> String {
    match filefinder::ui_logic_st1::fonts::stored(settings) {
        SYSTEM_MONO => system.to_owned(),
        name => name.to_owned(),
    }
}
