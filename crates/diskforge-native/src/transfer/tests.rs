use super::*;
use cap_std::ambient_authority;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
const SPACE: u64 = 128 * 1024 * 1024;
struct Fixture {
    root: PathBuf,
    source: File,
    dest: Dir,
}
impl Fixture {
    fn new(data: &[u8]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-copy-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("dest")).unwrap();
        fs::write(root.join("source.bin"), data).unwrap();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        let source = dir.open("source.bin").unwrap();
        let dest = dir.open_dir("dest").unwrap();
        Self { root, source, dest }
    }
    fn source_bytes(&self) -> Vec<u8> {
        fs::read(self.root.join("source.bin")).unwrap()
    }
    fn dest_names(&self) -> Vec<String> {
        self.dest
            .entries()
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Never clean up outside our synthetic, exclusively created test directory.
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn copies_multiple_blocks_and_reports_monotone_progress() {
    let data: Vec<u8> = (0..BLOCK_BYTES * 2 + 37).map(|i| (i % 251) as u8).collect();
    let mut f = Fixture::new(&data);
    let mut progress = Vec::new();
    let result = copy_to_partial(
        &mut f.source,
        &f.dest,
        42,
        data.len() as u64,
        SPACE,
        &CancellationToken::default(),
        |p| progress.push(p),
    )
    .unwrap();
    assert_eq!(result.bytes, data.len() as u64);
    assert_eq!(result.name, ".diskforge-000000000000002a.part");
    assert_eq!(f.dest_names(), vec![result.name.clone()]);
    assert_eq!(f.dest.read(&result.name).unwrap(), data);
    assert_eq!(f.source_bytes(), data);
    assert_eq!(progress.first().unwrap().copied_bytes, 0);
    assert_eq!(progress.last().unwrap().copied_bytes, data.len() as u64);
    assert!(progress
        .windows(2)
        .all(|p| p[0].copied_bytes <= p[1].copied_bytes));
    assert!(progress
        .iter()
        .all(|p| p.total_bytes == data.len() as u64 && p.copied_bytes <= p.total_bytes));
}

#[test]
fn exclusive_creation_preserves_existing_partial() {
    let mut f = Fixture::new(b"source");
    let name = ".diskforge-0000000000000001.part";
    f.dest.write(name, b"already here").unwrap();
    let failure = copy_to_partial(
        &mut f.source,
        &f.dest,
        1,
        6,
        SPACE,
        &CancellationToken::default(),
        |_| {},
    )
    .unwrap_err();
    assert_eq!(failure.error.kind(), io::ErrorKind::AlreadyExists);
    assert!(failure.partial_name.is_none());
    assert_eq!(f.dest.read(name).unwrap(), b"already here");
    assert_eq!(f.source_bytes(), b"source");
}

#[test]
fn cancellation_retains_identifiable_partial_and_source() {
    let data = vec![3; BLOCK_BYTES * 3];
    let mut f = Fixture::new(&data);
    let cancel = CancellationToken::default();
    let failure = copy_to_partial(
        &mut f.source,
        &f.dest,
        5,
        data.len() as u64,
        SPACE,
        &cancel,
        |p| {
            if p.copied_bytes >= BLOCK_BYTES as u64 {
                cancel.cancel();
            }
        },
    )
    .unwrap_err();
    assert_eq!(failure.error.kind(), io::ErrorKind::Interrupted);
    assert_eq!(failure.copied_bytes, BLOCK_BYTES as u64);
    let name = failure.partial_name.unwrap();
    assert_eq!(f.dest.read(name).unwrap(), &data[..BLOCK_BYTES]);
    assert_eq!(f.source_bytes(), data);
}

#[test]
fn insufficient_space_incorrect_size_and_precancel_refuse_before_write() {
    let mut f = Fixture::new(b"small");
    let token = CancellationToken::default();
    let a = copy_to_partial(&mut f.source, &f.dest, 2, 5, 4, &token, |_| {}).unwrap_err();
    assert!(a.partial_name.is_none());
    let b = copy_to_partial(&mut f.source, &f.dest, 3, 4, SPACE, &token, |_| {}).unwrap_err();
    assert!(b.partial_name.is_none());
    token.cancel();
    let c = copy_to_partial(&mut f.source, &f.dest, 4, 5, SPACE, &token, |_| {}).unwrap_err();
    assert_eq!(c.error.kind(), io::ErrorKind::Interrupted);
    assert!(c.partial_name.is_none());
    assert!(f.dest_names().is_empty());
    assert_eq!(f.source_bytes(), b"small");
}

#[test]
fn empty_source_creates_empty_partial_and_rewinds() {
    let mut f = Fixture::new(b"");
    f.source.seek(SeekFrom::Start(4)).unwrap();
    let mut r = copy_to_partial(
        &mut f.source,
        &f.dest,
        6,
        0,
        SPACE,
        &CancellationToken::default(),
        |_| {},
    )
    .unwrap();
    let mut data = vec![];
    r.file.read_to_end(&mut data).unwrap();
    assert!(data.is_empty());
    assert_eq!(r.bytes, 0);
}

#[test]
fn injected_quota_failure_reports_only_accepted_bytes() {
    struct LimitedWriter {
        data: Vec<u8>,
        limit: usize,
    }
    impl Write for LimitedWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            let remaining = self.limit - self.data.len();
            if remaining == 0 {
                return Err(io::Error::from(io::ErrorKind::StorageFull));
            }
            let n = remaining.min(data.len()).min(13);
            self.data.extend_from_slice(&data[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let source = vec![8; BLOCK_BYTES + 50];
    let mut reader = &source[..];
    let mut writer = LimitedWriter {
        data: Vec::new(),
        limit: 113,
    };
    let mut copied = 0;
    let mut observed = vec![];
    let err = copy_stream(
        &mut reader,
        &mut writer,
        source.len() as u64,
        &CancellationToken::default(),
        &mut copied,
        &mut |p| observed.push(p.copied_bytes),
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::StorageFull);
    assert_eq!(copied, 113);
    assert_eq!(observed.last(), Some(&113));
    assert_eq!(writer.data, source[..113]);
}

#[test]
fn stream_refuses_short_and_grown_source_without_writing_extra_bytes() {
    let token = CancellationToken::default();
    for (source, expected, error) in [
        (&b"abc"[..], 5, io::ErrorKind::UnexpectedEof),
        (&b"abcde"[..], 3, io::ErrorKind::InvalidData),
    ] {
        let mut reader = source;
        let mut writer = Vec::new();
        let mut copied = 0;
        let failure = copy_stream(
            &mut reader,
            &mut writer,
            expected,
            &token,
            &mut copied,
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(failure.kind(), error);
        assert_eq!(copied, 3);
        assert_eq!(writer, b"abc");
    }
}

#[test]
fn verification_reads_both_handles_and_matches_known_sha256() {
    let mut f = Fixture::new(b"abc");
    let cancel = CancellationToken::default();
    let mut partial =
        copy_to_partial(&mut f.source, &f.dest, 8, 3, SPACE, &cancel, |_| {}).unwrap();
    let report = verify_partial(&mut f.source, &mut partial, &cancel).unwrap();
    assert_eq!(report.bytes, 3);
    // SHA-256("abc"), standard test vector, not computed by implementation under test.
    let actual = report
        .sha256
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(
        actual,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(f.source_bytes(), b"abc");
    assert_eq!(f.dest.read(&partial.name).unwrap(), b"abc");
}

#[test]
fn verification_refuses_same_size_different_bytes_and_keeps_source() {
    let data = vec![3; BLOCK_BYTES * 2 + 19];
    let mut f = Fixture::new(&data);
    let token = CancellationToken::default();
    let mut partial = copy_to_partial(
        &mut f.source,
        &f.dest,
        9,
        data.len() as u64,
        SPACE,
        &token,
        |_| {},
    )
    .unwrap();
    partial
        .file
        .seek(SeekFrom::Start(BLOCK_BYTES as u64 + 1))
        .unwrap();
    partial.file.write_all(&[7]).unwrap();
    partial.file.sync_all().unwrap();
    let error = verify_partial(&mut f.source, &mut partial, &token).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(f.source_bytes(), data);
    assert_eq!(f.dest_names(), vec![partial.name]);
}

#[test]
fn verification_refuses_wrong_size_and_cancelled_job() {
    let mut f = Fixture::new(b"abcd");
    let token = CancellationToken::default();
    let mut partial =
        copy_to_partial(&mut f.source, &f.dest, 10, 4, SPACE, &token, |_| {}).unwrap();
    partial.file.set_len(3).unwrap();
    assert_eq!(
        verify_partial(&mut f.source, &mut partial, &token)
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidData
    );
    token.cancel();
    assert_eq!(
        verify_partial(&mut f.source, &mut partial, &token)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    assert_eq!(f.dest.read(&partial.name).unwrap(), b"abc");
    assert_eq!(f.source_bytes(), b"abcd");
}

#[test]
fn verification_accepts_empty_file_and_rewinds_handles() {
    let mut f = Fixture::new(b"");
    let token = CancellationToken::default();
    let mut partial =
        copy_to_partial(&mut f.source, &f.dest, 11, 0, SPACE, &token, |_| {}).unwrap();
    let report = verify_partial(&mut f.source, &mut partial, &token).unwrap();
    assert_eq!(report.bytes, 0);
    let actual = report
        .sha256
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(
        actual,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(f.source.stream_position().unwrap(), 0);
    assert_eq!(partial.file.stream_position().unwrap(), 0);
}

#[test]
fn journal_records_verified_copy_and_preserves_original() {
    use super::journal::{execute_with_publisher, Journal};
    let mut f = Fixture::new(b"abc");
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let record = journal.plan("source.bin", "dest/source.bin", 3).unwrap();
    let id = record.id;
    assert_eq!(record.status, "planned");
    // Synthetic publisher: only a fixture. The Windows handle publisher has its own test.
    let result = execute_with_publisher(
        &journal,
        record,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |p, d, name| {
            assert_eq!(journal.get(id).unwrap().status, "verified");
            d.write(name, d.read(&p.name)?)?;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(result.status, "published");
    assert_eq!(result.copied_bytes, 3);
    assert_eq!(
        result.sha256.as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(journal.get(id).unwrap().status, "published");
    assert_eq!(f.dest.read("source.bin").unwrap(), b"abc");
    assert_eq!(f.source_bytes(), b"abc");
}

#[test]
fn journal_records_cancellation_and_does_not_publish() {
    use super::journal::{execute_with_publisher, Journal};
    let data = vec![3; BLOCK_BYTES * 3];
    let mut f = Fixture::new(&data);
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let record = journal
        .plan("source.bin", "dest/source.bin", data.len() as u64)
        .unwrap();
    let cancel = CancellationToken::default();
    let result = execute_with_publisher(
        &journal,
        record,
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
        |_, _, _| panic!("interrupted copy must not publish"),
    )
    .unwrap();
    assert_eq!(result.status, "interrupted");
    assert_eq!(result.copied_bytes, BLOCK_BYTES as u64);
    assert!(result.partial_name.is_some());
    assert!(f.dest.read("source.bin").is_err());
    assert_eq!(f.source_bytes(), data);
}

#[test]
fn publisher_refusal_keeps_verified_part_and_collision_untouched() {
    use super::journal::{execute_with_publisher, Journal};
    let mut f = Fixture::new(b"abc");
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let record = journal.plan("source.bin", "dest/source.bin", 3).unwrap();
    let result = execute_with_publisher(
        &journal,
        record,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, dir, name| {
            dir.write(name, b"race collision")?;
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        },
    )
    .unwrap();
    assert_eq!(result.status, "verified_unpublished");
    assert_eq!(f.dest.read("source.bin").unwrap(), b"race collision");
    assert_eq!(f.dest.read(result.partial_name.unwrap()).unwrap(), b"abc");
    assert_eq!(f.source_bytes(), b"abc");
}

#[cfg(windows)]
#[test]
fn windows_publishes_the_verified_handle_without_replacing_destination() {
    let mut f = Fixture::new(b"abc");
    let token = CancellationToken::default();
    let mut partial =
        copy_to_partial(&mut f.source, &f.dest, 13, 3, SPACE, &token, |_| {}).unwrap();
    verify_partial(&mut f.source, &mut partial, &token).unwrap();
    f.dest.write("collision.bin", b"existing").unwrap();
    assert!(windows::publish(&mut partial, &f.dest, "collision.bin").is_err());
    assert_eq!(f.dest.read("collision.bin").unwrap(), b"existing");
    windows::publish(&mut partial, &f.dest, "copy.bin").unwrap();
    assert_eq!(f.dest.read("copy.bin").unwrap(), b"abc");
    assert!(f.dest.symlink_metadata(&partial.name).is_err());
    assert_eq!(f.source_bytes(), b"abc");
}

#[test]
fn journal_refuses_unsafe_names_and_survives_reopen() {
    use super::journal::{safe_name, Journal};
    for name in [
        "../escape",
        "C:stream",
        "AUX.txt",
        "COM1",
        "trailing. ",
        ".DiskForge-123.part",
        "LPT².log",
    ] {
        assert!(!safe_name(name), "{name}");
    }
    assert!(safe_name("épreuve 1.bin"));
    let fixture = Fixture::new(b"abc");
    let path = fixture.root.join("journal.sqlite3");
    let journal = Journal::open(&path).unwrap();
    let record = journal.plan("source.bin", "dest/source.bin", 3).unwrap();
    drop(journal);
    let reopened = Journal::open(&path).unwrap();
    assert_eq!(reopened.recent().unwrap()[0].id, record.id);
    assert_eq!(reopened.get(record.id).unwrap().status, "planned");
}

#[test]
fn simulated_destination_disconnect_preserves_source_and_requires_new_copy() {
    // Real synthetic files; inject a destination I/O error after one block,
    // without disconnecting a real device or touching personal data.
    struct DisconnectWriter {
        file: File,
        remaining: usize,
    }
    impl Write for DisconnectWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "Destination débranchée (injection test)",
                ));
            }
            let count = data.len().min(self.remaining);
            let n = self.file.write(&data[..count])?;
            self.remaining -= n;
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }
    let data: Vec<u8> = (0..BLOCK_BYTES * 3 + 13).map(|i| (i % 251) as u8).collect();
    let mut f = Fixture::new(&data);
    let old_name = ".diskforge-000000000000002a.part";
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    let mut destination = DisconnectWriter {
        file: f.dest.open_with(old_name, &opts).unwrap(),
        remaining: BLOCK_BYTES,
    };
    let mut copied = 0;
    let mut seen = vec![];
    let cancel = CancellationToken::default();
    let error = copy_stream(
        &mut f.source,
        &mut destination,
        data.len() as u64,
        &cancel,
        &mut copied,
        &mut |p| seen.push(p.copied_bytes),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotConnected);
    assert_eq!(copied, BLOCK_BYTES as u64);
    assert_eq!(seen.last(), Some(&copied));
    drop(destination);
    assert_eq!(f.source_bytes(), data);
    assert_eq!(f.dest.read(old_name).unwrap(), data[..BLOCK_BYTES]);
    assert!(f.dest.read("source.bin").is_err());
    // A new plan gets a new ID: do not append to, delete or reuse the old part.
    let mut retry = copy_to_partial(
        &mut f.source,
        &f.dest,
        43,
        data.len() as u64,
        SPACE,
        &cancel,
        |_| {},
    )
    .unwrap();
    let verified = verify_partial(&mut f.source, &mut retry, &cancel).unwrap();
    assert_eq!(verified.bytes, data.len() as u64);
    assert_ne!(retry.name, old_name);
    assert_eq!(f.dest.read(old_name).unwrap(), data[..BLOCK_BYTES]);
    assert_eq!(f.dest.read(&retry.name).unwrap(), data);
    assert_eq!(f.source_bytes(), data);
}

fn check_injected_publication_outcome(
    fixture: &mut Fixture,
    expect_ambiguous: bool,
) -> (journal::TransferRecord, usize) {
    let path = fixture.root.join("history.sqlite3");
    let journal = journal::Journal::open(&path).unwrap();
    let data = fixture.source_bytes();
    let record = journal
        .plan("source.bin", "out/source.bin", data.len() as u64)
        .unwrap();
    let publish_calls = std::cell::Cell::new(0);
    let result = journal::execute_with_pause(
        &journal,
        record,
        &mut fixture.source,
        &fixture.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        None,
        |_, _, _| Ok(()),
        |_| {},
        |_, _, _| {
            if expect_ambiguous {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::AlreadyExists))
            }
        },
        |_, _, _| {
            publish_calls.set(publish_calls.get() + 1);
            Err(io::Error::other(journal::PublicationOutcomeUnknown))
        },
    )
    .unwrap();
    drop(journal);
    let reopened = journal::Journal::open(&path).unwrap();
    let recorded = reopened.get(result.id).unwrap();
    assert_eq!(recorded.status, result.status);
    assert_eq!(recorded.error, result.error);
    assert_eq!(recorded.sha256, result.sha256);
    assert_eq!(recorded.partial_name, result.partial_name);
    assert_eq!(recorded.copied_bytes, data.len() as u64);
    let part = recorded.partial_name.as_deref().unwrap();
    assert_eq!(fixture.dest_names(), [part]);
    assert_eq!(fixture.dest.read(part).unwrap(), data);
    assert_eq!(fixture.source_bytes(), data);
    let rows = reports::recent_reports(&path).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].restore_candidate);
    (recorded, publish_calls.get())
}

#[test]
fn indeterminate_publication_reopens_for_manual_review() {
    // Preserve the exclusively created QA fixture so that neither test nor
    // worker deletes or renames the files under observation.
    let mut fixture = std::mem::ManuallyDrop::new(Fixture::new(b"publication QA"));
    let (row, publish_calls) = check_injected_publication_outcome(&mut fixture, true);
    assert_eq!(publish_calls, 1);
    assert_eq!(row.status, "verified");
    assert!(row.error.unwrap().contains("Publication incertaine"));
    let snapshots =
        operations::recent_operation_observations(&fixture.root.join("history.sqlite3")).unwrap();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(
        snapshots[0].status,
        operations::OperationStatus::NeedsReview
    );
    assert!(snapshots[0].manual_review_required);
}

#[test]
fn certain_refusal_before_publication_stays_distinct() {
    let mut fixture = std::mem::ManuallyDrop::new(Fixture::new(b"publication QA"));
    let (row, publish_calls) = check_injected_publication_outcome(&mut fixture, false);
    assert_eq!(publish_calls, 0);
    assert_eq!(row.status, "verified_unpublished");
    assert!(row.error.unwrap().contains("AlreadyExists"));
    let snapshots =
        operations::recent_operation_observations(&fixture.root.join("history.sqlite3")).unwrap();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(
        snapshots[0].status,
        operations::OperationStatus::VerifiedUnpublished
    );
}

#[test]
fn disconnected_destination_at_publication_is_journaled_and_source_is_preserved() {
    use super::journal::{execute_with_publisher, Journal};
    let mut f = Fixture::new(b"fixture de transfert");
    let expected = f.source_bytes();
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let record = journal
        .plan("source.bin", "dest/source.bin", expected.len() as u64)
        .unwrap();
    let id = record.id;
    let outcome = execute_with_publisher(
        &journal,
        record,
        &mut f.source,
        &f.dest,
        "source.bin",
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, _, _| {
            Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "Destination débranchée (injection test)",
            ))
        },
    )
    .unwrap();
    assert_eq!(outcome.status, "verified_unpublished");
    assert!(outcome.error.as_deref().unwrap().contains("NotConnected"));
    assert!(outcome.sha256.is_some());
    assert_eq!(journal.get(id).unwrap().status, "verified_unpublished");
    assert!(f.dest.read("source.bin").is_err());
    assert_eq!(
        f.dest.read(outcome.partial_name.unwrap()).unwrap(),
        expected
    );
    assert_eq!(f.source_bytes(), expected);
}

#[test]
fn ambiguous_unicode_in_any_path_component_refused() {
    for c in [
        '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
        '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{2028}', '\u{2029}', '\n',
    ] {
        assert!(!journal::safe_name(&format!("file{c}.txt")));
        assert!(!journal::safe_display_path(&PathBuf::from(format!(
            "folder{c}/file.txt"
        ))));
    }
    assert!(journal::safe_name("été.txt"));
    assert!(journal::safe_display_path(&PathBuf::from(
        "dossier été/file.txt"
    )));
}

#[cfg(unix)]
#[test]
fn existing_partial_and_final_symlinks_refused_without_modifying_target() {
    let mut f = Fixture::new(b"source");
    let sentinel = f.root.join("sentinel");
    fs::write(&sentinel, b"keep").unwrap();
    let part = ".diskforge-000000000000002a.part";
    std::os::unix::fs::symlink(&sentinel, f.root.join("dest").join(part)).unwrap();
    assert!(copy_to_partial(
        &mut f.source,
        &f.dest,
        42,
        6,
        SPACE,
        &CancellationToken::default(),
        |_| {}
    )
    .is_err());
    std::os::unix::fs::symlink(&sentinel, f.root.join("dest/final.txt")).unwrap();
    assert!(journal::require_absent(&f.dest, "final.txt").is_err());
    assert_eq!(fs::read(sentinel).unwrap(), b"keep");
}

#[test]
fn distinct_name_candidate_never_overwrites_or_truncates() {
    use super::session::choose_distinct_name;
    let f = Fixture::new(b"first");
    f.dest.write("source.bin", b"existing original").unwrap();
    f.dest
        .write("source - copie distincte 001.bin", b"previous copy")
        .unwrap();
    let candidate = choose_distinct_name(&f.dest, "source.bin").unwrap();
    assert_eq!(candidate, "source - copie distincte 002.bin");
    assert_eq!(f.dest.read("source.bin").unwrap(), b"existing original");
    assert_eq!(
        f.dest.read("source - copie distincte 001.bin").unwrap(),
        b"previous copy"
    );
    assert_eq!(f.source_bytes(), b"first");
    assert_eq!(
        choose_distinct_name(&f.dest, "épreuve.tar.gz").unwrap(),
        "épreuve.tar - copie distincte 001.gz"
    );
    assert!(choose_distinct_name(&f.dest, "CON.txt").is_err());
    assert!(choose_distinct_name(&f.dest, &format!("{}.txt", "x".repeat(240))).is_err());
    assert!(choose_distinct_name(&f.dest, "../escape").is_err());
    for i in 2..=100 {
        f.dest
            .write(format!("source - copie distincte {i:03}.bin"), b"occupied")
            .unwrap();
    }
    assert!(choose_distinct_name(&f.dest, "source.bin").is_err());
    assert_eq!(f.dest_names().len(), 101);
}

#[test]
fn common_worker_rejects_late_collision_at_the_exact_distinct_target() {
    use super::{
        journal::{execute_with_publisher, Journal},
        session::choose_distinct_name,
    };
    let mut f = Fixture::new(b"abc");
    let name = choose_distinct_name(&f.dest, "source.bin").unwrap();
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let record = journal
        .plan("source.bin", &format!("dest/{name}"), 3)
        .unwrap();
    f.dest.write(&name, b"late collision").unwrap();
    let result = execute_with_publisher(
        &journal,
        record,
        &mut f.source,
        &f.dest,
        &name,
        SPACE,
        &CancellationToken::default(),
        |_| {},
        |_, _, _| panic!("Collision must not publish"),
    )
    .unwrap();
    assert_eq!(result.status, "failed");
    assert_eq!(f.dest.read(&name).unwrap(), b"late collision");
    assert_eq!(f.dest_names().len(), 1, "no auto retry or second name");
    assert_eq!(f.source_bytes(), b"abc");
}

#[test]
fn budgeted_preflight_refusal_and_multiblock_copy_use_shared_journal() {
    use super::journal::{execute_with_publisher, fail_preflight, Journal};
    let data: Vec<u8> = (0..BLOCK_BYTES * 4 + 17).map(|i| (i % 251) as u8).collect();
    let mut f = Fixture::new(&data);
    let size = data.len() as u64;
    let quota = BackupQuota::from_mib(64).unwrap();
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    assert!(quota.check_capacity(size, size + SPACE_MARGIN - 1).is_err());
    let plan = journal
        .plan_with_origin(
            "source.bin",
            "dest/refused.bin",
            size,
            TransferOrigin::SyncForgeDistinct,
        )
        .unwrap();
    let refused = fail_preflight(&journal, plan, "capacité insuffisante", false).unwrap();
    assert_eq!(refused.status, "failed");
    assert_eq!(refused.copied_bytes, 0);
    assert!(refused.partial_name.is_none());
    assert!(f.dest_names().is_empty());
    assert!(fail_preflight(&journal, refused, "double", false).is_err());
    let plan = journal
        .plan_with_origin(
            "source.bin",
            "dest/cancel-before.bin",
            size,
            TransferOrigin::SyncForgeDistinct,
        )
        .unwrap();
    let result = fail_preflight(&journal, plan, "annulé avant écriture", true).unwrap();
    assert_eq!(result.status, "interrupted");
    assert_eq!(result.copied_bytes, 0);
    assert!(result.partial_name.is_none());
    assert!(f.dest_names().is_empty());
    quota.check_capacity(size, SPACE).unwrap();
    let plan = journal
        .plan_with_origin(
            "source.bin",
            "dest/full.bin",
            size,
            TransferOrigin::SyncForgeDistinct,
        )
        .unwrap();
    let result = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "full.bin",
        SPACE,
        &CancellationToken::default(),
        |p| assert!(p.copied_bytes <= size && p.copied_bytes <= quota.bytes()),
        |part, dir, name| {
            let mut out = dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
            out.write_all(&dir.read(&part.name)?)
        },
    )
    .unwrap();
    assert_eq!(result.status, "published");
    assert_eq!(result.copied_bytes, size);
    assert!(result.sha256.is_some());
    assert_eq!(f.dest.read("full.bin").unwrap(), data);
    let cancel = CancellationToken::default();
    let plan = journal
        .plan_with_origin(
            "source.bin",
            "dest/interrupted.bin",
            size,
            TransferOrigin::SyncForgeDistinct,
        )
        .unwrap();
    let result = execute_with_publisher(
        &journal,
        plan,
        &mut f.source,
        &f.dest,
        "interrupted.bin",
        SPACE,
        &cancel,
        |p| {
            if p.copied_bytes >= BLOCK_BYTES as u64 {
                cancel.cancel();
            }
        },
        |_, _, _| panic!("interrupted budgeted copy must not publish"),
    )
    .unwrap();
    assert_eq!(result.status, "interrupted");
    assert!(result.copied_bytes <= size);
    assert!(result.partial_name.is_some());
    assert!(f.dest.read("interrupted.bin").is_err());
    assert_eq!(f.dest.read("full.bin").unwrap(), data);
    assert_eq!(f.source_bytes(), data);
}

#[cfg(windows)]
#[test]
fn windows_backup_quota_refuses_before_creating_any_destination() {
    let f = Fixture::new(b"small");
    let source = f.root.join("oversized.bin");
    let oversized = fs::File::create(&source).unwrap();
    oversized.set_len(64 * 1024 * 1024 + 1).unwrap();
    drop(oversized);
    let result = prepare_sync_backup_with_quota(
        source.clone(),
        f.root.join("dest"),
        BackupQuota::from_mib(64).unwrap(),
    );
    assert_eq!(result.err().unwrap(), "Quota de sauvegarde dépassé.");
    assert!(f.dest_names().is_empty());
    assert_eq!(fs::metadata(source).unwrap().len(), 64 * 1024 * 1024 + 1);
}

#[cfg(windows)]
#[test]
fn windows_distinct_copies_publish_two_versions_and_refuse_changed_target() {
    use std::time::{Duration, Instant};
    let f = Fixture::new(b"first version");
    let root = f.root.canonicalize().unwrap();
    fs::create_dir(root.join("other")).unwrap();
    fs::write(root.join("other/source.bin"), b"second version").unwrap();
    let dest = root.join("dest");
    let journal = root.join("distinct-journal.sqlite3");
    fs::write(dest.join("source.bin"), b"keep original").unwrap();
    fs::write(dest.join("source - copie distincte 001.bin"), b"keep prior").unwrap();
    let state = NativeTransferState::default();
    for (source, index, expected) in [
        (root.join("source.bin"), 2, b"first version".as_slice()),
        (
            root.join("other/source.bin"),
            3,
            b"second version".as_slice(),
        ),
    ] {
        let plan = prepare_distinct_transfer(source.clone(), dest.clone()).unwrap();
        let name = format!("source - copie distincte {index:03}.bin");
        assert!(plan.preview().contains(&name));
        let started = state
            .begin_selection()
            .unwrap()
            .start(plan, &journal)
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let done = loop {
            let record = state.snapshot().unwrap().unwrap();
            if !matches!(record.status.as_str(), "planned" | "copying" | "verified") {
                break record;
            }
            assert!(Instant::now() < deadline, "native transfer timeout");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(done.id, started.id);
        assert_eq!(done.status, "published", "{:?}", done.error);
        assert!(done.sha256.is_some());
        assert_eq!(fs::read(dest.join(&name)).unwrap(), expected);
        assert_eq!(fs::read(source).unwrap(), expected);
    }
    let late = prepare_distinct_transfer(root.join("source.bin"), dest.clone()).unwrap();
    let target = dest.join("source - copie distincte 004.bin");
    assert!(late.preview().contains("004.bin"));
    fs::write(&target, b"keep late arrival").unwrap();
    assert!(state
        .begin_selection()
        .unwrap()
        .start(late, &journal)
        .is_err());
    assert_eq!(recent_transfers(&journal).unwrap().len(), 2);
    assert_eq!(fs::read(&target).unwrap(), b"keep late arrival");
    assert_eq!(fs::read(dest.join("source.bin")).unwrap(), b"keep original");
    assert_eq!(
        fs::read(dest.join("source - copie distincte 001.bin")).unwrap(),
        b"keep prior"
    );
    assert!(!dest.join("source - copie distincte 005.bin").exists());
}

fn wait_for_pause(control: &super::pause::PauseControl) {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    loop {
        if control.phase().unwrap() == TransferPhase::Paused {
            return;
        }
        assert!(
            now.elapsed() < Duration::from_secs(10),
            "worker did not acknowledge a pause at a block checkpoint"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn same_session_pause_resumes_verified_fixture_and_revalidates_exact_handles() {
    use super::{
        journal::{execute_with_pause, Journal},
        pause::PauseControl,
    };
    use std::{sync::Arc, time::Duration};
    let data: Vec<u8> = (0..BLOCK_BYTES * 4 + 17).map(|i| (i % 251) as u8).collect();
    let f = Fixture::new(&data);
    let root = f.root.clone();
    let gate = PauseControl::test_limit(Duration::from_secs(20));
    let worker_gate = gate.clone();
    let checks = Arc::new(AtomicU64::new(0));
    let worker_checks = checks.clone();
    let worker = std::thread::spawn(move || {
        let mut f = f;
        let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let size = f.source.metadata().unwrap().len();
        let row = journal.plan("source.bin", "dest/out.bin", size).unwrap();
        let cancel = CancellationToken::default();
        let mut requested = false;
        let done = execute_with_pause(
            &journal,
            row,
            &mut f.source,
            &f.dest,
            "out.bin",
            SPACE,
            &cancel,
            Some(&worker_gate),
            |src, _dir, part| {
                worker_checks.fetch_add(1, Ordering::Relaxed);
                assert_eq!(src.metadata()?.len(), size);
                let (partial, _name, count) = part.expect("resume must retain exact opened part");
                assert_eq!(count, BLOCK_BYTES as u64);
                assert_eq!(partial.metadata()?.len(), count);
                Ok(())
            },
            |progress| {
                if !requested && progress.copied_bytes == BLOCK_BYTES as u64 {
                    requested = true;
                    worker_gate.request(true).unwrap();
                }
            },
            |_, _, _| Ok(()),
            |part, dir, name| {
                let mut out =
                    dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
                out.write_all(&dir.read(&part.name)?)
            },
        )
        .unwrap();
        (f, done)
    });
    wait_for_pause(&gate);
    let partial = root.join("dest/.diskforge-0000000000000001.part");
    assert_eq!(fs::metadata(&partial).unwrap().len(), BLOCK_BYTES as u64);
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(
        fs::metadata(&partial).unwrap().len(),
        BLOCK_BYTES as u64,
        "progress is actually frozen"
    );
    assert!(!root.join("dest/out.bin").exists());
    gate.request(false).unwrap();
    let (f, done) = worker.join().unwrap();
    assert_eq!(done.status, "published");
    assert_eq!(done.copied_bytes, data.len() as u64);
    assert_eq!(checks.load(Ordering::Relaxed), 1);
    assert!(done.sha256.is_some());
    assert_eq!(f.dest.read("out.bin").unwrap(), data);
    assert_eq!(f.source_bytes(), data);
    assert_eq!(gate.phase().unwrap(), TransferPhase::Publishing);
    assert!(
        gate.request(true).is_err(),
        "no pause during verification/publication"
    );
}

#[test]
fn pause_timeout_interrupts_without_publication_or_deleting_partial() {
    use super::{
        journal::{execute_with_pause, Journal},
        pause::PauseControl,
    };
    use std::time::Duration;
    let data = vec![5; BLOCK_BYTES * 3];
    let mut f = Fixture::new(&data);
    let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let row = journal
        .plan("source.bin", "dest/out.bin", data.len() as u64)
        .unwrap();
    let gate = PauseControl::test_limit(Duration::from_millis(80));
    let cancel = CancellationToken::default();
    let result = execute_with_pause(
        &journal,
        row,
        &mut f.source,
        &f.dest,
        "out.bin",
        SPACE,
        &cancel,
        Some(&gate),
        |_, _, _| panic!("expired pause must never resume"),
        |p| {
            if p.copied_bytes == BLOCK_BYTES as u64 {
                gate.request(true).unwrap();
            }
        },
        |_, _, _| Ok(()),
        |_, _, _| panic!("expired pause must never publish"),
    )
    .unwrap();
    assert_eq!(gate.phase().unwrap(), TransferPhase::PauseExpired);
    assert_eq!(result.status, "interrupted");
    assert_eq!(result.copied_bytes, BLOCK_BYTES as u64);
    assert!(result.error.unwrap().contains("Pause cumulée expirée"));
    assert!(result.partial_name.is_some());
    assert!(f.dest.read("out.bin").is_err());
    assert_eq!(f.source_bytes(), data);
}
#[test]
fn cancel_during_pause_wakes_the_actual_worker_and_resume_refusal_keeps_partial() {
    use super::{
        journal::{execute_with_pause, Journal},
        pause::PauseControl,
    };
    use std::time::Duration;
    for cancel_case in [true, false] {
        let data = vec![8; BLOCK_BYTES * 3];
        let f = Fixture::new(&data);
        let gate = PauseControl::test_limit(Duration::from_secs(20));
        let worker_gate = gate.clone();
        let cancel = CancellationToken::default();
        let worker_cancel = cancel.clone();
        let worker = std::thread::spawn(move || {
            let mut f = f;
            let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
            let size = f.source.metadata().unwrap().len();
            let row = journal.plan("source.bin", "dest/out.bin", size).unwrap();
            let done = execute_with_pause(
                &journal,
                row,
                &mut f.source,
                &f.dest,
                "out.bin",
                SPACE,
                &worker_cancel,
                Some(&worker_gate),
                |_, _, _| {
                    Err(io::Error::other(
                        "Identité de fixture changée pendant la pause.",
                    ))
                },
                |p| {
                    if p.copied_bytes == BLOCK_BYTES as u64 {
                        worker_gate.request(true).unwrap();
                    }
                },
                |_, _, _| Ok(()),
                |_, _, _| panic!("cancel/refused resume cannot publish"),
            )
            .unwrap();
            (f, done)
        });
        wait_for_pause(&gate);
        if cancel_case {
            gate.cancel(&cancel).unwrap();
        } else {
            gate.request(false).unwrap();
        }
        let (f, done) = worker.join().unwrap();
        assert_eq!(
            done.status,
            if cancel_case { "interrupted" } else { "failed" }
        );
        assert_eq!(done.copied_bytes, BLOCK_BYTES as u64);
        assert!(done.partial_name.is_some());
        assert!(f.dest.read("out.bin").is_err());
        assert_eq!(f.source_bytes(), data);
    }
}

#[test]
fn cancel_publication_barrier_refuses_race_in_both_orders() {
    use super::{
        journal::{execute_with_pause, Journal},
        pause::PauseControl,
    };
    for before_publication in [true, false] {
        let mut f = Fixture::new(b"proof");
        let journal = Journal::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let row = journal.plan("source.bin", "dest/out.bin", 5).unwrap();
        let gate = PauseControl::default();
        let cancel = CancellationToken::default();
        let result = execute_with_pause(
            &journal,
            row,
            &mut f.source,
            &f.dest,
            "out.bin",
            SPACE,
            &cancel,
            Some(&gate),
            |_, _, _| Ok(()),
            |_| {},
            |_, _, _| {
                if before_publication {
                    // Simulate cancellation during destination/part preflight,
                    // AFTER the journal's initial cancellation check.
                    gate.cancel(&cancel).map_err(io::Error::other)?;
                }
                Ok(())
            },
            |part, dir, name| {
                assert!(
                    !before_publication,
                    "accepted cancellation must never call publisher"
                );
                assert_eq!(gate.phase().unwrap(), TransferPhase::Publishing);
                assert!(
                    gate.cancel(&cancel).is_err(),
                    "engaged publication cannot falsely accept cancel"
                );
                assert!(!cancel.is_cancelled());
                let mut out =
                    dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
                out.write_all(&dir.read(&part.name)?)
            },
        )
        .unwrap();
        if before_publication {
            assert_eq!(result.status, "interrupted");
            assert!(f.dest.read("out.bin").is_err());
            assert!(result.partial_name.is_some());
        } else {
            assert_eq!(result.status, "published");
            assert_eq!(f.dest.read("out.bin").unwrap(), b"proof");
        }
        assert_eq!(f.source_bytes(), b"proof");
    }
}

#[cfg(windows)]
#[test]
fn windows_queue_dispatches_two_verified_copies_and_never_implicitly_starts_pending() {
    use super::queue::{NativeCopyQueue, QueuePhase};
    use std::time::{Duration, Instant};
    let fixture = Fixture::new(b"queue source one");
    let root = fixture.root.canonicalize().unwrap();
    let dest = root.join("dest");
    let journal = root.join("queue-journal.sqlite3");
    for name in ["second", "cancelled", "declined", "collision", "revoked"] {
        fs::write(root.join(format!("{name}.bin")), name.as_bytes()).unwrap();
    }
    let state = NativeTransferState::default();
    let mut queue = NativeCopyQueue::new(state.clone());
    let mut ids = Vec::new();
    for name in [
        "source",
        "second",
        "cancelled",
        "declined",
        "collision",
        "revoked",
    ] {
        ids.push(
            queue
                .enqueue_selected_copy(
                    prepare_transfer(root.join(format!("{name}.bin")), dest.clone()).unwrap(),
                )
                .unwrap(),
        );
    }
    assert_eq!(queue.snapshots().unwrap().len(), 6);
    assert!(queue
        .snapshots()
        .unwrap()
        .iter()
        .all(|row| row.phase == QueuePhase::WaitingForConfirmation && row.copied_bytes == Some(0)));
    assert!(fixture.dest_names().is_empty());
    assert!(!journal.exists());
    queue.cancel(ids[2]).unwrap();
    assert!(queue.cancel(ids[2]).is_err());
    let busy = state.begin_selection().unwrap();
    assert!(queue
        .dispatch_next_with_native_confirmation(&journal, |_| panic!("busy owner must not prompt"))
        .is_err());
    drop(busy);
    for (index, name, data) in [
        (0, "source.bin", b"queue source one".as_slice()),
        (1, "second.bin", b"second".as_slice()),
    ] {
        assert!(!dest.join(name).exists());
        let started = queue
            .dispatch_next_with_native_confirmation(&journal, |preview| {
                assert!(preview.contains(name));
                true // fixture-only trusted-native callback, not a renderer bool
            })
            .unwrap()
            .unwrap();
        assert_eq!(started.id, ids[index]);
        assert_eq!(started.phase, QueuePhase::Running);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let rows = queue.snapshots().unwrap();
            let current = rows.iter().find(|row| row.id == started.id).unwrap();
            if current.phase == QueuePhase::CopyPublished {
                assert_eq!(current.copied_bytes, Some(data.len() as u64));
                break;
            }
            assert_eq!(current.phase, QueuePhase::Running);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(fs::read(dest.join(name)).unwrap(), data);
        assert_eq!(fs::read(root.join(name)).unwrap(), data);
        assert!(queue.cancel(started.id).is_err()); // no undo of published copy
    }
    let declined = queue
        .dispatch_next_with_native_confirmation(&journal, |_| false)
        .unwrap()
        .unwrap();
    assert_eq!(declined.id, ids[3]);
    assert_eq!(declined.phase, QueuePhase::Declined);
    fs::write(dest.join("collision.bin"), b"keep collision").unwrap();
    let refused = queue
        .dispatch_next_with_native_confirmation(&journal, |_| true)
        .unwrap()
        .unwrap();
    assert_eq!(refused.id, ids[4]);
    assert_eq!(refused.phase, QueuePhase::Refused);
    queue.revoke_pending();
    assert!(queue
        .dispatch_next_with_native_confirmation(&journal, |_| panic!("revoked must not prompt"))
        .unwrap()
        .is_none());
    assert!(!dest.join("cancelled.bin").exists());
    assert!(!dest.join("declined.bin").exists());
    assert!(!dest.join("revoked.bin").exists());
    assert_eq!(
        fs::read(dest.join("collision.bin")).unwrap(),
        b"keep collision"
    );
    assert_eq!(recent_transfers(&journal).unwrap().len(), 2);
    for name in ["cancelled", "declined", "collision", "revoked"] {
        assert_eq!(
            fs::read(root.join(format!("{name}.bin"))).unwrap(),
            name.as_bytes()
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_queue_owner_revokes_modal_and_pending_on_reload_without_undo() {
    use super::queue::{
        owner::{Action, QueueOwner},
        QueuePhase,
    };
    use std::time::{Duration, Instant};
    let fixture = Fixture::new(b"owner source");
    let root = fixture.root.canonicalize().unwrap();
    let dest = root.join("dest");
    let journal = root.join("queue-owner-journal.sqlite3");
    fs::write(root.join("another.bin"), b"another").unwrap();
    let state = NativeTransferState::default();
    let owner = QueueOwner::new(state.clone());
    owner.page_load("main", true, true);
    let add = |name: &str| {
        let seen = owner.snapshot(true).unwrap();
        owner
            .begin(true, seen.epoch, seen.revision, Action::Pick)
            .unwrap()
            .enqueue(
                prepare_transfer(root.join(name), dest.clone()).unwrap(),
                true,
            )
            .unwrap()
    };
    let _ = add("source.bin");
    let seen = add("another.bin");
    let first = seen
        .rows
        .iter()
        .find(|r| r.phase == QueuePhase::WaitingForConfirmation)
        .unwrap()
        .id
        .get();
    let other = seen.rows.last().unwrap().id.get();
    assert!(owner
        .begin(true, seen.epoch, seen.revision, Action::Dispatch(other))
        .is_err());
    let seen = owner.snapshot(true).unwrap();
    let lease = owner
        .begin(true, seen.epoch, seen.revision, Action::Dispatch(first))
        .unwrap();
    assert!(lease
        .dispatch(
            &journal,
            true,
            |_| {
                // Represents the native page-load callbacks occurring during a modal.
                owner.page_load("main", false, true);
                owner.page_load("main", true, true);
                true
            },
            || true
        )
        .is_err());
    assert!(!journal.exists());
    assert!(fixture.dest_names().is_empty());
    let new = owner.snapshot(true).unwrap();
    assert_ne!(seen.epoch, new.epoch);
    assert!(!new
        .rows
        .iter()
        .any(|r| r.phase == QueuePhase::WaitingForConfirmation));
    assert!(owner
        .begin(true, seen.epoch, seen.revision, Action::Pick)
        .is_err());

    let seen = add("source.bin");
    let first = seen.rows.last().unwrap().id.get();
    let view = owner
        .begin(true, seen.epoch, seen.revision, Action::Cancel(first))
        .unwrap()
        .cancel(true)
        .unwrap();
    assert!(view
        .rows
        .iter()
        .any(|r| r.id.get() == first && r.phase == QueuePhase::CancelledBeforeStart));
    assert!(owner
        .begin(true, seen.epoch, seen.revision, Action::Cancel(first))
        .is_err());
    let seen = add("source.bin");
    let first = seen.rows.last().unwrap().id.get();
    let view = owner
        .begin(true, seen.epoch, seen.revision, Action::Dispatch(first))
        .unwrap()
        .dispatch(&journal, true, |_| false, || true)
        .unwrap();
    assert!(view
        .rows
        .iter()
        .any(|r| r.id.get() == first && r.phase == QueuePhase::Declined));
    assert!(!journal.exists());

    let _ = add("source.bin");
    let seen = add("another.bin");
    let first = seen
        .rows
        .iter()
        .find(|r| r.phase == QueuePhase::WaitingForConfirmation)
        .unwrap()
        .id
        .get();
    owner
        .begin(true, seen.epoch, seen.revision, Action::Dispatch(first))
        .unwrap()
        .dispatch(&journal, true, |_| true, || true)
        .unwrap();
    // Reload invalidates only pending authority; it must not cancel an already
    // committed job nor implicitly dispatch the other selection.
    owner.page_load("main", false, true);
    owner.page_load("main", true, true);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let seen = owner.snapshot(true).unwrap();
        assert!(!seen
            .rows
            .iter()
            .any(|r| r.phase == QueuePhase::WaitingForConfirmation));
        let current = seen.rows.iter().find(|r| r.id.get() == first).unwrap();
        if current.phase == QueuePhase::CopyPublished {
            break;
        }
        assert_eq!(current.phase, QueuePhase::Running);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read(dest.join("source.bin")).unwrap(), b"owner source");
    assert_eq!(fs::read(root.join("source.bin")).unwrap(), b"owner source");
    assert!(!dest.join("another.bin").exists());
    let seen = add("another.bin");
    let id = seen.rows.last().unwrap().id.get();
    fs::write(dest.join("another.bin"), b"collision witness").unwrap();
    let view = owner
        .begin(true, seen.epoch, seen.revision, Action::Dispatch(id))
        .unwrap()
        .dispatch(&journal, true, |_| true, || true)
        .unwrap();
    assert!(view
        .rows
        .iter()
        .any(|r| r.id.get() == id && r.phase == QueuePhase::Refused));
    assert_eq!(
        fs::read(dest.join("another.bin")).unwrap(),
        b"collision witness"
    );
    assert_eq!(fs::read(root.join("another.bin")).unwrap(), b"another");
    assert_eq!(recent_transfers(&journal).unwrap().len(), 1);
    owner.close("main");
    assert!(owner.snapshot(true).is_err());
}

#[test]
fn scheduled_copy_uses_real_worker_throttle_and_verifies_fixture_bytes() {
    let source = vec![0x71; BLOCK_BYTES * 3];
    let mut f = Fixture::new(&source);
    let cancel = CancellationToken::default();
    let pause = pause::PauseControl::with_copy_rate(1024 * 1024);
    let expected_hash =
        scheduled_backup::snapshot_digest(&mut f.source, source.len() as u64, &cancel).unwrap();
    let started = std::time::Instant::now();
    let mut partial = copy_to_partial_controlled(
        &mut f.source,
        &f.dest,
        77,
        source.len() as u64,
        SPACE,
        &cancel,
        Some(&pause),
        |_, _, _| Ok(()),
        |_| {},
    )
    .unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_nanos(187_500_000));
    let proof = verify_partial(&mut f.source, &mut partial, &cancel).unwrap();
    assert_eq!(proof.sha256, expected_hash);
    assert_eq!(f.dest.read(&partial.name).unwrap(), source);
    assert_eq!(f.source_bytes(), source);
    assert_eq!(f.dest_names(), vec![partial.name]);
}

#[test]
fn scheduled_copy_cancellation_during_throttle_never_completes() {
    let source = vec![0xFB; BLOCK_BYTES * 2];
    let mut f = Fixture::new(&source);
    let cancel = CancellationToken::default();
    let pause = pause::PauseControl::with_copy_rate(1024 * 1024);
    let signal = cancel.clone();
    let failure = copy_to_partial_controlled(
        &mut f.source,
        &f.dest,
        78,
        source.len() as u64,
        SPACE,
        &cancel,
        Some(&pause),
        |_, _, _| Ok(()),
        |p| {
            if p.copied_bytes == BLOCK_BYTES as u64 {
                pause.cancel(&signal).unwrap();
            }
        },
    )
    .unwrap_err();
    assert_eq!(failure.copied_bytes, BLOCK_BYTES as u64);
    assert!(cancel.is_cancelled());
    assert_eq!(f.source_bytes(), source);
    assert!(f.dest_names().iter().all(|n| n.ends_with(".part")));
}

#[cfg(windows)]
mod scheduled_backup_ntfs {
    use super::*;
    use crate::transfer::{
        scheduled_backup::{
            choose_confirm_and_schedule_backup_native, prepare_scheduled_backup,
            BackupScheduleControl,
        },
        sync_schedule::{NativeScheduleState, ScheduleOptions},
    };
    use std::{
        path::Path,
        time::{Duration, Instant},
    };

    // Trusted fixture actor: this checks the actual native preview for the exact
    // synthetic paths/name and runs the existing Rust permit only when matched.
    // No renderer boolean, real dialog, account, personal path or production IPC.
    fn confirm_fixture(
        preview: &str,
        source: &Path,
        expected_destination: &Path,
        delay_seconds: u64,
        quota_mib: u32,
    ) -> bool {
        assert!(preview.contains(source.to_str().unwrap()));
        assert!(preview.contains(expected_destination.to_str().unwrap()));
        assert!(preview.contains(&format!("après {delay_seconds} secondes actives")));
        assert!(preview.contains("1 Mio/s"));
        assert!(preview.contains("Aucun écrasement"));
        assert!(preview.contains(&format!("Quota choisi : {quota_mib} Mio")));
        assert!(preview.contains("plafond effectif par fichier : 64 Mio"));
        true
    }

    fn await_terminal(state: &NativeTransferState, id: u64) -> TransferSnapshot {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let record = state.snapshot().unwrap().unwrap();
            assert_eq!(record.id, id);
            if !matches!(record.status.as_str(), "planned" | "copying" | "verified") {
                return record;
            }
            assert!(Instant::now() < deadline, "native scheduled backup timeout");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn windows_scheduled_backup_wait_pauses_then_publishes_verified_distinct_copy() {
        let data = vec![0x71; BLOCK_BYTES * 3];
        let f = Fixture::new(&data);
        let root = f.root.canonicalize().unwrap();
        let source = root.join("source.bin");
        let dest = root.join("dest");
        let previous = dest.join("source - copie distincte 001.bin");
        fs::write(&previous, b"preserve prior version").unwrap();
        let target = dest.join("source - copie distincte 002.bin");
        let journal = root.join("scheduled-journal.sqlite3");
        let state = NativeTransferState::default();
        let scheduler = NativeScheduleState::default();
        let control = BackupScheduleControl::default();
        let worker_state = state.clone();
        let worker_scheduler = scheduler.clone();
        let worker_control = control.clone();
        let worker_journal = journal.clone();
        let worker_source = source.clone();
        let worker_target = target.clone();
        let started_at = Instant::now();
        let waiting = std::thread::spawn(move || {
            choose_confirm_and_schedule_backup_native(
                &worker_state,
                &worker_scheduler,
                &worker_journal,
                &worker_control,
                BackupQuota::from_mib(64).unwrap(),
                ScheduleOptions::new(15, 1).unwrap(),
                || Ok(Some(worker_source.clone())),
                || Ok(Some(dest)),
                |preview| {
                    // A competing write-access open must fail while the native
                    // source handle freezes identity/content. No write requested.
                    assert!(fs::OpenOptions::new()
                        .write(true)
                        .open(&worker_source)
                        .is_err());
                    confirm_fixture(preview, &worker_source, &worker_target, 15, 64)
                },
            )
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if scheduler.set_paused(true).is_ok() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "native wait never became pausable"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let paused_at = Instant::now();
        std::thread::sleep(Duration::from_millis(150));
        assert!(state.begin_selection().is_err());
        assert!(state.snapshot().unwrap().is_none());
        assert!(!journal.exists());
        assert!(!target.exists());
        assert_eq!(f.dest_names().len(), 1);
        let pause_duration = paused_at.elapsed();
        scheduler.set_paused(false).unwrap();
        let started = waiting.join().unwrap().unwrap().unwrap();
        assert!(started_at.elapsed() >= Duration::from_secs(15) + pause_duration);
        let done = await_terminal(&state, started.id);
        let expected = Sha256::digest(&data);
        let expected_hex: String = expected.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(done.status, "published", "{:?}", done.error);
        assert_eq!(done.sha256.as_deref(), Some(expected_hex.as_str()));
        assert_eq!(done.copied_bytes, data.len() as u64);
        assert_eq!(done.total_bytes, data.len() as u64);
        assert_eq!(done.origin, TransferOrigin::SyncForgeDistinct);
        assert!(done.partial_name.is_none());
        assert_eq!(fs::read(&target).unwrap(), data);
        assert_eq!(fs::read(&source).unwrap(), data);
        assert_eq!(fs::read(&previous).unwrap(), b"preserve prior version");
        assert_eq!(f.dest_names().len(), 2);
        let rows = recent_transfers(&journal).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, done.id);
        assert_eq!(rows[0].status, "published");
        assert_eq!(rows[0].sha256.as_deref(), Some(expected_hex.as_str()));
        assert_eq!(rows[0].source, source.to_str().unwrap());
        assert_eq!(rows[0].destination, target.to_str().unwrap());
        assert!(control.cancel().is_err()); // publication isn't reversible
        assert!(state.begin_selection().is_ok());
    }

    #[test]
    fn windows_scheduled_backup_wait_cancel_never_dispatches() {
        let f = Fixture::new(b"scheduled cancellation fixture");
        let root = f.root.canonicalize().unwrap();
        let source = root.join("source.bin");
        let dest = root.join("dest");
        let target = dest.join("source - copie distincte 001.bin");
        let journal = root.join("scheduled-cancel-journal.sqlite3");
        let state = NativeTransferState::default();
        let scheduler = NativeScheduleState::default();
        let control = BackupScheduleControl::default();
        let permit = state.begin_selection().unwrap();
        let plan = prepare_scheduled_backup(
            source.clone(),
            dest,
            BackupQuota::from_mib(64).unwrap(),
            ScheduleOptions::new(15, 1).unwrap(),
            &CancellationToken::default(),
        )
        .unwrap();
        let worker_control = control.clone();
        let worker_journal = journal.clone();
        let worker_source = source.clone();
        let worker_target = target.clone();
        let waiting = std::thread::spawn(move || {
            plan.confirm_and_wait(
                permit,
                &scheduler,
                &worker_journal,
                &worker_control,
                |preview| confirm_fixture(preview, &worker_source, &worker_target, 15, 64),
            )
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if control.cancel().is_ok() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "waiting cancel never became available"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(waiting.join().unwrap().unwrap().is_none());
        assert!(!journal.exists());
        assert!(!target.exists());
        assert!(f.dest_names().is_empty());
        assert_eq!(
            fs::read(&source).unwrap(),
            b"scheduled cancellation fixture"
        );
        assert!(state.snapshot().unwrap().is_none());
        assert!(control.cancel().is_err());
        assert!(state.begin_selection().is_ok());
    }

    #[test]
    fn windows_scheduled_backup_worker_cancel_respects_publication_barrier() {
        let data = vec![0xA6; 8 * 1024 * 1024];
        let f = Fixture::new(&data);
        let root = f.root.canonicalize().unwrap();
        let source = root.join("source.bin");
        let dest = root.join("dest");
        let target = dest.join("source - copie distincte 001.bin");
        let journal = root.join("scheduled-active-cancel-journal.sqlite3");
        let state = NativeTransferState::default();
        let scheduler = NativeScheduleState::default();
        let control = BackupScheduleControl::default();
        let permit = state.begin_selection().unwrap();
        let plan = prepare_scheduled_backup(
            source.clone(),
            dest,
            BackupQuota::from_mib(64).unwrap(),
            ScheduleOptions::test_option(Duration::ZERO),
            &CancellationToken::default(),
        )
        .unwrap();
        let started = plan
            .confirm_and_wait(permit, &scheduler, &journal, &control, |preview| {
                confirm_fixture(preview, &source, &target, 0, 64)
            })
            .unwrap()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let current = state.snapshot().unwrap().unwrap();
            assert_eq!(current.id, started.id);
            assert_eq!(current.status, "copying");
            if current.copied_bytes >= BLOCK_BYTES as u64 {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "paced worker never copied first block"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        // This is the schedule control after its native-worker handoff, not
        // access to the raw cancellation token. Accepted cancel cannot publish.
        control.cancel().unwrap();
        let done = await_terminal(&state, started.id);
        assert_eq!(done.status, "interrupted", "{:?}", done.error);
        assert!(done.copied_bytes >= BLOCK_BYTES as u64);
        assert!(done.copied_bytes < data.len() as u64);
        let part = done.partial_name.as_ref().unwrap();
        assert_eq!(f.dest_names(), vec![part.clone()]);
        assert_eq!(f.dest.metadata(part).unwrap().len(), done.copied_bytes);
        assert!(!target.exists());
        assert_eq!(fs::read(&source).unwrap(), data);
        let rows = recent_transfers(&journal).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "interrupted");
        assert!(rows[0].sha256.is_none());
        assert!(control.cancel().is_err());
    }

    #[test]
    fn windows_scheduled_backup_native_confirmation_decline_is_inert() {
        let f = Fixture::new(b"native confirmation refusal fixture");
        let root = f.root.canonicalize().unwrap();
        let source = root.join("source.bin");
        let dest = root.join("dest");
        let target = dest.join("source - copie distincte 001.bin");
        let journal = root.join("scheduled-confirmation-decline.sqlite3");
        let state = NativeTransferState::default();
        let scheduler = NativeScheduleState::default();
        let control = BackupScheduleControl::default();
        let order = std::cell::Cell::new(0);
        let res = choose_confirm_and_schedule_backup_native(
            &state,
            &scheduler,
            &journal,
            &control,
            BackupQuota::from_mib(256).unwrap(),
            ScheduleOptions::new(15, 1).unwrap(),
            || {
                assert_eq!(order.replace(1), 0);
                assert!(state.begin_selection().is_err());
                Ok(Some(source.clone()))
            },
            || {
                assert_eq!(order.replace(2), 1);
                Ok(Some(dest.clone()))
            },
            |preview| {
                assert_eq!(order.replace(3), 2);
                assert!(confirm_fixture(preview, &source, &target, 15, 256));
                assert!(state.begin_selection().is_err());
                assert!(state.snapshot().unwrap().is_none());
                false
            },
        )
        .unwrap();
        assert!(res.is_none());
        assert_eq!(order.get(), 3);
        assert!(state.snapshot().unwrap().is_none());
        assert!(state.begin_selection().is_ok());
        assert!(scheduler.set_paused(true).is_err());
        assert!(control.cancel().is_err());
        assert!(!journal.exists());
        assert!(f.dest_names().is_empty());
        assert_eq!(
            fs::read(&source).unwrap(),
            b"native confirmation refusal fixture"
        );
        // A declined control cannot prompt again or later launch a backup.
        assert!(choose_confirm_and_schedule_backup_native(
            &state,
            &scheduler,
            &journal,
            &control,
            BackupQuota::from_mib(256).unwrap(),
            ScheduleOptions::new(15, 1).unwrap(),
            || panic!("declined control must not select"),
            || panic!("declined control must not select"),
            |_| panic!("declined control must not prompt"),
        )
        .is_err());
        assert!(!journal.exists());

        // Cancel the very first picker: no destination picker or confirmation.
        let cancelled = BackupScheduleControl::default();
        assert!(choose_confirm_and_schedule_backup_native(
            &state,
            &scheduler,
            &journal,
            &cancelled,
            BackupQuota::from_mib(64).unwrap(),
            ScheduleOptions::new(15, 1).unwrap(),
            || Ok(None),
            || panic!("cancelled source must not select destination"),
            |_| panic!("cancelled source must not confirm"),
        )
        .unwrap()
        .is_none());
        assert!(!journal.exists());
        assert!(state.begin_selection().is_ok());
    }

    #[test]
    fn windows_scheduled_backup_late_collision_expiry_and_absolute_bound_refused() {
        let f = Fixture::new(b"scheduled refusal fixture");
        let root = f.root.canonicalize().unwrap();
        let source = root.join("source.bin");
        let dest = root.join("dest");
        let target = dest.join("source - copie distincte 001.bin");
        let journal = root.join("scheduled-refusal-journal.sqlite3");
        let state = NativeTransferState::default();
        let scheduler = NativeScheduleState::default();
        // Short test-only wait to exercise the exact normal dispatch path
        // without an artificial 30 seconds in the refusal cases.
        let make_plan = || {
            prepare_scheduled_backup(
                source.clone(),
                dest.clone(),
                BackupQuota::from_mib(64).unwrap(),
                ScheduleOptions::test_option(Duration::ZERO),
                &CancellationToken::default(),
            )
            .unwrap()
        };
        let permit = state.begin_selection().unwrap();
        let plan = make_plan();
        let control = BackupScheduleControl::default();
        assert!(plan
            .confirm_and_wait(permit, &scheduler, &journal, &control, |preview| {
                assert!(confirm_fixture(preview, &source, &target, 0, 64));
                fs::write(&target, b"late collision witness").unwrap();
                true
            })
            .is_err());
        assert!(!journal.exists());
        assert_eq!(fs::read(&target).unwrap(), b"late collision witness");
        assert_eq!(f.dest_names().len(), 1);
        assert!(control.cancel().is_err());

        let permit = state.begin_selection().unwrap();
        let mut plan = make_plan();
        let next = dest.join("source - copie distincte 002.bin");
        plan.expire_for_fixture();
        let err = plan
            .confirm_and_wait(
                permit,
                &scheduler,
                &journal,
                &BackupScheduleControl::default(),
                |preview| confirm_fixture(preview, &source, &next, 0, 64),
            )
            .err()
            .unwrap();
        assert_eq!(err, "Sélection planifiée expirée.");
        assert!(!journal.exists());
        assert!(!next.exists());
        assert_eq!(f.dest_names().len(), 1);
        assert_eq!(fs::read(&source).unwrap(), b"scheduled refusal fixture");
        assert!(state.snapshot().unwrap().is_none());
        assert!(state.begin_selection().is_ok());

        let oversized = root.join("scheduled-oversized.bin");
        let size = 64 * 1024 * 1024 + 1;
        let oversized_file = fs::File::create(&oversized).unwrap();
        oversized_file.set_len(size).unwrap();
        drop(oversized_file);
        let refused = prepare_scheduled_backup(
            oversized.clone(),
            dest,
            BackupQuota::from_mib(1024).unwrap(),
            ScheduleOptions::test_option(Duration::ZERO),
            &CancellationToken::default(),
        )
        .err()
        .unwrap();
        assert_eq!(
            refused,
            "Sauvegarde planifiée limitée à un fichier de 64 Mio."
        );
        assert_eq!(fs::metadata(oversized).unwrap().len(), size);
        assert!(!journal.exists());
        assert_eq!(f.dest_names().len(), 1);
    }
}
