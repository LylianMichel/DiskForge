//! P11-013 restricted reader policy experiment, compiled only in native tests.
//! No external execution, real signature verification, trust store, IPC or
//! product capability. All positive attestations/pins below are synthetic.
//! The existing BlockedUntilNativeAssociationProof gate remains unchanged.
use super::strict_text;
use sha2::{Digest, Sha256};

const MAX_BYTES: usize = 256 * 1024;
const MAX_AGE: u64 = 60;
type Hash = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReaderId {
    ControlledText,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Architecture {
    Arm64,
    X64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    volume: u64,
    object: u128,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReaderPin {
    reader: ReaderId,
    version: u32,
    arch: Architecture,
    // These values come from an independently trusted release manifest and
    // installation binding, never from the observed executable itself.
    full_pe_hash: Hash,
    signer_key_hash: Hash,
    manifest_hash: Hash,
    manifest_key_hash: Hash,
    manifest_expiry: u64,
    install_root: Identity,
    executable: Identity,
    absolute_path_hash: Hash,
}

// No reader is provisioned. The test-specific pin below is not a trusted
// publisher, not a certificate and not an active allowlist entry.
const DEFAULT_ALLOWLIST: &[ReaderPin] = &[];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verification {
    Valid,
    Invalid,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Revocation {
    Good,
    Revoked,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReaderEvidence {
    reader: ReaderId,
    version: u32,
    arch: Architecture,
    full_pe_hash: Hash,
    signer_key_hash: Hash,
    signature: Verification,
    revocation: Revocation,
    manifest_hash: Hash,
    manifest_key_hash: Hash,
    manifest_signature: Verification,
    manifest_expiry: u64,
    install_root: Identity,
    executable: Identity,
    absolute_path_hash: Hash,
    // Represent results of independent native checks still to be implemented.
    // These are not renderer-supplied values or a real proof in this fixture.
    local_ntfs: bool,
    ordinary_pe: bool,
    no_follow_ancestors: bool,
    single_link: bool,
    protected_install: bool,
    exact_held_identity: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    ReaderNotApproved,
    ReaderUnverified,
    ReaderChanged,
    SourceUnverified,
    Consent,
    Expired,
    Changed,
    Content,
    Ack,
}

fn reader_id(request: &str) -> Result<ReaderId, Refusal> {
    match request {
        "controlled-text" => Ok(ReaderId::ControlledText),
        _ => Err(Refusal::ReaderNotApproved),
    }
}
fn valid_reader(pin: &ReaderPin, observed: &ReaderEvidence, now: u64) -> bool {
    pin.version != 0
        && pin.full_pe_hash != [0; 32]
        && pin.signer_key_hash != [0; 32]
        && pin.manifest_hash != [0; 32]
        && pin.manifest_key_hash != [0; 32]
        && pin.absolute_path_hash != [0; 32]
        && pin.reader == observed.reader
        && pin.version == observed.version
        && pin.arch == observed.arch
        && pin.full_pe_hash == observed.full_pe_hash
        && pin.signer_key_hash == observed.signer_key_hash
        && pin.manifest_hash == observed.manifest_hash
        && pin.manifest_key_hash == observed.manifest_key_hash
        && pin.manifest_expiry == observed.manifest_expiry
        && now < pin.manifest_expiry
        && observed.signature == Verification::Valid
        && observed.revocation == Revocation::Good
        && observed.manifest_signature == Verification::Valid
        && pin.install_root == observed.install_root
        && pin.executable == observed.executable
        && pin.absolute_path_hash == observed.absolute_path_hash
        && observed.install_root.volume == observed.executable.volume
        && observed.install_root.object != 0
        && observed.executable.object != 0
        && observed.install_root != observed.executable
        && observed.local_ntfs
        && observed.ordinary_pe
        && observed.no_follow_ancestors
        && observed.single_link
        && observed.protected_install
        && observed.exact_held_identity
}
fn checked_reader(
    request: &str,
    allowlist: &[ReaderPin],
    first: ReaderEvidence,
    second: ReaderEvidence,
    now: u64,
) -> Result<ReaderPin, Refusal> {
    let requested = reader_id(request)?;
    let mut matched = allowlist.iter().filter(|pin| pin.reader == requested);
    let pin = matched.next().ok_or(Refusal::ReaderNotApproved)?;
    if matched.next().is_some() {
        return Err(Refusal::ReaderNotApproved);
    }
    if first != second {
        return Err(Refusal::ReaderChanged);
    }
    if !valid_reader(pin, &first, now) {
        return Err(Refusal::ReaderUnverified);
    }
    Ok(*pin)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SourceObservation {
    selection_epoch: u64,
    entry: u128,
    root: Identity,
    file: Identity,
    length: usize,
    modification: u64,
    // Existing native source-proof plus the proposed additional stream gate.
    scoped: bool,
    ordinary_txt: bool,
    no_follow: bool,
    single_link: bool,
    default_stream_only: bool,
}
fn valid_source(observed: &SourceObservation) -> bool {
    observed.selection_epoch != 0
        && observed.entry != 0
        && observed.root.volume == observed.file.volume
        && observed.root.object != 0
        && observed.file.object != 0
        && observed.root != observed.file
        && observed.length <= MAX_BYTES
        && observed.scoped
        && observed.ordinary_txt
        && observed.no_follow
        && observed.single_link
        && observed.default_stream_only
}
#[derive(Debug)]
struct PreparedFixture {
    pin: ReaderPin,
    reader: ReaderEvidence,
    source: SourceObservation,
    nonce: u128,
    prepared_at: u64,
}
fn prepare_fixture(
    request: &str,
    allowlist: &[ReaderPin],
    first: ReaderEvidence,
    second: ReaderEvidence,
    source: SourceObservation,
    nonce: u128,
    now: u64,
) -> Result<PreparedFixture, Refusal> {
    let pin = checked_reader(request, allowlist, first, second, now)?;
    if !valid_source(&source) || nonce == 0 {
        return Err(Refusal::SourceUnverified);
    }
    Ok(PreparedFixture {
        pin,
        reader: first,
        source,
        nonce,
        prepared_at: now,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FixtureConsent {
    Cancelled,
    Approved {
        reader: ReaderId,
        selection_epoch: u64,
        entry: u128,
        nonce: u128,
    },
}
struct ReadFixture {
    before: SourceObservation,
    after: SourceObservation,
    first_bytes: Vec<u8>,
    independently_read_bytes: Vec<u8>,
}
fn digest(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}
// A fixture-private in-memory immutable copy; never a source path, mutable
// file, tty command or handle authorizing a real launch.
#[derive(Debug)]
struct SnapshotFixture {
    bytes: Box<[u8]>,
    digest: Hash,
    nonce: u128,
    issued_at: u64,
    expires_at: u64,
}
fn confirm_fixture(
    prepared: PreparedFixture,
    consent: FixtureConsent,
    reader_now: ReaderEvidence,
    source_now: SourceObservation,
    now: u64,
    read_fixture: impl FnOnce() -> ReadFixture,
) -> Result<SnapshotFixture, Refusal> {
    if consent
        != (FixtureConsent::Approved {
            reader: prepared.pin.reader,
            selection_epoch: prepared.source.selection_epoch,
            entry: prepared.source.entry,
            nonce: prepared.nonce,
        })
    {
        return Err(Refusal::Consent);
    }
    let expires_at = prepared
        .prepared_at
        .checked_add(MAX_AGE)
        .ok_or(Refusal::Expired)?;
    if now < prepared.prepared_at || now >= expires_at {
        return Err(Refusal::Expired);
    }
    if reader_now != prepared.reader || !valid_reader(&prepared.pin, &reader_now, now) {
        return Err(Refusal::ReaderChanged);
    }
    if source_now != prepared.source || !valid_source(&source_now) {
        return Err(Refusal::Changed);
    }
    // Read only after a fresh, exact simulated confirmation. Never accept
    // a source change or rely solely on equality of its display name/size.
    let read = read_fixture();
    if read.before != source_now || read.after != source_now {
        return Err(Refusal::Changed);
    }
    if read.first_bytes.len() != source_now.length
        || read.independently_read_bytes.len() != source_now.length
        || !strict_text(&read.first_bytes)
        || !strict_text(&read.independently_read_bytes)
        || read.first_bytes != read.independently_read_bytes
    {
        return Err(Refusal::Content);
    }
    let first_hash = digest(&read.first_bytes);
    if digest(&read.independently_read_bytes) != first_hash {
        return Err(Refusal::Content);
    }
    Ok(SnapshotFixture {
        bytes: read.first_bytes.into_boxed_slice(),
        digest: first_hash,
        nonce: prepared.nonce,
        issued_at: now,
        expires_at: expires_at.min(prepared.pin.manifest_expiry),
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FixtureAck {
    nonce: u128,
    length: usize,
    digest: Hash,
}
// This consumer performs only an in-process fixture check. There are no
// subprocesses, renderer commands, paths, IPC or network in this module.
fn fixture_consumer(snapshot: &SnapshotFixture) -> Result<FixtureAck, Refusal> {
    if snapshot.bytes.len() > MAX_BYTES
        || !strict_text(&snapshot.bytes)
        || digest(&snapshot.bytes) != snapshot.digest
    {
        return Err(Refusal::Content);
    }
    Ok(FixtureAck {
        nonce: snapshot.nonce,
        length: snapshot.bytes.len(),
        digest: snapshot.digest,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FixtureOutcome {
    MockConsumptionOnlyRuntimeBlocked,
}
fn acknowledge_fixture(
    snapshot: SnapshotFixture,
    acks: &[FixtureAck],
    now: u64,
) -> Result<FixtureOutcome, Refusal> {
    if now < snapshot.issued_at || now >= snapshot.expires_at {
        return Err(Refusal::Expired);
    }
    if acks.len() != 1
        || acks[0]
            != (FixtureAck {
                nonce: snapshot.nonce,
                length: snapshot.bytes.len(),
                digest: snapshot.digest,
            })
    {
        return Err(Refusal::Ack);
    }
    // No successful launch token: this is only an in-memory acknowledgment.
    Ok(FixtureOutcome::MockConsumptionOnlyRuntimeBlocked)
}

mod tests {
    use super::*;
    const PIN: ReaderPin = ReaderPin {
        reader: ReaderId::ControlledText,
        version: 7,
        arch: Architecture::Arm64,
        full_pe_hash: [1; 32],
        signer_key_hash: [2; 32],
        manifest_hash: [3; 32],
        manifest_key_hash: [4; 32],
        manifest_expiry: 200,
        install_root: Identity {
            volume: 8,
            object: 10,
        },
        executable: Identity {
            volume: 8,
            object: 11,
        },
        absolute_path_hash: [5; 32],
    };
    // Deliberately separate synthetic evidence from the independent expected
    // fixture values above. These are not a certificate or a signed binary.
    const OBS: ReaderEvidence = ReaderEvidence {
        reader: ReaderId::ControlledText,
        version: 7,
        arch: Architecture::Arm64,
        full_pe_hash: [1; 32],
        signer_key_hash: [2; 32],
        signature: Verification::Valid,
        revocation: Revocation::Good,
        manifest_hash: [3; 32],
        manifest_key_hash: [4; 32],
        manifest_signature: Verification::Valid,
        manifest_expiry: 200,
        install_root: Identity {
            volume: 8,
            object: 10,
        },
        executable: Identity {
            volume: 8,
            object: 11,
        },
        absolute_path_hash: [5; 32],
        local_ntfs: true,
        ordinary_pe: true,
        no_follow_ancestors: true,
        single_link: true,
        protected_install: true,
        exact_held_identity: true,
    };
    const BODY: &[u8] = b"fixture reader text";
    fn source(length: usize) -> SourceObservation {
        SourceObservation {
            selection_epoch: 12,
            entry: 13,
            root: Identity {
                volume: 3,
                object: 20,
            },
            file: Identity {
                volume: 3,
                object: 21,
            },
            length,
            modification: 5,
            scoped: true,
            ordinary_txt: true,
            no_follow: true,
            single_link: true,
            default_stream_only: true,
        }
    }
    fn prepared(src: SourceObservation) -> PreparedFixture {
        prepare_fixture("controlled-text", &[PIN], OBS, OBS, src, 987, 100).unwrap()
    }
    fn approved(src: SourceObservation) -> FixtureConsent {
        FixtureConsent::Approved {
            reader: ReaderId::ControlledText,
            selection_epoch: src.selection_epoch,
            entry: src.entry,
            nonce: 987,
        }
    }
    fn reads(src: SourceObservation, bytes: &[u8]) -> ReadFixture {
        ReadFixture {
            before: src,
            after: src,
            first_bytes: bytes.to_vec(),
            independently_read_bytes: bytes.to_vec(),
        }
    }
    fn snapshot() -> SnapshotFixture {
        let src = source(BODY.len());
        confirm_fixture(prepared(src), approved(src), OBS, src, 101, || {
            reads(src, BODY)
        })
        .unwrap()
    }

    #[test]
    fn p11_013_trusted_reader_empty_allowlist_and_unknown_are_blocked() {
        assert!(DEFAULT_ALLOWLIST.is_empty());
        assert_eq!(
            checked_reader("controlled-text", DEFAULT_ALLOWLIST, OBS, OBS, 100),
            Err(Refusal::ReaderNotApproved)
        );
        for request in [
            "",
            "notepad.exe",
            "C:\\Windows\\reader.exe",
            "controlled-text --open",
            "https://example.invalid",
            "controlled-text ",
        ] {
            assert_eq!(
                checked_reader(request, &[PIN], OBS, OBS, 100),
                Err(Refusal::ReaderNotApproved)
            );
        }
        assert_eq!(
            checked_reader("controlled-text", &[PIN, PIN], OBS, OBS, 100),
            Err(Refusal::ReaderNotApproved)
        );
    }

    #[test]
    fn p11_013_trusted_reader_exact_independent_pin_and_all_unknowns_refuse() {
        assert_eq!(
            checked_reader("controlled-text", &[PIN], OBS, OBS, 100),
            Ok(PIN)
        );
        for altered in [
            ReaderEvidence { version: 8, ..OBS },
            ReaderEvidence {
                arch: Architecture::X64,
                ..OBS
            },
            ReaderEvidence {
                full_pe_hash: [9; 32],
                ..OBS
            },
            ReaderEvidence {
                signer_key_hash: [9; 32],
                ..OBS
            },
            ReaderEvidence {
                signature: Verification::Invalid,
                ..OBS
            },
            ReaderEvidence {
                signature: Verification::Unknown,
                ..OBS
            },
            ReaderEvidence {
                revocation: Revocation::Revoked,
                ..OBS
            },
            ReaderEvidence {
                revocation: Revocation::Unknown,
                ..OBS
            },
            ReaderEvidence {
                manifest_hash: [9; 32],
                ..OBS
            },
            ReaderEvidence {
                manifest_key_hash: [9; 32],
                ..OBS
            },
            ReaderEvidence {
                manifest_signature: Verification::Invalid,
                ..OBS
            },
            ReaderEvidence {
                manifest_signature: Verification::Unknown,
                ..OBS
            },
            ReaderEvidence {
                manifest_expiry: 201,
                ..OBS
            },
            ReaderEvidence {
                install_root: Identity {
                    volume: 8,
                    object: 12,
                },
                ..OBS
            },
            ReaderEvidence {
                executable: Identity {
                    volume: 8,
                    object: 99,
                },
                ..OBS
            },
            ReaderEvidence {
                executable: Identity {
                    volume: 9,
                    object: 11,
                },
                ..OBS
            },
            ReaderEvidence {
                absolute_path_hash: [9; 32],
                ..OBS
            },
            ReaderEvidence {
                local_ntfs: false,
                ..OBS
            },
            ReaderEvidence {
                ordinary_pe: false,
                ..OBS
            },
            ReaderEvidence {
                no_follow_ancestors: false,
                ..OBS
            },
            ReaderEvidence {
                single_link: false,
                ..OBS
            },
            ReaderEvidence {
                protected_install: false,
                ..OBS
            },
            ReaderEvidence {
                exact_held_identity: false,
                ..OBS
            },
        ] {
            assert_eq!(
                checked_reader("controlled-text", &[PIN], altered, altered, 100),
                Err(Refusal::ReaderUnverified)
            );
            assert_eq!(
                checked_reader("controlled-text", &[PIN], OBS, altered, 100),
                Err(Refusal::ReaderChanged)
            );
        }
        assert_eq!(
            checked_reader("controlled-text", &[PIN], OBS, OBS, 200),
            Err(Refusal::ReaderUnverified)
        );
    }

    #[test]
    fn p11_013_trusted_reader_cancel_stale_and_expiry_precede_read() {
        let src = source(BODY.len());
        assert_eq!(
            confirm_fixture(
                prepared(src),
                FixtureConsent::Cancelled,
                OBS,
                src,
                101,
                || panic!("cancelled read")
            )
            .unwrap_err(),
            Refusal::Consent
        );
        for consent in [
            FixtureConsent::Approved {
                reader: ReaderId::ControlledText,
                selection_epoch: 11,
                entry: src.entry,
                nonce: 987,
            },
            FixtureConsent::Approved {
                reader: ReaderId::ControlledText,
                selection_epoch: src.selection_epoch,
                entry: 99,
                nonce: 987,
            },
            FixtureConsent::Approved {
                reader: ReaderId::ControlledText,
                selection_epoch: src.selection_epoch,
                entry: src.entry,
                nonce: 988,
            },
        ] {
            assert_eq!(
                confirm_fixture(prepared(src), consent, OBS, src, 101, || panic!(
                    "foreign consent read"
                ))
                .unwrap_err(),
                Refusal::Consent
            );
        }
        for current in [
            SourceObservation {
                selection_epoch: 13,
                ..src
            },
            SourceObservation { entry: 99, ..src },
            SourceObservation {
                file: Identity {
                    volume: 3,
                    object: 23,
                },
                ..src
            },
            SourceObservation {
                modification: 6,
                ..src
            },
        ] {
            assert_eq!(
                confirm_fixture(prepared(src), approved(src), OBS, current, 101, || panic!(
                    "stale read"
                ))
                .unwrap_err(),
                Refusal::Changed
            );
        }
        assert_eq!(
            confirm_fixture(
                prepared(src),
                approved(src),
                ReaderEvidence {
                    full_pe_hash: [9; 32],
                    ..OBS
                },
                src,
                101,
                || panic!("changed reader read")
            )
            .unwrap_err(),
            Refusal::ReaderChanged
        );
        for now in [99, 160, 200] {
            assert_eq!(
                confirm_fixture(prepared(src), approved(src), OBS, src, now, || panic!(
                    "expired read"
                ))
                .unwrap_err(),
                Refusal::Expired
            );
        }
    }

    #[test]
    fn p11_013_trusted_reader_source_refuses_unsafe_or_changed_bytes() {
        let src = source(BODY.len());
        for invalid in [
            SourceObservation {
                length: MAX_BYTES + 1,
                ..src
            },
            SourceObservation {
                scoped: false,
                ..src
            },
            SourceObservation {
                ordinary_txt: false,
                ..src
            },
            SourceObservation {
                no_follow: false,
                ..src
            },
            SourceObservation {
                single_link: false,
                ..src
            },
            SourceObservation {
                default_stream_only: false,
                ..src
            },
        ] {
            assert_eq!(
                prepare_fixture("controlled-text", &[PIN], OBS, OBS, invalid, 987, 100)
                    .unwrap_err(),
                Refusal::SourceUnverified
            );
        }
        let invalid = [
            [0xff].as_slice(),
            b"nul\0".as_slice(),
            "\u{202e}".as_bytes(),
        ];
        for bytes in invalid {
            let src = source(bytes.len());
            assert_eq!(
                confirm_fixture(prepared(src), approved(src), OBS, src, 101, || reads(
                    src, bytes
                ))
                .unwrap_err(),
                Refusal::Content
            );
        }
        let mut read = reads(src, BODY);
        read.independently_read_bytes[0] ^= 1;
        assert_eq!(
            confirm_fixture(prepared(src), approved(src), OBS, src, 101, || read).unwrap_err(),
            Refusal::Content
        );
        let mut read = reads(src, BODY);
        read.after.modification += 1;
        assert_eq!(
            confirm_fixture(prepared(src), approved(src), OBS, src, 101, || read).unwrap_err(),
            Refusal::Changed
        );
    }

    #[test]
    fn p11_013_trusted_reader_bounded_snapshot_is_owned_and_ack_is_mock_only() {
        for bytes in [
            vec![],
            vec![b'x'; MAX_BYTES],
            "été\r\n\tfin".as_bytes().to_vec(),
        ] {
            let mut original = bytes.clone();
            let src = source(original.len());
            let snapshot = confirm_fixture(prepared(src), approved(src), OBS, src, 101, || {
                reads(src, &original)
            })
            .unwrap();
            original.fill(0);
            assert_eq!(&*snapshot.bytes, &bytes);
            assert_eq!(snapshot.digest, digest(&bytes));
            let ack = fixture_consumer(&snapshot).unwrap();
            assert_eq!(
                acknowledge_fixture(snapshot, &[ack], 102),
                Ok(FixtureOutcome::MockConsumptionOnlyRuntimeBlocked)
            );
        }
    }

    #[test]
    fn p11_013_trusted_reader_ack_exact_once_and_bounded_lifetime() {
        let ack = fixture_consumer(&snapshot()).unwrap();
        for wrong in [
            FixtureAck { nonce: 988, ..ack },
            FixtureAck {
                length: ack.length + 1,
                ..ack
            },
            FixtureAck {
                digest: [9; 32],
                ..ack
            },
        ] {
            assert_eq!(
                acknowledge_fixture(snapshot(), &[wrong], 102),
                Err(Refusal::Ack)
            );
        }
        assert_eq!(acknowledge_fixture(snapshot(), &[], 102), Err(Refusal::Ack));
        assert_eq!(
            acknowledge_fixture(snapshot(), &[ack, ack], 102),
            Err(Refusal::Ack)
        );
        for now in [100, 160] {
            assert_eq!(
                acknowledge_fixture(snapshot(), &[ack], now),
                Err(Refusal::Expired)
            );
        }
    }
}
