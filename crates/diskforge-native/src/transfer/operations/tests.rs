use super::*;
use crate::transfer::{
    journal::{execute_with_publisher, Journal},
    CopyProgress, PartialCopy, BLOCK_BYTES,
};
use cap_std::{
    ambient_authority,
    fs::{Dir, File},
};
use diskforge_scanner::CancellationToken;
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
const SPACE: u64 = 128 * 1024 * 1024;

struct Fixture {
    root: PathBuf,
    source: File,
    dest: Dir,
    data: Vec<u8>,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-operation-fixture-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Self::new_at(root)
    }
    fn new_at(root: PathBuf) -> Self {
        // Exclusive creation: a test helper must never adopt an existing root.
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("dest")).unwrap();
        let data = vec![0x51; BLOCK_BYTES * 3];
        fs::write(root.join("source.bin"), &data).unwrap();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        let source = dir.open("source.bin").unwrap();
        let dest = dir.open_dir("dest").unwrap();
        Self {
            root,
            source,
            dest,
            data,
        }
    }
    fn journal(&self) -> Journal {
        Journal::open(&self.root.join("journal.sqlite3")).unwrap()
    }
    fn recovered(&self) -> Vec<OperationSnapshot> {
        recent_operation_observations(&self.root.join("journal.sqlite3")).unwrap()
    }
    fn planned(&self, journal: &Journal) -> TransferRecord {
        journal
            .plan("source.bin", "dest/source.bin", self.data.len() as u64)
            .unwrap()
    }
    fn assert_original(&self) {
        assert_eq!(fs::read(self.root.join("source.bin")).unwrap(), self.data);
    }
    fn names(&self) -> Vec<String> {
        self.dest
            .entries()
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Synthetic fixture only, never any user data.
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn never_publish(_: &mut PartialCopy, _: &Dir, _: &str) -> io::Result<()> {
    panic!("a failed plan must not publish")
}

#[test]
fn unsupported_actions_refused_and_selection_reuses_shared_lock() {
    let state = NativeTransferState::default();
    for action in [
        FileAction::Move,
        FileAction::Rename,
        FileAction::Delete,
        FileAction::Trash,
        FileAction::Restore,
    ] {
        assert!(FileOperationSelection::begin(&state, action).is_err());
    }
    let selection = FileOperationSelection::begin(&state, FileAction::Copy).unwrap();
    assert!(state.begin_selection().is_err());
    assert!(FileOperationSelection::begin(&state, FileAction::Copy).is_err());
    assert!(cancel_operation(&state, 1).is_err());
    assert!(cancel_operation(&state, 0).is_err());
    assert!(cancel_operation(&state, crate::JS_MAX + 1).is_err());
    assert!(active_operation(&state).unwrap().is_none());
    drop(selection);
    assert!(state.begin_selection().is_ok());
}

#[test]
fn insufficient_space_and_preexisting_collision_never_write_or_delete() {
    let mut f = Fixture::new();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let result = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        1,
        &CancellationToken::default(),
        |_| {},
        never_publish,
    )
    .unwrap();
    assert_eq!(result.status, "failed");
    assert_eq!(
        snapshot_from_record(&result, Observation::Live)
            .unwrap()
            .status,
        OperationStatus::Failed
    );
    assert!(f.names().is_empty());
    assert!(!f.recovered()[0].partial_recorded);
    f.dest.write("source.bin", b"existing").unwrap();
    let result = execute_with_publisher(
        &journal,
        f.planned(&journal),
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        never_publish,
    )
    .unwrap();
    assert_eq!(result.status, "failed");
    assert_eq!(f.names(), vec!["source.bin"]);
    assert_eq!(f.dest.read("source.bin").unwrap(), b"existing");
    f.assert_original();
}

#[test]
fn late_collision_is_refused_after_copy_and_retains_verified_part() {
    let mut f = Fixture::new();
    let journal = f.journal();
    let result = execute_with_publisher(
        &journal,
        f.planned(&journal),
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |p: CopyProgress| {
            if p.copied_bytes == p.total_bytes {
                f.dest.write("source.bin", b"late collision").unwrap();
            }
        },
        never_publish,
    )
    .unwrap();
    assert_eq!(result.status, "verified_unpublished");
    assert_eq!(f.dest.read("source.bin").unwrap(), b"late collision");
    assert_eq!(
        f.dest
            .read(result.partial_name.as_deref().unwrap())
            .unwrap(),
        f.data
    );
    let recovered = f.recovered();
    assert_eq!(recovered[0].status, OperationStatus::VerifiedUnpublished);
    assert!(recovered[0].manual_review_required);
    f.assert_original();
}

#[test]
fn cancellation_retains_partial_and_reopen_does_not_resume() {
    let mut f = Fixture::new();
    let journal = f.journal();
    let cancel = CancellationToken::default();
    let result = execute_with_publisher(
        &journal,
        f.planned(&journal),
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &cancel,
        |p| {
            if p.copied_bytes >= BLOCK_BYTES as u64 {
                cancel.cancel();
            }
        },
        never_publish,
    )
    .unwrap();
    assert_eq!(result.status, "interrupted");
    assert_eq!(result.copied_bytes, BLOCK_BYTES as u64);
    let names = f.names();
    drop(journal);
    for _ in 0..2 {
        let observed = f.recovered();
        assert_eq!(observed[0].status, OperationStatus::Interrupted);
        assert!(observed[0].manual_review_required);
        assert_eq!(f.names(), names);
    }
    assert!(f.dest.read("source.bin").is_err());
    f.assert_original();
}

#[test]
fn simulated_worker_panic_after_verified_journal_is_uncertain_on_reopen() {
    let mut f = Fixture::new();
    let journal = f.journal();
    let plan = f.planned(&journal);
    // Simulate process interruption at the publication boundary. The
    // fixture publisher never writes the final destination before panicking.
    let id = plan.id;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        execute_with_publisher(
            &journal,
            plan,
            &mut f.source,
            &f.dest,
            "source.bin",
            SPACE,
            &CancellationToken::default(),
            |_| {},
            |_, _, _| {
                assert_eq!(journal.get(id).unwrap().status, "verified");
                panic!("simulated worker interruption")
            },
        )
    }));
    assert!(result.is_err());
    assert_eq!(journal.get(id).unwrap().status, "verified");
    let names = f.names();
    drop(journal);
    assert_eq!(f.recovered()[0].status, OperationStatus::NeedsReview);
    assert!(f.recovered()[0].manual_review_required);
    assert_eq!(f.names(), names);
    assert!(f.dest.read("source.bin").is_err());
    f.assert_original();
}

#[test]
fn planned_and_inconsistent_rows_never_become_success_or_expose_paths() {
    let f = Fixture::new();
    let journal = f.journal();
    let mut record = f.planned(&journal);
    assert_eq!(f.recovered()[0].status, OperationStatus::NeedsReview);
    record.status = "published".into();
    record.source = "private-source-marker".into();
    record.destination = "private-destination-marker".into();
    record.sha256 = Some("private-hash-marker".into());
    record.error = Some("private-error-marker".into());
    let snapshot = snapshot_from_record(&record, Observation::Journal).unwrap();
    assert_eq!(snapshot.status, OperationStatus::NeedsReview);
    let encoded = serde_json::to_string(&snapshot).unwrap();
    assert!(!encoded.contains("private-"));
    record.copied_bytes = record.total_bytes + 1;
    assert!(snapshot_from_record(&record, Observation::Journal).is_err());
}

#[test]
fn successful_verified_copy_and_crash_after_publication_are_distinct() {
    // All publication below is synthetic, exclusively created fixtures, not a
    // production alternative to Windows's no-replace handle publisher.
    use std::io::Write;
    for crash_after in [false, true] {
        let mut f = Fixture::new();
        let journal = f.journal();
        let plan = f.planned(&journal);
        let id = plan.id;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            execute_with_publisher(
                &journal,
                plan,
                &mut f.source,
                &f.dest,
                "source.bin",
                SPACE,
                &CancellationToken::default(),
                |_| {},
                |part, dir, name| {
                    assert_eq!(journal.get(id).unwrap().status, "verified");
                    let mut out = dir.open_with(
                        name,
                        cap_std::fs::OpenOptions::new().write(true).create_new(true),
                    )?;
                    out.write_all(&dir.read(&part.name)?)?;
                    out.sync_all()?;
                    if crash_after {
                        panic!("simulated interruption after publication");
                    }
                    Ok(())
                },
            )
        }));
        assert_eq!(f.dest.read("source.bin").unwrap(), f.data);
        if crash_after {
            assert!(result.is_err());
            assert_eq!(journal.get(id).unwrap().status, "verified");
        } else {
            assert_eq!(result.unwrap().unwrap().status, "published");
        }
        let names = f.names();
        drop(journal);
        let observed = f.recovered();
        assert_eq!(
            observed[0].status,
            if crash_after {
                OperationStatus::NeedsReview
            } else {
                OperationStatus::CopyPublished
            }
        );
        assert_eq!(observed[0].manual_review_required, crash_after);
        assert_eq!(f.names(), names); // Read-only observation; recovery cannot rewrite any file.
        f.assert_original();
    }
}

// P07-041: a real termination of a dedicated libtest child, not a panic
// unwinding a worker. No process id comes from environment or from the user.
const CRASH_CHILD: &str = "DISKFORGE_P07_041_CRASH_CHILD";
const CRASH_TEST: &str =
    "transfer::operations::tests::abrupt_child_termination_preserves_uncertain_journal_and_source";

fn crash_root(nonce: &str, pid: u32) -> PathBuf {
    assert!(nonce.len() <= 100);
    let components: Vec<_> = nonce.split('-').collect();
    assert_eq!(components.len(), 3);
    assert!(components
        .iter()
        .all(|part| { !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) }));
    std::env::temp_dir().join(format!("diskforge-p07-crash-{nonce}-{pid}"))
}

fn crash_checkpoint(root: &std::path::Path, stage: &str) -> ! {
    use std::io::Write;
    // The marker is outside the destination. The parent waits for its entire
    // value, not just file existence. The callback cannot return to production.
    let mut marker = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join("ready"))
        .unwrap();
    marker.write_all(stage.as_bytes()).unwrap();
    marker.sync_all().unwrap();
    // Bound a child that loses its parent. A timeout is a failed test, not
    // permission to continue the transfer or publish anything.
    std::thread::sleep(std::time::Duration::from_secs(60));
    panic!("dedicated fixture child was not terminated by parent");
}

fn crash_child(nonce: &str, stage: &str) {
    assert!(matches!(stage, "copying" | "verified"));
    let mut f = Fixture::new_at(crash_root(nonce, std::process::id()));
    f.dest.write("sentinel.bin", b"unrelated fixture").unwrap();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let id = plan.id;
    let root = f.root.clone();
    let result = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |progress| {
            if stage == "copying" && progress.copied_bytes == BLOCK_BYTES as u64 {
                let row = journal.get(id).unwrap();
                assert_eq!(row.status, "copying");
                assert!(row.partial_name.is_some());
                crash_checkpoint(&root, stage);
            }
        },
        |_, _, _| {
            assert_eq!(stage, "verified", "copying checkpoint missed");
            let row = journal.get(id).unwrap();
            assert_eq!(row.status, "verified");
            assert_eq!(row.copied_bytes, row.total_bytes);
            assert!(row.sha256.is_some());
            crash_checkpoint(&root, stage);
        },
    );
    panic!("child transfer unexpectedly returned: {}", result.is_ok());
}

struct CrashChildGuard {
    child: std::process::Child,
    // Set only after the child created its exclusive fixture directory and
    // emitted the matching checkpoint. Never clean an arbitrary env path.
    owned_root: Option<PathBuf>,
}
impl Drop for CrashChildGuard {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        if let Some(root) = self.owned_root.take() {
            let _ = fs::remove_dir_all(root);
        }
    }
}

#[test]
fn abrupt_child_termination_preserves_uncertain_journal_and_source() {
    use sha2::{Digest, Sha256};
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    // The child re-enters this single test by exact libtest name. A validated
    // nonce yields only a new temporary directory named with its own PID.
    if let Some(spec) = std::env::var_os(CRASH_CHILD) {
        let spec = spec.into_string().expect("invalid fixture child spec");
        let (nonce, stage) = spec.split_once(':').expect("invalid fixture child spec");
        crash_child(nonce, stage);
        unreachable!("child must be terminated");
    }

    let data = vec![0x51; BLOCK_BYTES * 3];
    let expected_hash: String = Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    for stage in ["copying", "verified"] {
        let nonce = format!(
            "{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CRASH_TEST, "--nocapture", "--test-threads=1"])
            .env(CRASH_CHILD, format!("{nonce}:{stage}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .expect("spawn only the current test executable");
        let root = crash_root(&nonce, child.id());
        let mut guard = CrashChildGuard {
            child,
            owned_root: None,
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            assert!(
                guard.child.try_wait().unwrap().is_none(),
                "fixture child exited before checkpoint: {stage}"
            );
            if fs::read(root.join("ready")).is_ok_and(|value| value == stage.as_bytes()) {
                guard.owned_root = Some(root.clone());
                break;
            }
            assert!(
                Instant::now() < deadline,
                "fixture checkpoint timeout: {stage}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        // Real forced termination of our own still-running test child.
        // No graceful cancellation, no destructor, no target OS shutdown.
        guard.child.kill().expect("terminate dedicated test child");
        assert!(!guard.child.wait().unwrap().success());

        let path = root.join("journal.sqlite3");
        let rows = crate::transfer::recent_transfers(&path).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.status, stage);
        assert!(row.error.is_none());
        let part = format!(".diskforge-{:016x}.part", row.id);
        assert_eq!(row.partial_name.as_deref(), Some(part.as_str()));
        let copied = if stage == "copying" {
            // Progress is not a durable journal checkpoint; the actual partial
            // is longer than its last recorded durable copied-byte count.
            assert_eq!(row.copied_bytes, 0);
            assert!(row.sha256.is_none());
            BLOCK_BYTES
        } else {
            assert_eq!(row.copied_bytes, data.len() as u64);
            assert_eq!(row.sha256.as_deref(), Some(expected_hash.as_str()));
            data.len()
        };
        let dest = root.join("dest");
        let mut expected_names = vec![part.clone(), "sentinel.bin".to_owned()];
        expected_names.sort();
        let snapshot = recent_operation_observations(&path).unwrap();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].journal_id, row.id);
        assert_eq!(snapshot[0].observation, Observation::Journal);
        assert_eq!(snapshot[0].status, OperationStatus::NeedsReview);
        assert!(snapshot[0].manual_review_required);
        assert!(snapshot[0].partial_recorded);
        assert_eq!(snapshot[0].observed_copied_bytes, row.copied_bytes);
        for _ in 0..2 {
            // A new reopen must not resume, publish, remove or reclassify.
            assert_eq!(recent_operation_observations(&path).unwrap(), snapshot);
            let reopened = crate::transfer::recent_transfers(&path).unwrap();
            assert_eq!(reopened.len(), 1);
            assert_eq!(
                serde_json::to_value(&reopened[0]).unwrap(),
                serde_json::to_value(row).unwrap()
            );
            assert_eq!(fs::read(root.join("source.bin")).unwrap(), data);
            assert_eq!(fs::read(dest.join(&part)).unwrap(), data[..copied]);
            assert_eq!(
                fs::read(dest.join("sentinel.bin")).unwrap(),
                b"unrelated fixture"
            );
            let mut names: Vec<_> = fs::read_dir(&dest)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            assert_eq!(names, expected_names);
        }
        fs::remove_dir_all(&root).expect("clean only the owned synthetic fixture");
        guard.owned_root = None;
        println!("P07_041_ABRUPT_CHILD_{stage}_PASS");
    }
}

mod capacity_faults;

#[cfg(windows)]
mod vhd_cloud;

#[test]
fn worker_preserves_verified_on_final_receipt_refusal() {
    use crate::transfer::{
        queue::{fixture_live_phase, QueuePhase},
        session::worker_error_observation,
    };

    let mut f = Fixture::new();
    let journal = f.journal();
    journal.fixture_refuse_publication_record();
    let plan = f.planned(&journal);
    let fallback = plan.clone();
    let mut publish_calls = 0;
    let error = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, _, _| {
            publish_calls += 1;
            Ok(())
        },
    )
    .unwrap_err();
    assert_eq!(publish_calls, 1);
    assert!(error.contains("Résultat final incertain"));
    assert_eq!(journal.get(fallback.id).unwrap().status, "verified");
    let names = f.names();
    let terminal = worker_error_observation(&journal, fallback, error.clone());
    drop(journal);
    let historical = f.recovered();
    assert_eq!(historical[0].status, OperationStatus::NeedsReview);
    assert!(historical[0].manual_review_required);

    let live = snapshot_from_record(&terminal, Observation::Live).unwrap();
    let phase = fixture_live_phase(live.clone());
    assert_eq!(
        (live.status, phase),
        (OperationStatus::NeedsReview, QueuePhase::Uncertain)
    );
    assert!(live.manual_review_required);
    assert_eq!(terminal.error.as_deref(), Some(error.as_str()));
    assert!(
        !crate::transfer::reports::ReportRow::try_from(&terminal)
            .unwrap()
            .restore_candidate
    );
    assert_eq!(f.names(), names);
    assert_eq!(names.len(), 1);
    assert!(f.dest.read("source.bin").is_err());
    assert_eq!(f.dest.read(&names[0]).unwrap(), f.data);
    f.assert_original();
}

#[test]
fn worker_attested_failure_stays_failed_and_missing_receipt_is_unconfirmed() {
    use crate::transfer::{
        queue::{fixture_live_phase, QueuePhase},
        session::worker_error_observation,
    };

    let mut f = Fixture::new();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let mut fallback = plan.clone();
    let failed = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        0,
        &CancellationToken::default(),
        |_| {},
        never_publish,
    )
    .unwrap();
    assert_eq!(failed.status, "failed");
    assert!(failed.sha256.is_none());
    let error = "fixture worker error".to_string();
    let terminal = worker_error_observation(&journal, fallback.clone(), error.clone());
    let live = snapshot_from_record(&terminal, Observation::Live).unwrap();
    assert_eq!(live.status, OperationStatus::Failed);
    assert_eq!(fixture_live_phase(live), QueuePhase::Failed);

    fallback.id += 1;
    fallback.status = "verified".into();
    let terminal = worker_error_observation(&journal, fallback, error);
    assert_eq!(terminal.status, "planned");
    assert!(terminal.phase.is_none());
    assert!(f.names().is_empty());
    f.assert_original();
}

#[test]
fn worker_error_after_durable_publication_keeps_the_receipt() {
    use crate::transfer::{
        queue::{fixture_live_phase, QueuePhase},
        session::worker_error_observation,
    };

    let mut f = Fixture::new();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let fallback = plan.clone();
    let published = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, _, _| Ok(()),
    )
    .unwrap();
    assert_eq!(published.status, "published");
    let terminal = worker_error_observation(&journal, fallback, "fixture late error".into());
    assert_eq!(terminal.status, "published");
    assert!(terminal.error.is_none());
    let live = snapshot_from_record(&terminal, Observation::Live).unwrap();
    assert_eq!(fixture_live_phase(live), QueuePhase::CopyPublished);
    assert!(f.dest.read("source.bin").is_err());
    f.assert_original();
}

#[test]
fn worker_unreadable_final_receipt_needs_review() {
    use crate::transfer::{
        queue::{fixture_live_phase, QueuePhase},
        session::worker_error_observation,
    };

    let mut f = Fixture::new();
    let journal = f.journal();
    journal.fixture_refuse_publication_record();
    let plan = f.planned(&journal);
    let fallback = plan.clone();
    let mut publish_calls = 0;
    let error = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, _, _| {
            publish_calls += 1;
            Ok(())
        },
    )
    .unwrap_err();
    assert!(error.contains("Résultat final incertain"));
    assert_eq!(journal.get(fallback.id).unwrap().status, "verified");
    let names = f.names();

    // Hold a real SQLite lock only during the worker's post-failure read.
    let blocker = rusqlite::Connection::open(f.root.join("journal.sqlite3")).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert!(journal.get(fallback.id).is_err());
    let terminal = worker_error_observation(&journal, fallback, error.clone());
    blocker.execute_batch("ROLLBACK").unwrap();
    drop(blocker);
    drop(journal);

    let rows = f.recovered();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, OperationStatus::NeedsReview);
    let live = snapshot_from_record(&terminal, Observation::Live).unwrap();
    let phase = fixture_live_phase(live.clone());
    assert_eq!(
        (live.status, phase),
        (OperationStatus::NeedsReview, QueuePhase::Uncertain)
    );
    assert!(live.manual_review_required);
    assert_eq!(terminal.status, "planned");
    assert_eq!(terminal.phase, None);
    assert_eq!(terminal.error.as_deref(), Some(error.as_str()));
    assert!(terminal.sha256.is_none());
    assert!(terminal.partial_name.is_none());
    assert!(
        !crate::transfer::reports::ReportRow::try_from(&terminal)
            .unwrap()
            .restore_candidate
    );
    assert_eq!(publish_calls, 1);
    assert_eq!(f.names(), names);
    assert_eq!(names.len(), 1);
    assert!(f.dest.read("source.bin").is_err());
    assert_eq!(f.dest.read(&names[0]).unwrap(), f.data);
    f.assert_original();
}

#[test]
fn worker_live_nonterminal_error_is_not_running() {
    use crate::transfer::queue::{fixture_live_phase, QueuePhase};

    let f = Fixture::new();
    let journal = f.journal();
    let mut row = f.planned(&journal);
    for status in ["planned", "copying"] {
        row.status = status.into();
        row.error = None;
        let live = snapshot_from_record(&row, Observation::Live).unwrap();
        assert_eq!(live.status, OperationStatus::Running);
        assert_eq!(fixture_live_phase(live), QueuePhase::Running);
        row.error = Some("Résultat non confirmé".into());
        let live = snapshot_from_record(&row, Observation::Live).unwrap();
        let phase = fixture_live_phase(live.clone());
        assert_eq!(
            (live.status, phase),
            (OperationStatus::NeedsReview, QueuePhase::Uncertain)
        );
        assert!(live.manual_review_required);
    }
}
