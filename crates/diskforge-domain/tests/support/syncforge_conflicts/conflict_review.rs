//! P14-025: preparation of PURE conflict classification against a corroborated
//! synthetic base. Reuses DFU-017/S15 values; never grants access or applies a plan.
use super::fixture_scope::{FixtureObservation, FixtureShareScope, Side};
use super::sync_contract::{EntryKind, FileVersion, FixturePair, RelativeName, MAX_SAFE_INTEGER};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewError {
    Scope,
    NotDryRun,
    Revision,
    InvalidBase,
    ContradictoryVersion,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Review {
    IdenticalContent,
    OneSideChanged(Side),
    ConcurrentConflict,
    UnknownBase,
    UnknownIncomplete,
    UnknownMissing,
    UnknownLineage,
    AmbiguousName,
    UnsupportedKind,
}

/// Proof in the fixture only; an ACK is not evidence of real content or permission.
#[derive(Clone, Debug)]
pub struct AcknowledgedFixtureBase {
    scope: FixtureShareScope,
    policy_revision: u64,
    name: RelativeName,
    a: FileVersion,
    b: FileVersion,
}

fn valid_rev(r: u64) -> bool {
    (1..=MAX_SAFE_INTEGER).contains(&r)
}

pub(crate) fn check_inputs(
    scope: &FixtureShareScope,
    pair: &FixturePair,
    expected_revision: u64,
    observed_revision: u64,
) -> Result<(), ReviewError> {
    if !valid_rev(expected_revision) || expected_revision != observed_revision {
        return Err(ReviewError::Revision);
    }
    if scope.can_apply()
        || pair.policy().can_apply()
        || !pair.policy().dry_run()
        || pair.policy().allows_remote_delete()
        || pair.policy().auto()
    {
        return Err(ReviewError::NotDryRun);
    }
    if scope.policy().direction() != pair.policy().direction() {
        return Err(ReviewError::Scope);
    }
    for (side, manifest) in [(Side::A, pair.a()), (Side::B, pair.b())] {
        let expected = scope.observation_for(side);
        if manifest.share_id() != &expected.share_id
            || manifest.device_id() != &expected.device_id
            || manifest.generation() != expected.generation
        {
            return Err(ReviewError::Scope);
        }
    }
    Ok(())
}

pub(crate) fn same_endpoint(old: &FixtureObservation, now: &FixtureObservation) -> bool {
    old.share_id == now.share_id
        && old.device_id == now.device_id
        && old.folder_id == now.folder_id
        && old.generation <= now.generation
}

pub(crate) fn known_file(v: &FileVersion) -> bool {
    v.kind() == EntryKind::File && v.size_bytes().is_some() && v.hash().is_some()
}
pub(crate) fn same_content(a: &FileVersion, b: &FileVersion) -> Result<bool, ReviewError> {
    if !known_file(a) || !known_file(b) {
        return Err(ReviewError::InvalidBase);
    }
    if a.hash() == b.hash() && a.size_bytes() != b.size_bytes() {
        return Err(ReviewError::ContradictoryVersion);
    }
    Ok(a.hash() == b.hash() && a.size_bytes() == b.size_bytes())
}

fn key(name: &RelativeName) -> Vec<String> {
    name.segments().iter().map(|s| s.to_uppercase()).collect()
}
fn ascii(name: &RelativeName) -> bool {
    name.segments().iter().all(|s| s.is_ascii())
}

pub(crate) fn find_exact<'a>(
    entries: &'a [FileVersion],
    name: &RelativeName,
) -> Result<Option<&'a FileVersion>, Review> {
    // Fixture conservatively refuses non-ASCII or case aliases. The real
    // path policy/identity verification is not replaced by this comparison.
    if !ascii(name) {
        return Err(Review::AmbiguousName);
    }
    let wanted = key(name);
    if entries
        .iter()
        .any(|e| key(e.name()) == wanted && e.name() != name)
    {
        return Err(Review::AmbiguousName);
    }
    Ok(entries.iter().find(|e| e.name() == name))
}

impl AcknowledgedFixtureBase {
    pub fn from_fixture_ack(
        scope: &FixtureShareScope,
        pair: &FixturePair,
        policy_revision: u64,
        name: &RelativeName,
        acknowledged_a: bool,
        acknowledged_b: bool,
    ) -> Result<Self, ReviewError> {
        check_inputs(scope, pair, policy_revision, policy_revision)?;
        if !acknowledged_a || !acknowledged_b || !pair.a().complete() || !pair.b().complete() {
            return Err(ReviewError::InvalidBase);
        }
        let a = find_exact(pair.a().entries(), name)
            .map_err(|_| ReviewError::InvalidBase)?
            .ok_or(ReviewError::InvalidBase)?;
        let b = find_exact(pair.b().entries(), name)
            .map_err(|_| ReviewError::InvalidBase)?
            .ok_or(ReviewError::InvalidBase)?;
        if !same_content(a, b)? {
            return Err(ReviewError::InvalidBase);
        }
        Ok(Self {
            scope: scope.clone(),
            policy_revision,
            name: name.clone(),
            a: a.clone(),
            b: b.clone(),
        })
    }

    pub(crate) fn check(
        &self,
        scope: &FixtureShareScope,
        policy_revision: u64,
        name: &RelativeName,
    ) -> Result<(), ReviewError> {
        if self.policy_revision != policy_revision || !valid_rev(policy_revision) {
            return Err(ReviewError::Revision);
        }
        if &self.name != name
            || self.scope.policy().direction() != scope.policy().direction()
            || [Side::A, Side::B]
                .iter()
                .any(|&s| !same_endpoint(&self.scope.observation_for(s), &scope.observation_for(s)))
        {
            return Err(ReviewError::Scope);
        }
        Ok(())
    }

    pub(crate) fn version(&self, side: Side) -> &FileVersion {
        match side {
            Side::A => &self.a,
            Side::B => &self.b,
        }
    }
}

fn against_local_base(now: &FileVersion, base: &FileVersion) -> Result<Option<bool>, ReviewError> {
    // Version IDs are *local to a device*, never compare across A and B.
    let same = same_content(now, base)?;
    if now.version_id() == base.version_id() && !same {
        return Err(ReviewError::ContradictoryVersion);
    }
    if same {
        return Ok(Some(false));
    }
    // A longer lineage requires explicit history validation, not guessing.
    if now.base_revision() != Some(base.version_id()) {
        return Ok(None);
    }
    Ok(Some(true))
}

pub fn detect(
    scope: &FixtureShareScope,
    pair: &FixturePair,
    expected_revision: u64,
    observed_revision: u64,
    name: &RelativeName,
    base: Option<&AcknowledgedFixtureBase>,
) -> Result<Review, ReviewError> {
    check_inputs(scope, pair, expected_revision, observed_revision)?;
    if let Some(base) = base {
        base.check(scope, expected_revision, name)?;
    }
    if !pair.a().complete() || !pair.b().complete() {
        return Ok(Review::UnknownIncomplete);
    }
    // Distinguish aliases from absence before comparing identities.
    let a = match find_exact(pair.a().entries(), name) {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let b = match find_exact(pair.b().entries(), name) {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        _ => return Ok(Review::UnknownMissing),
    };
    if !known_file(a) || !known_file(b) {
        return Ok(Review::UnsupportedKind);
    }
    let same = same_content(a, b)?;
    if let Some(base) = base {
        // Check contradictory local versions even when peer content matches.
        let changed_a = against_local_base(a, base.version(Side::A))?;
        let changed_b = against_local_base(b, base.version(Side::B))?;
        if same {
            return Ok(Review::IdenticalContent);
        }
        return Ok(match (changed_a, changed_b) {
            (Some(true), Some(true)) => Review::ConcurrentConflict,
            (Some(true), Some(false)) => Review::OneSideChanged(Side::A),
            (Some(false), Some(true)) => Review::OneSideChanged(Side::B),
            _ => Review::UnknownLineage,
        });
    }
    Ok(if same {
        Review::IdenticalContent
    } else {
        Review::UnknownBase
    })
}
