use diskforge_scanner::{
    scan_selected_directory, verify_duplicates, CancellationToken, HashIssueKind, HashLimits,
    ScanLimits,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-duplicates-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root.canonicalize().unwrap())
    }
    fn scan(&self) -> diskforge_scanner::ScanReport {
        scan_selected_directory(
            &self.0,
            ScanLimits::default(),
            &CancellationToken::default(),
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
#[test]
fn same_size_different_contents_are_not_duplicates() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.0.join("sub")).unwrap();
    fs::write(fixture.0.join("a"), b"abc").unwrap();
    fs::write(fixture.0.join("sub/b"), b"abc").unwrap();
    fs::write(fixture.0.join("c"), b"xyz").unwrap();
    fs::write(fixture.0.join("alone"), b"alone").unwrap();
    let report = verify_duplicates(
        &fixture.scan(),
        HashLimits::default(),
        &CancellationToken::default(),
    );
    assert!(report.complete, "{:?}", report.issues);
    assert_eq!(report.candidate_count, 3);
    assert_eq!(report.hashed_count, 3);
    assert_eq!(report.groups.len(), 1);
    assert_eq!(
        report.groups[0].sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(report.groups[0].paths.len(), 2);
    assert!(report.groups[0].paths.iter().all(|p| !p.ends_with('c')));
    assert_eq!(fs::read(fixture.0.join("c")).unwrap(), b"xyz");
}
#[test]
fn checks_content_beyond_one_buffer_and_empty_files() {
    let fixture = Fixture::new();
    let mut bytes = vec![1u8; 200_000];
    fs::write(fixture.0.join("a"), &bytes).unwrap();
    fs::write(fixture.0.join("b"), &bytes).unwrap();
    *bytes.last_mut().unwrap() = 2;
    fs::write(fixture.0.join("c"), &bytes).unwrap();
    fs::write(fixture.0.join("zero1"), []).unwrap();
    fs::write(fixture.0.join("zero2"), []).unwrap();
    let result = verify_duplicates(
        &fixture.scan(),
        HashLimits::default(),
        &CancellationToken::default(),
    );
    assert!(result.complete, "{:?}", result.issues);
    assert_eq!(result.groups.len(), 2);
    assert_eq!(result.groups[0].size, 200_000);
    assert_eq!(result.groups[0].paths.len(), 2);
    assert_eq!(result.groups[1].size, 0);
}
#[test]
fn changed_file_rejected_and_cancellation_or_budget_report_partial() {
    let fixture = Fixture::new();
    fs::write(fixture.0.join("a"), b"abc").unwrap();
    fs::write(fixture.0.join("b"), b"abc").unwrap();
    let scan = fixture.scan();
    let cancel = CancellationToken::default();
    cancel.cancel();
    let stopped = verify_duplicates(&scan, HashLimits::default(), &cancel);
    assert!(!stopped.complete && stopped.hashed_count == 0 && stopped.groups.is_empty());
    assert_eq!(stopped.issues[0].kind, HashIssueKind::Cancelled);
    let limited = verify_duplicates(
        &scan,
        HashLimits {
            max_bytes: 3,
            ..HashLimits::default()
        },
        &CancellationToken::default(),
    );
    assert!(!limited.complete && limited.hashed_count == 1 && limited.groups.is_empty());
    assert_eq!(limited.issues[0].kind, HashIssueKind::Limit);
    fs::write(fixture.0.join("b"), b"changed").unwrap();
    let changed = verify_duplicates(&scan, HashLimits::default(), &CancellationToken::default());
    assert!(!changed.complete && changed.groups.is_empty());
    assert!(changed
        .issues
        .iter()
        .any(|e| e.kind == HashIssueKind::Changed));
    assert_eq!(fs::read(fixture.0.join("b")).unwrap(), b"changed");
}
#[cfg(unix)]
#[test]
fn symlink_substitution_is_refused() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let outside = Fixture::new();
    fs::write(outside.0.join("secret"), b"abc").unwrap();
    fs::write(fixture.0.join("a"), b"abc").unwrap();
    fs::write(fixture.0.join("b"), b"abc").unwrap();
    let scan = fixture.scan();
    fs::remove_file(fixture.0.join("b")).unwrap();
    symlink(outside.0.join("secret"), fixture.0.join("b")).unwrap();
    let result = verify_duplicates(&scan, HashLimits::default(), &CancellationToken::default());
    assert!(!result.complete && result.hashed_count == 1 && result.groups.is_empty());
    assert_eq!(
        result.issues[0].kind,
        HashIssueKind::Filesystem(diskforge_scanner::ScanIssueKind::LinkSkipped)
    );
    assert_eq!(fs::read(outside.0.join("secret")).unwrap(), b"abc");
}
