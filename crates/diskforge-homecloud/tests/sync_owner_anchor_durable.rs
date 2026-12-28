//! Disposable, test-only SQLite owner-anchor experiment for P14-024.
//! Different processes use a fresh, synthetic owner DB separate from the
//! receiver fixture. This is not a trusted device, production store, grant,
//! transport, real power-loss measurement or protection against restoration
//! of BOTH databases. No production module or network is invoked.
//! Reopen contract: an independently authenticated owner observation binds
//! the pair, transfer instance, source/plan, generation, offset, digest,
//! fence and revocation. A missing, invalid or mismatched stored observation
//! denies the attempt. Refusal preserves the receiver checkpoint and part.
//! An exact, unrevoked match admits only a new authorization attempt. The
//! native design must reauthenticate the peer, obtain a fresh one-shot owner
//! decision and recheck the binding and revocation when consuming it. No old
//! grant, fence or receiver checkpoint can authorize a read or publication.
//! The witness must be outside receiver restores and owner-store restores.
//! Updates must leave conflicts and interrupted commits denied until the
//! owner can reconcile both records. A restored witness defeats this model.
//! Here witness survival is simulated in memory. Reopen checks are sequential
//! on fixture files. A separate two-process test checks revocation between
//! synthetic claim proof and CAS; durable witnesses, native authentication
//! and authorization remain outside this fixture.
use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const BLOCK: usize = 65_536;
const INITIAL: usize = 2 * BLOCK;
const NEXT_OFFSET: usize = 5 * BLOCK;
const TOTAL: usize = 6 * BLOCK;
const CHILD: &str = "fixture_owner_child";
const MODE: &str = "DF_DURABLE_OWNER_TEST_MODE";
const BINDING_TEXT: &[u8] =
    b"fixture-v1|transfer1|owner-scope1|owner-pin1|receiver-pin1|plan1|source-v1|epoch7";
static NEXT: AtomicU64 = AtomicU64::new(0);
const SCHEMA: &str = "CREATE TABLE anchor (slot INTEGER PRIMARY KEY CHECK(slot=1), binding BLOB NOT NULL CHECK(length(binding)=32), generation INTEGER NOT NULL CHECK(generation BETWEEN 1 AND 5), offset INTEGER NOT NULL CHECK(offset>0 AND offset<393216 AND offset%65536=0), digest BLOB NOT NULL CHECK(length(digest)=32), fence INTEGER NOT NULL CHECK(fence>0), phase INTEGER NOT NULL CHECK(phase IN(0,1,2)), revoked INTEGER NOT NULL CHECK(revoked IN(0,1))) STRICT";

fn hash(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}
fn source() -> Vec<u8> {
    (0..TOTAL)
        .map(|i| ((i / BLOCK) * 31 + i % 251) as u8)
        .collect()
}
fn binding() -> Vec<u8> {
    let mut context = BINDING_TEXT.to_vec();
    context.extend(hash(&source()));
    hash(&context)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Row {
    binding: Vec<u8>,
    generation: i64,
    offset: i64,
    digest: Vec<u8>,
    fence: i64,
    phase: i64,
    revoked: i64,
}

fn read(db: &Connection) -> Row {
    read_row(db).unwrap()
}

fn read_row(db: &Connection) -> rusqlite::Result<Row> {
    db.query_row(
        "SELECT binding,generation,offset,digest,fence,phase,revoked FROM anchor WHERE slot=1",
        [],
        |r| {
            Ok(Row {
                binding: r.get(0)?,
                generation: r.get(1)?,
                offset: r.get(2)?,
                digest: r.get(3)?,
                fence: r.get(4)?,
                phase: r.get(5)?,
                revoked: r.get(6)?,
            })
        },
    )
}

/// Real SQL compare-and-swap on all observed fields, not just generation.
/// Test helpers always run this under an IMMEDIATE transaction.
fn cas(db: &Connection, before: &Row, next: &Row) -> bool {
    db.execute("UPDATE anchor SET binding=?1,generation=?2,offset=?3,digest=?4,fence=?5,phase=?6,revoked=?7 WHERE slot=1 AND binding=?8 AND generation=?9 AND offset=?10 AND digest=?11 AND fence=?12 AND phase=?13 AND revoked=?14", params![&next.binding,next.generation,next.offset,&next.digest,next.fence,next.phase,next.revoked,&before.binding,before.generation,before.offset,&before.digest,before.fence,before.phase,before.revoked]).unwrap() == 1
}

fn commit_cas(db: &mut Connection, before: &Row, next: &Row) -> bool {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let won = cas(&tx, before, next);
    tx.commit().unwrap();
    won
}

fn checked_file(path: &Path) {
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
}

fn connect(root: &Path) -> Connection {
    connect_path(&root.join("owner/anchor.sqlite3"))
}
fn connect_receiver(root: &Path) -> Connection {
    connect_path(&root.join("receiver/checkpoint.sqlite3"))
}
fn connect_path(path: &Path) -> Connection {
    checked_file(path);
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    db.busy_timeout(Duration::from_secs(8)).unwrap();
    let journal: String = db
        .query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal, "delete");
    db.execute_batch("PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;")
        .unwrap();
    assert_eq!(
        db.query_row("PRAGMA synchronous", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    db
}

fn created_file(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "df-owner-anchor-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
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
        builder.create(&root).unwrap();
        fs::create_dir(root.join("owner")).unwrap();
        fs::create_dir(root.join("receiver")).unwrap();
        let marker = root.file_name().unwrap().to_str().unwrap().as_bytes();
        created_file(&root.join("fixture.marker"), marker);
        created_file(&root.join("owner/anchor.sqlite3"), &[]);
        created_file(&root.join("receiver/part.fixture"), &source()[..INITIAL]);
        created_file(&root.join("receiver/checkpoint.sqlite3"), &[]);
        for mut db in [connect(&root), connect_receiver(&root)] {
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .unwrap();
            tx.execute_batch(SCHEMA).unwrap();
            tx.execute(
                "INSERT INTO anchor VALUES(1,?1,1,?2,?3,1,0,0)",
                params![binding(), INITIAL as i64, hash(&source()[..INITIAL])],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        Self(root)
    }
    fn part(&self) -> PathBuf {
        self.0.join("receiver/part.fixture")
    }
    fn snapshot_receiver(&self) -> (Vec<u8>, Vec<u8>) {
        let db_path = self.0.join("receiver/checkpoint.sqlite3");
        checked_file(&db_path);
        assert!(!self.0.join("receiver/checkpoint.sqlite3-journal").exists());
        (fs::read(db_path).unwrap(), fs::read(self.part()).unwrap())
    }
    fn restore_receiver(&self, snapshot: &(Vec<u8>, Vec<u8>)) {
        // Explicit harness-only restoration of the earlier coherent image,
        // all connections closed. No restoration or truncation by protocol.
        self.write_part(&snapshot.1);
        assert!(snapshot.0.len() <= 1024 * 1024);
        let db_path = self.0.join("receiver/checkpoint.sqlite3");
        checked_file(&db_path);
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(db_path)
            .unwrap();
        file.write_all(&snapshot.0).unwrap();
        file.sync_all().unwrap();
    }
    fn write_part(&self, bytes: &[u8]) {
        assert!(bytes.len() <= TOTAL);
        checked_file(&self.part());
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(self.part())
            .unwrap();
        file.write_all(bytes).unwrap();
        file.sync_all().unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Fixed names in the unique directory created by this harness only.
        for name in [
            "receiver/checkpoint.sqlite3-journal",
            "receiver/checkpoint.sqlite3",
            "receiver/part.fixture",
            "owner/anchor.sqlite3-journal",
            "owner/anchor.sqlite3",
            "fixture.marker",
        ] {
            let _ = fs::remove_file(self.0.join(name));
        }
        for name in ["receiver", "owner"] {
            let _ = fs::remove_dir(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn child_root() -> PathBuf {
    // Child accepts no caller-specified path. Its exact cwd is created by
    // parent, under canonical temp directory, with a matching marker.
    let root = std::env::current_dir().unwrap().canonicalize().unwrap();
    assert_eq!(
        root.parent().unwrap(),
        std::env::temp_dir().canonicalize().unwrap()
    );
    let name = root.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("df-owner-anchor-"));
    for sub in ["owner", "receiver"] {
        let dir = root.join(sub);
        let meta = fs::symlink_metadata(&dir).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        assert_eq!(dir.canonicalize().unwrap(), dir);
    }
    let marker = root.join("fixture.marker");
    checked_file(&marker);
    assert_eq!(fs::read(marker).unwrap(), name.as_bytes());
    root
}

fn rehash(root: &Path, row: &Row) -> bool {
    let part = root.join("receiver/part.fixture");
    checked_file(&part);
    let mut retained = File::open(part).unwrap().take((TOTAL + 1) as u64);
    let mut actual = Vec::new();
    retained.read_to_end(&mut actual).unwrap();
    let offset = usize::try_from(row.offset).unwrap();
    if !(offset > 0 && offset < TOTAL && offset % BLOCK == 0) || actual.len() != offset {
        return false;
    }
    row.binding == binding() && actual == source()[..offset] && hash(&actual) == row.digest
}

fn challenge(db: &mut Connection) -> Option<Row> {
    let old = read(db);
    if old.revoked != 0 {
        return None;
    }
    let new = Row {
        fence: old.fence.checked_add(1)?,
        phase: 1,
        ..old.clone()
    };
    commit_cas(db, &old, &new).then_some(new)
}

#[derive(Debug, Eq, PartialEq)]
enum Refusal {
    Stale,
    Declined,
    OlderAnchor,
    NewerReceiver,
    Integrity,
}

fn claim(
    db: &mut Connection,
    root: &Path,
    observed: &Row,
    confirmed: bool,
) -> Result<Row, Refusal> {
    claim_with_proof_barrier(db, root, observed, confirmed, |_| {})
}

fn claim_with_proof_barrier(
    db: &mut Connection,
    root: &Path,
    observed: &Row,
    confirmed: bool,
    after_proof: impl FnOnce(&Result<(), Refusal>),
) -> Result<Row, Refusal> {
    // Fixture synthetic owner decision only. Exact challenge is consumed,
    // including failed fresh consent or local rehash; no actual authority.
    if observed.revoked != 0 || observed.phase != 1 || read(db) != *observed {
        return Err(Refusal::Stale);
    }
    let receiver = read(&connect_receiver(root));
    let result = if !confirmed {
        Err(Refusal::Declined)
    } else if receiver.binding != observed.binding || !rehash(root, &receiver) {
        Err(Refusal::Integrity)
    } else if receiver.generation < observed.generation {
        Err(Refusal::OlderAnchor)
    } else if receiver.generation > observed.generation {
        Err(Refusal::NewerReceiver)
    } else if receiver.offset != observed.offset || receiver.digest != observed.digest {
        Err(Refusal::Integrity)
    } else {
        Ok(())
    };
    // Test-only synchronization seam: independently verified local proof
    // has completed, but the exact observed owner CAS has not started yet.
    after_proof(&result);
    let next = Row {
        fence: observed.fence.checked_add(1).ok_or(Refusal::Stale)?,
        phase: if result.is_ok() { 2 } else { 0 },
        ..observed.clone()
    };
    if !commit_cas(db, observed, &next) {
        return Err(Refusal::Stale);
    }
    result.map(|_| next)
}

fn advance_row(root: &Path, active: &Row) -> Row {
    assert_eq!(
        (
            active.phase,
            active.revoked,
            active.generation,
            active.offset
        ),
        (2, 0, 1, INITIAL as i64)
    );
    let next = Row {
        generation: 2,
        offset: NEXT_OFFSET as i64,
        digest: hash(&source()[..NEXT_OFFSET]),
        phase: 0,
        ..active.clone()
    };
    assert!(
        rehash(root, &next),
        "receiver durable fixture must exactly match independently generated source prefix"
    );
    let receiver = read(&connect_receiver(root));
    assert_eq!(
        (
            receiver.binding,
            receiver.generation,
            receiver.offset,
            receiver.digest
        ),
        (
            next.binding.clone(),
            next.generation,
            next.offset,
            next.digest.clone()
        )
    );
    next
}

fn restart(db: &mut Connection) {
    let old = read(db);
    assert_eq!(old.revoked, 0);
    assert!(commit_cas(
        db,
        &old,
        &Row {
            fence: old.fence.checked_add(1).unwrap(),
            phase: 0,
            ..old.clone()
        }
    ));
}

fn marker(label: &str) {
    println!("df-owner-anchor:{}:{}", std::process::id(), label);
    std::io::stdout().flush().unwrap();
}

struct ChildGuard {
    child: Child,
    receiver: mpsc::Receiver<String>,
    reader: Option<JoinHandle<()>>,
}
impl ChildGuard {
    fn spawn(fixture: &Fixture, mode: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .current_dir(&fixture.0)
            .env(MODE, mode)
            .args(["--ignored", "--exact", CHILD, "--nocapture"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        assert_ne!(child.id(), std::process::id());
        let stdout = child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        Self {
            child,
            receiver,
            reader: Some(reader),
        }
    }
    fn receive(&self, labels: &[&str]) -> usize {
        let deadline = Instant::now() + Duration::from_secs(25);
        loop {
            let line = self
                .receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("child failed to reach exact fixture marker");
            if let Some(i) = labels.iter().position(|label| {
                line.ends_with(&format!("df-owner-anchor:{}:{}", self.child.id(), label))
            }) {
                return i;
            }
        }
    }
    fn go(&mut self) {
        self.child.stdin.take().unwrap().write_all(b"go\n").unwrap();
    }
    fn go_keep_pipe(&mut self) {
        let stdin = self.child.stdin.as_mut().unwrap();
        stdin.write_all(b"go\n").unwrap();
        stdin.flush().unwrap();
    }
    fn killed(&mut self) {
        assert!(self.child.try_wait().unwrap().is_none());
        self.child.kill().unwrap();
        assert!(!self.child.wait().unwrap().success());
    }
    fn finished(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                return;
            }
            assert!(Instant::now() < deadline, "fixture child did not exit");
            thread::sleep(Duration::from_millis(10));
        }
    }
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

#[test]
#[ignore = "fixture child; exact parent harness only"]
fn fixture_owner_child() {
    let mode = std::env::var(MODE).unwrap();
    assert!(matches!(
        mode.as_str(),
        "race" | "before-commit" | "after-commit" | "revoke-after-proof"
    ));
    let root = child_root();
    let mut db = connect(&root);
    let observed = read(&db);
    if matches!(mode.as_str(), "race" | "revoke-after-proof") {
        assert_eq!((observed.phase, observed.revoked), (1, 0));
        marker(&format!(
            "ready-{}-{}-{}",
            observed.generation, observed.fence, observed.phase
        ));
    } else {
        marker("ready");
    }
    let mut command = String::new();
    std::io::stdin().read_line(&mut command).unwrap();
    assert_eq!(command.trim(), "go");
    if mode == "revoke-after-proof" {
        // Reach the real proof/CAS boundary inside the same claim helper.
        let result = claim_with_proof_barrier(&mut db, &root, &observed, true, |proof| {
            assert_eq!(proof, &Ok(()));
            marker("proof-ready");
            let mut resume = String::new();
            std::io::stdin().read_line(&mut resume).unwrap();
            assert_eq!(resume.trim(), "go");
        });
        // SQLite BUSY or a panic is not the expected business refusal.
        assert_eq!(result, Err(Refusal::Stale));
        marker("revoked-stale");
        return;
    }
    if mode == "race" {
        // This is the actual fixture claim path (rehash, consent, exact
        // challenged state and transactional CAS), not two new challenges.
        match claim(&mut db, &root, &observed, true) {
            Ok(active) => {
                assert_eq!(
                    active,
                    Row {
                        fence: observed.fence + 1,
                        phase: 2,
                        ..observed
                    }
                );
                marker("won");
            }
            Err(Refusal::Stale) => marker("stale"),
            Err(other) => panic!("unexpected claim refusal: {other:?}"),
        }
        return;
    }
    let next = advance_row(&root, &observed);
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    assert!(cas(&tx, &observed, &next));
    if mode == "before-commit" {
        tx.cache_flush().unwrap();
        assert!(
            root.join("owner/anchor.sqlite3-journal")
                .metadata()
                .unwrap()
                .len()
                > 0
        );
        marker("uncommitted");
        thread::sleep(Duration::from_secs(45));
        panic!("parent did not interrupt before commit");
    }
    tx.commit().unwrap();
    marker("committed-no-response");
    thread::sleep(Duration::from_secs(45));
    panic!("parent did not interrupt after commit");
}

#[test]
fn p14_024_durable_owner_two_process_cas_exactly_one_winner() {
    let fx = Fixture::new();
    let mut db = connect(&fx.0);
    let before = challenge(&mut db).unwrap();
    drop(db);
    let receiver_before = fx.snapshot_receiver();
    let mut a = ChildGuard::spawn(&fx, "race");
    let mut b = ChildGuard::spawn(&fx, "race");
    // Both independent children have fetched the exact same durable
    // challenged generation/fence/phase before either is allowed to claim.
    let ready = format!(
        "ready-{}-{}-{}",
        before.generation, before.fence, before.phase
    );
    a.receive(&[ready.as_str()]);
    b.receive(&[ready.as_str()]);
    a.go();
    b.go();
    let x = a.receive(&["won", "stale"]);
    let y = b.receive(&["won", "stale"]);
    a.finished();
    b.finished();
    assert_ne!(x, y);
    let mut db = connect(&fx.0);
    let after = read(&db);
    assert_eq!(
        after,
        Row {
            fence: before.fence + 1,
            phase: 2,
            ..before.clone()
        }
    );
    assert_eq!(claim(&mut db, &fx.0, &before, true), Err(Refusal::Stale));
    assert_eq!(read(&db), after);
    assert_eq!(fx.snapshot_receiver(), receiver_before);
}

fn crash_case(mode: &str, marker_label: &str, committed: bool) {
    let fx = Fixture::new();
    let mut db = connect(&fx.0);
    let c = challenge(&mut db).unwrap();
    let active = claim(&mut db, &fx.0, &c, true).unwrap();
    let old_snapshot = fx.snapshot_receiver();
    fx.write_part(&source()[..NEXT_OFFSET]);
    {
        let mut receiver_db = connect_receiver(&fx.0);
        let previous = read(&receiver_db);
        let next = Row {
            generation: 2,
            offset: NEXT_OFFSET as i64,
            digest: hash(&source()[..NEXT_OFFSET]),
            ..previous.clone()
        };
        assert!(rehash(&fx.0, &next));
        assert!(commit_cas(&mut receiver_db, &previous, &next));
    }
    let new_snapshot = fx.snapshot_receiver();
    let next = advance_row(&fx.0, &active);
    drop(db);
    let owner_path = fx.0.join("owner/anchor.sqlite3");
    let owner_image_before = fs::read(&owner_path).unwrap();
    let mut child = ChildGuard::spawn(&fx, mode);
    child.receive(&["ready"]);
    child.go();
    child.receive(&[marker_label]);
    // The marker follows a real rowcount-one SQL CAS and explicit flush
    // (before commit) or transaction commit (after). Inspect the owned file
    // before allowing any parent-side SQLite connection to recover it.
    if !committed {
        assert_ne!(fs::read(&owner_path).unwrap(), owner_image_before);
        assert!(
            fx.0.join("owner/anchor.sqlite3-journal")
                .metadata()
                .unwrap()
                .len()
                > 0
        );
    } else {
        assert!(!fx.0.join("owner/anchor.sqlite3-journal").exists());
    }
    child.killed();
    assert_eq!(fs::read(fx.part()).unwrap(), source()[..NEXT_OFFSET]);
    let mut db = connect(&fx.0);
    assert_eq!(
        read(&db),
        if committed {
            next.clone()
        } else {
            active.clone()
        }
    );
    restart(&mut db);
    let observed = read(&db);
    assert!(
        !commit_cas(&mut db, &active, &next),
        "old active fence cannot advance after owner restart"
    );
    assert_eq!(read(&db), observed);
    // A coherent receiver rollback retains its old bytes but may not move
    // the owner record backwards. An uncommitted newer receiver likewise
    // cannot claim old owner state from its larger file.
    if committed {
        fx.restore_receiver(&old_snapshot);
    }
    let receiver_before = fx.snapshot_receiver();
    let c = challenge(&mut db).unwrap();
    assert_eq!(
        claim(&mut db, &fx.0, &c, true),
        Err(if committed {
            Refusal::OlderAnchor
        } else {
            Refusal::NewerReceiver
        })
    );
    let consumed = read(&db);
    // Only the challenge fence/phase changed; authoritative receipt exact.
    assert_eq!(
        consumed,
        Row {
            fence: c.fence + 1,
            phase: 0,
            ..observed.clone()
        }
    );
    assert_eq!(claim(&mut db, &fx.0, &c, true), Err(Refusal::Stale));
    assert_eq!(read(&db), consumed);
    assert_eq!(fx.snapshot_receiver(), receiver_before);
    // Fresh exact source proof and separate consent can recover only the
    // owner-committed historical prefix; fixture restore is test-owned.
    let exact_snapshot = if committed {
        &new_snapshot
    } else {
        &old_snapshot
    };
    fx.restore_receiver(exact_snapshot);
    let mut corrupt = exact_snapshot.1.clone();
    corrupt[BLOCK] ^= 0x80;
    fx.write_part(&corrupt);
    let c = challenge(&mut db).unwrap();
    assert_eq!(claim(&mut db, &fx.0, &c, true), Err(Refusal::Integrity));
    assert_eq!(fs::read(fx.part()).unwrap(), corrupt);
    assert_eq!(read(&db).digest, observed.digest);
    fx.restore_receiver(exact_snapshot);
    let c = challenge(&mut db).unwrap();
    assert_eq!(claim(&mut db, &fx.0, &c, false), Err(Refusal::Declined));
    assert_eq!(claim(&mut db, &fx.0, &c, true), Err(Refusal::Stale));
    let c = challenge(&mut db).unwrap();
    let active = claim(&mut db, &fx.0, &c, true).unwrap();
    let revoked = Row {
        revoked: 1,
        phase: 0,
        ..active.clone()
    };
    assert!(commit_cas(&mut db, &active, &revoked));
    drop(db);
    let mut db = connect(&fx.0);
    assert_eq!(read(&db), revoked);
    assert!(challenge(&mut db).is_none());
    assert_eq!(claim(&mut db, &fx.0, &c, true), Err(Refusal::Stale));
    assert!(!commit_cas(&mut db, &active, &observed));
}

#[test]
fn p14_024_durable_owner_abrupt_before_commit_keeps_old_receipt() {
    crash_case("before-commit", "uncommitted", false);
}
#[test]
fn p14_024_durable_owner_abrupt_after_commit_rejects_restored_receiver() {
    crash_case("after-commit", "committed-no-response", true);
}

// The caller supplies the exact owner observation authenticated by a witness
// outside both restore domains. This fixture keeps it in memory across DB
// reopen; it does not implement witness persistence or authentication.
#[derive(Debug, PartialEq, Eq)]
enum ReopenRefusal {
    Unavailable,
    Invalid,
    WitnessMismatch,
    Revoked,
}

fn check_reopened_owner(path: &Path, witness: &Row) -> Result<(), ReopenRefusal> {
    let metadata = fs::symlink_metadata(path).map_err(|_| ReopenRefusal::Unavailable)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(ReopenRefusal::Invalid);
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| ReopenRefusal::Invalid)?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")
        .map_err(|_| ReopenRefusal::Invalid)?;
    let observed = read_row(&db).map_err(|_| ReopenRefusal::Invalid)?;
    if &observed != witness {
        return Err(ReopenRefusal::WitnessMismatch);
    }
    if observed.revoked != 0 {
        return Err(ReopenRefusal::Revoked);
    }
    // Only a precondition for starting a separate fresh authorization.
    Ok(())
}

#[test]
fn p14_024_owner_reopen_refuses_missing_and_corrupt_db() {
    let fx = Fixture::new();
    let owner = fx.0.join("owner/anchor.sqlite3");
    let witness = read(&connect(&fx.0));
    let saved = fx.snapshot_receiver();
    assert_eq!(check_reopened_owner(&owner, &witness), Ok(()));

    let absent = fx.0.join("owner/absent.sqlite3");
    assert_eq!(
        check_reopened_owner(&absent, &witness),
        Err(ReopenRefusal::Unavailable)
    );
    assert!(!absent.exists());

    let corrupt = b"not an SQLite database";
    fs::write(&owner, corrupt).unwrap();
    assert_eq!(
        check_reopened_owner(&owner, &witness),
        Err(ReopenRefusal::Invalid)
    );
    assert_eq!(fs::read(&owner).unwrap(), corrupt);
    assert_eq!(fx.snapshot_receiver(), saved);
}

#[test]
fn p14_024_owner_reopen_refuses_restored_pre_revocation_image() {
    let fx = Fixture::new();
    let owner = fx.0.join("owner/anchor.sqlite3");
    let saved = fx.snapshot_receiver();
    let mut db = connect(&fx.0);
    let c = challenge(&mut db).unwrap();
    let active = claim(&mut db, &fx.0, &c, true).unwrap();
    let old_owner = fs::read(&owner).unwrap();
    let revoked = Row {
        fence: active.fence + 1,
        phase: 0,
        revoked: 1,
        ..active.clone()
    };
    assert!(commit_cas(&mut db, &active, &revoked));
    drop(db);
    assert_eq!(
        check_reopened_owner(&owner, &revoked),
        Err(ReopenRefusal::Revoked)
    );

    // Both local snapshots now describe the pre-revocation prefix. The old
    // receiver bytes are intact and pass rehash, but the owner image regressed.
    fs::write(&owner, &old_owner).unwrap();
    fx.restore_receiver(&saved);
    let receiver = read(&connect_receiver(&fx.0));
    assert!(rehash(&fx.0, &receiver));
    assert_eq!(read(&connect(&fx.0)), active);
    assert_eq!(
        check_reopened_owner(&owner, &revoked),
        Err(ReopenRefusal::WitnessMismatch)
    );
    assert_eq!(fs::read(&owner).unwrap(), old_owner);
    assert_eq!(fx.snapshot_receiver(), saved);
}

#[test]
fn p14_024_durable_owner_revocation_after_proof_before_claim_cas() {
    let fx = Fixture::new();
    let mut db = connect(&fx.0);
    let challenged = challenge(&mut db).unwrap();
    drop(db);
    let receiver_before = fx.snapshot_receiver();
    let mut child = ChildGuard::spawn(&fx, "revoke-after-proof");
    let ready = format!(
        "ready-{}-{}-{}",
        challenged.generation, challenged.fence, challenged.phase
    );
    child.receive(&[ready.as_str()]);
    child.go_keep_pipe();
    child.receive(&["proof-ready"]);

    // The independently running child observed this exact challenged row
    // and completed its synthetic consent + receiver rehash. Only now
    // does the parent commit revocation in its own SQLite transaction.
    let mut db = connect(&fx.0);
    assert_eq!(read(&db), challenged);
    let revoked = Row {
        fence: challenged.fence.checked_add(1).unwrap(),
        phase: 0,
        revoked: 1,
        ..challenged.clone()
    };
    assert!(commit_cas(&mut db, &challenged, &revoked));
    drop(db);
    assert_eq!(read(&connect(&fx.0)), revoked);
    let owner_path = fx.0.join("owner/anchor.sqlite3");
    let owner_after_revocation = fs::read(&owner_path).unwrap();
    assert_eq!(fx.snapshot_receiver(), receiver_before);

    // Child resumes after the durable revocation and must lose exact CAS,
    // not acquire a permit or rewrite the receiver. Its IPC is a fixture
    // stdin/stdout barrier, never a transport or actual authorization.
    child.go();
    child.receive(&["revoked-stale"]);
    child.finished();
    assert_eq!(fs::read(&owner_path).unwrap(), owner_after_revocation);
    assert_eq!(fx.snapshot_receiver(), receiver_before);

    let mut db = connect(&fx.0);
    assert_eq!(read(&db), revoked);
    assert!(challenge(&mut db).is_none());
    assert_eq!(
        claim(&mut db, &fx.0, &challenged, true),
        Err(Refusal::Stale)
    );
    assert_eq!(read(&db), revoked);
    assert_eq!(fx.snapshot_receiver(), receiver_before);
}
