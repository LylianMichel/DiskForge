#![cfg(windows)]

// Physical NTFS catalogue-boundary recipe with exclusively owned synthetic files.
use diskforge_native::{
    fileforge_live::{EntryReference, NativeFileForgeState, PageRequest},
    NativeScanState,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
const FIXTURE_ATTEMPTS: usize = 32;
static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

// Acquire ownership only through a successful exclusive create. A collision
// is never opened, reused or removed, and any other error is returned.
fn allocate_fixture(
    base: &Path,
    prefix: &str,
    mut next_suffix: impl FnMut() -> u64,
) -> io::Result<PathBuf> {
    for _ in 0..FIXTURE_ATTEMPTS {
        let path = base.join(format!("{prefix}-{}", next_suffix()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "exclusive fixture allocation attempts exhausted",
    ))
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let prefix = format!(
            "df-qa-125-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        Self(
            allocate_fixture(&std::env::temp_dir(), &prefix, || {
                FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            })
            .expect("exclusive fixture allocation"),
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn page(root: &str, parent: Option<EntryReference>, offset: usize) -> PageRequest {
    PageRequest {
        root_id: root.into(),
        parent,
        offset,
        limit: 200,
    }
}
#[test]
fn fixture_allocation_collision_preserves_occupied_directory() {
    // All deliberate collisions are children of an exclusively owned fixture.
    let f = Fixture::new();
    let occupied = f.0.join("allocation-0");
    fs::create_dir(&occupied).unwrap();
    let sentinel = occupied.join("sentinel.txt");
    fs::write(&sentinel, b"collision witness").unwrap();

    let mut suffix = 0;
    let selected = allocate_fixture(&f.0, "allocation", || {
        let current = suffix;
        suffix += 1;
        current
    })
    .unwrap();
    assert_eq!(suffix, 2);
    assert_eq!(selected, f.0.join("allocation-1"));
    assert_eq!(fs::read_dir(&selected).unwrap().count(), 0);
    assert_eq!(fs::read(&sentinel).unwrap(), b"collision witness");
    assert_eq!(fs::read_dir(&occupied).unwrap().count(), 1);

    let mut attempts = 0;
    let error = allocate_fixture(&f.0, "allocation", || {
        attempts += 1;
        0
    })
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(attempts, FIXTURE_ATTEMPTS);
    assert_eq!(fs::read(&sentinel).unwrap(), b"collision witness");
    assert_eq!(fs::read_dir(&occupied).unwrap().count(), 1);
}
#[test]
fn actual_ntfs_long_unicode_nested_path_selected_root() {
    let f = Fixture::new();
    let names = [
        format!("alpha-{}-\u{00e9}preuve", "a".repeat(84)),
        format!("beta-{}-\u{00e9}preuve", "b".repeat(84)),
        format!("gamma-{}-\u{00e9}preuve", "c".repeat(84)),
    ];
    let mut nested = f.0.clone();
    for name in &names {
        nested.push(name);
        fs::create_dir(&nested).unwrap();
    }
    let file = nested.join("t\u{00e9}moin.txt");
    fs::write(&file, b"local QA only").unwrap();
    assert!(file.to_string_lossy().len() > 260);
    let state = NativeFileForgeState::default();
    let live = state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &NativeScanState::default())
        .unwrap();
    let root = live.root_id;
    let mut parent = None;
    for name in &names {
        let result = state.list(page(&root, parent, 0)).unwrap();
        assert_eq!(result.total, 1);
        let item = &result.items[0];
        assert!(item.display_path.ends_with(name));
        parent = Some(item.entry_ref.clone());
    }
    let result = state.list(page(&root, parent.clone(), 0)).unwrap();
    assert_eq!(result.total, 1);
    assert!(result.items[0].display_path.ends_with("t\u{00e9}moin.txt"));
    assert_eq!(result.items[0].size_bytes, Some(13));
    assert_eq!(fs::read(&file).unwrap(), b"local QA only");
    state.close(root).unwrap();
}
#[test]
fn actual_ntfs_catalogue_observation_cap_is_atomic_and_4096_pages() {
    let f = Fixture::new();
    for i in 0..4097 {
        let p = f.0.join(format!("item-{i:04}.txt"));
        fs::File::create_new(p).unwrap();
    }
    let state = NativeFileForgeState::default();
    let scans = NativeScanState::default();
    assert!(
        state
            .begin_selection()
            .unwrap()
            .finish(&f.0, None, &scans)
            .is_err(),
        "4097 entries must refuse at the initial selection snapshot, never truncate"
    );
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 4097);
    fs::remove_file(f.0.join("item-4096.txt")).unwrap();
    let live = state
        .begin_selection()
        .unwrap()
        .finish(&f.0, None, &scans)
        .unwrap();
    let root = live.root_id;
    let first = state.list(page(&root, None, 0)).unwrap();
    assert_eq!(first.total, 4096);
    assert_eq!(first.items.len(), 200);
    let last = state.list(page(&root, None, 4000)).unwrap();
    assert_eq!(last.total, 4096);
    assert_eq!(last.items.len(), 96);
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 4096);
    assert_eq!(fs::metadata(f.0.join("item-0000.txt")).unwrap().len(), 0);
    state.close(root).unwrap();
}
