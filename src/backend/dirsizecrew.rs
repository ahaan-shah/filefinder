//! Folder sizes for the listing: every asked folder is walked at once by a small crew sharing one queue of directories.
//! A small folder answers in the time it takes to read it, never behind a large sibling.
use super::dirsize::DirSize;
use crate::oflags::{O_DIRECTORY, O_NOFOLLOW};
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString, OsStr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Instant;

// Past eight, cached metadata reads only contend on the kernel's own locks; measured on a 20-thread laptop.
const CREW: usize = 8;
// The heap buffer one getdents64 call fills, about a thousand names.
const DENTS_BYTES: usize = 32 * 1024;
const STACK_BYTES: usize = 256 * 1024;
// A step below the window's own threads, so a cold walk never costs a frame.
const NICE: c_int = 5;

const AT_FDCWD: c_int = -100;
const AT_SYMLINK_NOFOLLOW: c_int = 0x100;
const AT_NO_AUTOMOUNT: c_int = 0x800;
const AT_EMPTY_PATH: c_int = 0x1000;
const AT_STATX_DONT_SYNC: c_int = 0x4000;
const O_CLOEXEC: c_int = 0o2000000;
const ENOENT: i32 = 2;
// STATX_TYPE | STATX_INO | STATX_SIZE: the size, and the identity a child is reopened under.
const STATX_WANTED: c_uint = 0x1 | 0x100 | 0x200;
const S_IFMT: u16 = 0o170000;
const S_IFDIR: u16 = 0o040000;
const DT_UNKNOWN: u8 = 0;
const DT_DIR: u8 = 4;

// linux/stat.h struct statx, 256 bytes, up to the device fields this walk reads.
#[repr(C)]
struct Statx {
    mask: u32,
    blksize: u32,
    attributes: u64,
    nlink: u32,
    uid: u32,
    gid: u32,
    mode: u16,
    pad: u16,
    ino: u64,
    size: u64,
    blocks: u64,
    attributes_mask: u64,
    times: [u64; 8],
    rdev: [u32; 2],
    dev: [u32; 2],
    rest: [u64; 14],
}
const _: () = assert!(std::mem::size_of::<Statx>() == 256);

// std already links the system libc, so these are declared here rather than taking a crate.
// birthtime.rs declares the same statx over its own opaque 256 bytes.
#[allow(clashing_extern_declarations)]
extern "C" {
    fn openat(dir: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
    fn getdents64(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn statx(dir: c_int, path: *const c_char, flags: c_int, mask: c_uint, out: *mut c_void) -> c_int;
    fn setpriority(which: c_int, who: c_uint, prio: c_int) -> c_int;
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    dev: [u32; 2],
    ino: u64,
}

fn stat_at(dir: c_int, name: &CStr, flags: c_int) -> std::io::Result<Statx> {
    // SAFETY: Statx is integers only, so zero is a valid value, and the kernel writes at most its 256 bytes.
    let mut out = unsafe { std::mem::zeroed::<Statx>() };
    let flags = flags | AT_SYMLINK_NOFOLLOW | AT_NO_AUTOMOUNT | AT_STATX_DONT_SYNC;
    if unsafe { statx(dir, name.as_ptr(), flags, STATX_WANTED, std::ptr::addr_of_mut!(out).cast()) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(out)
}

impl Statx {
    fn identity(&self) -> Identity {
        Identity { dev: self.dev, ino: self.ino }
    }
    fn is_dir(&self) -> bool {
        self.mode & S_IFMT == S_IFDIR
    }
}

/// One asked folder's running total; it answers when its last open directory has been read.
struct Row {
    row: usize,
    root: PathBuf,
    dev: [u32; 2],
    bytes: AtomicU64,
    open: AtomicUsize,
    partial: AtomicBool,
}

struct Dir {
    row: usize,
    path: PathBuf,
    identity: Identity,
}

/// Directories waiting to be read, newest first within a folder, which bounds memory to the tree's depth and breadth at one level.
#[derive(Default)]
struct Queue {
    waiting: Vec<Vec<Dir>>,
    // How many directories each folder has had read, so the least served folder goes next and small ones answer first.
    served: Vec<u32>,
    reading: usize,
}

impl Queue {
    fn add(&mut self, dir: Dir) {
        self.waiting.push(vec![dir]);
        self.served.push(0);
    }

    fn take(&mut self) -> Option<Dir> {
        let least = (0..self.waiting.len()).filter(|&row| !self.waiting[row].is_empty()).min_by_key(|&row| self.served[row])?;
        self.served[least] += 1;
        self.reading += 1;
        self.waiting[least].pop()
    }
}

/// What the owner watches while a crew runs: the last sign of progress, and the folders being read right now.
#[derive(Default)]
pub struct Pulse {
    beat: AtomicU64,
    held: Mutex<Vec<PathBuf>>,
}

fn clock_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Pulse {
    /// How long ago any directory was opened or finished; None before the first.
    pub fn quiet_ms(&self) -> Option<u64> {
        match self.beat.load(Ordering::Relaxed) {
            0 => None,
            beat => Some(clock_ms().saturating_sub(beat)),
        }
    }
    /// The asked folders some thread is inside, so a wedged crew names every mount that holds it.
    pub fn held(&self) -> Vec<PathBuf> {
        locked(&self.held).clone()
    }
    fn beat(&self) {
        self.beat.store(clock_ms().max(1), Ordering::Relaxed);
    }
    pub fn hold(&self, root: &Path) {
        locked(&self.held).push(root.to_path_buf());
    }
    pub fn release(&self, root: &Path) {
        let mut held = locked(&self.held);
        if let Some(at) = held.iter().position(|path| path == root) {
            held.swap_remove(at);
        }
    }
}

struct Crew<'a> {
    rows: Vec<Row>,
    queue: Mutex<Queue>,
    wake: Condvar,
    stop: &'a (dyn Fn() -> bool + Sync),
    done: &'a (dyn Fn(usize, DirSize) + Sync),
    pulse: &'a Pulse,
}

/// Walks every folder in `asked` and calls `done` once for each, in the order they finish.
pub fn walk(asked: Vec<(usize, PathBuf)>, stop: &(dyn Fn() -> bool + Sync), pulse: &Pulse, done: &(dyn Fn(usize, DirSize) + Sync)) {
    let mut rows = Vec::with_capacity(asked.len());
    let mut queue = Queue::default();
    let mounts = super::iomount::mount_body();
    for (row, root) in asked {
        if stop() {
            done(row, DirSize { bytes: 0, partial: true });
            continue;
        }
        pulse.beat();
        pulse.hold(&root);
        let start = super::dirsize::remote_size(&root, &mounts).map_or_else(
            || {
                CString::new(root.as_os_str().as_bytes())
                    .ok()
                    .and_then(|name| stat_at(AT_FDCWD, &name, 0).ok())
                    .filter(Statx::is_dir)
                    .ok_or(DirSize { bytes: 0, partial: true })
            },
            Err,
        );
        pulse.release(&root);
        match start {
            Err(size) => done(row, size),
            Ok(stat) => {
                queue.add(Dir { row: rows.len(), path: root.clone(), identity: stat.identity() });
                rows.push(Row { row, root, dev: stat.dev, bytes: AtomicU64::new(stat.size), open: AtomicUsize::new(1), partial: AtomicBool::new(false) });
            }
        }
    }
    if rows.is_empty() {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(CREW);
    let crew = Crew { rows, queue: Mutex::new(queue), wake: Condvar::new(), stop, done, pulse };
    std::thread::scope(|scope| {
        for at in 1..threads {
            // A thread the system refuses only makes the crew smaller; this one always works.
            let _ = std::thread::Builder::new()
                .name(format!("filefinder-size{at}"))
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, || crew.work());
        }
        crew.work();
    });
}

impl Crew<'_> {
    fn work(&self) {
        // SAFETY: PRIO_PROCESS with 0 names the calling thread on Linux; a refusal only leaves it at its old priority.
        let _ = unsafe { setpriority(0, 0, NICE) };
        let mut buffer = vec![0u64; DENTS_BYTES / 8];
        let mut children = Vec::new();
        while let Some(dir) = self.next() {
            let row = &self.rows[dir.row];
            if (self.stop)() {
                row.partial.store(true, Ordering::Relaxed);
            } else {
                self.pulse.beat();
                self.pulse.hold(&row.root);
                self.read(&dir, row, &mut buffer, &mut children);
                self.pulse.release(&row.root);
                self.pulse.beat();
            }
            // Children are counted before this directory lets go, so the total never closes early.
            row.open.fetch_add(children.len(), Ordering::Relaxed);
            {
                let mut queue = locked(&self.queue);
                queue.reading -= 1;
                let more = !children.is_empty();
                queue.waiting[dir.row].append(&mut children);
                if more || queue.reading == 0 {
                    self.wake.notify_all();
                }
            }
            if row.open.fetch_sub(1, Ordering::AcqRel) == 1 {
                (self.done)(row.row, DirSize { bytes: row.bytes.load(Ordering::Relaxed), partial: row.partial.load(Ordering::Relaxed) });
            }
        }
    }

    // The next directory, or None once nothing is queued and nobody can queue more.
    fn next(&self) -> Option<Dir> {
        let mut queue = locked(&self.queue);
        loop {
            if let Some(dir) = queue.take() {
                return Some(dir);
            }
            if queue.reading == 0 {
                return None;
            }
            queue = self.wake.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn read(&self, dir: &Dir, row: &Row, buffer: &mut [u64], children: &mut Vec<Dir>) {
        let missed = || row.partial.store(true, Ordering::Relaxed);
        let Ok(name) = CString::new(dir.path.as_os_str().as_bytes()) else { return missed() };
        let raw = unsafe { openat(AT_FDCWD, name.as_ptr(), O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC) };
        if raw < 0 {
            // Gone since its parent was read: there is nothing left to count, so the total is still whole.
            if std::io::Error::last_os_error().raw_os_error() != Some(ENOENT) {
                missed();
            }
            return;
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        // The path was resolved again, so only the directory its parent named is read, never one swapped in.
        if stat_at(raw, c"", AT_EMPTY_PATH).ok().map(|stat| stat.identity()) != Some(dir.identity) {
            return missed();
        }
        let mut bytes = 0;
        loop {
            if (self.stop)() {
                missed();
                break;
            }
            let read = unsafe { getdents64(fd.as_raw_fd(), buffer.as_mut_ptr().cast(), std::mem::size_of_val(buffer)) };
            if read < 0 {
                missed();
                break;
            }
            if read == 0 {
                break;
            }
            // SAFETY: the kernel wrote `read` bytes of whole records into the buffer.
            let records = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), read as usize) };
            bytes += entries(records, |name, kind| self.count(&fd, dir, row, name, kind, children));
        }
        row.bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    // One entry's own size; a folder on the same device is queued as well.
    fn count(&self, fd: &OwnedFd, dir: &Dir, row: &Row, name: &CStr, kind: u8, children: &mut Vec<Dir>) -> u64 {
        let stat = match stat_at(fd.as_raw_fd(), name, 0) {
            Ok(stat) => stat,
            Err(error) => {
                if error.raw_os_error() != Some(ENOENT) {
                    row.partial.store(true, Ordering::Relaxed);
                }
                return 0;
            }
        };
        if kind != DT_UNKNOWN && (kind == DT_DIR) != stat.is_dir() {
            row.partial.store(true, Ordering::Relaxed);
        } else if stat.is_dir() && stat.dev == row.dev {
            children.push(Dir { row: dir.row, path: dir.path.join(OsStr::from_bytes(name.to_bytes())), identity: stat.identity() });
        }
        stat.size
    }
}

// Sample record: d_ino u64, d_off u64, d_reclen u16, d_type u8, then the NUL-ended name.
fn entries(mut records: &[u8], mut each: impl FnMut(&CStr, u8) -> u64) -> u64 {
    const NAME: usize = 19;
    let mut bytes = 0;
    while records.len() > NAME {
        let length = usize::from(u16::from_ne_bytes([records[16], records[17]]));
        if length <= NAME || length > records.len() {
            break;
        }
        if let Ok(name) = CStr::from_bytes_until_nul(&records[NAME..length]) {
            if !matches!(name.to_bytes(), b"." | b"..") {
                bytes += each(name, records[18]);
            }
        }
        records = &records[length..];
    }
    bytes
}

#[cfg(test)]
#[path = "dirsizecrew_tests.rs"]
mod tests;
