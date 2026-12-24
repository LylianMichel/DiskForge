//! P07-040: an actual native service journey on synthetic files.
//! Linux tests copy + verify a partial only; Windows additionally publishes and journals.
#![cfg(any(windows, target_os = "linux"))]

use diskforge_native::{NativeScanState, ScanSnapshot};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const FIRST: &str = "épreuve-a.txt";
const SECOND: &str = "épreuve-b.txt";
const DIFFERENT: &str = "different.txt";
const SAME: &[u8] = b"diskforge-fixture-A";
const OTHER: &[u8] = b"diskforge-fixture-B";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "diskforge-p07-040-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let fixture = Self(path.canonicalize().unwrap());
        fs::create_dir(fixture.0.join("source")).unwrap();
        fs::create_dir(fixture.0.join("destination")).unwrap();
        for (name, data) in [(FIRST, SAME), (SECOND, SAME), (DIFFERENT, OTHER)] {
            fs::write(fixture.0.join("source").join(name), data).unwrap();
        }
        fixture
    }

    fn assert_origins(&self) {
        for (name, data) in [(FIRST, SAME), (SECOND, SAME), (DIFFERENT, OTHER)] {
            assert_eq!(fs::read(self.0.join("source").join(name)).unwrap(), data);
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Only our uniquely created synthetic directory; no operator-supplied path.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_scan(state: &NativeScanState, id: u64) -> ScanSnapshot {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let snapshot = state.snapshot(id).unwrap();
        if snapshot.status != "running" {
            return snapshot;
        }
        assert!(Instant::now() < deadline, "scan timeout");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn detect_duplicate_confirm_then_copy_without_erasing_source() {
    let fixture = Fixture::new();
    let state = NativeScanState::default();
    let scan = state
        .begin_selection()
        .unwrap()
        .start(fixture.0.join("source"))
        .unwrap();
    let result = wait_scan(&state, scan.scan_id);
    assert_eq!(result.status, "completed");
    assert!(result.complete, "{:?}", result.issues);
    assert_eq!(result.file_count, 3);
    assert_eq!(result.logical_bytes, Some((SAME.len() * 3) as u64));

    let job = state.start_duplicates(scan.scan_id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let summary = loop {
        let s = state.duplicate_summary(job.job_id).unwrap();
        if s.status != "running" {
            break s;
        }
        assert!(Instant::now() < deadline, "duplicate timeout");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(summary.complete, "{:?}", summary.issues);
    assert_eq!(
        (
            summary.candidate_count,
            summary.hashed_count,
            summary.group_count
        ),
        (3, 3, 1)
    );
    let groups = state.duplicate_groups(job.job_id, 0).unwrap();
    let group = &groups.groups[0];
    let expected_hash = hex(Sha256::digest(SAME).as_slice());
    assert_eq!(group.path_count, 2);
    assert_eq!(group.sha256, expected_hash);
    let paths = state
        .duplicate_paths(job.job_id, group.group_index, 0)
        .unwrap();
    assert_eq!(paths.total, 2);
    let source = fixture.0.join("source").join(FIRST);
    let selected = paths
        .paths
        .iter()
        .position(|p| PathBuf::from(p) == source)
        .unwrap();
    assert!(paths.paths.iter().all(|p| !p.ends_with(DIFFERENT)));
    assert!(state
        .review_duplicate_group(job.job_id, group.group_index, Some(selected), false)
        .is_err());
    let decision = state
        .review_duplicate_group(job.job_id, group.group_index, Some(selected), true)
        .unwrap();
    assert_eq!(decision.keep_index, Some(selected));
    fixture.assert_origins();
    assert_eq!(
        fs::read_dir(fixture.0.join("destination")).unwrap().count(),
        0
    );

    // In the application, the duplicate decision does not authorize a transfer.
    // The operator must independently select the file/destination and confirm.
    #[cfg(windows)]
    {
        use diskforge_native::transfer::{prepare_transfer, recent_transfers, NativeTransferState};
        let destination = fixture.0.join("destination");
        let target = destination.join(FIRST);
        let journal = fixture.0.join("journal.sqlite3");
        let transfer = NativeTransferState::default();
        let permit = transfer.begin_selection().unwrap();
        let plan = prepare_transfer(source.clone(), destination.clone()).unwrap();
        assert!(plan.preview().contains(FIRST));
        assert!(plan.preview().contains("L’original est conservé"));
        drop(plan);
        drop(permit); // Native confirmation cancelled.
        assert!(!target.exists());
        assert!(!journal.exists());
        let plan = prepare_transfer(source.clone(), destination.clone()).unwrap();
        let run = transfer
            .begin_selection()
            .unwrap()
            .start(plan, &journal)
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let done = loop {
            let item = transfer.snapshot().unwrap().unwrap();
            if !matches!(item.status.as_str(), "planned" | "copying" | "verified") {
                break item;
            }
            assert!(Instant::now() < deadline, "transfer timeout");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(done.id, run.id);
        assert_eq!(done.status, "published", "{:?}", done.error);
        assert_eq!(done.sha256.as_deref(), Some(expected_hash.as_str()));
        assert_eq!(done.copied_bytes, SAME.len() as u64);
        assert_eq!(
            hex(Sha256::digest(fs::read(&target).unwrap()).as_slice()),
            expected_hash
        );
        let history = recent_transfers(&journal).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].status, "published");
        assert!(
            prepare_transfer(source, destination).is_err(),
            "collision refused"
        );
        assert_eq!(fs::read(&target).unwrap(), SAME);
        assert_eq!(recent_transfers(&journal).unwrap().len(), 1);
    }
    #[cfg(target_os = "linux")]
    {
        use cap_std::{ambient_authority, fs::Dir};
        use diskforge_native::transfer::{copy_to_partial, verify_partial};
        use diskforge_scanner::CancellationToken;
        let src = Dir::open_ambient_dir(fixture.0.join("source"), ambient_authority()).unwrap();
        let dst =
            Dir::open_ambient_dir(fixture.0.join("destination"), ambient_authority()).unwrap();
        let mut file = src.open(FIRST).unwrap();
        let cancel = CancellationToken::default();
        let mut partial = copy_to_partial(
            &mut file,
            &dst,
            40,
            SAME.len() as u64,
            1024 * 1024,
            &cancel,
            |_| {},
        )
        .unwrap();
        let verified = verify_partial(&mut file, &mut partial, &cancel).unwrap();
        assert_eq!(verified.bytes, SAME.len() as u64);
        assert_eq!(hex(&verified.sha256), expected_hash);
        assert_eq!(dst.read(&partial.name).unwrap(), SAME);
        assert!(
            !fixture.0.join("destination").join(FIRST).exists(),
            "no native publication on Linux"
        );
        assert!(diskforge_native::transfer::prepare_transfer(
            source,
            fixture.0.join("destination")
        )
        .is_err());
    }
    fixture.assert_origins();
}
