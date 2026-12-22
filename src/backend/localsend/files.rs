// What one send holds: every regular file the person picked, and the files inside a picked folder. A link inside
// a folder is left out, so a folder never carries along something that lives outside it.
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 10_000;
const MAX_DEPTH: usize = 64;
const O_NOFOLLOW: i32 = 0o400000;

#[derive(Debug)]
pub(super) struct Item {
    pub path: PathBuf,
    /// The name the other device sees: the file's own, or its place inside the picked folder.
    pub name: String,
    pub size: u64,
    identity: (u64, u64),
    // A picked link is followed, as opening it would be; anything under a picked folder is not.
    picked: bool,
}

impl Item {
    /// The same file that was listed, still a regular file; a swap since then is an error, never another file's bytes.
    pub fn open(&self) -> Result<File, String> {
        let gone = || format!("{} changed before it could be sent.", self.name);
        let flags = if self.picked { 0 } else { O_NOFOLLOW };
        let (file, meta) = crate::backend::regfile::open_if_regular_with_meta(&self.path, flags).map_err(|_| gone())?;
        if (meta.dev(), meta.ino()) != self.identity || meta.len() != self.size {
            return Err(gone());
        }
        Ok(file)
    }

    pub fn kind(&self) -> &'static str {
        kind(&self.name)
    }
}

pub(super) fn gather(paths: &[String]) -> Result<Vec<Item>, String> {
    let mut out = Vec::new();
    for path in paths {
        let path = Path::new(path);
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if !path.is_absolute() || name.is_empty() {
            return Err("LocalSend was given a path it cannot send.".into());
        }
        let meta = std::fs::metadata(path)
            .map_err(|error| format!("{name} could not be read: {}.", crate::error::io_message(&error)))?;
        if meta.is_dir() {
            folder(path, &name, 0, &mut out)?;
        } else if meta.is_file() {
            push(&mut out, path.to_path_buf(), name, &meta, true)?;
        } else {
            return Err(format!("{name} is not a file or a folder."));
        }
    }
    if out.is_empty() {
        return Err("There are no files in there to send.".into());
    }
    Ok(out)
}

fn push(out: &mut Vec<Item>, path: PathBuf, name: String, meta: &std::fs::Metadata, picked: bool) -> Result<(), String> {
    if out.len() >= MAX_FILES {
        return Err(format!("That is more than {MAX_FILES} files. Compress it first."));
    }
    out.push(Item { path, name, size: meta.len(), identity: (meta.dev(), meta.ino()), picked });
    Ok(())
}

fn folder(path: &Path, name: &str, depth: usize, out: &mut Vec<Item>) -> Result<(), String> {
    let unread = |error: std::io::Error| format!("{name} could not be read: {}.", crate::error::io_message(&error));
    if depth > MAX_DEPTH {
        return Err(format!("{name} is nested too deeply to send. Compress it first."));
    }
    let mut entries = std::fs::read_dir(path).map_err(unread)?.collect::<Result<Vec<_>, _>>().map_err(unread)?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let inner = format!("{name}/{}", entry.file_name().to_string_lossy());
        // The entry's own metadata never follows a link.
        let meta = entry.metadata().map_err(unread)?;
        if meta.is_dir() {
            folder(&entry.path(), &inner, depth + 1, out)?;
        } else if meta.is_file() {
            push(out, entry.path(), inner, &meta, false)?;
        }
    }
    Ok(())
}

// The receiving app only uses this to choose an icon and a gallery, so the common ones are enough.
fn kind(name: &str) -> &'static str {
    let ext = name.rsplit('/').next().and_then(|leaf| leaf.rsplit_once('.')).map_or(String::new(), |(_, ext)| ext.to_ascii_lowercase());
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "apk" => "application/vnd.android.package-archive",
        "txt" | "md" | "log" | "csv" => "text/plain",
        _ => "application/octet-stream",
    }
}
