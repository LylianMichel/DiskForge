//! Native unit-only composition of #160 synthetic block verifier and the
//! existing private #161 journal+publisher. No transport, native permission,
//! IPC or user file. The actual mTLS fixture remains a separate proof.
use super::*;
use diskforge_domain::syncforge::{fixture_scope, sync_contract};
use std::cell::Cell;

#[path = "../../../../tests/support/syncforge_transport_mock/block_payload_fixture.rs"]
mod block_payload_fixture;
#[path = "../../../../tests/support/syncforge_transport_mock/block_receipts_mock.rs"]
mod block_receipts_mock;
#[path = "../../../../tests/support/syncforge_transport_mock/grant_mock.rs"]
mod grant_mock;
#[path = "../../../../tests/support/syncforge_transport_mock/pairing_mock.rs"]
mod pairing_mock;

mod fixture_block_size {
    pub use crate::transfer::BLOCK_BYTES;
}

use block_payload_fixture::{verify_fixture_input, Refusal as BlockRefusal};
use block_receipts_mock::{BlockEvidence, FIXTURE_MAX_BLOCK_BYTES};
use grant_mock::FixtureDecision;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InputFailure {
    Owner,
    Block(BlockRefusal),
    Integrity(RestoreFailure),
}

struct Expected {
    total: u64,
    blocks: Vec<BlockEvidence>,
    whole: Digest,
}

impl Expected {
    fn from_source(trusted: &[u8]) -> Self {
        let block_size = FIXTURE_MAX_BLOCK_BYTES as usize;
        let blocks = trusted
            .chunks(block_size)
            .enumerate()
            .map(|(index, block)| BlockEvidence {
                offset: (index * block_size) as u64,
                size_bytes: block.len() as u64,
                digest_label: digest(block),
            })
            .collect();
        Self {
            total: trusted.len() as u64,
            blocks,
            whole: digest(trusted),
        }
    }

    /// The caller retains precisely this immutable buffer throughout both
    /// verifications. No path, transport receipt or positive mock decision
    /// crosses into runtime. Native destination confirmation remains distinct.
    fn verify<'a>(
        &self,
        transmitted: &'a [u8],
        decision: FixtureDecision,
        owner_confirmed: bool,
        cancel: &CancellationToken,
    ) -> Result<CheckedRemoteDownload<'a>, InputFailure> {
        if !owner_confirmed {
            return Err(InputFailure::Owner);
        }
        verify_fixture_input(
            transmitted,
            self.blocks.clone(),
            self.total,
            self.total,
            self.whole.clone(),
            decision,
            cancel,
        )
        .map_err(InputFailure::Block)?;
        // Independent source digest comes from the untouched source fixture,
        // not from the transport/candidate bytes. Existing restore constructor
        // separately recalculates the entire input's SHA-256 and exact length.
        CheckedRemoteDownload::from_verified_response(
            transmitted,
            self.total,
            &digest(transmitted),
            &self.whole,
        )
        .map_err(InputFailure::Integrity)
    }
}

const OWNER_ELIGIBLE: FixtureDecision = FixtureDecision::EligibleFixtureOnly;
const OUTPUT: &str = "verified-sync.txt";
const SOURCE: &str = "synthetic-source.txt";
const SENTINEL: &str = "unrelated-fixture.txt";

/// Unique, fresh fixture directory only. This is setup/source evidence,
/// not an ability to choose or modify a real user's folder.
fn source_fixture(bytes: &[u8]) -> Fixture {
    let source = Fixture::new();
    let dir = source.dir();
    dir.write(SOURCE, bytes).unwrap();
    dir.write(SENTINEL, b"preserve synthetic sentinel").unwrap();
    source
}

fn assert_source(source: &Fixture, original: &[u8]) {
    assert_eq!(source.dir().read(SOURCE).unwrap(), original);
    assert_eq!(
        source.dir().read(SENTINEL).unwrap(),
        b"preserve synthetic sentinel"
    );
}

fn publish(
    data: CheckedRemoteDownload<'_>,
    destination: &Fixture,
    journal: &journal::RemoteRestoreJournal,
    cancel: &CancellationToken,
    authorize: impl FnMut() -> bool,
) -> Result<RestoreReceipt, RestoreFailure> {
    let filename = DisplayName::new(OUTPUT).unwrap();
    #[cfg(windows)]
    {
        // Existing production NTFS handle/no-follow/no-replace path. Only
        // this fixture calls the private publish method (no product caller).
        let plan = PreparedRemoteRestore::prepare(data, destination.0.clone(), filename)?;
        plan.publish(journal, cancel, authorize)
    }
    #[cfg(not(windows))]
    {
        // Existing Linux fixture's hard-link-exclusive publisher only; not a
        // new Linux native runtime. Reuse its exact helper (no duplicate).
        let dir = destination.dir();
        execute_journaled(
            journal,
            &data,
            &dir,
            &filename,
            Ok(u64::MAX),
            cancel,
            authorize,
            |part, dir, name, authorize| {
                cancelled(cancel)?;
                if !authorize() {
                    return Err(io::Error::other("fixture owner refused"));
                }
                fixture_publish(part, dir, name)
            },
        )
    }
}

fn assert_empty(destination: &Fixture) {
    assert!(destination.dir().entries().unwrap().next().is_none());
}

#[test]
fn p14_023_verified_synthetic_blocks_publish_through_existing_worker() {
    // At least two wire blocks and 16+ shared native 64 KiB writes.
    let mut original = vec![b'a'; FIXTURE_MAX_BLOCK_BYTES as usize];
    original.extend_from_slice(b"verified fixture tail");
    let source = source_fixture(&original);
    let source_observed = source.dir().read(SOURCE).unwrap();
    let expected = Expected::from_source(&source_observed);
    let transmitted = original.clone();
    let cancel = CancellationToken::default();

    let destination = Fixture::new();
    let journal_fixture = Fixture::new();
    assert_ne!(source.0, destination.0);
    assert_ne!(source.0, journal_fixture.0);
    assert_ne!(destination.0, journal_fixture.0);
    assert_empty(&destination);
    // No destination or journal effect until the synthetic owner approval
    // and successful block/final verification are checked.
    let checked = expected
        .verify(&transmitted, OWNER_ELIGIBLE, true, &cancel)
        .unwrap();
    assert_empty(&destination);
    assert_empty(&journal_fixture);

    let journal_path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&journal_path).unwrap();
    let owner_live = Cell::new(true);
    let saw_verified = Cell::new(false);
    let receipt = publish(checked, &destination, &journal, &cancel, || {
        if journal
            .fixture_rows()
            .first()
            .is_some_and(|row| row.status == "verified")
        {
            saw_verified.set(true);
        }
        owner_live.get()
    })
    .unwrap();
    assert!(saw_verified.get());
    assert_eq!(receipt.size_bytes, original.len() as u64);
    let expected_sha: [u8; 32] = Sha256::digest(&source_observed).into();
    assert_eq!(receipt.source_sha256, expected_sha);
    let published = destination.dir().read(OUTPUT).unwrap();
    assert_eq!(published, original);
    assert_eq!(digest(&published), expected.whole);
    assert!(destination.dir().symlink_metadata(PART_NAME).is_err());
    assert_source(&source, &original);

    drop(journal);
    let rows = journal::RemoteRestoreJournal::fixture_read_rows(&journal_path).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, receipt.journal_id);
    assert_eq!(rows[0].status, "published");
    assert_eq!(rows[0].copied_bytes, original.len() as u64);
    assert!(rows[0].partial_name.is_none());
    assert!(rows[0].sha256.is_none());
    assert_eq!(rows[0].source, "homecloud_remote_download");
    assert_eq!(rows[0].destination, "native_selected_destination");
}

#[test]
fn p14_023_wrong_block_final_cancel_and_missing_owner_do_not_stage() {
    let original = b"independent synthetic bytes";
    let source = source_fixture(original);
    let observed = source.dir().read(SOURCE).unwrap();
    let mut expected = Expected::from_source(&observed);
    let destination = Fixture::new();
    let journal_fixture = Fixture::new();
    let cancel = CancellationToken::default();

    let mut corrupt = original.to_vec();
    corrupt[0] ^= 1;
    assert!(matches!(
        expected.verify(&corrupt, OWNER_ELIGIBLE, true, &cancel),
        Err(InputFailure::Block(BlockRefusal::BlockHash))
    ));
    assert!(matches!(
        expected.verify(
            &original[..original.len() - 1],
            OWNER_ELIGIBLE,
            true,
            &cancel
        ),
        Err(InputFailure::Block(BlockRefusal::Truncated))
    ));
    let mut suffix = original.to_vec();
    suffix.push(b'x');
    assert!(matches!(
        expected.verify(&suffix, OWNER_ELIGIBLE, true, &cancel),
        Err(InputFailure::Block(BlockRefusal::Suffix))
    ));
    assert!(matches!(
        expected.verify(original, OWNER_ELIGIBLE, false, &cancel),
        Err(InputFailure::Owner)
    ));
    assert!(matches!(
        expected.verify(original, FixtureDecision::InactivePair, true, &cancel),
        Err(InputFailure::Block(BlockRefusal::Unauthorized))
    ));
    expected.whole = digest(b"independent different source");
    assert!(matches!(
        expected.verify(original, OWNER_ELIGIBLE, true, &cancel),
        Err(InputFailure::Block(BlockRefusal::FinalHash))
    ));
    cancel.cancel();
    assert!(matches!(
        expected.verify(original, OWNER_ELIGIBLE, true, &cancel),
        Err(InputFailure::Block(BlockRefusal::Cancelled))
    ));
    assert_empty(&destination);
    assert_empty(&journal_fixture);
    assert_source(&source, original);
}

#[test]
fn p14_023_verified_input_cancel_and_late_collision_never_overwrite() {
    let original = vec![b'c'; 3 * BLOCK_BYTES + 19];
    let source = source_fixture(&original);
    let observed = source.dir().read(SOURCE).unwrap();
    let expected = Expected::from_source(&observed);
    let transmitted = original.clone();

    let destination = Fixture::new();
    let journal_fixture = Fixture::new();
    let cancel = CancellationToken::default();
    let data = expected
        .verify(&transmitted, OWNER_ELIGIBLE, true, &cancel)
        .unwrap();
    let journal_path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&journal_path).unwrap();
    let cancelled_after_part = Cell::new(false);
    let dir = destination.dir();
    assert!(matches!(
        publish(data, &destination, &journal, &cancel, || {
            // Cancel after the shared worker has really written a block to
            // its exclusive fixture part, never after native final publication.
            if dir
                .symlink_metadata(PART_NAME)
                .is_ok_and(|meta| meta.len() >= BLOCK_BYTES as u64)
            {
                cancelled_after_part.set(true);
                cancel.cancel();
            }
            true
        }),
        Err(RestoreFailure::OutcomeUnconfirmed)
    ));
    assert!(cancelled_after_part.get());
    assert!(destination.dir().symlink_metadata(OUTPUT).is_err());
    assert!(destination.dir().symlink_metadata(PART_NAME).is_ok());
    let partial = destination.dir().read(PART_NAME).unwrap();
    assert!(!partial.is_empty() && partial.len() < original.len());
    assert_eq!(partial, original[..partial.len()]);
    drop(journal);
    let rows = journal::RemoteRestoreJournal::fixture_read_rows(&journal_path).unwrap();
    assert_eq!(rows.len(), 1);
    assert_ne!(rows[0].status, "published");
    assert!(rows[0].partial_name.is_some());
    assert_source(&source, &original);

    // Independent new consent and plan for a separate, empty fixture.
    let late = Fixture::new();
    let late_journal = Fixture::new();
    let cancel = CancellationToken::default();
    let data = expected
        .verify(&transmitted, OWNER_ELIGIBLE, true, &cancel)
        .unwrap();
    let path = late_journal.0.join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&path).unwrap();
    let inserted = Cell::new(false);
    let dir = late.dir();
    assert!(matches!(
        publish(data, &late, &journal, &cancel, || {
            // Inject an exclusive synthetic collision only after the actual
            // hash re-read is journaled as verified. Never overwrite it.
            if !inserted.get()
                && journal
                    .fixture_rows()
                    .first()
                    .is_some_and(|row| row.status == "verified")
            {
                let mut options = OpenOptions::new();
                options
                    .write(true)
                    .create_new(true)
                    .follow(FollowSymlinks::No);
                let mut file = dir.open_with(OUTPUT, &options).unwrap();
                file.write_all(b"keep synthetic collision").unwrap();
                file.sync_all().unwrap();
                inserted.set(true);
            }
            true
        }),
        Err(RestoreFailure::OutcomeUnconfirmed)
    ));
    assert!(inserted.get());
    assert_eq!(
        late.dir().read(OUTPUT).unwrap(),
        b"keep synthetic collision"
    );
    assert_eq!(late.dir().read(PART_NAME).unwrap(), original);
    assert_source(&source, &original);
    drop(journal);
    let rows = journal::RemoteRestoreJournal::fixture_read_rows(&path).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, "verified");
    assert!(rows[0].error.is_some());
    assert!(rows[0].partial_name.is_some());
}

#[cfg(target_os = "linux")]
mod authenticated_pipe {
    use super::*;
    use std::io::Read;
    use std::os::{fd::FromRawFd, unix::fs::FileTypeExt};

    fn fixture_pipe_reader(variable: &str) -> std::fs::File {
        assert_eq!(
            std::env::var("DF_SYNC_PIPE_FIXTURE").as_deref(),
            Ok("hosted-v1")
        );
        let fd: u32 = std::env::var(variable).unwrap().parse().unwrap();
        assert!((3..=1024).contains(&fd));
        let descriptor = format!("/proc/self/fd/{fd}");
        assert!(std::fs::read_link(&descriptor)
            .unwrap()
            .to_string_lossy()
            .starts_with("pipe:["));
        assert!(std::fs::metadata(&descriptor)
            .unwrap()
            .file_type()
            .is_fifo());
        // SAFETY: pass_fds gives this child sole ownership of the checked
        // inherited pipe descriptor. The caller verifies distinct descriptors
        // and consumes each exactly once. No other File owns this handle.
        let file = unsafe { std::fs::File::from_raw_fd(fd as i32) };
        assert!(file.metadata().unwrap().file_type().is_fifo());
        file
    }

    fn consume_fixture(expect_publish: bool) {
        assert_ne!(
            std::env::var("DF_SYNC_DATA_FD")
                .unwrap()
                .parse::<u32>()
                .unwrap(),
            std::env::var("DF_SYNC_COMMIT_FD")
                .unwrap()
                .parse::<u32>()
                .unwrap()
        );
        let mut original = vec![b'd'; FIXTURE_MAX_BLOCK_BYTES as usize];
        original.extend_from_slice(b"fixed synthetic pipe fixture");
        let source = source_fixture(&original);
        let observed = source.dir().read(SOURCE).unwrap();
        let expected = Expected::from_source(&observed);
        let destination = Fixture::new();
        let journal_fixture = Fixture::new();
        let mut received = Vec::new();
        fixture_pipe_reader("DF_SYNC_DATA_FD")
            .take(original.len() as u64 + 1)
            .read_to_end(&mut received)
            .unwrap();
        let cancel = CancellationToken::default();
        let checked = expected.verify(&received, OWNER_ELIGIBLE, true, &cancel);
        // Owner fixture is local and independent; the supervisor's token
        // attests only that the exact producer test finished successfully.
        // Neither the pipe nor token grants any native runtime authority.
        let mut commit = Vec::new();
        fixture_pipe_reader("DF_SYNC_COMMIT_FD")
            .take(2)
            .read_to_end(&mut commit)
            .unwrap();
        let candidate = match (checked, commit.as_slice()) {
            (Ok(data), [0x71]) => Some(data),
            _ => None,
        };
        assert_eq!(candidate.is_some(), expect_publish);
        assert_empty(&destination);
        assert_empty(&journal_fixture);
        if let Some(data) = candidate {
            let path = journal_fixture.0.join("homecloud-restore-journal.sqlite3");
            let journal = journal::RemoteRestoreJournal::fixture_create_new(&path).unwrap();
            let receipt = publish(data, &destination, &journal, &cancel, || true).unwrap();
            assert_eq!(receipt.size_bytes, original.len() as u64);
            let final_bytes = destination.dir().read(OUTPUT).unwrap();
            assert_eq!(final_bytes, original);
            assert_eq!(digest(&final_bytes), expected.whole);
            assert!(destination.dir().symlink_metadata(PART_NAME).is_err());
            drop(journal);
            let rows = journal::RemoteRestoreJournal::fixture_read_rows(&path).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].status, "published");
        } else {
            assert_empty(&destination);
            assert_empty(&journal_fixture);
        }
        assert_source(&source, &original);
    }

    #[test]
    #[ignore = "isolated hosted pipe supervisor only"]
    fn dfu_020_verified_pipe_publishes_only_fixed_fixture() {
        consume_fixture(true);
    }

    #[test]
    #[ignore = "isolated hosted pipe supervisor only"]
    fn dfu_020_invalid_pipe_never_publishes() {
        consume_fixture(false);
    }
}

#[test]
fn p14_024_fresh_verified_retry_preserves_old_partial_and_source() {
    let mut original = vec![b'a'; FIXTURE_MAX_BLOCK_BYTES as usize];
    original.extend_from_slice(b"fresh retry tail");
    let source = source_fixture(&original);
    let observed = source.dir().read(SOURCE).unwrap();
    let expected = Expected::from_source(&observed);

    let abandoned = Fixture::new();
    let abandoned_journal = Fixture::new();
    let abandoned_path = abandoned_journal
        .0
        .join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&abandoned_path).unwrap();
    let cancel = CancellationToken::default();
    let checked = expected
        .verify(&original, OWNER_ELIGIBLE, true, &cancel)
        .unwrap();
    let dir = abandoned.dir();
    assert!(matches!(
        publish(checked, &abandoned, &journal, &cancel, || {
            if dir
                .symlink_metadata(PART_NAME)
                .is_ok_and(|meta| meta.len() >= BLOCK_BYTES as u64)
            {
                cancel.cancel();
            }
            true
        }),
        Err(RestoreFailure::OutcomeUnconfirmed)
    ));
    let old_partial = dir.read(PART_NAME).unwrap();
    assert!(!old_partial.is_empty() && old_partial.len() < original.len());
    assert_eq!(old_partial, original[..old_partial.len()]);
    assert!(dir.symlink_metadata(OUTPUT).is_err());
    drop(journal);

    // Independent owner confirmation and fresh fixture plan. No reuse of,
    // cleanup of, or authorization from the abandoned partial.
    let retry = Fixture::new();
    let retry_journal = Fixture::new();
    assert_empty(&retry);
    assert_empty(&retry_journal);
    let cancel = CancellationToken::default();
    let retry_bytes = source.dir().read(SOURCE).unwrap();
    let checked = expected
        .verify(&retry_bytes, OWNER_ELIGIBLE, true, &cancel)
        .unwrap();
    let retry_path = retry_journal.0.join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&retry_path).unwrap();
    let receipt = publish(checked, &retry, &journal, &cancel, || true).unwrap();
    assert_eq!(receipt.size_bytes, original.len() as u64);
    let published = retry.dir().read(OUTPUT).unwrap();
    assert_eq!(published, original);
    assert_eq!(digest(&published), expected.whole);
    assert!(retry.dir().symlink_metadata(PART_NAME).is_err());
    assert_eq!(dir.read(PART_NAME).unwrap(), old_partial);
    assert!(dir.symlink_metadata(OUTPUT).is_err());
    assert_source(&source, &original);
    drop(journal);

    let old_rows = journal::RemoteRestoreJournal::fixture_read_rows(&abandoned_path).unwrap();
    let new_rows = journal::RemoteRestoreJournal::fixture_read_rows(&retry_path).unwrap();
    assert_eq!(old_rows.len(), 1);
    assert_ne!(old_rows[0].status, "published");
    assert!(old_rows[0].partial_name.is_some());
    assert_eq!(new_rows.len(), 1);
    assert_eq!(new_rows[0].status, "published");
    assert_eq!(new_rows[0].copied_bytes, original.len() as u64);
    assert!(new_rows[0].partial_name.is_none());
}
