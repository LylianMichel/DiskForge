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

#[cfg(unix)]
#[test]
fn symlink_cycles_and_outside_targets_not_followed() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let outside = Fixture::new();
    fixture.populate();
    fs::write(outside.path().join("outside.txt"), b"ne pas suivre").unwrap();
    symlink(fixture.path(), fixture.path().join("cycle")).unwrap();
    symlink(outside.path(), fixture.path().join("outside")).unwrap();
    symlink(
        fixture.path().join("a.txt"),
        fixture.path().join("file-link"),
    )
    .unwrap();
    symlink(
        fixture.path().join("missing"),
        fixture.path().join("dangling"),
    )
    .unwrap();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert_eq!(report.status, ScanStatus::Completed);
    assert!(!report.complete);
    assert_eq!(total_file_size(&report.entries), Ok(15));
    assert_eq!(
        report
            .issues
            .iter()
            .filter(|i| i.kind == ScanIssueKind::LinkSkipped)
            .count(),
        4
    );
    for root in [
        fixture.path().join("cycle"),
        fixture.path().join("cycle/documents"),
    ] {
        let report =
            scan_selected_directory(&root, ScanLimits::default(), &CancellationToken::default());
        assert_eq!(report.status, ScanStatus::Failed);
        assert!(report.entries.is_empty());
        assert_eq!(report.issues[0].kind, ScanIssueKind::LinkSkipped);
    }
}

#[cfg(unix)]
#[test]
fn permission_denied_preserves_readable_siblings() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    fixture.populate();
    let blocked = fixture.path().join("blocked");
    fs::create_dir(&blocked).unwrap();
    fs::write(blocked.join("unreadable.txt"), b"blocked").unwrap();
    let previous = fs::metadata(&blocked).unwrap().permissions();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0)).unwrap();
    let inaccessible = fs::read_dir(&blocked).is_err();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    fs::set_permissions(&blocked, previous).unwrap();
    // Certains environnements de test s'exécutent avec des droits permettant
    // de lire malgré le mode 000. Ne pas simuler un refus d'accès réel.
    if !inaccessible {
        eprintln!("Refus système non reproductible avec les droits de cet environnement.");
        return;
    }
    assert_eq!(report.status, ScanStatus::Completed);
    assert!(!report.complete);
    assert!(report
        .issues
        .iter()
        .any(|i| i.path == blocked && i.kind == ScanIssueKind::PermissionDenied));
    assert_eq!(total_file_size(&report.entries), Ok(15));
    assert!(!report
        .entries
        .iter()
        .any(|e| e.path.ends_with("unreadable.txt")));
}

#[cfg(windows)]
#[test]
fn junction_cycle_not_followed() {
    use std::process::Command;
    let fixture = Fixture::new();
    fixture.populate();
    let link = fixture.path().join("cycle");
    // Junction de test uniquement, dans le dossier synthétique. Le chemin de
    // données passe par des variables, pas par du code PowerShell interpolé.
    let native_link = link.to_string_lossy();
    let native_target = fixture.path().to_string_lossy();
    let native_link = native_link.strip_prefix(r"\\?\").unwrap_or(&native_link);
    let native_target = native_target
        .strip_prefix(r"\\?\")
        .unwrap_or(&native_target);
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:DF_LINK -Target $env:DF_TARGET | Out-Null"])
        .env("DF_LINK", native_link)
        .env("DF_TARGET", native_target)
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    let root_report =
        scan_selected_directory(&link, ScanLimits::default(), &CancellationToken::default());
    // Ne jamais supprimer récursivement la cible d'une jonction.
    fs::remove_dir(&link).unwrap();
    assert_eq!(report.status, ScanStatus::Completed);
    assert!(!report.complete);
    assert_eq!(total_file_size(&report.entries), Ok(15));
    assert!(report
        .issues
        .iter()
        .any(|issue| issue.path == link && issue.kind == ScanIssueKind::LinkSkipped));
    assert_eq!(root_report.status, ScanStatus::Failed);
    assert!(root_report.entries.is_empty());
}

#[test]
fn logical_summary_and_partial_total() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    let sizes = report.sizes();
    assert_eq!(sizes.observed_logical_bytes, Some(15));
    assert_eq!(sizes.total_logical_bytes, Some(15));
    assert_eq!(report.allocations.len(), 3);
    for allocation in &report.allocations {
        assert_eq!(
            report.entries[allocation.entry_index].kind,
            diskforge_domain::EntryKind::File
        );
    }
    let partial = scan_selected_directory(
        fixture.path(),
        ScanLimits {
            max_entries: 1,
            ..ScanLimits::default()
        },
        &CancellationToken::default(),
    );
    assert!(!partial.complete);
    assert_eq!(partial.sizes().total_logical_bytes, None);
    assert_eq!(partial.sizes().total_allocated_bytes, None);
}

#[cfg(unix)]
#[test]
fn sparse_file_reports_allocated_blocks_not_logical_length() {
    use std::os::unix::fs::MetadataExt;
    let fixture = Fixture::new();
    let path = fixture.path().join("sparse.bin");
    let file = fs::File::create(&path).unwrap();
    file.set_len(8 * 1024 * 1024).unwrap(); // Fichier de test creux ; pas de remplissage.
    drop(file);
    let meta = fs::metadata(&path).unwrap();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert!(report.complete);
    assert_eq!(report.sizes().total_logical_bytes, Some(meta.len()));
    let allocated = meta.blocks() * 512;
    assert_eq!(report.sizes().total_allocated_bytes, Some(allocated));
    assert_eq!(report.allocations[0].allocated_bytes, Some(allocated));
    eprintln!(
        "Fichier creux synthétique : {} octets logiques, {} octets alloués.",
        meta.len(),
        allocated
    );
}

#[cfg(unix)]
#[test]
fn hard_links_count_as_two_paths_but_only_one_allocation() {
    use std::os::unix::fs::MetadataExt;
    let fixture = Fixture::new();
    let path = fixture.path().join("original.txt");
    fs::write(&path, b"abc").unwrap();
    fs::hard_link(&path, fixture.path().join("alias.txt")).unwrap();
    let meta = fs::metadata(&path).unwrap();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert!(report.complete);
    assert_eq!(report.sizes().total_logical_bytes, Some(6));
    assert_eq!(
        report.sizes().total_allocated_bytes,
        Some(meta.blocks() * 512)
    );
    assert_eq!(report.sizes().observed_hard_link_paths, Some(2));
    assert!(report.allocations.iter().all(|a| a.link_count == Some(2)));
}

#[cfg(windows)]
#[test]
fn windows_allocation_is_unknown_not_invented() {
    let fixture = Fixture::new();
    fixture.populate();
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert!(report.complete);
    assert_eq!(report.sizes().total_logical_bytes, Some(15));
    assert_eq!(report.sizes().total_allocated_bytes, None);
    assert_eq!(report.sizes().observed_hard_link_paths, None);
    assert!(report
        .allocations
        .iter()
        .all(|a| a.allocated_bytes.is_none() && a.link_count.is_none()));
}
