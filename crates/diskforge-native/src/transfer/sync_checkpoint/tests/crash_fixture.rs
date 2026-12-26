//! Two-process crash-consistency evidence on disposable fixture files.
//! No production hook/failpoint: the uncommitted scenario deliberately
//! reproduces the private checkpoint SQL CAS inside a test transaction.
use super::*;
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread::{self, JoinHandle},
    time::Duration,
};

const MODE: &str = "DF_SYNC_CHECKPOINT_CRASH_FIXTURE";
const CHILD: &str = "transfer::sync_checkpoint::tests::crash_fixture::fixture_crash_child";
const JOURNAL: &str = "receipts.fixture.sqlite3-journal";

struct ChildGuard {
    child: Child,
    reader: Option<JoinHandle<()>>,
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

fn marker(mode: &str, pid: u32) -> String {
    format!("df-checkpoint-crash-ready:{mode}:{pid}")
}

fn kill_at_marker(fixture: &Fixture, mode: &str) {
    // This is the exact current test binary, not a shell or externally
    // selected command. No source/DB handle is inherited from the parent.
    let mut child = Command::new(std::env::current_exe().unwrap())
        .current_dir(&fixture.0)
        .env(MODE, mode)
        .args(["--ignored", "--exact", CHILD, "--nocapture"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    assert_ne!(child.id(), std::process::id());
    let expected = marker(mode, child.id());
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let mut guard = ChildGuard {
        child,
        reader: Some(thread::spawn(move || {
            // Keep the pipe open and drain until the killed process exits.
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.contains(&expected) {
                    let _ = sender.send(());
                }
            }
        })),
    };
    receiver
        .recv_timeout(Duration::from_secs(30))
        .expect("exact child must reach the requested durability boundary");
    assert!(guard.child.try_wait().unwrap().is_none());
    // Terminate only the owned child handle; no arbitrary PID, no signal
    // handler, no graceful SQLite/file destructor in the fixture child.
    guard.child.kill().unwrap();
    assert!(!guard.child.wait().unwrap().success());
}

fn sleep_until_killed(mode: &str) -> ! {
    println!("{}", marker(mode, std::process::id()));
    std::io::stdout().flush().unwrap();
    // Bound a rogue child if its parent is interrupted; panic rather than
    // report a pass when no parent actually killed this exact child.
    thread::sleep(Duration::from_secs(45));
    panic!("fixture parent did not terminate the child at its marker")
}

#[test]
#[ignore = "fixture child; only the abrupt-process parent tests launch it"]
fn fixture_crash_child() {
    let mode = std::env::var(MODE).unwrap();
    assert!(matches!(
        mode.as_str(),
        "uncommitted" | "committed" | "corrupt"
    ));
    let cwd = validated_child_fixture();
    let data = bytes();
    let plan = plan(&data);
    let cancel = CancellationToken::default();
    let root = root(&cwd);
    let mut source = source(&root);
    let mut journal = Checkpoint::open(connect(&cwd, false), false).unwrap();
    let first = read_record(&journal.0).unwrap().unwrap();
    assert_eq!(first.generation, 1);
    assert_eq!(first.offset, BLOCK);
    assert_eq!(
        first.prefix,
        <Hash>::from(Sha256::digest(&data[..BLOCK_BYTES]))
    );
    assert_eq!(first.state, 0);

    // In this fixture, write the synthetic next block to the ordinary
    // existing part only. Never open an arbitrary path/create/replace.
    // The part writer is deliberately separate from Checkpoint (which
    // still never writes content). The flush is real before the marker.
    let mut block = data[BLOCK_BYTES..2 * BLOCK_BYTES].to_vec();
    if mode == "corrupt" {
        block[BLOCK_BYTES / 2] ^= 0x80;
    }
    {
        let mut part = open_part(&root, true).unwrap();
        assert_ne!(
            checkpoint_file_identity(&part).unwrap(),
            checkpoint_file_identity(&source).unwrap()
        );
        assert_eq!(part.seek(SeekFrom::End(0)).unwrap(), BLOCK);
        part.write_all(&block).unwrap();
        part.sync_all().unwrap();
    }
    if mode == "corrupt" {
        sleep_until_killed(&mode);
    }
    if mode == "committed" {
        // Exercise the real private checkpoint implementation, including
        // its fsync/re-observation and real committed SQL CAS.
        assert_eq!(
            journal.checkpoint(&plan, &root, &mut source, 1, 2 * BLOCK, &cancel),
            Ok(2)
        );
        let updated = read_record(&journal.0).unwrap().unwrap();
        assert_eq!(updated.generation, 2);
        assert_eq!(updated.offset, 2 * BLOCK);
        assert_eq!(updated.state, 0);
        assert!(!cwd.join(JOURNAL).exists());
        sleep_until_killed(&mode);
    }

    // Exercise deliberately uncommitted on-disk changes. The test uses
    // the same real observe() and exact SQL CAS as checkpoint(), but keeps
    // this transaction uncommitted on purpose. No production failpoint.
    let tx = journal
        .0
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let prior = read_record(&tx).unwrap().unwrap();
    assert_eq!(prior, first);
    let proof = observe(
        &plan,
        &root,
        &mut source,
        2 * BLOCK,
        Some(BLOCK),
        true,
        &cancel,
    )
    .unwrap();
    assert_eq!(proof.binding, prior.binding);
    assert_eq!(proof.previous_prefix, Some(prior.prefix));
    assert_eq!(
        tx.execute(
            "UPDATE checkpoint SET generation=?1, offset=?2, prefix=?3 WHERE slot=1 AND generation=?4 AND state=0",
            params![2i64, (2 * BLOCK) as i64, proof.prefix.as_slice(), 1i64],
        )
        .unwrap(),
        1
    );
    assert_eq!(read_record(&tx).unwrap().unwrap().generation, 2);
    // Force dirty pages to the SQLite VFS while the transaction is still
    // open. Thus the proof is not just dropping memory containing changes.
    tx.cache_flush().unwrap();
    let rollback = fs::symlink_metadata(cwd.join(JOURNAL)).unwrap();
    assert!(rollback.is_file() && !rollback.file_type().is_symlink());
    assert!(rollback.len() > 0);
    // Keep tx, held part and source alive until killed.
    sleep_until_killed(&mode);
}

fn assert_unchanged_files(fixture: &Fixture, expected_part: &[u8]) {
    assert_eq!(fixture.part_bytes(), expected_part);
    assert_eq!(fs::read(fixture.0.join(SOURCE)).unwrap(), bytes());
    let mut names: Vec<_> = fs::read_dir(&fixture.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut allowed = vec![SOURCE.to_string(), PART_NAME.to_string(), DB.to_string()];
    if fixture.0.join(JOURNAL).exists() {
        allowed.push(JOURNAL.to_string());
    }
    allowed.sort();
    assert_eq!(names, allowed, "no publication or unrelated file");
}

#[test]
fn abrupt_exit_with_dirty_sqlite_pages_recovers_old_receipt_and_never_reuses_extra_bytes() {
    let fixture = Fixture::new();
    let data = bytes();
    let cancel = CancellationToken::default();
    let journal = first(&fixture);
    let old = read_record(&journal.0).unwrap().unwrap();
    drop(journal);
    let initial_db = fs::read(fixture.0.join(DB)).unwrap();
    kill_at_marker(&fixture, "uncommitted");

    // Observe real dirty page writes, plus a nonempty rollback journal,
    // before allowing SQLite to reopen and recover the old transaction.
    let dirty_db = fs::read(fixture.0.join(DB)).unwrap();
    assert_ne!(dirty_db, initial_db);
    let rollback = fs::symlink_metadata(fixture.0.join(JOURNAL)).unwrap();
    assert!(rollback.is_file() && !rollback.file_type().is_symlink());
    assert!(rollback.len() > 0);
    assert_unchanged_files(&fixture, &data[..2 * BLOCK_BYTES]);

    let mut journal = fixture.db(false);
    assert_eq!(read_record(&journal.0).unwrap(), Some(old));
    assert!(!fixture.0.join(JOURNAL).exists());
    // Neither the previous receipt (length mismatch), nor an invented
    // next generation, may consume the extra retained bytes.
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &cancel,
        ),
        Err(Failure::Integrity)
    );
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            2,
            &cancel,
        ),
        Err(Failure::State)
    );
    assert_unchanged_files(&fixture, &data[..2 * BLOCK_BYTES]);

    // A distinct explicit historical recheck can advance only using
    // the independent unchanged plan and exact old generation. This is
    // NOT a new grant/owner decision or a continuation of transport.
    let mut stale = plan(&data);
    stale.epoch += 1;
    assert_eq!(
        journal.checkpoint(
            &stale,
            &fixture.root(),
            &mut fixture.source(),
            1,
            2 * BLOCK,
            &cancel,
        ),
        Err(Failure::Integrity)
    );
    assert_eq!(
        journal.checkpoint(
            &plan(&data),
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
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            2 * BLOCK,
            &cancel,
        ),
        Ok(2)
    );
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            2,
            &cancel,
        ),
        Ok(HistoricalPrefix {
            offset: 2 * BLOCK,
            digest: Sha256::digest(&data[..2 * BLOCK_BYTES]).into(),
        })
    );
    drop(journal);
    let mut journal = fixture.db(false);
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            2,
            &cancel,
        ),
        Err(Failure::State)
    );
    assert_unchanged_files(&fixture, &data[..2 * BLOCK_BYTES]);
}

#[test]
fn abrupt_exit_after_real_commit_retains_new_receipt_and_drops_stale_generation() {
    let fixture = Fixture::new();
    let data = bytes();
    let cancel = CancellationToken::default();
    drop(first(&fixture));
    kill_at_marker(&fixture, "committed");
    assert!(!fixture.0.join(JOURNAL).exists());
    assert_unchanged_files(&fixture, &data[..2 * BLOCK_BYTES]);
    let mut journal = fixture.db(false);
    let record = read_record(&journal.0).unwrap().unwrap();
    assert_eq!(record.generation, 2);
    assert_eq!(record.offset, 2 * BLOCK);
    assert_eq!(
        record.prefix,
        <Hash>::from(Sha256::digest(&data[..2 * BLOCK_BYTES]))
    );
    assert_eq!(record.state, 0);
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &cancel,
        ),
        Err(Failure::State)
    );
    let mut wrong_peer = plan(&data);
    wrong_peer.peer_pin = [90; 32];
    assert_eq!(
        journal.consume_for_review(
            &wrong_peer,
            &fixture.root(),
            &mut fixture.source(),
            2,
            &cancel,
        ),
        Err(Failure::Integrity)
    );
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            2,
            &cancel,
        ),
        Ok(HistoricalPrefix {
            offset: 2 * BLOCK,
            digest: Sha256::digest(&data[..2 * BLOCK_BYTES]).into(),
        })
    );
    assert_eq!(
        journal.checkpoint(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            2,
            3 * BLOCK,
            &cancel,
        ),
        Err(Failure::State)
    );
    drop(journal);
    assert_eq!(read_record(&fixture.db(false).0).unwrap().unwrap().state, 1);
    assert_unchanged_files(&fixture, &data[..2 * BLOCK_BYTES]);
}

#[test]
fn abrupt_exit_after_corrupt_fsync_refuses_old_receipt_and_new_historical_checkpoint() {
    let fixture = Fixture::new();
    let data = bytes();
    let cancel = CancellationToken::default();
    let journal = first(&fixture);
    let old = read_record(&journal.0).unwrap();
    drop(journal);
    kill_at_marker(&fixture, "corrupt");
    let mut expected = data[..2 * BLOCK_BYTES].to_vec();
    expected[BLOCK_BYTES + BLOCK_BYTES / 2] ^= 0x80;
    assert_unchanged_files(&fixture, &expected);
    let mut journal = fixture.db(false);
    assert_eq!(read_record(&journal.0).unwrap(), old);
    assert_eq!(
        journal.consume_for_review(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            &cancel,
        ),
        Err(Failure::Integrity)
    );
    assert_eq!(
        journal.checkpoint(
            &plan(&data),
            &fixture.root(),
            &mut fixture.source(),
            1,
            2 * BLOCK,
            &cancel,
        ),
        Err(Failure::Integrity)
    );
    assert_eq!(read_record(&journal.0).unwrap(), old);
    assert_unchanged_files(&fixture, &expected);
}
