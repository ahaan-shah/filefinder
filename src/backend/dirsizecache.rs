//! The last whole size of every folder walked, so a folder seen before states its size at once while a fresh walk checks it.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "filefinder/folder-sizes";
// The oldest answers go first past this many folders, which holds the file near half a megabyte.
const KEPT: usize = 4096;
// A file larger than this was not written here, so it is left unread and replaced.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const SAVE_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Known {
    bytes: u64,
    seen: u64,
}

pub struct SizeCache {
    file: PathBuf,
    known: Option<HashMap<PathBuf, Known>>,
    dirty: bool,
    saved: Option<Instant>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

// Sample record: "1797863539 4096 /home/user/folder" and a NUL, which no path can carry.
fn parse(bytes: &[u8]) -> HashMap<PathBuf, Known> {
    bytes
        .split(|byte| *byte == 0)
        .filter_map(|record| {
            let mut fields = record.splitn(3, |byte| *byte == b' ');
            let mut number = || std::str::from_utf8(fields.next()?).ok()?.parse::<u64>().ok();
            let (seen, bytes) = (number()?, number()?);
            let path = fields.next().filter(|path| path.first() == Some(&b'/'))?;
            Some((PathBuf::from(std::ffi::OsString::from_vec(path.to_vec())), Known { bytes, seen }))
        })
        .collect()
}

fn read(file: &Path) -> HashMap<PathBuf, Known> {
    let mut bytes = Vec::new();
    let Some(open) = super::regfile::open_regular(file) else { return HashMap::new() };
    match open.take(MAX_BYTES + 1).read_to_end(&mut bytes) {
        Ok(read) if read as u64 <= MAX_BYTES => parse(&bytes),
        _ => HashMap::new(),
    }
}

impl SizeCache {
    pub fn new() -> Self {
        Self::at(crate::userfile::cache_home().join(FILE))
    }

    pub fn at(file: PathBuf) -> Self {
        Self { file, known: None, dirty: false, saved: None }
    }

    // Read on the first folder size a window asks for, so a start with none costs nothing.
    fn known(&mut self) -> &mut HashMap<PathBuf, Known> {
        self.known.get_or_insert_with(|| read(&self.file))
    }

    pub fn get(&mut self, path: &Path) -> Option<u64> {
        self.known().get(path).map(|known| known.bytes)
    }

    pub fn learn(&mut self, path: PathBuf, bytes: u64) {
        let seen = now();
        self.known().insert(path, Known { bytes, seen });
        self.dirty = true;
    }

    /// Writes what is new, at most once every few seconds unless `now` insists; a cache that cannot be written is only slower.
    pub fn save(&mut self, insist: bool) {
        if !self.dirty || !(insist || self.saved.map_or(true, |at| at.elapsed() >= SAVE_EVERY)) {
            return;
        }
        self.saved = Some(Instant::now());
        self.dirty = false;
        // Another window may have written since this one read, so its newer answers are kept.
        let theirs = read(&self.file);
        let known = self.known();
        for (path, other) in theirs {
            let mine = known.entry(path).or_insert(other);
            if other.seen > mine.seen {
                *mine = other;
            }
        }
        if known.len() > KEPT {
            let mut seen: Vec<u64> = known.values().map(|known| known.seen).collect();
            let cut = seen.len() - KEPT;
            let oldest = *seen.select_nth_unstable(cut).1;
            known.retain(|_, known| known.seen >= oldest);
        }
        let mut body = Vec::with_capacity(known.len() * 80);
        for (path, known) in known.iter() {
            let _ = write!(body, "{} {} ", known.seen, known.bytes);
            body.extend_from_slice(path.as_os_str().as_bytes());
            body.push(0);
        }
        let _ = replace(&self.file, &body);
    }
}

// Folder names are private, so the file is the owner's alone; the rename leaves no reader a half-written one.
fn replace(file: &Path, body: &[u8]) -> std::io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(folder)?;
    let draft = folder.join(format!(".folder-sizes.{}", std::process::id()));
    let _ = std::fs::remove_file(&draft);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&draft)
        .and_then(|mut open| open.write_all(body))
        .and_then(|()| std::fs::rename(&draft, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::testdir::TestDir;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn sizes_come_back_from_a_private_file_whatever_their_names_hold() {
        let sandbox = TestDir::new("size-cache");
        let file = sandbox.join("cache/folder-sizes");
        let odd = PathBuf::from(std::ffi::OsString::from_vec(b"/tmp/two words\n\xff".to_vec()));
        let mut cache = SizeCache::at(file.clone());
        assert_eq!(cache.get(&odd), None);
        cache.learn(odd.clone(), 42);
        cache.save(true);
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(SizeCache::at(file).get(&odd), Some(42));
    }

    #[test]
    fn two_windows_keep_each_others_answers() {
        let sandbox = TestDir::new("size-cache-shared");
        let file = sandbox.join("folder-sizes");
        let (mut one, mut two) = (SizeCache::at(file.clone()), SizeCache::at(file.clone()));
        one.learn("/a".into(), 1);
        two.learn("/b".into(), 2);
        one.save(true);
        two.save(true);
        let mut both = SizeCache::at(file);
        assert_eq!((both.get(Path::new("/a")), both.get(Path::new("/b"))), (Some(1), Some(2)));
    }

    #[test]
    fn a_damaged_file_reads_as_whatever_records_are_whole() {
        assert!(parse(b"nonsense\0 1 /a\01 x /b\05 6 relative\0").is_empty());
        assert_eq!(parse(b"5 6 /ok\07 8 /cut").len(), 2);
    }

    #[test]
    fn the_oldest_folders_are_forgotten_first() {
        let sandbox = TestDir::new("size-cache-bound");
        let file = sandbox.join("folder-sizes");
        let mut cache = SizeCache::at(file);
        let known = cache.known();
        for at in 0..KEPT as u64 + 10 {
            known.insert(format!("/{at}").into(), Known { bytes: at, seen: at });
        }
        cache.dirty = true;
        cache.save(true);
        assert_eq!(cache.known().len(), KEPT);
        assert_eq!(cache.get(Path::new("/0")), None);
        assert!(cache.get(Path::new("/20")).is_some());
    }
}
