// filefinder flash choose [start]: the image flasher's own file picker, with disk image filters first.
use crate::error::io_message;
use crate::jsondoc::{self, Json};
use crate::uistore;
use std::fs;
use std::path::{Path, PathBuf};

const DIR: &str = "filefinder/flash";

// A reply created for this invocation is transient, including one the consumer refuses.
struct ChooserReply<'a>(&'a Path);

impl Drop for ChooserReply<'_> {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_file(self.0) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("filefinder: {} could not be cleaned up: {}", self.0.display(), io_message(&e));
            }
        }
    }
}

fn discard_reply(path: &Path) -> Result<(), String> {
    crate::persistdoc::read(path, crate::persistdoc::reply)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{} could not be consumed: {}", path.display(), io_message(&e))),
    }
}

fn consume_reply(path: &Path, answer: &str) -> Result<(), String> {
    crate::persistdoc::parse(answer, crate::persistdoc::reply)
        .map_err(|e| format!("{}: the chooser reply was rejected ({})", path.display(), e))?;
    fs::remove_file(path)
        .map_err(|e| format!("{} could not be consumed: {}", path.display(), io_message(&e)))
}

// The globs the pane accepts, one per suffix of the probe's own table.
fn image_globs() -> Vec<String> {
    crate::backend::flash::IMAGE_SUFFIXES.iter().map(|(suffix, _)| format!("*{suffix}")).collect()
}

// filefinder flash <verb>: choose [start] is the flasher's one verb, and anything else is a usage error.
pub fn flash_command(args: &[String]) -> i32 {
    if args.get(2).map(String::as_str) == Some("choose") {
        return flash_choose(&args[3..]);
    }
    eprintln!("filefinder: flash takes choose [start]");
    2
}

// filefinder flash choose [start]: the "Choose an image…" row, Filefinder's own picker with disk image filters first, in the download directory.
fn flash_choose(rest: &[String]) -> i32 {
    let start = rest.first().map(String::as_str).unwrap_or("");
    let dir = match uistore::state_home() {
        Ok(state) => state.join(DIR),
        Err(e) => {
            eprintln!("filefinder: {}", e);
            return 2;
        }
    };
    let reply = dir.join("reply.json");
    if let Err(e) = uistore::make_dir(&dir) {
        eprintln!("filefinder: {}", e);
        return 2;
    }
    if let Err(e) = discard_reply(&reply) {
        eprintln!("filefinder: {}", e);
        return 2;
    }
    let _reply_cleanup = ChooserReply(&reply);
    let globs = image_globs().into_iter().map(Json::Str).collect();
    let request = Json::Obj(vec![
        ("mode".to_string(), Json::Str("open".to_string())),
        ("directory".to_string(), Json::Bool(false)),
        ("multiple".to_string(), Json::Bool(false)),
        ("title".to_string(), Json::Str("Choose an image".to_string())),
        ("folder".to_string(), Json::Str(if start.is_empty() { download_dir() } else { start.to_string() })),
        ("filters".to_string(), Json::Arr(vec![
            Json::Obj(vec![("label".to_string(), Json::Str("Disk images".to_string())), ("globs".to_string(), Json::Arr(globs))]),
            Json::Obj(vec![("label".to_string(), Json::Str("All files".to_string())), ("globs".to_string(), Json::Arr(vec![Json::Str("*".to_string())]))]),
        ])),
    ]);
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("filefinder"));
    let finished = std::process::Command::new(exe)
        .arg("--pick")
        .arg(&reply)
        .env("FILEFINDER_PICKER", jsondoc::render(&request))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status();
    if finished.map(|s| !s.success()).unwrap_or(true) {
        eprintln!("filefinder: the chooser could not be opened");
        return 2;
    }
    let answer = match fs::read_to_string(&reply) {
        Ok(answer) => answer,
        Err(e) => {
            eprintln!("filefinder: {} was not written, so the chooser answered nothing: {}", reply.display(), io_message(&e));
            return 2;
        }
    };
    if let Err(e) = consume_reply(&reply, &answer) {
        eprintln!("filefinder: {}", e);
        return 2;
    }
    if let Some(path) = chosen_file(&answer) {
        println!("{}", path);
    }
    0
}

// Sample input, the picker's reply file: {"response":0,"uris":["file:///home/gm/Downloads/debian-13.iso"]}
pub fn chosen_file(answer: &str) -> Option<String> {
    chosen_dir(answer)
}

// Sample input, one line of ~/.config/user-dirs.dirs, which is shell syntax:
// XDG_PICTURES_DIR="$HOME/Pictures"
pub fn user_dirs_line(line: &str, home: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let (name, value) = line.split_once('=')?;
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }
    Some((name.trim().to_string(), value.replace("$HOME", home)))
}

// The XDG download directory, or the home directory when user-dirs names none.
fn download_dir() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let config = crate::userfile::config_home().unwrap_or_else(|_| PathBuf::from(&home).join(".config"));
    let text = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    download_dir_with(&home, &text)
}

// Split from download_dir so the fallback is pinned without touching the environment.
fn download_dir_with(home: &str, config: &str) -> String {
    for line in config.lines() {
        if let Some((name, value)) = user_dirs_line(line, home) {
            if name == "XDG_DOWNLOAD_DIR" && !value.is_empty() && value != home {
                return value.trim_end_matches('/').to_string();
            }
        }
    }
    if home.is_empty() {
        return String::new();
    }
    PathBuf::from(home).join("Downloads").to_string_lossy().to_string()
}

// Sample input, what the picker writes into its reply file:
// {"response":0,"uris":["file:///home/gm/Work"]}
pub fn chosen_dir(answer: &str) -> Option<String> {
    let doc = jsondoc::parse(answer).ok()?;
    if doc.get("response").and_then(Json::as_f64)? as i64 != 0 {
        return None;
    }
    let uri = doc.get("uris").and_then(Json::as_array)?.first().and_then(Json::as_str)?;
    let path = uri.strip_prefix("file://")?;
    Some(decode(path))
}

// Percent escapes, which a bookmarks file carries for every space in a path.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        // Read as bytes, never as a string slice: a percent followed by one hex digit and a
        // multi-byte character would put a slice boundary inside that character and panic.
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

