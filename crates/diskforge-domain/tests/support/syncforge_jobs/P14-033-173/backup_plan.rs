//! #173: synthetic backup/restore preview, no paths, filesystem, content,
//! actual hash calculation, version store, quota reservation, restore or purge.
const MAX_SAFE: u64 = 9_007_199_254_740_991;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureVersion {
    pub version: u64,
    pub root: u64,
    pub object: u64,
    pub size: u64,
    pub digest: [u8; 32],
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Absent { root: u64, parent: u64 },
    Existing,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlanKind {
    BackupDistinctVersion,
    RestoreDistinctTarget,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    OptInRequired,
    InvalidVersion,
    CollisionOrUnknown,
    SameRootOrObject,
    QuotaRecheckRequired,
    HashOrSizeMismatch,
    NoProof,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Preview {
    pub kind: PlanKind,
    pub version: FixtureVersion,
    pub target_root: u64,
    pub target_parent: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuotaHint {
    Unknown,
    Refused,
    PreviewEnough,
}
pub fn propose(
    kind: PlanKind,
    version: FixtureVersion,
    target: Target,
    opt_in_fixture: bool,
    quota: QuotaHint,
) -> Result<Preview, Error> {
    // Fixture-only opt-in is a UI preference, not the native confirmation.
    if !opt_in_fixture {
        return Err(Error::OptInRequired);
    }
    if version.version == 0
        || version.root == 0
        || version.object == 0
        || version.size > MAX_SAFE
        || [version.version, version.root, version.object]
            .iter()
            .any(|n| *n > MAX_SAFE)
    {
        return Err(Error::InvalidVersion);
    }
    let Target::Absent { root, parent } = target else {
        return Err(Error::CollisionOrUnknown);
    };
    if root == 0 || parent == 0 || root > MAX_SAFE || parent > MAX_SAFE {
        return Err(Error::InvalidVersion);
    }
    // Conservative: distinct root is necessary, not sufficient, for a distinct
    // target. Native must verify identity/volume/location, no aliases/links.
    if root == version.root || parent == version.object {
        return Err(Error::SameRootOrObject);
    }
    if quota != QuotaHint::PreviewEnough {
        return Err(Error::QuotaRecheckRequired);
    }
    Ok(Preview {
        kind,
        version,
        target_root: root,
        target_parent: parent,
    })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureProof {
    pub size: u64,
    pub digest: [u8; 32],
    pub source_preserved: bool,
    pub distinct_target: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Review {
    MatchingFixtureOnly,
}
pub fn review_fixture(p: &Preview, proof: Option<FixtureProof>) -> Result<Review, Error> {
    let p2 = proof.ok_or(Error::NoProof)?;
    if !p2.source_preserved || !p2.distinct_target {
        return Err(Error::NoProof);
    }
    if p2.size != p.version.size || p2.digest != p.version.digest {
        return Err(Error::HashOrSizeMismatch);
    }
    Ok(Review::MatchingFixtureOnly)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn v() -> FixtureVersion {
        FixtureVersion {
            version: 1,
            root: 2,
            object: 3,
            size: 42,
            digest: [42; 32],
        }
    }
    fn t() -> Target {
        Target::Absent { root: 4, parent: 5 }
    }
    #[test]
    fn both_previews_distinct_and_non_authorizing() {
        for kind in [
            PlanKind::BackupDistinctVersion,
            PlanKind::RestoreDistinctTarget,
        ] {
            let p = propose(kind, v(), t(), true, QuotaHint::PreviewEnough).unwrap();
            assert_eq!(p.kind, kind);
            assert_eq!(
                review_fixture(
                    &p,
                    Some(FixtureProof {
                        size: 42,
                        digest: [42; 32],
                        source_preserved: true,
                        distinct_target: true
                    })
                ),
                Ok(Review::MatchingFixtureOnly)
            );
        }
    }
    #[test]
    fn unknown_quota_collision_and_same_target_refused() {
        assert_eq!(
            propose(
                PlanKind::BackupDistinctVersion,
                v(),
                t(),
                false,
                QuotaHint::PreviewEnough
            ),
            Err(Error::OptInRequired)
        );
        for target in [Target::Unknown, Target::Existing] {
            assert_eq!(
                propose(
                    PlanKind::RestoreDistinctTarget,
                    v(),
                    target,
                    true,
                    QuotaHint::PreviewEnough
                ),
                Err(Error::CollisionOrUnknown)
            );
        }
        assert_eq!(
            propose(
                PlanKind::RestoreDistinctTarget,
                v(),
                Target::Absent { root: 2, parent: 5 },
                true,
                QuotaHint::PreviewEnough
            ),
            Err(Error::SameRootOrObject)
        );
        assert_eq!(
            propose(
                PlanKind::BackupDistinctVersion,
                v(),
                t(),
                true,
                QuotaHint::Unknown
            ),
            Err(Error::QuotaRecheckRequired)
        );
    }
    #[test]
    fn mismatch_interruption_or_missing_source_never_positive() {
        let p = propose(
            PlanKind::RestoreDistinctTarget,
            v(),
            t(),
            true,
            QuotaHint::PreviewEnough,
        )
        .unwrap();
        assert_eq!(review_fixture(&p, None), Err(Error::NoProof));
        assert_eq!(
            review_fixture(
                &p,
                Some(FixtureProof {
                    size: 42,
                    digest: [1; 32],
                    source_preserved: true,
                    distinct_target: true
                })
            ),
            Err(Error::HashOrSizeMismatch)
        );
        assert_eq!(
            review_fixture(
                &p,
                Some(FixtureProof {
                    size: 42,
                    digest: [42; 32],
                    source_preserved: false,
                    distinct_target: true
                })
            ),
            Err(Error::NoProof)
        );
        assert_eq!(
            review_fixture(
                &p,
                Some(FixtureProof {
                    size: 42,
                    digest: [42; 32],
                    source_preserved: true,
                    distinct_target: false
                })
            ),
            Err(Error::NoProof)
        );
    }
}
