//! Test-only composition of the *local* phase fence and existing journaled
//! worker. No actual modal, trusted native-owner claim or distributed grant.
use super::{Gate, OwnerStamp, Phase, PlanBinding, PublicationPermit, Refusal, RootIdentity};
use crate::transfer::remote_restore::{
    execute_journaled, journal, only_part, CheckedRemoteDownload, RestoreFailure, PART_NAME,
};
#[cfg(not(windows))]
use cap_std::{ambient_authority, fs::Dir};
use diskforge_domain::{homecloud::contract::DisplayName, syncforge::sync_contract::Digest};
use diskforge_scanner::CancellationToken;
use sha2::{Digest as _, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const CONTENT: &[u8] = b"fixture owner publication barrier";
const NAME: &str = "synthetic.txt";
const OWNER: OwnerStamp = OwnerStamp {
    window_key: 10,
    process: 11,
    thread: 12,
    generation: 1,
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);
const MAX_FIXTURE_ATTEMPTS: usize = 128;

fn allocate_fixture_dir(base: &Path, prefix: &str, seq: &AtomicU64) -> io::Result<PathBuf> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    // Concurrent tests may observe the same clock tick. Claim the path
    // with an exclusive directory creation, never by opening an existing path.
    for _ in 0..MAX_FIXTURE_ATTEMPTS {
        let suffix = seq.fetch_add(1, Ordering::Relaxed);
        let path = base.join(format!("{prefix}-{suffix}"));
        match builder.create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "cannot allocate a unique owner publication fixture directory",
    ))
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let prefix = format!(
            "df-owner-publication-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        Self(
            allocate_fixture_dir(&std::env::temp_dir(), &prefix, &NEXT_FIXTURE)
                .expect("unique owner publication fixture directory"),
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only the unique disposable fixture; no real user path.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn fixture_directories_are_unique_and_existing_entries_are_preserved() {
    // All deliberately colliding names live inside a newly allocated fixture.
    let owned = Fixture::new();
    let seq = AtomicU64::new(0);
    let barrier = std::sync::Barrier::new(16);
    let existing_dir = owned.0.join("same-0");
    let existing_file = owned.0.join("same-1");
    fs::create_dir(&existing_dir).unwrap();
    fs::write(existing_dir.join("sentinel"), b"untouched").unwrap();
    fs::write(&existing_file, b"regular-file").unwrap();

    let paths = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..16)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    allocate_fixture_dir(&owned.0, "same", &seq).unwrap()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        paths
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        paths.len()
    );
    assert_eq!(paths.len(), 16);
    assert_eq!(seq.load(Ordering::Relaxed), 18);
    assert!(paths
        .iter()
        .all(|path| path.is_dir() && path != &existing_dir && path != &existing_file));
    assert_eq!(
        fs::read(existing_dir.join("sentinel")).unwrap(),
        b"untouched"
    );
    assert_eq!(fs::read(&existing_file).unwrap(), b"regular-file");
}

#[test]
fn fixture_directory_allocation_has_bounded_collision_retries() {
    let owned = Fixture::new();
    let seq = AtomicU64::new(0);
    for suffix in 0..MAX_FIXTURE_ATTEMPTS {
        fs::create_dir(owned.0.join(format!("bounded-{suffix}"))).unwrap();
    }
    let failure = allocate_fixture_dir(&owned.0, "bounded", &seq).unwrap_err();
    assert_eq!(failure.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(seq.load(Ordering::Relaxed), MAX_FIXTURE_ATTEMPTS as u64);
    assert_eq!(
        fs::symlink_metadata(owned.0.join(format!("bounded-{MAX_FIXTURE_ATTEMPTS}")))
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    for suffix in 0..MAX_FIXTURE_ATTEMPTS {
        assert_eq!(
            fs::read_dir(owned.0.join(format!("bounded-{suffix}")))
                .unwrap()
                .count(),
            0
        );
    }

    // Only collisions are retried; another I/O error is returned immediately.
    let seq = AtomicU64::new(0);
    let missing_parent = owned.0.join("missing");
    assert_eq!(
        allocate_fixture_dir(&missing_parent, "unused", &seq)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(seq.load(Ordering::Relaxed), 1);
}

#[derive(Clone, Copy)]
enum Scenario {
    RevokeBefore,
    RevokeAfter,
    CollisionAfter,
}

fn exercise(scenario: Scenario) {
    let source = Fixture::new();
    let destination = Fixture::new();
    let store = Fixture::new();
    let source_path = source.0.join("source.txt");
    fs::write(&source_path, CONTENT).unwrap();
    let original = fs::read(&source_path).unwrap();
    let independent: [u8; 32] = Sha256::digest(&original).into();
    let digest = Digest::new(
        &independent
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    )
    .unwrap();
    let checked = CheckedRemoteDownload::from_verified_response(
        CONTENT,
        CONTENT.len() as u64,
        &digest,
        &digest,
    )
    .unwrap();
    let plan = PlanBinding {
        pairing_nonce: [1; 32],
        local_pin: [2; 32],
        peer_pin: [3; 32],
        scope_digest: [4; 32],
        source: [5; 32],
        version: 1,
        plan_digest: [6; 32],
        whole_sha256: independent,
        output_name_digest: Sha256::digest(NAME.as_bytes()).into(),
        total: CONTENT.len() as u64,
        quota: CONTENT.len() as u64,
        revocation_epoch: 1,
    };
    #[cfg(windows)]
    let (dir, root) = {
        use crate::transfer::windows;
        use std::os::windows::io::AsRawHandle;
        let dir = windows::open_destination(&destination.0).unwrap();
        let (volume, index) = windows::file_id(dir.as_raw_handle()).unwrap();
        (dir, RootIdentity(volume, index))
    };
    #[cfg(not(windows))]
    let (dir, root) = {
        use std::os::unix::fs::MetadataExt;
        // Test-only Unix synthetic root; not a native Windows capability.
        (
            Dir::open_ambient_dir(&destination.0, ambient_authority()).unwrap(),
            RootIdentity(1, fs::metadata(&destination.0).unwrap().ino()),
        )
    };
    let gate = Gate::new(OWNER, plan).unwrap();
    gate.reserve_picker(OWNER, plan).unwrap();
    gate.select(OWNER, plan, root).unwrap();
    // Explicitly synthetic fixture confirmation, never a real owner claim.
    gate.confirm(OWNER, plan, root).unwrap();
    gate.begin_staging(OWNER, plan, root).unwrap();
    let journal_path = store.0.join("homecloud-restore-journal.sqlite3");
    let journal = journal::RemoteRestoreJournal::fixture_create_new(&journal_path).unwrap();
    let mut permit: Option<PublicationPermit<'_>> = None;
    let filename = DisplayName::new(NAME).unwrap();
    let result = execute_journaled(
        &journal,
        &checked,
        &dir,
        &filename,
        Ok(u64::MAX),
        &CancellationToken::default(),
        || gate.require_phase(OWNER, plan, Phase::Staging).is_ok(),
        |part, dir, name, _| {
            only_part(dir)?;
            #[cfg(windows)]
            {
                use crate::transfer::windows;
                windows::available(dir, &destination.0).map_err(io::Error::other)?;
                windows::revalidate_partial(dir, part)?;
            }
            // Existing worker has fsynced and rehashed its exclusive part
            // and persisted "verified" before invoking this callback.
            assert_eq!(journal.fixture_rows()[0].status, "verified");
            gate.finalize(OWNER, plan, root).unwrap();
            if matches!(scenario, Scenario::RevokeBefore) {
                gate.revoke().unwrap();
                assert!(matches!(
                    gate.begin_publication(OWNER, plan, root),
                    Err(Refusal::Revoked)
                ));
                return Err(io::Error::other("fixture revoked before publication"));
            }
            permit = Some(gate.begin_publication(OWNER, plan, root).unwrap());
            assert_eq!(gate.revoke(), Err(Refusal::TooLate));
            if matches!(scenario, Scenario::CollisionAfter) {
                // Synthetic unrelated late collision. Never replace.
                dir.write(name, b"preserve synthetic target")?;
            }
            #[cfg(windows)]
            return crate::transfer::windows::publish(part, dir, name);
            #[cfg(not(windows))]
            {
                // Same no-replace *fixture* hard-link primitive used in
                // existing remote_restore tests; no Linux production writer.
                super::super::tests::fixture_publish(part, dir, name)
            }
        },
    );
    match scenario {
        Scenario::RevokeBefore => {
            assert!(matches!(result, Err(RestoreFailure::OutcomeUnconfirmed)));
            assert_eq!(gate.phase().unwrap(), Phase::Revoked);
            assert!(permit.is_none());
            assert!(dir.symlink_metadata(NAME).is_err());
            assert_eq!(dir.read(PART_NAME).unwrap(), CONTENT);
            assert_eq!(journal.fixture_rows()[0].status, "verified");
        }
        Scenario::RevokeAfter => {
            assert!(result.is_ok());
            permit.take().unwrap().committed().unwrap();
            assert_eq!(gate.phase().unwrap(), Phase::Committed);
            assert_eq!(dir.read(NAME).unwrap(), CONTENT);
            assert!(dir.symlink_metadata(PART_NAME).is_err());
            assert_eq!(journal.fixture_rows()[0].status, "published");
        }
        Scenario::CollisionAfter => {
            assert!(matches!(result, Err(RestoreFailure::OutcomeUnconfirmed)));
            drop(permit.take());
            assert_eq!(gate.phase().unwrap(), Phase::Uncertain);
            assert_eq!(dir.read(NAME).unwrap(), b"preserve synthetic target");
            assert_eq!(dir.read(PART_NAME).unwrap(), CONTENT);
            assert_eq!(journal.fixture_rows()[0].status, "verified");
        }
    }
    assert_eq!(fs::read(source_path).unwrap(), original);
    drop(permit);
}

#[test]
fn revoked_before_barrier_preserves_verified_part_and_no_final_name() {
    exercise(Scenario::RevokeBefore)
}
#[test]
fn revoked_after_barrier_refuses_cancel_and_records_actual_publication() {
    exercise(Scenario::RevokeAfter)
}
#[test]
fn late_collision_does_not_replace_or_claim_rollback() {
    exercise(Scenario::CollisionAfter)
}
