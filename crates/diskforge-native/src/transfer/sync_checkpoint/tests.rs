use super::*;
use cap_std::ambient_authority;
use rusqlite::OpenFlags;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

mod crash_fixture;

const SOURCE: &str = "source.fixture";
const DB: &str = "receipts.fixture.sqlite3";

fn bytes() -> Vec<u8> {
    (0..3 * BLOCK_BYTES + 17)
        .map(|n| ((n * 97 + n / BLOCK_BYTES) % 251) as u8)
        .collect()
}

fn plan(data: &[u8]) -> Plan {
    Plan {
        transfer: [1; 32],
        owner_scope: [2; 32],
        local_pin: [4; 32],
        peer_pin: [3; 32],
        source_version: 7,
        epoch: 11,
        total: data.len() as u64,
        quota: data.len() as u64,
        expected_source: Sha256::digest(data).into(),
    }
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "df-sync-checkpoint-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).unwrap();
        fs::write(path.join(SOURCE), bytes()).unwrap();
        fs::write(path.join(PART_NAME), &bytes()[..BLOCK_BYTES]).unwrap();
        Self(path)
    }

    fn root(&self) -> Dir {
        root(&self.0)
    }
    fn source(&self) -> File {
        source(&self.root())
    }
    fn db(&self, create: bool) -> Checkpoint {
        Checkpoint::open(connect(&self.0, create), create).unwrap()
    }
    fn append(&self, data: &[u8]) {
        let mut part = fs::OpenOptions::new()
            .append(true)
            .open(self.0.join(PART_NAME))
            .unwrap();
        part.write_all(data).unwrap();
    }
    fn part_bytes(&self) -> Vec<u8> {
        fs::read(self.0.join(PART_NAME)).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root(path: &Path) -> Dir {
    Dir::open_ambient_dir(path, ambient_authority()).unwrap()
}
fn source(root: &Dir) -> File {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        options.share_mode(FILE_SHARE_READ);
    }
    root.open_with(SOURCE, &options).unwrap()
}
fn connect(path: &Path, create: bool) -> Connection {
    Connection::open_with_flags(
        path.join(DB),
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NOFOLLOW
            | if create {
                OpenFlags::SQLITE_OPEN_CREATE
            } else {
                OpenFlags::empty()
            },
    )
    .unwrap()
}
fn first(fixture: &Fixture) -> Checkpoint {
    let mut journal = fixture.db(true);
    assert_eq!(
        journal.checkpoint(
            &plan(&bytes()),
            &fixture.root(),
            &mut fixture.source(),
            0,
            BLOCK,
            &CancellationToken::default(),
        ),
        Ok(1)
    );
    journal
}

#[test]
fn monotonic_receipts_survive_reopen_and_are_consumed_once() {
    let fixture = Fixture::new();
    let data = bytes();
    let plan = plan(&data);
    let cancel = CancellationToken::default();
    drop(first(&fixture));
    fixture.append(&data[BLOCK_BYTES..2 * BLOCK_BYTES]);
    let mut journal = fixture.db(false);
    assert_eq!(
        journal.checkpoint(
            &plan,
            &fixture.root(),
            &mut fixture.source(),
            0,
            2 * BLOCK,
            &cancel,
        ),
        Err(Failure::State)
    );
    assert_eq!(
        journal.checkpoint(
            &plan,
            &fixture.root(),
            &mut fixture.source(),
            1,
            2 * BLOCK,
            &cancel,
        ),
        Ok(2)
    );
    assert_eq!(
        journal.checkpoint(
            &plan,
            &fixture.root(),
            &mut fixture.source(),
            2,
            2 * BLOCK,
            &cancel,
        ),
        Err(Failure::State)
    );
    drop(journal);

    let mut journal = fixture.db(false);
    assert_eq!(
        journal.consume_for_review(&plan, &fixture.root(), &mut fixture.source(), 1, &cancel),
        Err(Failure::State)
    );
    assert_eq!(
        journal.consume_for_review(&plan, &fixture.root(), &mut fixture.source(), 2, &cancel),
        Ok(HistoricalPrefix {
            offset: 2 * BLOCK,
            digest: Sha256::digest(&data[..2 * BLOCK_BYTES]).into(),
        })
    );
    drop(journal);
    let mut journal = fixture.db(false);
    assert_eq!(
        journal.consume_for_review(&plan, &fixture.root(), &mut fixture.source(), 2, &cancel),
        Err(Failure::State)
    );
    assert_eq!(fixture.part_bytes(), data[..2 * BLOCK_BYTES]);
    assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), data);
    assert!(!fixture.0.join("published.fixture").exists());
}

#[test]
fn concurrent_review_consumption_and_revocation_have_one_terminal_winner() {
    let fixture = Fixture::new();
    let original = first(&fixture);
    let mut expected_record = read_record(&original.0).unwrap().unwrap();
    drop(original);

    let data = bytes();
    let plan = plan(&data);
    let root = fixture.root();
    let mut source = fixture.source();
    let cancel = CancellationToken::default();
    let mut consumer = fixture.db(false);
    let mut revoker = fixture.db(false);
    let start = std::sync::Barrier::new(2);
    let (review, revoke) = std::thread::scope(|scope| {
        let revoker_start = &start;
        let revocation = scope.spawn(move || {
            revoker_start.wait();
            revoker.revoke(1)
        });
        start.wait();
        let review = consumer.consume_for_review(&plan, &root, &mut source, 1, &cancel);
        (review, revocation.join().unwrap())
    });
    drop(consumer);

    expected_record.state = match (review, revoke) {
        (Ok(proof), Err(Failure::State)) => {
            assert_eq!(
                proof,
                HistoricalPrefix {
                    offset: BLOCK,
                    digest: Sha256::digest(&data[..BLOCK_BYTES]).into(),
                }
            );
            1
        }
        (Err(Failure::State), Ok(())) => 2,
        unexpected => {
            panic!("expected one terminal transition and one stale receipt: {unexpected:?}")
        }
    };

    let journal_before_replay = fs::read(fixture.0.join(DB)).unwrap();
    let mut reopened = fixture.db(false);
    assert_eq!(read_record(&reopened.0).unwrap(), Some(expected_record));
    assert_eq!(
        reopened.consume_for_review(&plan, &root, &mut source, 1, &cancel),
        Err(Failure::State)
    );
    assert_eq!(reopened.revoke(1), Err(Failure::State));
    drop(reopened);
    assert_eq!(fs::read(fixture.0.join(DB)).unwrap(), journal_before_replay);
    assert_eq!(fixture.part_bytes(), data[..BLOCK_BYTES]);
    assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), data);
    assert!(!fixture.0.join("published.fixture").exists());
}

#[test]
fn extra_truncated_corrupt_partial_and_changed_source_are_refused() {
    let original = bytes();
    for variant in 0..4 {
        let fixture = Fixture::new();
        let mut journal = first(&fixture);
        let original_record = read_record(&journal.0).unwrap();
        match variant {
            // Crash window: payload on disk ahead of the committed receipt.
            0 => fixture.append(&original[BLOCK_BYTES..BLOCK_BYTES + 17]),
            1 => fs::write(fixture.0.join(PART_NAME), &original[..BLOCK_BYTES - 1]).unwrap(),
            2 => {
                let mut part = original[..BLOCK_BYTES].to_vec();
                part[0] ^= 0x80;
                fs::write(fixture.0.join(PART_NAME), part).unwrap();
            }
            3 => {
                let mut source = original.clone();
                *source.last_mut().unwrap() ^= 0x80;
                fs::write(fixture.0.join(SOURCE), source).unwrap();
            }
            _ => unreachable!(),
        }
        let part_before = fixture.part_bytes();
        let source_before = fs::read(fixture.0.join(SOURCE)).unwrap();
        let rejected = journal.consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        );
        assert_eq!(rejected, Err(Failure::Integrity));
        assert_eq!(read_record(&journal.0).unwrap(), original_record);
        assert_eq!(fixture.part_bytes(), part_before);
        assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), source_before);
    }
}

#[test]
fn stale_binding_quota_cancellation_and_terminal_revocation() {
    let fixture = Fixture::new();
    let original = bytes();
    let mut journal = first(&fixture);
    let cancel = CancellationToken::default();
    let previous = read_record(&journal.0).unwrap();
    for field in 0..8 {
        let mut changed = plan(&original);
        match field {
            0 => changed.transfer = [44; 32],
            1 => changed.owner_scope = [44; 32],
            2 => changed.peer_pin = [44; 32],
            3 => changed.source_version += 1,
            4 => changed.epoch += 1,
            5 => changed.quota = changed.total - 1,
            6 => changed.expected_source = [44; 32],
            7 => changed.local_pin = [44; 32],
            _ => unreachable!(),
        }
        assert!(journal
            .consume_for_review(&changed, &fixture.root(), &mut fixture.source(), 1, &cancel)
            .is_err());
        assert_eq!(read_record(&journal.0).unwrap(), previous);
    }
    let stopped = CancellationToken::default();
    stopped.cancel();
    assert_eq!(
        journal.consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &stopped,
        ),
        Err(Failure::Cancelled)
    );
    assert_eq!(journal.revoke(2), Err(Failure::State));
    assert_eq!(journal.revoke(1), Ok(()));
    drop(journal);
    let mut journal = fixture.db(false);
    assert_eq!(journal.revoke(1), Err(Failure::State));
    assert_eq!(
        journal.consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &cancel,
        ),
        Err(Failure::State)
    );
}

#[test]
fn identities_are_required_even_when_bytes_match() {
    let original = bytes();
    let fixture = Fixture::new();
    let mut journal = first(&fixture);
    fs::rename(fixture.0.join(PART_NAME), fixture.0.join("old.fixture")).unwrap();
    fs::write(fixture.0.join(PART_NAME), &original[..BLOCK_BYTES]).unwrap();
    assert_eq!(
        journal.consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        ),
        Err(Failure::Integrity)
    );
    fs::remove_file(fixture.0.join(PART_NAME)).unwrap();
    fs::hard_link(fixture.0.join("old.fixture"), fixture.0.join(PART_NAME)).unwrap();
    assert!(journal
        .consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        )
        .is_err());
    assert_eq!(fixture.part_bytes(), original[..BLOCK_BYTES]);
    assert_eq!(
        fs::read(fixture.0.join("old.fixture")).unwrap(),
        original[..BLOCK_BYTES]
    );

    let fixture = Fixture::new();
    let mut journal = first(&fixture);
    fs::rename(fixture.0.join(SOURCE), fixture.0.join("old-source.fixture")).unwrap();
    fs::write(fixture.0.join(SOURCE), &original).unwrap();
    assert_eq!(
        journal.consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        ),
        Err(Failure::Integrity)
    );
    let different_root = Fixture::new();
    assert_eq!(
        journal.consume_for_review(
            &plan(&original),
            &different_root.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        ),
        Err(Failure::Integrity)
    );
}

#[cfg(unix)]
#[test]
fn symbolic_part_refused_before_any_mutation() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let mut journal = first(&fixture);
    let original = bytes();
    fs::rename(fixture.0.join(PART_NAME), fixture.0.join("old.fixture")).unwrap();
    symlink("old.fixture", fixture.0.join(PART_NAME)).unwrap();
    assert!(journal
        .consume_for_review(
            &plan(&original),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        )
        .is_err());
    assert_eq!(
        fs::read(fixture.0.join("old.fixture")).unwrap(),
        original[..BLOCK_BYTES]
    );
    assert_eq!(read_record(&journal.0).unwrap().unwrap().state, 0);
}

#[test]
fn bad_geometry_and_database_integrity_fail_closed() {
    let fixture = Fixture::new();
    let data = bytes();
    let plan = plan(&data);
    let cancel = CancellationToken::default();
    let mut journal = fixture.db(true);
    for offset in [0, BLOCK - 1, BLOCK + 17, plan.total, MAX_BYTES] {
        assert_eq!(
            journal.checkpoint(
                &plan,
                &fixture.root(),
                &mut fixture.source(),
                0,
                offset,
                &cancel,
            ),
            Err(Failure::Invalid)
        );
        assert_eq!(read_record(&journal.0).unwrap(), None);
    }
    assert_eq!(
        journal.checkpoint(
            &plan,
            &fixture.root(),
            &mut fixture.source(),
            0,
            BLOCK,
            &cancel,
        ),
        Ok(1)
    );
    journal
        .0
        .execute("UPDATE checkpoint SET prefix=zeroblob(32)", [])
        .unwrap();
    drop(journal);
    let mut journal = fixture.db(false);
    assert_eq!(
        journal.consume_for_review(&plan, &fixture.root(), &mut fixture.source(), 1, &cancel),
        Err(Failure::Integrity)
    );
    journal
        .0
        .execute_batch("CREATE TABLE unrelated (id INTEGER);")
        .unwrap();
    drop(journal);
    assert!(matches!(
        Checkpoint::open(connect(&fixture.0, false), false),
        Err(Failure::Database)
    ));
    assert_eq!(fixture.part_bytes(), data[..BLOCK_BYTES]);
}

#[test]
fn aborted_sql_update_keeps_old_receipt_and_part_for_review() {
    let fixture = Fixture::new();
    let data = bytes();
    let mut journal = first(&fixture);
    let previous = read_record(&journal.0).unwrap();
    fixture.append(&data[BLOCK_BYTES..2 * BLOCK_BYTES]);
    // Inject an actual SQLite statement abort into this isolated connection
    // *after* normal schema admission. No production trigger is allowed.
    journal
        .0
        .execute_batch(
            "CREATE TEMP TRIGGER fixture_abort BEFORE UPDATE ON checkpoint BEGIN SELECT RAISE(ABORT,'fixture'); END;",
        )
        .unwrap();
    assert_eq!(
        journal.checkpoint(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            2 * BLOCK,
            &CancellationToken::default(),
        ),
        Err(Failure::Database)
    );
    assert_eq!(read_record(&journal.0).unwrap(), previous);
    drop(journal);
    let journal = fixture.db(false);
    assert_eq!(read_record(&journal.0).unwrap(), previous);
    assert_eq!(fixture.part_bytes(), data[..2 * BLOCK_BYTES]);
    assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), data);
}

#[test]
fn receipt_reopens_in_a_distinct_process_and_persists_consumed_state() {
    let fixture = Fixture::new();
    drop(first(&fixture)); // no inherited SQLite or file handle
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .current_dir(&fixture.0)
        .args([
            "--ignored",
            "--exact",
            "transfer::sync_checkpoint::tests::fixture_consume_child",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(child.status.success(), "{:?}", child.status);
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(stdout.contains("df-checkpoint-child-consumed"));
    assert!(stdout.contains("1 passed"));
    let mut journal = fixture.db(false);
    assert_eq!(
        journal.consume_for_review(
            &plan(&bytes()),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &CancellationToken::default(),
        ),
        Err(Failure::State)
    );
    assert_eq!(read_record(&journal.0).unwrap().unwrap().state, 1);
    assert_eq!(fixture.part_bytes(), bytes()[..BLOCK_BYTES]);
    assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), bytes());
}

/// Only the parent test runs this exact ignored child. No DB path argument
/// or user location: a private direct child of the host temp directory with
/// the exact synthetic bytes must already exist, no symlinks or creation.
#[test]
#[ignore = "fixture child; launched by receipt_reopens_in_a_distinct_process_and_persists_consumed_state"]
fn fixture_consume_child() {
    let cwd = validated_child_fixture();
    let data = bytes();
    let root = root(&cwd);
    let mut journal = Checkpoint::open(connect(&cwd, false), false).unwrap();
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &root,
            &mut source(&root),
            1,
            &CancellationToken::default(),
        ),
        Ok(HistoricalPrefix {
            offset: BLOCK,
            digest: Sha256::digest(&data[..BLOCK_BYTES]).into(),
        })
    );
    println!("df-checkpoint-child-consumed");
}

fn validated_child_fixture() -> PathBuf {
    let cwd = std::env::current_dir().unwrap();
    let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
    assert_eq!(
        fs::canonicalize(&cwd).unwrap().parent(),
        Some(temp.as_path())
    );
    assert!(cwd
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("df-sync-checkpoint-"));
    let metadata = fs::symlink_metadata(&cwd).unwrap();
    assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
    for name in [SOURCE, PART_NAME, DB] {
        let metadata = fs::symlink_metadata(cwd.join(name)).unwrap();
        assert!(metadata.is_file() && !metadata.file_type().is_symlink());
        assert!(metadata.len() < MAX_BYTES);
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            assert_eq!(metadata.file_attributes() & 0x400, 0);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(metadata.nlink(), 1);
        }
    }
    let data = bytes();
    assert_eq!(fs::read(cwd.join(SOURCE)).unwrap(), data);
    assert_eq!(fs::read(cwd.join(PART_NAME)).unwrap(), data[..BLOCK_BYTES]);
    cwd
}

// A separate fixed-name fixture so this test never recursively cleans a
// directory or borrows a real source, database, or receiver part.
struct CommitBusyFixture(PathBuf);
impl CommitBusyFixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "df-sync-commit-busy-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).unwrap();
        let fixture = Self(path);
        let data = bytes();
        for (name, contents) in [(SOURCE, data.as_slice()), (PART_NAME, &data[..BLOCK_BYTES])] {
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(fixture.0.join(name))
                .unwrap();
            file.write_all(contents).unwrap();
            file.sync_all().unwrap();
        }
        fixture
    }

    fn assert_parts(&self, expected_part: &[u8], original_source: &[u8]) {
        assert_eq!(fs::read(self.0.join(PART_NAME)).unwrap(), expected_part);
        assert_eq!(fs::read(self.0.join(SOURCE)).unwrap(), original_source);
        assert!(!self.0.join("published.fixture").exists());
    }
}
impl Drop for CommitBusyFixture {
    fn drop(&mut self) {
        for name in [SOURCE, PART_NAME, DB, "receipts.fixture.sqlite3-journal"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

std::thread_local! {
    static COMMIT_BUSY_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
fn refuse_commit_busy(_: i32) -> bool {
    COMMIT_BUSY_CALLS.with(|count| count.set(count.get().saturating_add(1)));
    false // fixture must return immediately; no retry or sleep
}
fn commit_busy_calls() -> u32 {
    COMMIT_BUSY_CALLS.with(|count| count.get())
}
fn clear_commit_busy_calls() {
    COMMIT_BUSY_CALLS.with(|count| count.set(0));
}
fn total_changed_rows(conn: &Connection) -> i64 {
    conn.query_row("SELECT total_changes()", [], |r| r.get(0))
        .unwrap()
}

#[derive(Clone, Copy, Debug)]
enum BusyOperation {
    Advance,
    Consume,
    Revoke,
}

fn failed_commit_busy_preserves_receipt(operation: BusyOperation) {
    let fixture = CommitBusyFixture::new();
    let data = bytes();
    let plan = plan(&data);
    let cancel = CancellationToken::default();
    let root = root(&fixture.0);
    let mut source = source(&root);
    let mut journal = Checkpoint::open(connect(&fixture.0, true), true).unwrap();
    assert_eq!(
        journal.checkpoint(&plan, &root, &mut source, 0, BLOCK, &cancel),
        Ok(1)
    );
    let old = read_record(&journal.0).unwrap();
    let expected_part = match operation {
        BusyOperation::Advance => {
            let mut part = fs::OpenOptions::new()
                .append(true)
                .open(fixture.0.join(PART_NAME))
                .unwrap();
            part.write_all(&data[BLOCK_BYTES..2 * BLOCK_BYTES]).unwrap();
            part.sync_all().unwrap();
            &data[..2 * BLOCK_BYTES]
        }
        _ => &data[..BLOCK_BYTES],
    };

    // This independently opened read-only connection establishes a real
    // SHARED lock in DELETE-journal mode (not a synthetic trigger or a
    // second writer). Its snapshot remains live until explicit ROLLBACK.
    let reader = Connection::open_with_flags(
        fixture.0.join(DB),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap();
    reader
        .busy_timeout(std::time::Duration::from_secs(0))
        .unwrap();
    assert_eq!(
        reader
            .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "delete"
    );
    reader.execute_batch("BEGIN DEFERRED;").unwrap();
    assert_eq!(read_record(&reader).unwrap(), old);
    assert!(!reader.is_autocommit());

    // First calibrate this actual lock boundary: a writer may BEGIN
    // IMMEDIATE and UPDATE one row, but COMMIT must return SQLITE_BUSY.
    // The test only changes the busy handler, not production schema or SQL.
    journal.0.busy_handler(Some(refuse_commit_busy)).unwrap();
    clear_commit_busy_calls();
    {
        let tx = journal
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        assert_eq!(
            tx.execute("UPDATE checkpoint SET state=2 WHERE slot=1 AND state=0", [])
                .unwrap(),
            1
        );
        let error = tx.commit().unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy)
        );
    }
    assert!(commit_busy_calls() > 0);
    assert!(journal.0.is_autocommit());
    assert_eq!(read_record(&journal.0).unwrap(), old);
    assert_eq!(read_record(&reader).unwrap(), old);

    // Now invoke the actual checkpoint method. Failure::Database intentionally
    // hides the SQLite code; the calibrated lock, exactly one completed row
    // change (total_changes counts rolled-back statements), and busy callback
    // distinguish a failed commit from an early BEGIN/UPDATE rejection.
    let changes_before = total_changed_rows(&journal.0);
    clear_commit_busy_calls();
    let failure = match operation {
        BusyOperation::Advance => journal
            .checkpoint(&plan, &root, &mut source, 1, 2 * BLOCK, &cancel)
            .map(|_| ()),
        BusyOperation::Consume => journal
            .consume_for_review(&plan, &root, &mut source, 1, &cancel)
            .map(|_| ()),
        BusyOperation::Revoke => journal.revoke(1),
    };
    assert_eq!(failure, Err(Failure::Database), "{operation:?}");
    assert_eq!(
        total_changed_rows(&journal.0),
        changes_before + 1,
        "actual UPDATE must have completed before commit refusal"
    );
    assert!(commit_busy_calls() > 0, "actual contention not observed");
    assert!(
        journal.0.is_autocommit(),
        "failed commit left a transaction"
    );
    assert_eq!(read_record(&journal.0).unwrap(), old);
    assert_eq!(read_record(&reader).unwrap(), old);
    fixture.assert_parts(expected_part, &data);

    reader.execute_batch("ROLLBACK;").unwrap();
    assert!(reader.is_autocommit());
    drop(reader);
    drop(journal);
    let mut journal = Checkpoint::open(connect(&fixture.0, false), false).unwrap();
    assert_eq!(read_record(&journal.0).unwrap(), old);
    fixture.assert_parts(expected_part, &data);

    // Positive control on the exact same historical action after unlock.
    // This proves the refusal was contention, not bad fixture geometry.
    match operation {
        BusyOperation::Advance => {
            assert_eq!(
                journal.checkpoint(&plan, &root, &mut source, 1, 2 * BLOCK, &cancel),
                Ok(2)
            );
            let record = read_record(&journal.0).unwrap().unwrap();
            assert_eq!(
                (record.generation, record.offset, record.state),
                (2, 2 * BLOCK, 0)
            );
            assert_eq!(record.prefix, <Hash>::from(Sha256::digest(expected_part)));
        }
        BusyOperation::Consume => {
            assert_eq!(
                journal.consume_for_review(&plan, &root, &mut source, 1, &cancel),
                Ok(HistoricalPrefix {
                    offset: BLOCK,
                    digest: Sha256::digest(expected_part).into(),
                })
            );
            assert_eq!(read_record(&journal.0).unwrap().unwrap().state, 1);
            assert_eq!(
                journal.consume_for_review(&plan, &root, &mut source, 1, &cancel),
                Err(Failure::State)
            );
        }
        BusyOperation::Revoke => {
            assert_eq!(journal.revoke(1), Ok(()));
            assert_eq!(read_record(&journal.0).unwrap().unwrap().state, 2);
            assert_eq!(
                journal.consume_for_review(&plan, &root, &mut source, 1, &cancel),
                Err(Failure::State)
            );
        }
    }
    let committed = read_record(&journal.0).unwrap();
    drop(journal);
    assert_eq!(
        read_record(
            &Checkpoint::open(connect(&fixture.0, false), false)
                .unwrap()
                .0
        )
        .unwrap(),
        committed
    );
    fixture.assert_parts(expected_part, &data);
}

#[test]
fn commit_busy_after_checkpoint_update_rolls_back() {
    failed_commit_busy_preserves_receipt(BusyOperation::Advance);
}
#[test]
fn commit_busy_after_consume_update_returns_no_historical_evidence() {
    failed_commit_busy_preserves_receipt(BusyOperation::Consume);
}
#[test]
fn commit_busy_after_revoke_update_does_not_report_durable_revocation() {
    failed_commit_busy_preserves_receipt(BusyOperation::Revoke);
}

#[test]
fn preexisting_temp_shadow_cannot_consume_main_checkpoint() {
    // Reuse the exclusive, non-recursively-cleaned fixed-name fixture.
    let fixture = CommitBusyFixture::new();
    let data = bytes();
    let plan = plan(&data);
    let cancel = CancellationToken::default();
    let root = root(&fixture.0);
    let mut source = source(&root);
    let mut journal = Checkpoint::open(connect(&fixture.0, true), true).unwrap();
    assert_eq!(
        journal.checkpoint(&plan, &root, &mut source, 0, BLOCK, &cancel),
        Ok(1)
    );
    let old = read_record(&journal.0).unwrap();
    drop(journal);
    let before = fs::read(fixture.0.join(DB)).unwrap();

    // Simulate an inadmissible connection with an identical TEMP table:
    // unqualified checkpoint resolves here, although sqlite_schema, the
    // main user_version, and its durable row are all correct.
    let conn = connect(&fixture.0, false);
    conn.execute_batch(&SCHEMA.replacen("CREATE TABLE", "CREATE TEMP TABLE", 1))
        .unwrap();
    assert_eq!(
        conn.execute(
            "INSERT INTO temp.checkpoint SELECT * FROM main.checkpoint",
            [],
        )
        .unwrap(),
        1
    );
    assert_eq!(read_record(&conn).unwrap(), old);
    assert_eq!(
        conn.query_row("SELECT sql FROM sqlite_schema", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        SCHEMA
    );
    assert_eq!(
        conn.query_row("SELECT count(*) FROM temp.sqlite_schema", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );

    match Checkpoint::open(conn, false) {
        Err(Failure::Database) => {} // expected admission refusal
        Ok(mut shadowed) => {
            // RED diagnostic on the old implementation: demonstrate real
            // false one-use historical evidence before failing this test.
            assert_eq!(
                shadowed.consume_for_review(&plan, &root, &mut source, 1, &cancel),
                Ok(HistoricalPrefix {
                    offset: BLOCK,
                    digest: Sha256::digest(&data[..BLOCK_BYTES]).into(),
                })
            );
            assert_eq!(
                shadowed
                    .0
                    .query_row("SELECT state FROM temp.checkpoint", [], |r| r
                        .get::<_, i64>(0))
                    .unwrap(),
                1
            );
            assert_eq!(
                shadowed
                    .0
                    .query_row("SELECT state FROM main.checkpoint", [], |r| r
                        .get::<_, i64>(0))
                    .unwrap(),
                0
            );
            drop(shadowed);
            let reopened = Checkpoint::open(connect(&fixture.0, false), false).unwrap();
            assert_eq!(read_record(&reopened.0).unwrap(), old);
            panic!("TEMP shadow yielded historical evidence without durable consumption");
        }
        Err(other) => panic!("unexpected admission refusal: {other:?}"),
    }

    assert_eq!(fs::read(fixture.0.join(DB)).unwrap(), before);
    fixture.assert_parts(&data[..BLOCK_BYTES], &data);
    let mut journal = Checkpoint::open(connect(&fixture.0, false), false).unwrap();
    assert_eq!(read_record(&journal.0).unwrap(), old);
    assert_eq!(
        journal.consume_for_review(&plan, &root, &mut source, 1, &cancel),
        Ok(HistoricalPrefix {
            offset: BLOCK,
            digest: Sha256::digest(&data[..BLOCK_BYTES]).into(),
        })
    );
    drop(journal);
    let mut journal = Checkpoint::open(connect(&fixture.0, false), false).unwrap();
    assert_eq!(read_record(&journal.0).unwrap().unwrap().state, 1);
    assert_eq!(
        journal.consume_for_review(&plan, &root, &mut source, 1, &cancel),
        Err(Failure::State)
    );
    fixture.assert_parts(&data[..BLOCK_BYTES], &data);
}

#[test]
fn preexisting_temp_object_refused_before_main_checkpoint_initialization() {
    let fixture = CommitBusyFixture::new();
    let data = bytes();
    let conn = connect(&fixture.0, true);
    conn.execute_batch("CREATE TEMP TABLE unrelated_fixture (id INTEGER);")
        .unwrap();
    assert_eq!(
        conn.query_row("PRAGMA main.user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(matches!(
        Checkpoint::open(conn, true),
        Err(Failure::Database)
    ));
    let conn = connect(&fixture.0, false);
    assert_eq!(
        conn.query_row("PRAGMA main.user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        conn.query_row("SELECT count(*) FROM main.sqlite_schema", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    fixture.assert_parts(&data[..BLOCK_BYTES], &data);

    // Normal empty dedicated connection remains admissible.
    let mut journal = Checkpoint::open(conn, true).unwrap();
    let root = root(&fixture.0);
    assert_eq!(
        journal.checkpoint(
            &plan(&data),
            &root,
            &mut source(&root),
            0,
            BLOCK,
            &CancellationToken::default(),
        ),
        Ok(1)
    );
    fixture.assert_parts(&data[..BLOCK_BYTES], &data);
}
