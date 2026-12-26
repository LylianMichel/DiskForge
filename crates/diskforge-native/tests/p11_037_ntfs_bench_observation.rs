//! Opt-in native metadata catalogue benchmark on an explicitly isolated,
//! newly created temporary fixture root. Windows is the NTFS target; the Linux
//! entry point checks the portable fixture and contract only.
#![cfg(any(windows, target_os = "linux"))]

use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, File, OpenOptions};
use diskforge_domain::{
    fileforge::{EntryRef, FileCatalog, FileError, ListRequest},
    EntryKind,
};
use diskforge_native::fileforge::NativeCatalog;
use std::{
    env,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const PAGE: usize = 200;
const REPETITIONS: usize = 5;
const ROOT_PREFIX: &str = "diskforge-ntfs-bench-";

/// This test never chooses a user folder. Its caller creates a new, empty,
/// dedicated temporary directory, and opts in by supplying the same path.
/// Do not canonicalize an arbitrary input: that could follow parent links.
fn explicit_empty_root() -> (PathBuf, Dir) {
    let path = PathBuf::from(
        env::var_os("DISKFORGE_NTFS_BENCH_ROOT")
            .expect("opt-in requires dedicated DISKFORGE_NTFS_BENCH_ROOT"),
    );
    assert!(path.is_absolute(), "absolute fixture root required");
    let nonce = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(ROOT_PREFIX))
        .expect("fixture-specific root name required");
    assert!(
        nonce.len() == 32 && nonce.bytes().all(|b| b.is_ascii_hexdigit()),
        "32 hex fixture nonce required"
    );
    assert!(
        env::temp_dir() == path,
        "process temporary directory must be the dedicated fixture"
    );
    #[cfg(windows)]
    for key in ["TEMP", "TMP"] {
        assert!(
            env::var_os(key).is_some_and(|value| PathBuf::from(value) == path),
            "TEMP and TMP must designate the dedicated fixture"
        );
    }
    #[cfg(target_os = "linux")]
    assert!(
        env::var_os("TMPDIR").is_some_and(|value| PathBuf::from(value) == path),
        "TMPDIR must designate the dedicated fixture"
    );

    // NativeCatalog preflight verifies a local accepted directory; on Windows
    // it requires NTFS and rejects network drives, SUBST aliases and reparse
    // points. This is metadata-only; never enumerate an arbitrary root.
    drop(NativeCatalog::from_selected_root(&path).expect("local fixture root not accepted"));
    let root = diskforge_scanner::open_selected_root(&path).expect("no-follow fixture root");
    assert!(
        root.entries().unwrap().next().is_none(),
        "dedicated fixture root must start empty"
    );
    (path, root)
}

/// Store the held child capability and names of only successfully created
/// files. Cleanup never recurses, follows a link or removes the caller's root.
/// On error an unexpected residual is left for inspection, not swept away.
struct Fixture {
    path: PathBuf,
    dir: Option<Dir>,
    parent: Option<Dir>,
    name: String,
    files: Vec<String>,
}
impl Fixture {
    fn new(parent: &Dir, parent_path: &Path, name: &str) -> Self {
        assert!(!name.is_empty() && !name.contains(['/', '\\']));
        let held_parent = parent.try_clone().expect("held fixture parent");
        parent
            .create_dir(name)
            .expect("exclusive fixture directory");
        let dir = parent.open_dir_nofollow(name).expect("held fixture child");
        assert!(dir.entries().unwrap().next().is_none());
        Self {
            path: parent_path.join(name),
            dir: Some(dir),
            parent: Some(held_parent),
            name: name.to_owned(),
            files: Vec::new(),
        }
    }

    fn dir(&self) -> &Dir {
        self.dir.as_ref().unwrap()
    }

    fn create_file(&mut self, name: &str, bytes: &[u8]) -> File {
        assert!(!name.is_empty() && !name.contains(['/', '\\']));
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        let mut file = self.dir().open_with(name, &options).unwrap();
        // Track the name once exclusive creation has succeeded, even if a
        // later write fails. The file is synthetic and capability-confined.
        self.files.push(name.to_owned());
        file.write_all(bytes).unwrap();
        file
    }

    fn remove_created_file(&mut self, name: &str) -> io::Result<()> {
        let index = self
            .files
            .iter()
            .position(|created| created == name)
            .expect("only a name created by this fixture may be removed");
        let metadata = self.dir().symlink_metadata(name)?;
        if !metadata.is_file() || metadata.is_symlink() {
            return Err(io::Error::other(
                "unexpected fixture entry; cleanup refused",
            ));
        }
        self.dir().remove_file(name)?;
        self.files.swap_remove(index);
        Ok(())
    }

    fn cleanup(&mut self) -> io::Result<()> {
        while let Some(name) = self.files.last().cloned() {
            self.remove_created_file(&name)?;
        }
        if self.dir().entries()?.next().is_some() {
            return Err(io::Error::other(
                "unexpected fixture residual; cleanup refused",
            ));
        }
        // Relative removal through the held parent, not the current
        // pathname of the child handle. Never recursively remove anything.
        // On Windows close the child before removal; this isolated fixture
        // does not claim resistance to adversarial concurrent renames.
        drop(self.dir.take().unwrap());
        self.parent.take().unwrap().remove_dir(&self.name)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if self.dir.is_some() {
            // Best effort on unwinding; never delete an unexpected entry.
            let _ = self.cleanup();
        }
    }
}

fn populate(f: &mut Fixture, n: usize) {
    for i in 0..n {
        f.create_file(&format!("fixture-{i:05}.txt"), b"x");
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
fn stats(vals: &[f64]) -> (f64, f64) {
    let mut sorted = vals.to_vec();
    sorted.sort_by(f64::total_cmp);
    (
        sorted[sorted.len() / 2],
        sorted[((sorted.len() as f64) * 0.95).ceil() as usize - 1],
    )
}

fn all_pages(catalog: &NativeCatalog, n: usize) -> f64 {
    let t = Instant::now();
    let mut first_ms = 0.0;
    let mut count = 0;
    while count < n {
        let req = ListRequest::new(catalog.root_id().clone(), None, count, PAGE).unwrap();
        let page = catalog.list(&req).expect("no partial/missing native page");
        if count == 0 {
            first_ms = ms(t);
        }
        assert_eq!(page.total, n);
        assert_eq!(page.offset, count);
        assert_eq!(page.items.len(), PAGE.min(n - count));
        for item in page.items {
            assert_eq!(item.kind(), EntryKind::File);
            assert_eq!(
                Path::new(item.display_path()).file_name().unwrap(),
                format!("fixture-{count:05}.txt").as_str()
            );
            assert_eq!(item.size_bytes(), Some(1));
            count += 1;
        }
    }
    assert_eq!(count, n);
    first_ms
}

fn measure_catalogues(root_path: &Path, root: &Dir) {
    for n in [10usize, 200, 4096] {
        let mut f = Fixture::new(root, root_path, &format!("files-{n}"));
        populate(&mut f, n);
        let mut first = Vec::new();
        let mut total = Vec::new();
        let mut warm = Vec::new();
        let mut open = Vec::new();
        for _ in 0..REPETITIONS {
            let t = Instant::now();
            let catalog = NativeCatalog::from_selected_root(&f.path).unwrap();
            open.push(ms(t));
            let t = Instant::now();
            first.push(all_pages(&catalog, n));
            total.push(ms(t));
            let req = ListRequest::new(catalog.root_id().clone(), None, 0, PAGE).unwrap();
            let t = Instant::now();
            assert_eq!(catalog.list(&req).unwrap().total, n);
            warm.push(ms(t));
        }
        println!(
            "N={n}, repetitions={REPETITIONS}, page_size={PAGE} root_open_ms_p50_p95={:?} first_list_ms_p50_p95={:?} whole_with_checks_ms_p50_p95={:?} same_catalog_relist_ms_p50_p95={:?}",
            stats(&open), stats(&first), stats(&total), stats(&warm)
        );
        f.cleanup().expect("owned fixture cleanup");
    }

    let mut f = Fixture::new(root, root_path, "over-limit");
    populate(&mut f, 4097);
    let catalog = NativeCatalog::from_selected_root(&f.path).unwrap();
    let req = ListRequest::new(catalog.root_id().clone(), None, 0, PAGE).unwrap();
    let t = Instant::now();
    assert!(matches!(catalog.list(&req), Err(FileError::Unavailable)));
    let refused_ms = ms(t);
    assert!(matches!(catalog.list(&req), Err(FileError::Unavailable)));
    let next = ListRequest::new(catalog.root_id().clone(), None, PAGE, PAGE).unwrap();
    assert!(matches!(catalog.list(&next), Err(FileError::Unavailable)));
    // A real removal of only our own last synthetic file brings the folder
    // below the ceiling. The same catalogue must now enumerate ALL 4096
    // entries, rather than retaining a partial snapshot from a failed list.
    f.remove_created_file("fixture-04096.txt").unwrap();
    all_pages(&catalog, 4096);
    drop(catalog);
    f.cleanup().expect("owned limit fixture cleanup");
    println!("N=4097 refused Unavailable three requests; same catalogue complete at 4096; first_refusal_ms={refused_ms:.3}");
}

fn unicode_long_path(root_path: &Path, root: &Dir) {
    let mut f = Fixture::new(root, root_path, "unicode-long");
    let names = [
        format!("niveau-1-{}", "é".repeat(90)),
        format!("niveau-2-{}", "文".repeat(80)),
        format!("niveau-3-{}", "é".repeat(90)),
    ];
    let mut a = Fixture::new(f.dir(), &f.path, &names[0]);
    let mut b = Fixture::new(a.dir(), &a.path, &names[1]);
    let mut c = Fixture::new(b.dir(), &b.path, &names[2]);
    let content = b"synthetic-long-path";
    let name = "preuve-é文.txt";
    let mut file = c.create_file(name, content);

    let catalog = NativeCatalog::from_selected_root(&f.path).unwrap();
    let mut parent: Option<EntryRef> = None;
    for name in &names {
        let req = ListRequest::new(catalog.root_id().clone(), parent, 0, PAGE).unwrap();
        let page = catalog.list(&req).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items.len(), 1);
        let item = &page.items[0];
        assert_eq!(item.kind(), EntryKind::Directory);
        assert_eq!(
            Path::new(item.display_path()).file_name().unwrap(),
            name.as_str()
        );
        assert_eq!(catalog.metadata(item.entry_ref()).unwrap(), *item);
        parent = Some(item.entry_ref().clone());
    }
    let req = ListRequest::new(catalog.root_id().clone(), parent, 0, PAGE).unwrap();
    let page = catalog.list(&req).unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items.len(), 1);
    let item = &page.items[0];
    assert_eq!(item.kind(), EntryKind::File);
    assert_eq!(Path::new(item.display_path()).file_name().unwrap(), name);
    let units = item.display_path().encode_utf16().count();
    assert!(units > 260, "fixture did not exercise a long path");
    assert_eq!(item.size_bytes(), Some(content.len() as u64));
    assert_eq!(catalog.metadata(item.entry_ref()).unwrap(), *item);
    // Re-read the original held synthetic handle, not a path from display.
    let mut observed = Vec::new();
    file.seek(SeekFrom::Start(0)).unwrap();
    file.read_to_end(&mut observed).unwrap();
    assert_eq!(observed, content);
    drop(file);
    drop(catalog);
    c.cleanup().unwrap();
    b.cleanup().unwrap();
    a.cleanup().unwrap();
    f.cleanup().unwrap();
    println!("Unicode nested metadata, >260 UTF-16 units, synthetic bytes unchanged; utf16_units={units}");
}

fn recipe() {
    let (path, root) = explicit_empty_root();
    measure_catalogues(&path, &root);
    unicode_long_path(&path, &root);
    assert!(root.entries().unwrap().next().is_none());
    println!("FIXTURE_EMPTY_AFTER_TEST");
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in local NTFS benchmark: only a newly created dedicated temporary fixture, never a user directory"]
fn windows_ntfs_filecatalog_benchmark() {
    println!("PROFILE=WINDOWS_NTFS_LOCAL, cache_not_flushed=true, threshold=none");
    recipe();
    println!("P11_037_WINDOWS_NTFS_BENCH_PASS");
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "opt-in portable Linux check of the fixture and catalogue contract; not Windows NTFS evidence"]
fn portable_linux_filecatalog_recipe() {
    println!("PROFILE=LINUX_PORTABLE_ONLY, cache_not_flushed=true, threshold=none");
    recipe();
    println!("P11_037_LINUX_PORTABLE_CHECK_PASS");
}
