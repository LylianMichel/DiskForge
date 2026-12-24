//! Geometry and receipt bookkeeping only. No payload, file, socket or transfer.
use super::grant_mock::FixtureDecision;
use super::sync_contract::{Digest, Identifier, MAX_SAFE_INTEGER};
use std::collections::{BTreeMap, BTreeSet};
/// S17 wire limits projected for fixture harness; reuse wire constants at integration.
pub const FIXTURE_MAX_BLOCK_BYTES: u64 = crate::syncforge_protocol::MAX_BLOCK_BYTES;
pub const FIXTURE_MAX_BLOCKS_PER_FILE: usize = crate::syncforge_protocol::MAX_BLOCKS_PER_FILE;
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockEvidence {
    pub offset: u64,
    pub size_bytes: u64,
    pub digest_label: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockPlan {
    plan_id: Identifier,
    generation: u64,
    total: u64,
    blocks: BTreeMap<u64, BlockEvidence>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MockReceipt {
    pub plan_id: Identifier,
    pub generation: u64,
    pub block: BlockEvidence,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockError {
    Generation,
    Limit,
    Quota,
    Geometry,
    WrongPlan,
    Unauthorized,
    Paused,
    UnexpectedBlock,
    HashOrSize,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiptDecision {
    RecordedFixture,
    DuplicateFixture,
}
impl BlockPlan {
    pub fn new(
        plan_id: Identifier,
        generation: u64,
        total: u64,
        quota: u64,
        blocks: Vec<BlockEvidence>,
    ) -> Result<Self, BlockError> {
        if generation == 0 || generation > MAX_SAFE_INTEGER {
            return Err(BlockError::Generation);
        }
        if total > MAX_SAFE_INTEGER
            || quota > MAX_SAFE_INTEGER
            || blocks.len() > FIXTURE_MAX_BLOCKS_PER_FILE
        {
            return Err(BlockError::Limit);
        }
        if total > quota {
            return Err(BlockError::Quota);
        }
        let mut offset = 0u64;
        let mut by_offset = BTreeMap::new();
        for b in blocks {
            if b.offset != offset || b.size_bytes == 0 || b.size_bytes > FIXTURE_MAX_BLOCK_BYTES {
                return Err(BlockError::Geometry);
            }
            offset = offset.checked_add(b.size_bytes).ok_or(BlockError::Limit)?;
            if offset > total {
                return Err(BlockError::Geometry);
            }
            by_offset.insert(b.offset, b);
        }
        if offset != total {
            return Err(BlockError::Geometry);
        }
        Ok(Self {
            plan_id,
            generation,
            total,
            blocks: by_offset,
        })
    }
    pub fn plan_id(&self) -> &Identifier {
        &self.plan_id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn total(&self) -> u64 {
        self.total
    }
}
pub struct ReceiptLedger {
    plan: BlockPlan,
    recorded: BTreeSet<u64>,
    accepted_bytes: u64,
    paused: bool,
}
impl ReceiptLedger {
    pub fn new(plan: BlockPlan) -> Self {
        Self {
            plan,
            recorded: BTreeSet::new(),
            accepted_bytes: 0,
            paused: false,
        }
    }
    fn check(
        &self,
        id: &Identifier,
        generation: u64,
        decision: FixtureDecision,
    ) -> Result<(), BlockError> {
        if decision != FixtureDecision::EligibleFixtureOnly {
            return Err(BlockError::Unauthorized);
        }
        if id != self.plan.plan_id() || generation != self.plan.generation() {
            return Err(BlockError::WrongPlan);
        }
        Ok(())
    }
    pub fn record(
        &mut self,
        receipt: &MockReceipt,
        decision: FixtureDecision,
    ) -> Result<ReceiptDecision, BlockError> {
        self.check(&receipt.plan_id, receipt.generation, decision)?;
        if self.paused {
            return Err(BlockError::Paused);
        }
        let expected = self
            .plan
            .blocks
            .get(&receipt.block.offset)
            .ok_or(BlockError::UnexpectedBlock)?;
        if expected != &receipt.block {
            return Err(BlockError::HashOrSize);
        }
        if self.recorded.contains(&receipt.block.offset) {
            return Ok(ReceiptDecision::DuplicateFixture);
        }
        let next = self
            .accepted_bytes
            .checked_add(receipt.block.size_bytes)
            .ok_or(BlockError::Limit)?;
        if next > self.plan.total {
            return Err(BlockError::Limit);
        }
        self.accepted_bytes = next;
        self.recorded.insert(receipt.block.offset);
        Ok(ReceiptDecision::RecordedFixture)
    }
    pub fn pause(&mut self) {
        self.paused = true
    }
    pub fn resume_mock(
        &mut self,
        id: &Identifier,
        generation: u64,
        decision: FixtureDecision,
    ) -> Result<Vec<u64>, BlockError> {
        self.check(id, generation, decision)?;
        self.paused = false;
        Ok(self
            .plan
            .blocks
            .keys()
            .filter(|o| !self.recorded.contains(o))
            .copied()
            .collect())
    }
    pub fn complete(&self) -> bool {
        !self.paused
            && self.recorded.len() == self.plan.blocks.len()
            && self.accepted_bytes == self.plan.total
    }
    pub fn accepted_bytes(&self) -> u64 {
        self.accepted_bytes
    }
    pub fn plan(&self) -> &BlockPlan {
        &self.plan
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn d(c: &str) -> Digest {
        Digest::new(&c.repeat(64)).unwrap()
    }
    fn blocks() -> Vec<BlockEvidence> {
        vec![
            BlockEvidence {
                offset: 0,
                size_bytes: 4,
                digest_label: d("a"),
            },
            BlockEvidence {
                offset: 4,
                size_bytes: 3,
                digest_label: d("b"),
            },
        ]
    }
    fn plan() -> BlockPlan {
        BlockPlan::new(id("fixture-plan"), 1, 7, 10, blocks()).unwrap()
    }
    fn receipt(i: usize) -> MockReceipt {
        MockReceipt {
            plan_id: id("fixture-plan"),
            generation: 1,
            block: blocks()[i].clone(),
        }
    }
    #[test]
    fn block_geometry_limits_and_quota() {
        assert_eq!(plan().total(), 7);
        assert!(matches!(
            BlockPlan::new(id("p"), 1, 7, 6, blocks()),
            Err(BlockError::Quota)
        ));
        assert!(matches!(
            BlockPlan::new(id("p"), 1, 7, 10, vec![blocks()[1].clone()]),
            Err(BlockError::Geometry)
        ));
        assert!(matches!(
            BlockPlan::new(id("p"), 1, 8, 10, blocks()),
            Err(BlockError::Geometry)
        ));
        assert!(matches!(
            BlockPlan::new(
                id("p"),
                1,
                FIXTURE_MAX_BLOCK_BYTES + 1,
                FIXTURE_MAX_BLOCK_BYTES + 1,
                vec![BlockEvidence {
                    offset: 0,
                    size_bytes: FIXTURE_MAX_BLOCK_BYTES + 1,
                    digest_label: d("a")
                }]
            ),
            Err(BlockError::Geometry)
        ));
        assert!(BlockPlan::new(id("p"), 1, 0, 0, vec![]).is_ok())
    }
    #[test]
    fn duplicates_and_hash_mismatch_not_double_counted() {
        let mut l = ReceiptLedger::new(plan());
        let ok = FixtureDecision::EligibleFixtureOnly;
        assert_eq!(
            l.record(&receipt(0), ok),
            Ok(ReceiptDecision::RecordedFixture)
        );
        assert_eq!(
            l.record(&receipt(0), ok),
            Ok(ReceiptDecision::DuplicateFixture)
        );
        assert_eq!(l.accepted_bytes(), 4);
        let mut bad = receipt(0);
        bad.block.digest_label = d("c");
        assert_eq!(l.record(&bad, ok), Err(BlockError::HashOrSize));
        assert_eq!(l.accepted_bytes(), 4);
        assert_eq!(
            l.record(&receipt(1), ok),
            Ok(ReceiptDecision::RecordedFixture)
        );
        assert!(l.complete());
        assert_eq!(l.accepted_bytes(), 7)
    }
    #[test]
    fn pause_resume_only_trusted_fixture_observations() {
        let mut l = ReceiptLedger::new(plan());
        let ok = FixtureDecision::EligibleFixtureOnly;
        l.record(&receipt(0), ok).unwrap();
        l.pause();
        assert_eq!(l.record(&receipt(1), ok), Err(BlockError::Paused));
        assert_eq!(
            l.resume_mock(&id("other"), 1, ok),
            Err(BlockError::WrongPlan)
        );
        assert_eq!(
            l.resume_mock(&id("fixture-plan"), 2, ok),
            Err(BlockError::WrongPlan)
        );
        assert_eq!(
            l.resume_mock(&id("fixture-plan"), 1, FixtureDecision::InactivePair),
            Err(BlockError::Unauthorized)
        );
        assert_eq!(l.resume_mock(&id("fixture-plan"), 1, ok).unwrap(), vec![4]);
        l.record(&receipt(1), ok).unwrap();
        assert!(l.complete())
    }
}
