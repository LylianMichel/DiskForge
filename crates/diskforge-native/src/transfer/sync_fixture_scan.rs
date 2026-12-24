//! P14-010, test-only adapter. Uses P07's exact streaming SHA-256 on bounded
//! in-memory bytes. No file, disk, live scanner, IPC, or network operation.
use super::{hash_exact, CancellationToken};
use diskforge_domain::syncforge::{
    fixture_scope::{FixtureObservation, FixtureShareScope, Side},
    index_observation::{
        FixtureMetadata, FixtureScanSnapshot, IndexError, ObservedEntry, MAX_FIXTURE_SCAN_BYTES,
    },
    sync_contract::{Digest, EntryKind, RelativeName, MAX_FIXTURE_ENTRIES, MAX_SAFE_INTEGER},
};
use std::io::{Cursor, Read};

pub(super) struct FixtureSample<'a> {
    pub name: RelativeName,
    pub before: FixtureMetadata,
    pub after: FixtureMetadata,
    pub bytes: &'a [u8],
}
/// Deliberately short reads exercise the same streaming primitive as P07.
struct SmallReads<'a>(Cursor<&'a [u8]>);
impl Read for SmallReads<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = buf.len().min(7);
        self.0.read(&mut buf[..n])
    }
}
pub(super) fn observe_fixture(
    scope: &FixtureShareScope,
    side: Side,
    observation: FixtureObservation,
    scan_revision: u64,
    samples: &[FixtureSample<'_>],
    cancel: &CancellationToken,
) -> Result<FixtureScanSnapshot, IndexError> {
    if !scope.permits_observation(side, &observation) || scope.can_apply() {
        return Err(IndexError::Scope);
    }
    if !(1..=MAX_SAFE_INTEGER).contains(&scan_revision) || samples.len() > MAX_FIXTURE_ENTRIES {
        return Err(IndexError::Limit);
    }
    if cancel.is_cancelled() {
        return Err(IndexError::Cancelled);
    }
    // Validate metadata/overall size before reading any fixture bytes.
    let mut total = 0u64;
    for sample in samples {
        sample.before.validate()?;
        sample.after.validate()?;
        if sample.before != sample.after {
            return Err(IndexError::Changed);
        }
        total = total
            .checked_add(sample.before.size_bytes.unwrap_or(0))
            .ok_or(IndexError::Limit)?;
        if total > MAX_FIXTURE_SCAN_BYTES {
            return Err(IndexError::Limit);
        }
    }
    let mut entries = Vec::with_capacity(samples.len());
    for sample in samples {
        if cancel.is_cancelled() {
            return Err(IndexError::Cancelled);
        }
        let hash = match sample.before.kind {
            EntryKind::Directory => {
                if !sample.bytes.is_empty() {
                    return Err(IndexError::Measurement);
                }
                None
            }
            EntryKind::File => {
                let expected = sample.before.size_bytes.ok_or(IndexError::Measurement)?;
                let mut reader = SmallReads(Cursor::new(sample.bytes));
                let digest = hash_exact(&mut reader, expected, cancel).map_err(|_| {
                    if cancel.is_cancelled() {
                        IndexError::Cancelled
                    } else {
                        IndexError::HashFailed
                    }
                })?;
                let hex = digest
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                Some(Digest::new(&hex)?)
            }
        };
        entries.push(ObservedEntry::new(
            sample.name.clone(),
            sample.before.clone(),
            hash,
        )?);
    }
    if cancel.is_cancelled() {
        return Err(IndexError::Cancelled);
    }
    FixtureScanSnapshot::new(scope, side, observation, scan_revision, entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use diskforge_domain::syncforge::{
        fixture_scope::FixtureEndpoint,
        index_observation::{BoundaryEvidence, LinkObservation, TargetScope},
        sync_contract::{Direction, FixturePolicy, Identifier, MAX_FIXTURE_ENTRIES},
    };

    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn scope() -> FixtureShareScope {
        FixtureShareScope::new(
            id("fixture-share"),
            FixtureEndpoint::new(id("device-a"), id("folder-a"), 7).unwrap(),
            FixtureEndpoint::new(id("device-b"), id("folder-b"), 8).unwrap(),
            FixturePolicy::new(Direction::Bidirectional),
        )
        .unwrap()
    }
    fn sample<'a>(name: &str, bytes: &'a [u8], expected: u64) -> FixtureSample<'a> {
        let before = FixtureMetadata {
            object_id: id(name),
            kind: EntryKind::File,
            size_bytes: Some(expected),
            modified_utc: Some(5),
            boundary: BoundaryEvidence {
                inside_selected_root: true,
                volume_matches: true,
                ancestors_no_follow: true,
                ordinary_attributes: true,
                link: LinkObservation::AbsentVerified,
                file_link_count: Some(1),
            },
        };
        FixtureSample {
            name: RelativeName::new(&[name]).unwrap(),
            before: before.clone(),
            after: before,
            bytes,
        }
    }
    #[test]
    fn known_sha256_exact_streaming_zero_and_nonempty() {
        let scope = scope();
        let samples = [sample("empty", b"", 0), sample("abc", b"abc", 3)];
        let snapshot = observe_fixture(
            &scope,
            Side::A,
            scope.observation_for(Side::A),
            1,
            &samples,
            &CancellationToken::default(),
        )
        .unwrap();
        assert_eq!(snapshot.entries().len(), 2);
        assert_eq!(
            snapshot.entries()[0].hash().unwrap().as_str(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            snapshot.entries()[1].hash().unwrap().as_str(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(snapshot.observation().generation, 7);
        assert_eq!(snapshot.scan_revision(), 1);
    }

    #[test]
    fn failed_or_cancelled_scan_has_no_complete_result() {
        let scope = scope();
        let observation = scope.observation_for(Side::A);
        for bad in [sample("short", b"a", 2), sample("grown", b"abc", 2)] {
            assert_eq!(
                observe_fixture(
                    &scope,
                    Side::A,
                    observation.clone(),
                    1,
                    &[bad],
                    &CancellationToken::default(),
                ),
                Err(IndexError::HashFailed)
            );
        }
        let mut changed = sample("changed", b"abc", 3);
        changed.after.object_id = id("replacement");
        assert_eq!(
            observe_fixture(
                &scope,
                Side::A,
                observation.clone(),
                1,
                &[changed],
                &CancellationToken::default()
            ),
            Err(IndexError::Changed)
        );
        let token = CancellationToken::default();
        token.cancel();
        assert_eq!(
            observe_fixture(
                &scope,
                Side::A,
                observation.clone(),
                1,
                &[sample("valid", b"abc", 3)],
                &token
            ),
            Err(IndexError::Cancelled)
        );
        assert_eq!(
            observe_fixture(
                &scope,
                Side::B,
                observation,
                1,
                &[],
                &CancellationToken::default()
            ),
            Err(IndexError::Scope)
        );
    }

    #[test]
    fn links_duplicate_identity_and_limits_refused() {
        let scope = scope();
        let obs = scope.observation_for(Side::A);
        let mut link = sample("link", b"abc", 3);
        link.before.boundary.link = LinkObservation::Symlink(TargetScope::Outside);
        link.after = link.before.clone();
        assert_eq!(
            observe_fixture(
                &scope,
                Side::A,
                obs.clone(),
                1,
                &[link],
                &CancellationToken::default()
            ),
            Err(IndexError::Boundary)
        );
        let a = sample("same", b"x", 1);
        let mut b = sample("same", b"x", 1);
        b.name = RelativeName::new(&["alias"]).unwrap();
        assert_eq!(
            observe_fixture(
                &scope,
                Side::A,
                obs.clone(),
                1,
                &[a, b],
                &CancellationToken::default()
            ),
            Err(IndexError::Boundary)
        );
        let many: Vec<_> = (0..MAX_FIXTURE_ENTRIES + 1)
            .map(|i| sample(&format!("f{i}"), b"", 0))
            .collect();
        assert_eq!(
            observe_fixture(
                &scope,
                Side::A,
                obs,
                1,
                &many,
                &CancellationToken::default()
            ),
            Err(IndexError::Limit)
        );
    }
}
