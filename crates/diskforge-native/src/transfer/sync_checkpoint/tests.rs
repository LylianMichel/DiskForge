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
