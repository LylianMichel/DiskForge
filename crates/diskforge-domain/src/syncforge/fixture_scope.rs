//! Synthetic observation matching, NOT a grant or filesystem authority.
//! Import path provisional for integration under diskforge_domain::syncforge.
pub use super::sync_contract::{Direction, Error, FixturePolicy, Identifier, MAX_SAFE_INTEGER};
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureEndpoint {
    device_id: Identifier,
    folder_id: Identifier,
    generation: u64,
}
impl FixtureEndpoint {
    pub fn new(
        device_id: Identifier,
        folder_id: Identifier,
        generation: u64,
    ) -> Result<Self, Error> {
        if generation == 0 || generation > MAX_SAFE_INTEGER {
            return Err(Error::Revision);
        }
        Ok(Self {
            device_id,
            folder_id,
            generation,
        })
    }
    pub fn device_id(&self) -> &Identifier {
        &self.device_id
    }
    pub fn folder_id(&self) -> &Identifier {
        &self.folder_id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    A,
    B,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureObservation {
    pub share_id: Identifier,
    pub device_id: Identifier,
    pub folder_id: Identifier,
    pub generation: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureShareScope {
    share_id: Identifier,
    a: FixtureEndpoint,
    b: FixtureEndpoint,
    policy: FixturePolicy,
}
impl FixtureShareScope {
    pub fn new(
        share_id: Identifier,
        a: FixtureEndpoint,
        b: FixtureEndpoint,
        policy: FixturePolicy,
    ) -> Result<Self, Error> {
        if a.device_id == b.device_id || a.folder_id == b.folder_id {
            return Err(Error::Scope);
        }
        Ok(Self {
            share_id,
            a,
            b,
            policy,
        })
    }
    pub fn observation_for(&self, side: Side) -> FixtureObservation {
        let e = match side {
            Side::A => &self.a,
            Side::B => &self.b,
        };
        FixtureObservation {
            share_id: self.share_id.clone(),
            device_id: e.device_id.clone(),
            folder_id: e.folder_id.clone(),
            generation: e.generation,
        }
    }
    /// Matches only the provided synthetic observation. A true value is not a
    /// device or filesystem permission, and cannot authorize reading or writing.
    pub fn permits_observation(&self, side: Side, observation: &FixtureObservation) -> bool {
        observation == &self.observation_for(side)
    }
    pub fn policy(&self) -> FixturePolicy {
        self.policy
    }
    pub fn can_apply(&self) -> bool {
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> Identifier {
        Identifier::new(s).unwrap()
    }
    fn scope() -> FixtureShareScope {
        FixtureShareScope::new(
            id("fixture-share"),
            FixtureEndpoint::new(id("fixture-a"), id("folder-a"), 1).unwrap(),
            FixtureEndpoint::new(id("fixture-b"), id("folder-b"), 2).unwrap(),
            FixturePolicy::new(Direction::AToB),
        )
        .unwrap()
    }
    #[test]
    fn exact_pair_observations_only() {
        let s = scope();
        let a = s.observation_for(Side::A);
        let b = s.observation_for(Side::B);
        assert!(s.permits_observation(Side::A, &a));
        assert!(s.permits_observation(Side::B, &b));
        assert!(!s.permits_observation(Side::B, &a));
        assert!(!s.can_apply());
        assert!(s.policy().dry_run());
        assert_eq!(s.policy().direction(), Direction::AToB)
    }
    #[test]
    fn stale_foreign_and_wrong_folder_refused() {
        let s = scope();
        let a = s.observation_for(Side::A);
        for x in [
            FixtureObservation {
                share_id: id("other"),
                ..a.clone()
            },
            FixtureObservation {
                device_id: id("foreign"),
                ..a.clone()
            },
            FixtureObservation {
                folder_id: id("other-folder"),
                ..a.clone()
            },
            FixtureObservation {
                generation: 0,
                ..a.clone()
            },
            FixtureObservation {
                generation: 2,
                ..a.clone()
            },
        ] {
            assert!(!s.permits_observation(Side::A, &x))
        }
    }
    #[test]
    fn duplicate_endpoint_and_bad_revision_refused() {
        let a = FixtureEndpoint::new(id("a"), id("folder-a"), 1).unwrap();
        assert_eq!(a.device_id().as_str(), "a");
        assert_eq!(a.folder_id().as_str(), "folder-a");
        assert_eq!(a.generation(), 1);
        assert!(matches!(
            FixtureEndpoint::new(id("x"), id("f"), 0),
            Err(Error::Revision)
        ));
        assert!(matches!(
            FixtureShareScope::new(
                id("s"),
                a.clone(),
                a,
                FixturePolicy::new(Direction::Bidirectional)
            ),
            Err(Error::Scope)
        ))
    }
}
