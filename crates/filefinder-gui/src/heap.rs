// mallopt(3) M_ARENA_MAX, the value at /usr/include/malloc.h line 141 on this box.
const M_ARENA_MAX: i32 = -8;
// GPUI runs one background worker per core; uncapped, glibc gives each its own arena (up to 8 per core),
// and each arena keeps its high-water mark after a preview or thumbnail decode frees its buffers.
// Seen: 17 arenas holding ~420 MB on a 20-core box. Two keeps contention low and the hoard small.
const ARENAS: i32 = 2;
// How often freed pages inside the arenas go back to the OS; malloc_trim(3) walks every arena.
const TRIM_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

// std already links the system libc, so its two symbols are declared here rather than taking a crate.
extern "C" {
    fn mallopt(param: i32, value: i32) -> i32;
    fn malloc_trim(pad: usize) -> i32;
}

// Must run before any thread allocates: an arena glibc has already handed out is never taken back.
pub fn cap_arenas() {
    // corner: glibc answers 1 whatever the parameter, so there is no failure to report.
    let _ = unsafe { mallopt(M_ARENA_MAX, ARENAS) };
}

// A sleeping thread that returns freed arena pages, so a burst of decoding does not stay resident.
pub fn trim_in_background() {
    let _ = std::thread::Builder::new()
        .name("filefinder-trim".into())
        .stack_size(64 * 1024)
        .spawn(|| loop {
            std::thread::sleep(TRIM_EVERY);
            let _ = unsafe { malloc_trim(0) };
        });
}
