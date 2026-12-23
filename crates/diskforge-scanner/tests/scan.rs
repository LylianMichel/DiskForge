use diskforge_domain::{total_file_size, ScanStatus};
use diskforge_scanner::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir();
        let root = base.join(format!(
            "diskforge-fixture-{stamp}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        // Résoudre uniquement le chemin du répertoire synthétique créé par ce test.
        Self(root.canonicalize().unwrap())
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn populate(&self) {
        fs::create_dir(self.0.join("documents")).unwrap();
        fs::write(self.0.join("a.txt"), b"abc").unwrap();
        fs::write(self.0.join("documents/b.txt"), b"12345").unwrap();
        fs::write(self.0.join("documents/élève.txt"), b"1234567").unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn scan_async_selected_tree_read_only() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = start_scan(
        fixture.0.clone(),
        ScanLimits::default(),
        CancellationToken::default(),
    )
    .unwrap()
    .join()
    .unwrap();
    assert_eq!(report.status, ScanStatus::Completed);
    assert!(report.complete);
    assert_eq!(report.entries.len(), 4);
    assert_eq!(total_file_size(&report.entries), Ok(15));
    assert!(report.entries.iter().any(|e| e.path.ends_with("élève.txt")));
    assert_eq!(fs::read(fixture.0.join("a.txt")).unwrap(), b"abc");
}

#[test]
fn cancellation_before_worker_start() {
    let fixture = Fixture::new();
    fixture.populate();
    let cancel = CancellationToken::default();
    cancel.cancel();
    let report = start_scan(fixture.0.clone(), ScanLimits::default(), cancel)
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(report.status, ScanStatus::Cancelled);
    assert!(!report.complete);
    assert!(report.entries.is_empty());
}

#[test]
fn limit_returns_partial_report() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits {
            max_entries: 1,
            ..ScanLimits::default()
        },
        &CancellationToken::default(),
    );
    assert!(!report.complete);
    assert!(report.entries.len() <= 1);
    assert!(report
        .issues
        .iter()
        .any(|i| i.kind == ScanIssueKind::EntryLimit));
}

#[test]
fn timeout_zero_returns_before_traversal() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits {
            max_duration: Duration::ZERO,
            ..ScanLimits::default()
        },
        &CancellationToken::default(),
    );
    assert!(!report.complete);
    assert!(report.entries.is_empty());
    assert_eq!(report.issues[0].kind, ScanIssueKind::TimeLimit);
}

#[test]
fn rejects_relative_file_and_system_root() {
    let fixture = Fixture::new();
    fixture.populate();
    #[cfg(windows)]
    let system = Path::new(r"C:\Windows");
    #[cfg(not(windows))]
    let system = Path::new("/etc");
    for path in [Path::new("relative"), &fixture.path().join("a.txt"), system] {
        let report =
            scan_selected_directory(path, ScanLimits::default(), &CancellationToken::default());
        assert_eq!(report.status, ScanStatus::Failed);
        assert!(report.entries.is_empty());
    }
}

#[test]
fn depth_limit_marks_incomplete() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits {
            max_depth: 0,
            ..ScanLimits::default()
        },
        &CancellationToken::default(),
    );
    assert!(!report.complete);
    assert!(report
        .issues
        .iter()
        .any(|i| i.kind == ScanIssueKind::DepthLimit));
}
