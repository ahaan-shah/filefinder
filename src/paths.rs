use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

// An empty FILEFINDER_FIGURES would resolve against the working directory, so it is no candidate.
fn env_figures_dir() -> Option<PathBuf> {
    figures_dir_from(std::env::var("FILEFINDER_FIGURES").ok())
}

// Split so a test names the value without writing this process's environment.
fn figures_dir_from(value: Option<String>) -> Option<PathBuf> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    Some(PathBuf::from(value))
}

// The file that marks a figures directory as whole.
pub const FIGURES_ENTRY: &str = "vendor/figure-helper.mjs";

// The Markdown figure engine's scripts (maths, Mermaid) ship as data beside the binary.
pub fn figures_dir() -> Option<PathBuf> {
    if let Some(p) = env_figures_dir() {
        if p.join(FIGURES_ENTRY).is_file() {
            return Some(p);
        }
    }
    let packaged = PathBuf::from("/usr/share/filefinder/figures");
    if packaged.join(FIGURES_ENTRY).is_file() {
        return Some(packaged);
    }
    // The dev tree keeps figures/ beside target/, so walk up from the binary.
    let exe = std::env::current_exe().ok()?;
    let dev = exe.parent()?.parent()?.parent()?.join("figures");
    if dev.join(FIGURES_ENTRY).is_file() {
        return Some(dev);
    }
    None
}

pub fn has_display() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

// Decodes %XX triplets in a file:// URI path; a malformed triplet passes through as literal text.
pub fn percent_decode(s: &str) -> String {
    String::from_utf8_lossy(&percent_decode_bytes(s)).into_owned()
}

// The raw bytes behind %XX triplets, for a name that need not be UTF-8.
pub fn percent_decode_bytes(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_digit(bytes[i + 1]), hex_digit(bytes[i + 2])) {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// std::path::absolute needs Rust 1.79 over the 1.77 floor; this joins cwd, drops CurDir, and keeps // and one trailing slash.
pub(crate) fn absolute(path: &str) -> std::io::Result<PathBuf> {
    let joined = Path::new(path);
    if joined.as_os_str().is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "an empty path has no absolute form"));
    }
    let joined = if joined.is_absolute() { joined.to_path_buf() } else { std::env::current_dir()?.join(joined) };
    let raw = joined.as_os_str().as_bytes();
    let double_slash = raw.starts_with(b"//") && raw.get(2) != Some(&b'/');
    let trailing_slash = raw.last() == Some(&b'/');
    let mut out = if double_slash { PathBuf::from("//") } else { PathBuf::new() };
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::RootDir if double_slash => {}
            other => out.push(other),
        }
    }
    if trailing_slash && !out.as_os_str().as_bytes().ends_with(b"/") {
        out.as_mut_os_string().push("/");
    }
    Ok(out)
}

// A relative argument made absolute and folded lexically, never above /, as g_file_new_for_commandline_arg reads one; anything else passes through.
pub fn commandline_path(arg: &str) -> String {
    if arg.starts_with('/') || arg.contains("://") {
        return arg.to_string();
    }
    let Ok(full) = absolute(arg) else {
        return arg.to_string();
    };
    let trailing_slash = full.as_os_str().as_bytes().ends_with(b"/");
    let mut out = PathBuf::from("/");
    for component in full.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    if trailing_slash && out.as_os_str().len() > 1 {
        out.push("");
    }
    out.into_os_string().into_string().unwrap_or_else(|_| arg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_filefinder_ui_is_not_a_candidate() {
        assert_eq!(figures_dir_from(Some(String::new())), None);
        assert_eq!(figures_dir_from(None), None);
        assert_eq!(figures_dir_from(Some("/filefinder-test/figures".into())), Some(PathBuf::from("/filefinder-test/figures")));
    }

    #[test]
    fn percent_decode_reads_the_normal_case() {
        assert_eq!(percent_decode("My%20Files"), "My Files");
        assert_eq!(percent_decode("plain"), "plain");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
    }

    #[test]
    fn a_literal_plus_is_not_decoded_to_a_space() {
        // RFC 3986 path decoding, not the application/x-www-form-urlencoded query rule: a file
        // literally named "a+b.txt" must round-trip, so only %XX triplets ever decode here.
        assert_eq!(percent_decode("a+b.txt"), "a+b.txt");
        assert_eq!(percent_decode("My%20Files+Archive"), "My Files+Archive");
    }

    #[test]
    fn a_malformed_triplet_passes_through_literally() {
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("100%2"), "100%2");
        assert_eq!(percent_decode("a%zzb"), "a%zzb");
    }

    // Relative cases read the cwd cargo gave the test, because changing it would race the other tests in the process.
    fn here() -> String {
        std::env::current_dir().unwrap().to_string_lossy().into_owned()
    }

    #[test]
    fn a_dot_start_is_the_launch_directory() {
        assert_eq!(commandline_path("."), here());
    }

    #[test]
    fn a_relative_name_joins_the_launch_directory() {
        assert_eq!(commandline_path("./a"), format!("{}/a", here()));
        assert_eq!(commandline_path("a/b"), format!("{}/a/b", here()));
    }

    #[test]
    fn a_dot_dot_inside_a_relative_path_folds_lexically() {
        assert_eq!(commandline_path("a/../b"), format!("{}/b", here()));
    }

    #[test]
    fn a_leading_dot_dot_names_the_parent_of_the_launch_directory() {
        let cwd = std::env::current_dir().unwrap();
        let parent = cwd.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "/".to_string());
        assert_eq!(commandline_path(".."), parent);
        assert_eq!(commandline_path("../x"), format!("{}/x", parent.trim_end_matches('/')));
    }

    #[test]
    fn dot_dot_never_climbs_above_the_root() {
        assert_eq!(commandline_path(&"../".repeat(64)), "/");
        assert_eq!(commandline_path(&format!("{}x", "../".repeat(64))), "/x");
    }

    #[test]
    fn an_absolute_path_passes_through_byte_for_byte() {
        for kept in ["/", "/etc/hostname", "/etc/", "/a/./b/../c", "//host/share", "/a//b/"] {
            assert_eq!(commandline_path(kept), kept);
        }
    }

    #[test]
    fn a_uri_passes_through() {
        for kept in ["smb://host/share", "file://./a.png", "trash:///"] {
            assert_eq!(commandline_path(kept), kept);
        }
    }

    #[test]
    fn an_empty_argument_stays_empty() {
        assert_eq!(commandline_path(""), "");
    }

    #[test]
    fn a_relative_trailing_slash_is_kept_once() {
        assert_eq!(commandline_path("a/"), format!("{}/a/", here()));
        assert_eq!(commandline_path("a//"), format!("{}/a/", here()));
    }
}
