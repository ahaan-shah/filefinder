use super::*;
use crate::backend::{dirsize, testdir::TestDir};
use std::os::unix::fs::{symlink, PermissionsExt};

fn sizes(asked: Vec<(usize, PathBuf)>, stop: &(dyn Fn() -> bool + Sync)) -> Vec<(usize, DirSize)> {
    let answers = Mutex::new(Vec::new());
    walk(asked, stop, &Pulse::default(), &|row, size| locked(&answers).push((row, size)));
    let mut answers = answers.into_inner().unwrap();
    answers.sort_by_key(|(row, _)| *row);
    answers
}

fn size(path: &Path) -> DirSize {
    let answers = sizes(vec![(7, path.to_path_buf())], &|| false);
    assert_eq!((answers.len(), answers[0].0), (1, 7), "one folder answers exactly once");
    answers[0].1
}

fn tree(sandbox: &TestDir, name: &str, folders: usize, files: usize) -> PathBuf {
    let root = sandbox.dir(name);
    for folder in 0..folders {
        let inner = root.join(format!("d{folder}/nested"));
        std::fs::create_dir_all(&inner).unwrap();
        for file in 0..files {
            std::fs::write(inner.join(format!("f{file}")), vec![b'x'; folder * 7 + file]).unwrap();
        }
    }
    root
}

#[test]
fn every_folder_answers_once_with_the_serial_walks_own_total() {
    let sandbox = TestDir::new("size-crew");
    let roots: Vec<_> = [("a", 0, 0), ("b", 1, 3), ("c", 40, 9), ("d", 3, 400)]
        .into_iter()
        .map(|(name, folders, files)| tree(&sandbox, name, folders, files))
        .collect();
    let answers = sizes(roots.iter().cloned().enumerate().collect(), &|| false);
    assert_eq!(answers.len(), roots.len());
    for ((_, crew), root) in answers.iter().zip(&roots) {
        let serial = dirsize::walk_while(root, &|| false);
        assert!(!crew.partial && !serial.partial);
        assert_eq!(crew.bytes, serial.bytes, "{}", root.display());
    }
}

#[test]
fn a_symlink_counts_itself_and_is_never_entered() {
    let sandbox = TestDir::new("size-crew-link");
    let root = sandbox.dir("root");
    let elsewhere = sandbox.dir("elsewhere");
    std::fs::write(elsewhere.join("huge"), vec![0; 100_000]).unwrap();
    symlink(&elsewhere, root.join("link")).unwrap();
    let answer = size(&root);
    assert!(!answer.partial);
    assert!(answer.bytes < 100_000);
    assert!(size(&root.join("link")).partial, "a link asked for by name is not a folder to walk");
}

#[test]
fn a_locked_folder_leaves_a_floor_for_its_own_row_only() {
    let sandbox = TestDir::new("size-crew-locked");
    let (open, shut) = (tree(&sandbox, "open", 1, 2), tree(&sandbox, "shut", 1, 2));
    let locked_dir = shut.join("d0/nested");
    std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    let answers = sizes(vec![(0, open), (1, shut)], &|| false);
    std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!answers[0].1.partial);
    assert!(answers[1].1.partial && answers[1].1.bytes > 0);
}

#[test]
fn a_stopped_crew_still_answers_every_folder() {
    let sandbox = TestDir::new("size-crew-stop");
    let asked: Vec<_> = (0..12).map(|at| (at, tree(&sandbox, &format!("t{at}"), 2, 2))).collect();
    let calls = AtomicUsize::new(0);
    let answers = sizes(asked.clone(), &|| calls.fetch_add(1, Ordering::Relaxed) > 20);
    assert_eq!(answers.len(), 12);
    assert!(answers.iter().any(|(_, size)| size.partial));
    assert!(sizes(asked, &|| true).iter().all(|(_, size)| size.partial && size.bytes == 0));
}

#[test]
fn a_missing_folder_answers_a_floor() {
    let sandbox = TestDir::new("size-crew-missing");
    assert!(size(&sandbox.join("gone")).partial);
    assert!(sizes(Vec::new(), &|| false).is_empty());
}

#[test]
fn a_folder_swapped_for_another_is_not_read() {
    let sandbox = TestDir::new("size-crew-swap");
    let root = tree(&sandbox, "root", 1, 1);
    let other = stat_at(AT_FDCWD, c"/", 0).unwrap().identity();
    let answers = Mutex::new(Vec::new());
    let pulse = Pulse::default();
    let crew = Crew {
        rows: vec![Row { row: 0, root: root.clone(), dev: other.dev, bytes: AtomicU64::new(0), open: AtomicUsize::new(1), partial: AtomicBool::new(false) }],
        queue: Mutex::new(Queue { waiting: vec![vec![Dir { row: 0, path: root, identity: other }]], served: vec![0], reading: 0 }),
        wake: Condvar::new(),
        stop: &|| false,
        done: &|_, size| locked(&answers).push(size),
        pulse: &pulse,
    };
    crew.work();
    let answers = answers.into_inner().unwrap();
    assert_eq!((answers.len(), answers[0].bytes, answers[0].partial), (1, 0, true));
    assert!(pulse.held().is_empty() && pulse.quiet_ms().is_some());
}

#[test]
fn a_small_folder_never_waits_for_a_large_sibling() {
    let sandbox = TestDir::new("size-crew-fair");
    let mut queue = Queue::default();
    let identity = stat_at(AT_FDCWD, c"/", 0).unwrap().identity();
    let dir = |row| Dir { row, path: sandbox.path().to_path_buf(), identity };
    queue.add(dir(0));
    queue.add(dir(1));
    assert_eq!(queue.take().unwrap().row, 0);
    queue.waiting[0].extend((0..100).map(|_| dir(0)));
    assert_eq!(queue.take().unwrap().row, 1, "the folder not read yet goes before the large one's hundred children");
    queue.waiting[1].push(dir(1));
    let next: Vec<_> = (0..3).map(|_| queue.take().unwrap().row).collect();
    assert_eq!(next, [0, 1, 0]);
}
