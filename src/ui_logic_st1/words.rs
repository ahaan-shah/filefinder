// The state word an errored menu row says in its hint slot: a fixed key, never a provider's reason.
use super::Text;

// The file type lives in the top four bits of st_mode.
const S_IFMT: u32 = 0o170000;
const S_IFLNK: u32 = 0o120000;

// LocalSend finds nobody on the network for any cause other than a folder.
pub fn localsend(folder: bool) -> Text {
    if folder {
        Text::Key("settings.words.localsend_folder")
    } else {
        Text::Key("settings.words.localsend_no_peers")
    }
}

// A link names itself; any other kind is special. A mode with no file type names nothing.
pub fn permissions(mode: u32) -> Text {
    let kind = mode & S_IFMT;
    if kind == 0 {
        Text::Empty
    } else if kind == S_IFLNK {
        Text::Key("settings.words.permissions_link")
    } else {
        Text::Key("settings.words.permissions_special")
    }
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
