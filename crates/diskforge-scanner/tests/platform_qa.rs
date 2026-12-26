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

    // Keep ACL snapshots outside the scanned subtree. Relative arguments are
    // fixed test literals, not user-controlled paths. Never alter the parent ACL.
    fn icacls(scan: &Path, args: &[&str]) -> std::process::Output {
        Command::new("icacls.exe")
            .current_dir(scan)
            .args(args)
            .output()
            .expect("icacls available on Windows")
    }
    fn check_acl_command(output: std::process::Output, phase: &str) {
        assert!(
            output.status.success(),
            "{phase}: icacls exit {:?}",
            output.status.code()
        );
    }
    // Windows PowerShell's .NET Framework ACL APIs permit a DACL-only
    // write with WRITE_DAC (normally held by the fixture owner). In contrast,
    // icacls /restore can demand SeRestorePrivilege (error 1300 for a standard
    // user). Do not request elevation, modify owner/group/SACL, or remove all
    // deny ACEs. The baseline, added deny and restore use this same API.
    // These scripts use only fixed paths relative to the unique test directory.
    // Establish the baseline with the same DACL-only API as restoration.
    // The test directory starts empty. A protected, explicit owner-only
    // grant avoids normalization of inherited ACEs from an arbitrary host.
    const SET_BASELINE: &str = r"
        $ErrorActionPreference = 'Stop'
        $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
        $path = [System.IO.Path]::Combine($env:DISKFORGE_QA_ACL_SCAN_DIR, 'blocked')
        $acl = [System.Security.AccessControl.DirectorySecurity]::new()
        $acl.SetAccessRuleProtection($true, $false)
        $inherit = [System.Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
        $rule = [System.Security.AccessControl.FileSystemAccessRule]::new(
            $sid, [System.Security.AccessControl.FileSystemRights]::FullControl,
            $inherit, [System.Security.AccessControl.PropagationFlags]::None,
            [System.Security.AccessControl.AccessControlType]::Allow)
        $acl.AddAccessRule($rule)
        [System.IO.Directory]::SetAccessControl($path, $acl)
    ";
    const SAVE_DACL: &str = r"
        $ErrorActionPreference = 'Stop'
        $access = [System.Security.AccessControl.AccessControlSections]::Access
        $dir = $env:DISKFORGE_QA_ACL_SCAN_DIR
        $path = [System.IO.Path]::Combine($dir, 'blocked')
        $snapshot = [System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($dir), 'original.dacl')
        $acl = [System.IO.Directory]::GetAccessControl($path, $access)
        if (-not $acl.AreAccessRulesProtected) { exit 1 }
        $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
        $rules = @($acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier]))
        $inherit = [System.Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
        if ($rules.Count -ne 1 -or $rules[0].IsInherited -or
            -not $rules[0].IdentityReference.Equals($sid) -or
            $rules[0].AccessControlType -ne [System.Security.AccessControl.AccessControlType]::Allow -or
            $rules[0].FileSystemRights -ne [System.Security.AccessControl.FileSystemRights]::FullControl -or
            $rules[0].InheritanceFlags -ne $inherit -or
            $rules[0].PropagationFlags -ne [System.Security.AccessControl.PropagationFlags]::None) {
            exit 1
        }
        [System.IO.File]::WriteAllBytes($snapshot, $acl.GetSecurityDescriptorBinaryForm())
    ";
    const DENY_LIST: &str = r"
        $ErrorActionPreference = 'Stop'
        $access = [System.Security.AccessControl.AccessControlSections]::Access
        $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
        $path = [System.IO.Path]::Combine($env:DISKFORGE_QA_ACL_SCAN_DIR, 'blocked')
        $acl = [System.IO.Directory]::GetAccessControl($path, $access)
        $rule = [System.Security.AccessControl.FileSystemAccessRule]::new(
            $sid, [System.Security.AccessControl.FileSystemRights]::ListDirectory,
            [System.Security.AccessControl.InheritanceFlags]::None,
            [System.Security.AccessControl.PropagationFlags]::None,
            [System.Security.AccessControl.AccessControlType]::Deny)
        $acl.AddAccessRule($rule)
        [System.IO.Directory]::SetAccessControl($path, $acl)
        $actual = [System.IO.Directory]::GetAccessControl($path, $access)
        $denies = @($actual.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier]) |
            Where-Object { $_.AccessControlType -eq [System.Security.AccessControl.AccessControlType]::Deny })
        if ($denies.Count -ne 1 -or $denies[0].IsInherited -or
            -not $denies[0].IdentityReference.Equals($sid) -or
            $denies[0].FileSystemRights -ne [System.Security.AccessControl.FileSystemRights]::ListDirectory -or
            $denies[0].InheritanceFlags -ne [System.Security.AccessControl.InheritanceFlags]::None -or
            $denies[0].PropagationFlags -ne [System.Security.AccessControl.PropagationFlags]::None) {
            exit 1
        }
    ";
    const RESTORE_DACL: &str = r"
        $ErrorActionPreference = 'Stop'
        $access = [System.Security.AccessControl.AccessControlSections]::Access
        $dir = $env:DISKFORGE_QA_ACL_SCAN_DIR
        $path = [System.IO.Path]::Combine($dir, 'blocked')
        $snapshot = [System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($dir), 'original.dacl')
        $acl = [System.IO.Directory]::GetAccessControl($path, $access)
        $acl.SetSecurityDescriptorBinaryForm([System.IO.File]::ReadAllBytes($snapshot), $access)
        if (-not $acl.AreAccessRulesProtected) { exit 1 }
        [System.IO.Directory]::SetAccessControl($path, $acl)
    ";
    fn dacl_only(scan: &Path, script: &str) -> std::io::Result<std::process::Output> {
        Command::new("powershell.exe")
            .current_dir(scan)
            .env("DISKFORGE_QA_ACL_SCAN_DIR", scan)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                script,
            ])
            .output()
    }
    fn check_dacl_command(scan: &Path, script: &str, phase: &str) {
        let output = dacl_only(scan, script).expect("Windows PowerShell available");
        assert!(
            output.status.success(),
            "{phase}: DACL-only operation exit {:?}",
            output.status.code()
        );
    }

    struct Restore<'a> {
        scan: &'a Path,
        armed: bool,
    }
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            if self.armed {
                let _ = dacl_only(self.scan, RESTORE_DACL);
            }
        }
    }

    let fixture = Fixture::new();
    let scan = fixture.path().join("scan");
    fs::create_dir(&scan).unwrap();
    let visible = scan.join("visible.txt");
    let blocked = scan.join("blocked");
    fs::create_dir(&blocked).unwrap();
    let hidden = blocked.join("unreadable.txt");
    fs::write(&visible, b"visible").unwrap();
    // Only the freshly created empty blocked subtree receives this ACL.
    // The owner grant is inheritable so the subsequent child remains readable;
    // the denial added later explicitly has no inheritance flags.
    check_dacl_command(
        &scan,
        SET_BASELINE,
        "establish explicit fixture-only DACL baseline",
    );
    fs::write(&hidden, b"blocked").unwrap();
    assert_eq!(fs::read(&hidden).unwrap(), b"blocked");

    assert!(
        fs::read_dir(&blocked).is_ok(),
        "fixture must be listable before denial"
    );
    check_acl_command(
        icacls(&scan, &["blocked", "/save", "..\\original.acl", "/Q"]),
        "save original fixture DACL",
    );
    let original = fs::read(fixture.path().join("original.acl")).unwrap();
    assert!(!original.is_empty(), "empty fixture DACL snapshot");
    check_dacl_command(&scan, SAVE_DACL, "snapshot fixture DACL (access only)");
    assert!(
        !fs::read(fixture.path().join("original.dacl"))
            .unwrap()
            .is_empty(),
        "empty binary fixture DACL snapshot"
    );

    // Restore even on assertion failure. RD is list-directory on a directory;
    // no inherited ACE and no change to the volume or any existing directory.
    let mut restore = Restore {
        scan: &scan,
        armed: true,
    };
    // Prove the current non-elevated caller can round-trip the DACL before
    // imposing any denial. Keep the same independent byte-level comparison.
    check_dacl_command(&scan, RESTORE_DACL, "preflight DACL-only restore");
    check_acl_command(
        icacls(&scan, &["blocked", "/save", "..\\preflight.acl", "/Q"]),
        "save DACL after restore preflight",
    );
    let preflight = fs::read(fixture.path().join("preflight.acl")).unwrap();
    assert!(
        preflight == original,
        "DACL-only preflight did not preserve the exact fixture DACL (original bytes {}, restored bytes {}, first difference {:?})",
        original.len(),
        preflight.len(),
        original.iter().zip(&preflight).position(|(a, b)| a != b)
    );
    check_dacl_command(&scan, DENY_LIST, "deny list on synthetic directory");
    let listing = fs::read_dir(&blocked).and_then(|mut entries| entries.next().transpose());
    assert_eq!(
        listing.err().map(|error| error.kind()),
        Some(ErrorKind::PermissionDenied)
    );
    let report =
        scan_selected_directory(&scan, ScanLimits::default(), &CancellationToken::default());
    check_dacl_command(
        &scan,
        RESTORE_DACL,
        "restore original fixture DACL (access only)",
    );
    check_acl_command(
        icacls(&scan, &["blocked", "/save", "..\\restored.acl", "/Q"]),
        "save restored fixture DACL",
    );
    let current = fs::read(fixture.path().join("restored.acl")).unwrap();
    // Exact bytes are compared without printing security metadata.
    assert!(
        current == original,
        "restored fixture DACL differs (original bytes {}, restored bytes {}, first difference {:?})",
        original.len(),
        current.len(),
        original.iter().zip(&current).position(|(a, b)| a != b)
    );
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
    let restored_report =
        scan_selected_directory(&scan, ScanLimits::default(), &CancellationToken::default());
    assert!(restored_report.complete);
    assert_eq!(total_file_size(&restored_report.entries), Ok(14));
    println!("WINDOWS_FIXTURE_ACL_DENIAL_AND_RESTORE_PASS");
}
