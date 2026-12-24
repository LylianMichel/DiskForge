//! Pure simulated policy: never executes, never grants permission.
pub const NATIVE_TRASH_ENABLED: bool = false;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    LiveObserved,
    Fixture,
    Cached,
    Partial,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Object {
    RegularFile,
    Directory,
    Link,
    Other,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Volume {
    LocalNtfs,
    Removable,
    Network,
    Other,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capability {
    Unsupported,
    Unknown,
    SimulatedReversible,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confirmation {
    Missing,
    Cancelled,
    SimulatedConfirmed,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Input {
    pub origin: Origin,
    pub object: Object,
    pub volume: Volume,
    pub same_identity: bool,
    pub current_revision: bool,
    pub single_selection: bool,
    pub permitted_attributes: bool,
    pub ordinary_access: bool,
    pub within_validated_limits: bool,
    pub capability: Capability,
    pub confirmation: Confirmation,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Cancelled,
    MissingConfirmation,
    UntrustedObservation,
    StaleIdentity,
    WrongObject,
    UnsupportedVolume,
    AttributesOrAccess,
    Limit,
    CapabilityUnproven,
    FeatureDisabled,
}
pub fn decide(i: Input) -> Refusal {
    if i.confirmation == Confirmation::Cancelled {
        return Refusal::Cancelled;
    }
    if i.confirmation != Confirmation::SimulatedConfirmed {
        return Refusal::MissingConfirmation;
    }
    if i.origin != Origin::LiveObserved {
        return Refusal::UntrustedObservation;
    }
    if !i.same_identity || !i.current_revision {
        return Refusal::StaleIdentity;
    }
    if i.object != Object::RegularFile || !i.single_selection {
        return Refusal::WrongObject;
    }
    if i.volume != Volume::LocalNtfs {
        return Refusal::UnsupportedVolume;
    }
    if !i.permitted_attributes || !i.ordinary_access {
        return Refusal::AttributesOrAccess;
    }
    if !i.within_validated_limits {
        return Refusal::Limit;
    }
    if i.capability != Capability::SimulatedReversible {
        return Refusal::CapabilityUnproven;
    }
    Refusal::FeatureDisabled
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulatedOutcome {
    Cancelled,
    Failed,
    Uncertain,
    SimulatedRecycled,
}
pub fn interpret_mock(
    cancelled: bool,
    call_success: bool,
    unique_receipt: bool,
    same_identity: bool,
    recoverability: bool,
    fallback: bool,
) -> SimulatedOutcome {
    if fallback {
        return SimulatedOutcome::Uncertain;
    }
    if cancelled {
        return if call_success || unique_receipt {
            SimulatedOutcome::Uncertain
        } else {
            SimulatedOutcome::Cancelled
        };
    }
    if !call_success {
        return if unique_receipt {
            SimulatedOutcome::Uncertain
        } else {
            SimulatedOutcome::Failed
        };
    }
    if unique_receipt && same_identity && recoverability {
        SimulatedOutcome::SimulatedRecycled
    } else {
        SimulatedOutcome::Uncertain
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn c() -> Input {
        Input {
            origin: Origin::LiveObserved,
            object: Object::RegularFile,
            volume: Volume::LocalNtfs,
            same_identity: true,
            current_revision: true,
            single_selection: true,
            permitted_attributes: true,
            ordinary_access: true,
            within_validated_limits: true,
            capability: Capability::SimulatedReversible,
            confirmation: Confirmation::SimulatedConfirmed,
        }
    }
    #[test]
    fn off() {
        assert!(!NATIVE_TRASH_ENABLED);
        assert_eq!(decide(c()), Refusal::FeatureDisabled)
    }
    #[test]
    fn confirmation() {
        assert_eq!(
            decide(Input {
                confirmation: Confirmation::Cancelled,
                ..c()
            }),
            Refusal::Cancelled
        );
        assert_eq!(
            decide(Input {
                confirmation: Confirmation::Missing,
                ..c()
            }),
            Refusal::MissingConfirmation
        )
    }
    #[test]
    fn stale() {
        for origin in [
            Origin::Fixture,
            Origin::Cached,
            Origin::Partial,
            Origin::Unknown,
        ] {
            assert_eq!(
                decide(Input { origin, ..c() }),
                Refusal::UntrustedObservation
            )
        }
        assert_eq!(
            decide(Input {
                same_identity: false,
                ..c()
            }),
            Refusal::StaleIdentity
        );
        assert_eq!(
            decide(Input {
                current_revision: false,
                ..c()
            }),
            Refusal::StaleIdentity
        )
    }
    #[test]
    fn unsupported() {
        for object in [Object::Directory, Object::Link, Object::Other] {
            assert_eq!(decide(Input { object, ..c() }), Refusal::WrongObject)
        }
        for volume in [
            Volume::Removable,
            Volume::Network,
            Volume::Other,
            Volume::Unknown,
        ] {
            assert_eq!(decide(Input { volume, ..c() }), Refusal::UnsupportedVolume)
        }
        assert_eq!(
            decide(Input {
                ordinary_access: false,
                ..c()
            }),
            Refusal::AttributesOrAccess
        );
        assert_eq!(
            decide(Input {
                within_validated_limits: false,
                ..c()
            }),
            Refusal::Limit
        );
        assert_eq!(
            decide(Input {
                capability: Capability::Unknown,
                ..c()
            }),
            Refusal::CapabilityUnproven
        )
    }
    #[test]
    fn mock_evidence() {
        for x in 0..64 {
            let b = |i| x & (1 << i) != 0;
            assert_eq!(
                interpret_mock(b(0), b(1), b(2), b(3), b(4), b(5))
                    == SimulatedOutcome::SimulatedRecycled,
                !b(0) && b(1) && b(2) && b(3) && b(4) && !b(5)
            )
        }
    }
}
