//! Test-only byte proof: in-memory Read, real SHA-256, no payload publication.
//! The plan and independent final digest are fixture evidence only. No path,
//! filesystem, socket, IPC, grant, persistent state or runtime transport.

use super::{
    block_receipts_mock::{
        BlockError, BlockEvidence, BlockPlan, MockReceipt, ReceiptDecision, ReceiptLedger,
        FIXTURE_MAX_BLOCKS_PER_FILE,
    },
    grant_mock::FixtureDecision,
    sync_contract::{Digest, Identifier},
};
use super::fixture_block_size::BLOCK_BYTES;
use diskforge_scanner::CancellationToken;
use sha2::{Digest as _, Sha256};
use std::io::{self, Read};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Refusal {
    Plan(BlockError),
    Unauthorized,
    WrongPlan,
    ReplayedOrOutOfOrder,
    WrongSize,
    Interrupted,
    Truncated,
    Suffix,
    BlockHash,
    FinalHash,
    Cancelled,
    Failed,
}

struct Verifier {
    ledger: ReceiptLedger,
    expected: Vec<BlockEvidence>,
    whole: Sha256,
    independent_final: Digest,
    next: usize,
    failed: bool,
}

impl Verifier {
    fn new(
        id: Identifier,
        generation: u64,
        total: u64,
        quota: u64,
        expected: Vec<BlockEvidence>,
        independent_final: Digest,
    ) -> Result<Self, Refusal> {
        // Bound the metadata clone before calling the existing plan validator.
        if expected.len() > FIXTURE_MAX_BLOCKS_PER_FILE {
            return Err(Refusal::Plan(BlockError::Limit));
        }
        // The existing plan owns all geometry, quota and shared wire limits.
        let plan = BlockPlan::new(id, generation, total, quota, expected.clone())
            .map_err(Refusal::Plan)?;
        Ok(Self {
            ledger: ReceiptLedger::new(plan),
            expected,
            whole: Sha256::new(),
            independent_final,
            next: 0,
            failed: false,
        })
    }

    fn accept<R: Read>(
        &mut self,
        id: &Identifier,
        generation: u64,
        offset: u64,
        size: u64,
        decision: FixtureDecision,
        reader: &mut R,
        cancel: &CancellationToken,
    ) -> Result<(), Refusal> {
        if self.failed {
            return Err(Refusal::Failed);
        }
        let result = self.accept_inner(id, generation, offset, size, decision, reader, cancel);
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn accept_inner<R: Read>(
        &mut self,
        id: &Identifier,
        generation: u64,
        offset: u64,
        size: u64,
        decision: FixtureDecision,
        reader: &mut R,
        cancel: &CancellationToken,
    ) -> Result<(), Refusal> {
        ensure_live(cancel)?;
        if decision != FixtureDecision::EligibleFixtureOnly {
            return Err(Refusal::Unauthorized);
        }
        if self.ledger.plan().plan_id() != id || self.ledger.plan().generation() != generation {
            return Err(Refusal::WrongPlan);
        }
        let expected = self
            .expected
            .get(self.next)
            .ok_or(Refusal::ReplayedOrOutOfOrder)?;
        if offset != expected.offset {
            return Err(Refusal::ReplayedOrOutOfOrder);
        }
        if size != expected.size_bytes {
            return Err(Refusal::WrongSize);
        }
        let mut block_hash = Sha256::new();
        // Commit the candidate whole-file digest only after the actual block
        // hash and receipt are both accepted. No payload buffering or writing.
        let mut candidate = self.whole.clone();
        let mut remaining = size;
        let mut buffer = vec![0; BLOCK_BYTES];
        while remaining != 0 {
            ensure_live(cancel)?;
            let bound = remaining.min(BLOCK_BYTES as u64) as usize;
            let count = reader
                .read(&mut buffer[..bound])
                .map_err(|_| Refusal::Interrupted)?;
            ensure_live(cancel)?;
            if count == 0 || count > bound {
                return Err(Refusal::Truncated);
            }
            block_hash.update(&buffer[..count]);
            candidate.update(&buffer[..count]);
            remaining -= count as u64;
        }
        let actual = hash_label(block_hash);
        if actual != expected.digest_label {
            return Err(Refusal::BlockHash);
        }
        ensure_live(cancel)?;
        let receipt = MockReceipt {
            plan_id: id.clone(),
            generation,
            block: BlockEvidence {
                offset,
                size_bytes: size,
                digest_label: actual,
            },
        };
        // Exact sequential receipt only. The bookkeeping fixture supports
        // idempotent duplicates; this byte proof deliberately refuses replay.
        if self
            .ledger
            .record(&receipt, decision)
            .map_err(Refusal::Plan)?
            != ReceiptDecision::RecordedFixture
        {
            return Err(Refusal::ReplayedOrOutOfOrder);
        }
        self.whole = candidate;
        self.next += 1;
        Ok(())
    }

    fn finish<R: Read>(self, reader: &mut R, cancel: &CancellationToken) -> Result<(), Refusal> {
        if self.failed {
            return Err(Refusal::Failed);
        }
        ensure_live(cancel)?;
        if !self.ledger.complete() || self.next != self.expected.len() {
            return Err(Refusal::Truncated);
        }
        // Exactly one byte read to refuse trailing payload, never unbounded drain.
        let mut extra = [0; 1];
        let count = reader.read(&mut extra).map_err(|_| Refusal::Interrupted)?;
        ensure_live(cancel)?;
        if count != 0 {
            return Err(Refusal::Suffix);
        }
        if hash_label(self.whole) != self.independent_final {
            return Err(Refusal::FinalHash);
        }
        Ok(())
    }
}

fn ensure_live(cancel: &CancellationToken) -> Result<(), Refusal> {
    if cancel.is_cancelled() {
        Err(Refusal::Cancelled)
    } else {
        Ok(())
    }
}

fn hash_label(hasher: Sha256) -> Digest {
    Digest::new(
        &hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    )
    .unwrap()
}

fn label(bytes: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hash_label(hasher)
}

fn id() -> Identifier {
    Identifier::new("fixture-payload").unwrap()
}

fn evidence(offset: u64, bytes: &[u8]) -> BlockEvidence {
    BlockEvidence {
        offset,
        size_bytes: bytes.len() as u64,
        digest_label: label(bytes),
    }
}

fn fixture() -> Verifier {
    Verifier::new(
        id(),
        1,
        7,
        7,
        vec![evidence(0, b"abcd"), evidence(4, b"efg")],
        label(b"abcdefg"),
    )
    .unwrap()
}

const ELIGIBLE: FixtureDecision = FixtureDecision::EligibleFixtureOnly;

/// Observable synthetic short reads, with no access outside the slice.
struct BoundedRead<'a> {
    rest: &'a [u8],
    calls: usize,
    cancel_on_read: Option<CancellationToken>,
}

impl<'a> BoundedRead<'a> {
    fn new(rest: &'a [u8]) -> Self {
        Self {
            rest,
            calls: 0,
            cancel_on_read: None,
        }
    }
}

impl Read for BoundedRead<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        assert!(out.len() <= BLOCK_BYTES);
        self.calls += 1;
        let n = out.len().min(self.rest.len()).min(4096);
        out[..n].copy_from_slice(&self.rest[..n]);
        self.rest = &self.rest[n..];
        if let Some(cancel) = &self.cancel_on_read {
            cancel.cancel();
        }
        Ok(n)
    }
}

fn accept(
    v: &mut Verifier,
    offset: u64,
    size: u64,
    reader: &mut impl Read,
    cancel: &CancellationToken,
) -> Result<(), Refusal> {
    v.accept(&id(), 1, offset, size, ELIGIBLE, reader, cancel)
}

#[test]
fn p14_022_actual_bytes_are_bounded_and_independently_hashed() {
    use super::block_receipts_mock::FIXTURE_MAX_BLOCK_BYTES;
    let first = FIXTURE_MAX_BLOCK_BYTES as usize;
    let mut trusted = vec![b'a'; first];
    trusted.extend_from_slice(b"fixture tail");
    let expected = vec![
        evidence(0, &trusted[..first]),
        evidence(first as u64, &trusted[first..]),
    ];
    let mut v = Verifier::new(
        id(),
        1,
        trusted.len() as u64,
        trusted.len() as u64,
        expected,
        label(&trusted),
    )
    .unwrap();
    // Independent copy, with actual short Read returns rather than hash labels.
    let transmitted = trusted.clone();
    let mut reader = BoundedRead::new(&transmitted);
    let cancel = CancellationToken::default();
    accept(&mut v, 0, first as u64, &mut reader, &cancel).unwrap();
    accept(
        &mut v,
        first as u64,
        (trusted.len() - first) as u64,
        &mut reader,
        &cancel,
    )
    .unwrap();
    assert_eq!(v.ledger.accepted_bytes(), trusted.len() as u64);
    assert!(reader.calls > first / BLOCK_BYTES);
    assert_eq!(v.finish(&mut reader, &cancel), Ok(()));
    assert!(reader.rest.is_empty());
}

#[test]
fn p14_022_quota_wrong_frame_and_replay_refuse_before_read() {
    assert!(matches!(
        Verifier::new(id(), 1, 4, 3, vec![evidence(0, b"abcd")], label(b"abcd")),
        Err(Refusal::Plan(BlockError::Quota))
    ));
    let cancel = CancellationToken::default();
    let mut input = BoundedRead::new(b"abcdefg");
    let mut v = fixture();
    assert_eq!(
        v.accept(&id(), 2, 0, 4, ELIGIBLE, &mut input, &cancel),
        Err(Refusal::WrongPlan)
    );
    let mut v = fixture();
    assert_eq!(
        v.accept(
            &id(),
            1,
            0,
            4,
            FixtureDecision::InactivePair,
            &mut input,
            &cancel
        ),
        Err(Refusal::Unauthorized)
    );
    let mut v = fixture();
    assert_eq!(
        accept(&mut v, 0, 5, &mut input, &cancel),
        Err(Refusal::WrongSize)
    );
    assert_eq!(input.calls, 0);
    let mut v = fixture();
    accept(&mut v, 0, 4, &mut input, &cancel).unwrap();
    let before = input.calls;
    assert_eq!(
        accept(&mut v, 0, 4, &mut input, &cancel),
        Err(Refusal::ReplayedOrOutOfOrder)
    );
    assert_eq!(input.calls, before);
    assert_eq!(v.ledger.accepted_bytes(), 4);
    assert_eq!(v.finish(&mut input, &cancel), Err(Refusal::Failed));
}

#[test]
fn p14_022_truncated_corrupted_suffix_and_wrong_final_digest_refused() {
    let cancel = CancellationToken::default();
    let mut v = fixture();
    let mut short = BoundedRead::new(b"abc");
    assert_eq!(
        accept(&mut v, 0, 4, &mut short, &cancel),
        Err(Refusal::Truncated)
    );
    assert_eq!(v.ledger.accepted_bytes(), 0);

    let mut v = fixture();
    let mut corrupt = BoundedRead::new(b"abXd");
    assert_eq!(
        accept(&mut v, 0, 4, &mut corrupt, &cancel),
        Err(Refusal::BlockHash)
    );
    assert_eq!(v.ledger.accepted_bytes(), 0);

    let mut v = fixture();
    let mut extra = BoundedRead::new(b"abcdefg!");
    accept(&mut v, 0, 4, &mut extra, &cancel).unwrap();
    accept(&mut v, 4, 3, &mut extra, &cancel).unwrap();
    assert_eq!(v.finish(&mut extra, &cancel), Err(Refusal::Suffix));

    let mut v = fixture();
    v.independent_final = label(b"other independently observed bytes");
    let mut input = BoundedRead::new(b"abcdefg");
    accept(&mut v, 0, 4, &mut input, &cancel).unwrap();
    accept(&mut v, 4, 3, &mut input, &cancel).unwrap();
    assert_eq!(v.finish(&mut input, &cancel), Err(Refusal::FinalHash));
}

#[test]
fn p14_022_cancellation_before_and_during_read_never_records_block() {
    let cancel = CancellationToken::default();
    cancel.cancel();
    let mut v = fixture();
    let mut input = BoundedRead::new(b"abcdefg");
    assert_eq!(
        accept(&mut v, 0, 4, &mut input, &cancel),
        Err(Refusal::Cancelled)
    );
    assert_eq!(input.calls, 0);
    assert_eq!(v.ledger.accepted_bytes(), 0);

    let cancel = CancellationToken::default();
    let mut v = fixture();
    let mut input = BoundedRead::new(b"abcdefg");
    input.cancel_on_read = Some(cancel.clone());
    assert_eq!(
        accept(&mut v, 0, 4, &mut input, &cancel),
        Err(Refusal::Cancelled)
    );
    assert_eq!(input.calls, 1);
    assert_eq!(v.ledger.accepted_bytes(), 0);
    assert_eq!(v.finish(&mut input, &cancel), Err(Refusal::Failed));
}

#[test]
fn p14_022_interrupted_read_and_empty_fixture_are_explicit() {
    struct Fault;
    impl Read for Fault {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("synthetic disconnect"))
        }
    }
    let cancel = CancellationToken::default();
    let mut v = fixture();
    assert_eq!(
        accept(&mut v, 0, 4, &mut Fault, &cancel),
        Err(Refusal::Interrupted)
    );
    assert_eq!(v.ledger.accepted_bytes(), 0);

    let v = Verifier::new(id(), 1, 0, 0, vec![], label(b"")).unwrap();
    let mut empty = BoundedRead::new(b"");
    assert_eq!(v.finish(&mut empty, &cancel), Ok(()));
    assert_eq!(empty.calls, 1);
}


/// Private test-only composition seam: the same immutable input slice that
/// passes the existing verifier may be independently rehashed by the
/// native publication fixture. This never grants a filesystem capability.
pub(super) fn verify_fixture_input(
    input: &[u8],
    expected: Vec<BlockEvidence>,
    total: u64,
    quota: u64,
    independent_final: Digest,
    decision: FixtureDecision,
    cancel: &CancellationToken,
) -> Result<(), Refusal> {
    ensure_live(cancel)?;
    if decision != FixtureDecision::EligibleFixtureOnly {
        return Err(Refusal::Unauthorized);
    }
    if expected.len() > FIXTURE_MAX_BLOCKS_PER_FILE {
        return Err(Refusal::Plan(BlockError::Limit));
    }
    let mut verifier = Verifier::new(
        id(),
        1,
        total,
        quota,
        expected.clone(),
        independent_final,
    )?;
    let mut reader = std::io::Cursor::new(input);
    for block in expected {
        verifier.accept(
            &id(),
            1,
            block.offset,
            block.size_bytes,
            decision,
            &mut reader,
            cancel,
        )?;
    }
    verifier.finish(&mut reader, cancel)
}
