use diskforge_domain::{total_file_size, ScanStatus};
use diskforge_scanner::{scan_selected_directory, CancellationToken, ScanIssueKind, ScanLimits};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Only a freshly-created directory owned by this test; no user path accepted.
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "diskforge-platform-qa-{stamp}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("create isolated QA fixture");
        Self(root.canonicalize().expect("resolve only own fixture"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only the newly-created fixture; none of these tests create links.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn long_utf8_path_over_260_units_is_scanned_without_modification() {
    let fixture = Fixture::new();
    let top = fixture.path().join("ordinary.txt");
    fs::write(&top, b"alpha").unwrap();
    // Individual components stay well below the per-component filesystem limit.
    let mut nested = fixture.path().to_path_buf();
    for depth in 0..6 {
        nested.push(format!("level-{depth:02}-{}", "x".repeat(60)));
        fs::create_dir(&nested).expect("create long synthetic path");
    }
    let long = nested.join("fichier-élève.bin");
    fs::write(&long, [0u8, 1, 2, 3, 4, 5, 6]).expect("write fixture only");
    assert!(long.to_string_lossy().encode_utf16().count() > 260);

    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert_eq!(report.status, ScanStatus::Completed);
    assert!(report.complete, "unexpected issues: {:?}", report.issues);
    assert_eq!(report.entries.len(), 8);
    assert_eq!(total_file_size(&report.entries), Ok(12));
    assert!(report
        .entries
        .iter()
        .any(|entry| Path::new(&entry.path) == long));
    assert_eq!(fs::read(top).unwrap(), b"alpha");
    assert_eq!(fs::read(long).unwrap(), [0u8, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn missing_selected_folder_fails_without_fabricated_total() {
    let fixture = Fixture::new();
    let existing = fixture.path().join("sibling.txt");
    fs::write(&existing, b"untouched").unwrap();
    let missing = fixture.path().join("not-present");
    let report = scan_selected_directory(
        &missing,
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert_eq!(report.status, ScanStatus::Failed);
    assert!(!report.complete);
    assert!(report.entries.is_empty());
    assert!(report
        .issues
        .iter()
        .any(|issue| issue.kind == ScanIssueKind::Disappeared));
    assert_eq!(report.sizes().total_logical_bytes, None);
    assert_eq!(fs::read(existing).unwrap(), b"untouched");
}

// The existing scan.rs permission_denied_preserves_readable_siblings test exercises
// a real mode-000 directory on Unix; Windows ACL and physical media remain manual
// in docs/validation-supports-v0.9.md. A simulated refusal is not a hardware result.
