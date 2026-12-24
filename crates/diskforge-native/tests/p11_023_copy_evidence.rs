//! #111: pure synthetic evidence classifier, not a transfer engine or
//! authority. No filesystem, hash computation, commands, copy or removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub bytes: u64,
    pub sha256: [u8; 32],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeObservation {
    Distinct,
    Same,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetObservation {
    Missing,
    Existing,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinalTarget {
    Missing,
    Present(FileFingerprint),
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    BeforeCopy,
    PartiallyCopied,
    Verified,
    Published,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    None,
    Cancelled,
    Io,
    Space,
    Integrity,
    Collision,
    Journal,
    Unknown,
}

#[derive(Clone, Copy, Debug)]
pub struct SyntheticEvidence {
    pub volumes: VolumeObservation,
    pub target_before: TargetObservation,
    pub source_before: FileFingerprint,
    pub source_after: Option<FileFingerprint>,
    pub part_after_verification: Option<FileFingerprint>,
    pub final_target: FinalTarget,
    pub stage: Stage,
    pub failure: Failure,
    pub durable_published_record: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    NotAnInterVolumeProof,
    TargetInitialStateNotProven,
    SourcePreservationNotProven,
    InterruptedNotPublished,
    VerifiedNotPublished,
    PublishedCopyObserved,
    NeedsReview,
}

pub fn classify(e: SyntheticEvidence) -> Verdict {
    use Verdict::*;
    if e.volumes != VolumeObservation::Distinct {
        return NotAnInterVolumeProof;
    }
    if e.target_before != TargetObservation::Missing {
        return TargetInitialStateNotProven;
    }
    if e.source_after != Some(e.source_before) {
        return SourcePreservationNotProven;
    }
    let verified = e.part_after_verification == Some(e.source_before);
    if e.stage == Stage::Published {
        if e.failure == Failure::None
            && verified
            && e.final_target == FinalTarget::Present(e.source_before)
            && e.durable_published_record
        {
            return PublishedCopyObserved; // evidence in fixture, never authority or move
        }
        return NeedsReview;
    }
    // A final-target observation or published journal contradicts non-publication.
    if e.final_target != FinalTarget::Missing || e.durable_published_record {
        return NeedsReview;
    }
    if e.stage == Stage::Verified && verified {
        return VerifiedNotPublished;
    }
    if matches!(e.stage, Stage::BeforeCopy | Stage::PartiallyCopied) && e.failure != Failure::None {
        return InterruptedNotPublished;
    }
    NeedsReview
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXPECTED: FileFingerprint = FileFingerprint {
        bytes: 3,
        sha256: [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ],
    }; // canonical SHA256 of ASCII 'abc'
    fn fixture() -> SyntheticEvidence {
        SyntheticEvidence {
            volumes: VolumeObservation::Distinct,
            target_before: TargetObservation::Missing,
            source_before: EXPECTED,
            source_after: Some(EXPECTED),
            part_after_verification: Some(EXPECTED),
            final_target: FinalTarget::Present(EXPECTED),
            stage: Stage::Published,
            failure: Failure::None,
            durable_published_record: true,
        }
    }
    #[test]
    fn published_copy_needs_all_evidence() {
        assert_eq!(classify(fixture()), Verdict::PublishedCopyObserved);
        for f in [
            Failure::Cancelled,
            Failure::Io,
            Failure::Space,
            Failure::Integrity,
            Failure::Collision,
            Failure::Journal,
            Failure::Unknown,
        ] {
            assert_eq!(
                classify(SyntheticEvidence {
                    failure: f,
                    ..fixture()
                }),
                Verdict::NeedsReview
            );
        }
        assert_eq!(
            classify(SyntheticEvidence {
                durable_published_record: false,
                ..fixture()
            }),
            Verdict::NeedsReview
        );
        assert_eq!(
            classify(SyntheticEvidence {
                part_after_verification: None,
                ..fixture()
            }),
            Verdict::NeedsReview
        );
        assert_eq!(
            classify(SyntheticEvidence {
                final_target: FinalTarget::Missing,
                ..fixture()
            }),
            Verdict::NeedsReview
        );
    }
    #[test]
    fn same_volume_or_unknown_volume_is_not_inter_volume_proof() {
        for v in [VolumeObservation::Same, VolumeObservation::Unknown] {
            assert_eq!(
                classify(SyntheticEvidence {
                    volumes: v,
                    ..fixture()
                }),
                Verdict::NotAnInterVolumeProof
            );
        }
    }
    #[test]
    fn initial_collision_or_unknown_target_blocks_proof() {
        for t in [TargetObservation::Existing, TargetObservation::Unknown] {
            assert_eq!(
                classify(SyntheticEvidence {
                    target_before: t,
                    ..fixture()
                }),
                Verdict::TargetInitialStateNotProven
            );
        }
    }
    #[test]
    fn source_missing_or_same_size_different_hash_never_passes() {
        let changed = FileFingerprint {
            sha256: [0; 32],
            ..EXPECTED
        };
        assert_eq!(
            classify(SyntheticEvidence {
                source_after: Some(changed),
                ..fixture()
            }),
            Verdict::SourcePreservationNotProven
        );
        assert_eq!(
            classify(SyntheticEvidence {
                source_after: None,
                ..fixture()
            }),
            Verdict::SourcePreservationNotProven
        );
        assert_eq!(
            classify(SyntheticEvidence {
                final_target: FinalTarget::Present(changed),
                ..fixture()
            }),
            Verdict::NeedsReview
        );
    }
    #[test]
    fn partial_interruption_and_verified_unpublished_do_not_claim_success() {
        for f in [
            Failure::Cancelled,
            Failure::Io,
            Failure::Space,
            Failure::Integrity,
            Failure::Collision,
            Failure::Journal,
            Failure::Unknown,
        ] {
            assert_eq!(
                classify(SyntheticEvidence {
                    stage: Stage::PartiallyCopied,
                    failure: f,
                    final_target: FinalTarget::Missing,
                    durable_published_record: false,
                    part_after_verification: None,
                    ..fixture()
                }),
                Verdict::InterruptedNotPublished
            );
        }
        assert_eq!(
            classify(SyntheticEvidence {
                stage: Stage::Verified,
                failure: Failure::Collision,
                final_target: FinalTarget::Missing,
                durable_published_record: false,
                ..fixture()
            }),
            Verdict::VerifiedNotPublished
        );
        assert_eq!(
            classify(SyntheticEvidence {
                stage: Stage::Verified,
                failure: Failure::Journal,
                ..fixture()
            }),
            Verdict::NeedsReview
        );
        assert_eq!(
            classify(SyntheticEvidence {
                stage: Stage::BeforeCopy,
                failure: Failure::Space,
                final_target: FinalTarget::Missing,
                durable_published_record: false,
                ..fixture()
            }),
            Verdict::InterruptedNotPublished
        );
    }
}

#[cfg(test)]
mod unknown_test {
    use super::*;
    #[test]
    fn unknown_final_target_is_not_absence_proof() {
        let f = FileFingerprint {
            bytes: 0,
            sha256: [0; 32],
        }; // symbolic comparison only
        assert_eq!(
            classify(SyntheticEvidence {
                volumes: VolumeObservation::Distinct,
                target_before: TargetObservation::Missing,
                source_before: f,
                source_after: Some(f),
                part_after_verification: None,
                final_target: FinalTarget::Unknown,
                stage: Stage::PartiallyCopied,
                failure: Failure::Io,
                durable_published_record: false,
            }),
            Verdict::NeedsReview
        );
    }
}

#[test]
fn manifest_recipes_have_exact_sha256_in_memory() {
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    let doc: Value =
        serde_json::from_str(include_str!("fixtures/p11_023_manifest_synthetic.json")).unwrap();
    let samples = doc["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 5);
    for entry in samples {
        let bytes = match entry["id"].as_str().unwrap() {
            "zero" => vec![],
            "three" => b"abc".to_vec(),
            "one_block" => vec![0x5a; 65536],
            "block_plus_one" => vec![0xa5; 65537],
            "collision_sentinel" => b"existing".to_vec(),
            other => panic!("unknown fixture recipe {other}"),
        };
        assert_eq!(entry["byte_length"].as_u64().unwrap(), bytes.len() as u64);
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(entry["sha256"].as_str().unwrap(), hash);
    }
}
