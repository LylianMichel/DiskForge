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

// Only a unique, synthetic directory created by this test is passed to the OS.
// Do not modify the ACL of the volume, parent directory, or existing user data.
#[cfg(windows)]
#[test]
fn windows_list_permission_denied_preserves_readable_siblings() {
    use std::{io::ErrorKind, process::Command};

    fn powershell(path: &Path, script: &str, sddl: Option<&str>) -> std::process::Output {
        let path = path.to_string_lossy();
        let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("DF_QA_BLOCKED", path);
        if let Some(sddl) = sddl {
            command.env("DF_QA_SDDL", sddl);
        }
        command.output().expect("PowerShell available on Windows")
    }

    const READ_ACL: &str = "$ErrorActionPreference='Stop'; (Get-Acl -LiteralPath $env:DF_QA_BLOCKED).GetSecurityDescriptorSddlForm([Security.AccessControl.AccessControlSections]::Access)";
    const DENY_LIST: &str = "$ErrorActionPreference='Stop'; $p=$env:DF_QA_BLOCKED; $acl=Get-Acl -LiteralPath $p; $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User; $rule=[Security.AccessControl.FileSystemAccessRule]::new($sid,[Security.AccessControl.FileSystemRights]::ListDirectory,[Security.AccessControl.InheritanceFlags]::None,[Security.AccessControl.PropagationFlags]::None,[Security.AccessControl.AccessControlType]::Deny); $acl.AddAccessRule($rule); Set-Acl -LiteralPath $p -AclObject $acl";
    const RESTORE_ACL: &str = "$ErrorActionPreference='Stop'; $p=$env:DF_QA_BLOCKED; $acl=Get-Acl -LiteralPath $p; $acl.SetSecurityDescriptorSddlForm($env:DF_QA_SDDL,[Security.AccessControl.AccessControlSections]::Access); Set-Acl -LiteralPath $p -AclObject $acl";

    struct Restore<'a> {
        path: &'a Path,
        sddl: &'a str,
        armed: bool,
    }
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            if self.armed {
                let _ = powershell(self.path, RESTORE_ACL, Some(self.sddl));
            }
        }
    }

    let fixture = Fixture::new();
    let visible = fixture.path().join("visible.txt");
    let blocked = fixture.path().join("blocked");
    fs::create_dir(&blocked).unwrap();
    let hidden = blocked.join("unreadable.txt");
    fs::write(&visible, b"visible").unwrap();
    fs::write(&hidden, b"blocked").unwrap();

    let original = powershell(&blocked, READ_ACL, None);
    assert!(original.status.success(), "read the fixture ACL");
    let sddl = String::from_utf8(original.stdout).unwrap();
    let sddl = sddl.trim();
    assert!(!sddl.is_empty());

    // Restore even on assertion failure. Check the actual OS error before
    // accepting the scanner result; never count a privileged bypass as PASS.
    let mut restore = Restore {
        path: &blocked,
        sddl,
        armed: true,
    };
    let deny = powershell(&blocked, DENY_LIST, None);
    assert!(deny.status.success(), "apply fixture-only list denial");
    let listing = fs::read_dir(&blocked);
    assert_eq!(
        listing.err().map(|error| error.kind()),
        Some(ErrorKind::PermissionDenied)
    );
    let report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    let restored = powershell(&blocked, RESTORE_ACL, Some(sddl));
    assert!(restored.status.success(), "restore original ACL");
    let current = powershell(&blocked, READ_ACL, None);
    assert!(current.status.success(), "read restored ACL");
    assert_eq!(String::from_utf8(current.stdout).unwrap().trim(), sddl);
    restore.armed = false;
    drop(restore);

    assert_eq!(report.status, ScanStatus::Completed);
    assert!(!report.complete);
    assert!(report
        .issues
        .iter()
        .any(|issue| issue.path == blocked && issue.kind == ScanIssueKind::PermissionDenied));
    assert!(report
        .entries
        .iter()
        .any(|entry| Path::new(&entry.path) == visible));
    assert!(!report
        .entries
        .iter()
        .any(|entry| Path::new(&entry.path) == hidden));
    assert_eq!(report.sizes().total_logical_bytes, None);
    assert_eq!(fs::read(&visible).unwrap(), b"visible");
    assert_eq!(fs::read(&hidden).unwrap(), b"blocked");
    let restored_report = scan_selected_directory(
        fixture.path(),
        ScanLimits::default(),
        &CancellationToken::default(),
    );
    assert!(restored_report.complete);
    assert_eq!(total_file_size(&restored_report.entries), Ok(14));
    println!("WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS");
}
