//! Deterministic capacity-fault injection on bounded, ordinary fixture files.
//! No physical exhaustion, filesystem/volume/permission changes or runtime hooks.
use super::*;
use crate::transfer::{journal::execute_with_pause, pause::PauseControl};

fn assert_reopened(
    fixture: &Fixture,
    record: &TransferRecord,
    expected_status: OperationStatus,
    expected_part: &[u8],
) {
    let name = record.partial_name.as_deref().unwrap();
    let mut names = fixture.names();
    names.sort();
    let mut expected_names = vec![name.to_owned(), "sentinel.bin".to_owned()];
    expected_names.sort();
    assert_eq!(names, expected_names);
    for _ in 0..2 {
        let observations = fixture.recovered();
        assert_eq!(observations.len(), 1);
        let observation = &observations[0];
        assert_eq!(observation.journal_id, record.id);
        assert_eq!(observation.observation, Observation::Journal);
        assert_eq!(observation.status, expected_status);
        assert_eq!(observation.observed_copied_bytes, record.copied_bytes);
        assert!(observation.manual_review_required && observation.partial_recorded);
        assert_eq!(fixture.dest.read(name).unwrap(), expected_part);
        assert_eq!(fixture.dest.read("sentinel.bin").unwrap(), b"keep fixture");
        assert!(fixture.dest.read("source.bin").is_err());
        assert_eq!(
            serde_json::to_value(fixture.journal().get(record.id).unwrap()).unwrap(),
            serde_json::to_value(record).unwrap()
        );
        let mut current_names = fixture.names();
        current_names.sort();
        assert_eq!(current_names, names);
        fixture.assert_original();
    }
}

#[test]
fn injected_storage_full_on_resume_after_a_real_block() {
    let mut f = Fixture::new();
    f.dest.write("sentinel.bin", b"keep fixture").unwrap();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let cancel = CancellationToken::default();
    let pause = PauseControl::default();
    let result = execute_with_pause(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &cancel,
        Some(&pause),
        |_, _, part| {
            let (handle, _, count) = part.expect("resume must retain the actual part");
            assert_eq!(count, BLOCK_BYTES as u64);
            assert_eq!(handle.metadata().unwrap().len(), count);
            // Simulate fresh capacity becoming unavailable after preflight
            // and after one actual block. No quota or disk settings touched.
            Err(io::Error::from(io::ErrorKind::StorageFull))
        },
        |progress| {
            if progress.copied_bytes == BLOCK_BYTES as u64 {
                pause.request(true).unwrap();
                pause.request(false).unwrap();
            }
        },
        never_publish,
        never_publish,
    )
    .unwrap();
    assert_eq!(result.status, "failed");
    assert_eq!(result.copied_bytes, BLOCK_BYTES as u64);
    assert!(result.sha256.is_none());
    assert!(result.error.as_deref().unwrap().contains("StorageFull"));
    assert!(!cancel.is_cancelled());
    drop(journal);
    assert_reopened(&f, &result, OperationStatus::Failed, &f.data[..BLOCK_BYTES]);
}

#[test]
fn injected_storage_full_at_publication_preserves_verified_part() {
    let mut f = Fixture::new();
    f.dest.write("sentinel.bin", b"keep fixture").unwrap();
    let journal = f.journal();
    let plan = f.planned(&journal);
    let id = plan.id;
    let result = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |part, _, _| {
            // Real copy and both SHA re-reads completed; verified intent
            // committed in SQLite. Inject publisher error before any rename.
            let row = journal.get(id).unwrap();
            assert_eq!(row.status, "verified");
            assert_eq!(row.copied_bytes, part.bytes);
            assert!(row.sha256.is_some());
            Err(io::Error::from(io::ErrorKind::StorageFull))
        },
    )
    .unwrap();
    assert_eq!(result.status, "verified_unpublished");
    assert_eq!(result.copied_bytes, f.data.len() as u64);
    assert!(result.sha256.as_deref().is_some_and(|s| s.len() == 64));
    assert!(result.error.as_deref().unwrap().contains("StorageFull"));
    drop(journal);
    assert_reopened(&f, &result, OperationStatus::VerifiedUnpublished, &f.data);
}
