//! Pure proposal for #109, not a filesystem permission or an operation.
//! Inputs are synthetic observations. No IPC, path, handle, or write primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Cancel,
    ChooseOtherTarget,
    NoReplace,
    Replace,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    CurrentAuthorized, // native service must independently establish this
    Stale,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Missing,
    ExistingFile,
    ExistingDirectory,
    ExistingOther,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Cancelled,
    NewPlanRequired,
    RefuseStale,
    RefuseUnknown,
    RefuseCollision,
    ReplacementUnavailable,
    CheckNativeNoReplaceAgain, // never permission; no effect possible here
}

pub fn decide(request: Request, scope: Scope, target: Target) -> Decision {
    use Decision::*;
    match request {
        Request::Cancel => return Cancelled,
        Request::ChooseOtherTarget => return NewPlanRequired,
        Request::Replace => return ReplacementUnavailable,
        Request::NoReplace => {}
    }
    match scope {
        Scope::Stale => return RefuseStale,
        Scope::Unknown => return RefuseUnknown,
        Scope::CurrentAuthorized => {}
    }
    match target {
        Target::Missing => CheckNativeNoReplaceAgain,
        Target::Unknown => RefuseUnknown,
        Target::ExistingFile | Target::ExistingDirectory | Target::ExistingOther => RefuseCollision,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    const TARGETS: [Target; 5] = [
        Target::Missing,
        Target::ExistingFile,
        Target::ExistingDirectory,
        Target::ExistingOther,
        Target::Unknown,
    ];
    const SCOPES: [Scope; 3] = [Scope::CurrentAuthorized, Scope::Stale, Scope::Unknown];

    #[test]
    fn replace_never_becomes_authorized() {
        for s in SCOPES {
            for t in TARGETS {
                assert_eq!(decide(Request::Replace, s, t), ReplacementUnavailable);
            }
        }
    }

    #[test]
    fn cancellation_and_alternate_destination_are_non_effectful() {
        for s in SCOPES {
            for t in TARGETS {
                assert_eq!(decide(Request::Cancel, s, t), Cancelled);
                assert_eq!(decide(Request::ChooseOtherTarget, s, t), NewPlanRequired);
            }
        }
    }

    #[test]
    fn only_observed_missing_and_current_scope_can_request_recheck() {
        for s in SCOPES {
            for t in TARGETS {
                assert_eq!(
                    decide(Request::NoReplace, s, t) == CheckNativeNoReplaceAgain,
                    s == Scope::CurrentAuthorized && t == Target::Missing,
                );
            }
        }
    }

    #[test]
    fn initial_and_late_collisions_fail_closed() {
        assert_eq!(
            decide(
                Request::NoReplace,
                Scope::CurrentAuthorized,
                Target::Missing
            ),
            CheckNativeNoReplaceAgain
        );
        for t in [
            Target::ExistingFile,
            Target::ExistingDirectory,
            Target::ExistingOther,
        ] {
            assert_eq!(
                decide(Request::NoReplace, Scope::CurrentAuthorized, t),
                RefuseCollision
            );
        }
        assert_eq!(
            decide(Request::NoReplace, Scope::Stale, Target::Missing),
            RefuseStale
        );
        assert_eq!(
            decide(
                Request::NoReplace,
                Scope::CurrentAuthorized,
                Target::Unknown
            ),
            RefuseUnknown
        );
    }
}
