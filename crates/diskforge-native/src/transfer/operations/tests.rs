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
