//! yazi-style file icons: a Nerd Font glyph per folder or file type, tinted from the theme palette.
use crate::palette::Theme;
use crate::row::marks::Mark;
use gpui::{
    font, point, App, Bounds, FontId, Global, GlyphId, Hsla, Pixels, SharedString, Size, TextRun,
    Window,
};
use std::{collections::HashMap, sync::OnceLock};

/// The face the glyphs are drawn in; any Nerd Font patched family works. The proportional faces come first, since
/// their widths are the glyphs' own and centre true, where a terminal face spills past its one-cell width.
const FACES: [&str; 6] = [
    "Symbols Nerd Font",
    "JetBrainsMono Nerd Font Propo",
    "Hack Nerd Font Propo",
    "JetBrainsMono Nerd Font",
    "JetBrainsMono NF",
    "Hack Nerd Font",
];

/// A palette role an icon takes its colour from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    Orange,
    Plain,
    Dim,
}

impl Tint {
    pub fn color(self, theme: &Theme) -> Hsla {
        // code_inks is bat's ANSI order: red, green, yellow, blue, magenta, cyan.
        match self {
            Tint::Red => theme.code_inks[0],
            Tint::Green => theme.code_inks[1],
            Tint::Yellow => theme.code_inks[2],
            Tint::Blue => theme.code_inks[3],
            Tint::Magenta => theme.code_inks[4],
            Tint::Cyan => theme.code_inks[5],
            Tint::Orange => theme.tag_listing_inks[1],
            Tint::Plain => theme.foreground,
            Tint::Dim => theme.metadata,
        }
    }
}

/// The installed Nerd Font family, looked up once; None draws the outline marks instead.
pub fn face(window: &Window) -> Option<&'static str> {
    static FACE: OnceLock<Option<&'static str>> = OnceLock::new();
    *FACE.get_or_init(|| {
        let names = window.text_system().all_font_names();
        FACES
            .into_iter()
            .find(|face| names.iter().any(|name| name == face))
    })
}

/// A home folder's well-known children, each a Material folder with its own emblem.
fn special_dir(name: &str) -> Option<char> {
    Some(match name {
        "Desktop" => '\u{f069d}',                 // folder-star
        "Documents" => '\u{f0c82}',               // folder-text
        "Downloads" => '\u{f024d}',               // folder-download
        "Music" => '\u{f1359}',                   // folder-music
        "Pictures" | "Photos" | "Screenshots" => '\u{f024f}', // folder-image
        "Videos" | "Movies" => '\u{f19fa}',       // folder-play
        "Public" => '\u{f024c}',                  // folder-account
        "Templates" => '\u{f19f6}',               // folder-file
        "projects" | "Projects" | "src" | "code" | "Code" | "dev" => '\u{f19fc}', // folder-wrench
        ".config" | "config" => '\u{f107f}',      // folder-cog
        ".git" => '\u{e5fb}',                     // folder-git
        ".ssh" | ".gnupg" => '\u{f08ac}',         // folder-key
        ".cache" => '\u{f0aba}',                  // folder-clock
        "mnt" | "media" => '\u{f0870}',           // folder-network
        "Trash" | ".Trash" => '\u{f0a7a}',        // trash-can
        _ => return None,
    })
}

fn by_extension(ext: &str) -> Option<(char, Tint)> {
    use Tint::*;
    Some(match ext {
        "txt" | "log" | "nfo" => ('\u{f15c}', Plain),
        "md" | "markdown" | "mdx" => ('\u{e73e}', Blue),
        "rs" => ('\u{e7a8}', Orange),
        "py" | "pyi" => ('\u{e73c}', Yellow),
        "js" | "mjs" | "cjs" => ('\u{e74e}', Yellow),
        "ts" | "mts" | "tsx" => ('\u{e628}', Blue),
        "jsx" => ('\u{e7ba}', Cyan),
        "html" | "htm" => ('\u{e736}', Orange),
        "css" | "scss" | "sass" | "less" => ('\u{e749}', Blue),
        "json" | "jsonc" => ('\u{e60b}', Yellow),
        "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" | "env" => ('\u{e615}', Dim),
        "lua" => ('\u{e620}', Blue),
        "sh" | "bash" | "zsh" | "fish" => ('\u{f489}', Green),
        "c" | "h" => ('\u{e61e}', Blue),
        "cpp" | "cc" | "cxx" | "hpp" => ('\u{e61d}', Blue),
        "go" => ('\u{e626}', Cyan),
        "java" | "jar" => ('\u{e738}', Red),
        "rb" => ('\u{e739}', Red),
        "php" => ('\u{e73d}', Magenta),
        "vim" => ('\u{e62b}', Green),
        "nix" => ('\u{f313}', Blue),
        "sql" | "db" | "sqlite" | "sqlite3" => ('\u{f1c0}', Dim),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "avif"
        | "tif" | "tiff" => ('\u{f1c5}', Yellow),
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" => ('\u{f1c8}', Magenta),
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "opus" | "aac" => ('\u{f1c7}', Cyan),
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" => ('\u{f410}', Yellow),
        "pdf" => ('\u{f1c1}', Red),
        "xlsx" | "xls" | "ods" | "csv" | "tsv" => ('\u{f1c3}', Green),
        "doc" | "docx" | "odt" | "rtf" => ('\u{f1c2}', Blue),
        "ppt" | "pptx" | "odp" => ('\u{f1c4}', Orange),
        "iso" | "img" | "dmg" => ('\u{f0a0}', Dim),
        "ttf" | "otf" | "woff" | "woff2" => ('\u{f031}', Dim),
        "gpg" | "asc" | "pem" | "key" | "pub" | "sig" => ('\u{f084}', Yellow),
        "lock" => ('\u{f023}', Dim),
        "deb" | "rpm" | "pkg" | "zst_pkg" => ('\u{f487}', Orange),
        "desktop" => ('\u{f108}', Dim),
        _ => return None,
    })
}

/// The glyph and tint for a row, by name first, then by what the backend made of it.
pub fn icon(name: &str, dir: bool, mark: Mark) -> (char, Tint) {
    if dir {
        let hidden = name.starts_with('.');
        return match special_dir(name) {
            Some(glyph) => (glyph, Tint::Blue),
            None if hidden => ('\u{f024b}', Tint::Dim),
            None => ('\u{f024b}', Tint::Blue),
        };
    }
    if mark == Mark::Symlink {
        return ('\u{f481}', Tint::Cyan);
    }
    // Drawn for every row of every frame, so nothing here may allocate.
    let named = |names: &[&str]| names.iter().any(|known| name.eq_ignore_ascii_case(known));
    if named(&["makefile", "justfile"]) {
        return ('\u{e779}', Tint::Dim);
    }
    if named(&["dockerfile"]) {
        return ('\u{f308}', Tint::Blue);
    }
    if named(&["license", "licence", "copying"]) {
        return ('\u{f0219}', Tint::Yellow);
    }
    if named(&["readme", "readme.md"]) {
        return ('\u{f00ba}', Tint::Yellow);
    }
    let mut lower = [0; 12];
    let found = name.rsplit_once('.').and_then(|(_, ext)| {
        let held = lower.get_mut(..ext.len())?;
        held.copy_from_slice(ext.as_bytes());
        held.make_ascii_lowercase();
        by_extension(std::str::from_utf8(held).ok()?)
    });
    if let Some(found) = found {
        return found;
    }
    match mark {
        Mark::Image => ('\u{f1c5}', Tint::Yellow),
        Mark::Film => ('\u{f1c8}', Tint::Magenta),
        Mark::Music => ('\u{f1c7}', Tint::Cyan),
        Mark::Archive => ('\u{f410}', Tint::Yellow),
        Mark::Table => ('\u{f1c3}', Tint::Green),
        Mark::Presentation => ('\u{f1c4}', Tint::Orange),
        Mark::Code | Mark::Language(_) => ('\u{f121}', Tint::Green),
        Mark::Terminal => ('\u{f489}', Tint::Green),
        Mark::Type => ('\u{f031}', Tint::Dim),
        Mark::FileText => ('\u{f15c}', Tint::Plain),
        _ => ('\u{f15b}', Tint::Plain),
    }
}

/// One icon as the text system shaped it, at the size that fits its slot.
#[derive(Clone, Copy)]
struct Shaped {
    font: FontId,
    glyph: GlyphId,
    size: Pixels,
    width: Pixels,
    ascent: Pixels,
    descent: Pixels,
}

/// Every icon drawn so far, so a frame of rows shapes nothing. A zoom adds sizes; past the cap it starts again.
#[derive(Default)]
struct Icons(HashMap<(&'static str, char, u32, u32), Option<Shaped>>);

impl Global for Icons {}

const HELD_ICONS: usize = 1024;

fn shape(face: &'static str, glyph: char, slot: Size<Pixels>, window: &Window) -> Option<Shaped> {
    let text: SharedString = glyph.to_string().into();
    let run = TextRun {
        len: text.len(),
        font: font(face),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let at = |size: Pixels| {
        let line = window
            .text_system()
            .shape_line(text.clone(), size, &[run.clone()], None);
        let part = line.runs.first()?;
        Some(Shaped {
            font: part.font_id,
            glyph: part.glyphs.first()?.id,
            size,
            width: line.width,
            ascent: line.ascent,
            descent: line.descent,
        })
    };
    let shaped = at(slot.height)?;
    // A wide glyph shrinks to the slot rather than spilling into the name.
    if shaped.width > slot.width && shaped.width > gpui::px(0.) {
        return at(shaped.size * (slot.width / shaped.width));
    }
    Some(shaped)
}

/// Draws one glyph centred in `slot`.
pub fn paint(
    face: &'static str,
    glyph: char,
    color: Hsla,
    slot: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let key = (
        face,
        glyph,
        f32::from(slot.size.width).to_bits(),
        f32::from(slot.size.height).to_bits(),
    );
    let held = cx.default_global::<Icons>().0.get(&key).copied();
    let shaped = held.unwrap_or_else(|| {
        let shaped = shape(face, glyph, slot.size, window);
        let icons = &mut cx.default_global::<Icons>().0;
        if icons.len() >= HELD_ICONS {
            icons.clear();
        }
        icons.insert(key, shaped);
        shaped
    });
    let Some(icon) = shaped else {
        return;
    };
    let x = slot.origin.x + (slot.size.width - icon.width) / 2.;
    let y = slot.origin.y + (slot.size.height - icon.size) / 2.;
    let baseline = window.pixel_snap(y) + (icon.size - icon.ascent - icon.descent) / 2. + icon.ascent;
    let _ = window.paint_glyph(
        point(window.pixel_snap(x), baseline),
        icon.font,
        icon.glyph,
        icon.size,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_picks_its_icon_whatever_its_case() {
        let file = |name| icon(name, false, Mark::File).0;
        assert_eq!(file("README.md"), file("readme"));
        assert_eq!(file("a.RS"), file("b.rs"));
        assert_eq!(file("NOTES.Markdown"), '\u{e73e}');
        assert_eq!(file("x.averylongextension"), '\u{f15b}');
        assert_eq!(file("naïve.é"), '\u{f15b}');
        assert_eq!(icon("Music", true, Mark::Folder).0, '\u{f1359}');
    }
}
