//! Candidate local confirmation fence for one receive attempt. Deliberately
//! private and unregistered: no IPC, network, persisted approval, renderer
//! constructor, or call to the existing remote-restore publisher.
//!
//! The native owner generation is local, NOT a TLS grant or a remote
//! revocation proof. The future host must feed real lifecycle invalidation
//! and new independently verified grant information into the same attempt.
#![allow(dead_code)] // compiled and tested while the candidate is dormant

#[cfg(test)]
mod publication_fixture;
#[cfg(windows)]
mod windows;

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_RECEIVE_BYTES: u64 = 127 * 64 * 1024;
const OWNER_MAX_AGE: Duration = Duration::from_secs(120);
// Same integer maximum used by the paired grant and receive plan.
const MAX_REVISION: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    InvalidPlan,
    Stale,
    WrongPhase,
    WrongRoot,
    Unavailable,
    Revoked,
    Cancelled,
    // A native rename might be engaged. Never promise rollback or delete.
    TooLate,
    Refused,
    Capacity,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct OwnerStamp {
    window_key: usize,
    process: u32,
    thread: u32,
    generation: u64,
}

impl OwnerStamp {
    fn valid(self) -> bool {
        self.window_key != 0 && self.process != 0 && self.thread != 0 && self.generation != 0
    }
}

// Independently acquired context, not an authorization or public decode
// format. Even a matching plan needs the genuine native confirmation and
// later the separate live TLS grant. The full digest binds block geometry.
#[derive(Clone, Copy, Eq, PartialEq)]
struct PlanBinding {
    pairing_nonce: [u8; 32],
    local_pin: [u8; 32],
    peer_pin: [u8; 32],
    scope_digest: [u8; 32],
    source: [u8; 32],
    version: u64,
    plan_digest: [u8; 32],
    whole_sha256: [u8; 32],
    output_name_digest: [u8; 32],
    total: u64,
    quota: u64,
    revocation_epoch: u64,
}

impl PlanBinding {
    fn valid(self) -> bool {
        [
            self.pairing_nonce,
            self.local_pin,
            self.peer_pin,
            self.scope_digest,
            self.source,
            self.plan_digest,
            self.whole_sha256,
            self.output_name_digest,
        ]
        .iter()
        .all(|id| *id != [0; 32])
            && self.local_pin != self.peer_pin
            && (1..=MAX_REVISION).contains(&self.version)
            && (1..=MAX_REVISION).contains(&self.revocation_epoch)
            && self.total != 0
            && self.total <= self.quota
            && self.quota <= MAX_RECEIVE_BYTES
    }
}

// Native volume serial + directory file index. An observation only; the
// actual native capability additionally retains the selected directory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RootIdentity(u32, u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Preparing,
    Choosing,
    Selected,
    Confirmed,
    Staging,
    Finalizing,
    Publishing,
    Committed,
    Uncertain,
    Revoked,
}

struct State {
    phase: Phase,
    root: Option<RootIdentity>,
}

struct Gate {
    owner: OwnerStamp,
    plan: PlanBinding,
    deadline: Instant,
    // Cancellation, local revocation and publication entry share this
    // mutex. Never hold it across modal UI, hashing, IO or network.
    state: Mutex<State>,
}

impl Gate {
    fn new(owner: OwnerStamp, plan: PlanBinding) -> Result<Self, Refusal> {
        if !owner.valid() || !plan.valid() {
            return Err(Refusal::InvalidPlan);
        }
        Ok(Self {
            owner,
            plan,
            deadline: Instant::now()
                .checked_add(OWNER_MAX_AGE)
                .ok_or(Refusal::Unavailable)?,
            state: Mutex::new(State {
                phase: Phase::Preparing,
                root: None,
            }),
        })
    }

    fn exact(&self, owner: OwnerStamp, plan: PlanBinding) -> Result<(), Refusal> {
        if self.owner != owner || self.plan != plan || Instant::now() >= self.deadline {
            return Err(Refusal::Stale);
        }
        Ok(())
    }

    fn reserve_picker(&self, owner: OwnerStamp, plan: PlanBinding) -> Result<(), Refusal> {
        let mut state = self.state.lock().map_err(|_| Refusal::Unavailable)?;
        self.exact(owner, plan)?;
        match state.phase {
            Phase::Preparing => {
                state.phase = Phase::Choosing;
                Ok(())
            }
            Phase::Revoked => Err(Refusal::Revoked),
            _ => Err(Refusal::WrongPhase),
        }
    }

    fn require_phase(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        phase: Phase,
    ) -> Result<(), Refusal> {
        let state = self.state.lock().map_err(|_| Refusal::Unavailable)?;
        self.exact(owner, plan)?;
        if state.phase == Phase::Revoked {
            return Err(Refusal::Revoked);
        }
        if state.phase != phase {
            return Err(Refusal::WrongPhase);
        }
        Ok(())
    }

    // Only the private native selector calls this after a no-follow root
    // observation. It is not consent. Test calls use synthetic identities.
    fn select(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
    ) -> Result<(), Refusal> {
        if root.1 == 0 {
            return Err(Refusal::WrongRoot);
        }
        let mut state = self.state.lock().map_err(|_| Refusal::Unavailable)?;
        self.exact(owner, plan)?;
        if state.phase == Phase::Revoked {
            return Err(Refusal::Revoked);
        }
        if state.phase != Phase::Choosing {
            return Err(Refusal::WrongPhase);
        }
        state.root = Some(root);
        state.phase = Phase::Selected;
        Ok(())
    }

    fn advance(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
        from: Phase,
        to: Phase,
    ) -> Result<(), Refusal> {
        let mut state = self.state.lock().map_err(|_| Refusal::Unavailable)?;
        self.exact(owner, plan)?;
        if state.phase == Phase::Revoked {
            return Err(Refusal::Revoked);
        }
        if state.root != Some(root) {
            return Err(Refusal::WrongRoot);
        }
        if state.phase != from {
            return Err(Refusal::WrongPhase);
        }
        state.phase = to;
        Ok(())
    }

    // Private caller only after real modal IDYES + exact live owner and
    // root checks. No generic boolean grants confirmation.
    fn confirm(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
    ) -> Result<(), Refusal> {
        self.advance(owner, plan, root, Phase::Selected, Phase::Confirmed)
    }

    fn begin_staging(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
    ) -> Result<(), Refusal> {
        self.advance(owner, plan, root, Phase::Confirmed, Phase::Staging)
    }

    fn finalize(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
    ) -> Result<(), Refusal> {
        // A future real publisher must independently verify fsync, exact
        // hash and length, part identity, root identity and journal before
        // calling this. The phase alone proves none of them.
        self.advance(owner, plan, root, Phase::Staging, Phase::Finalizing)
    }

    fn begin_publication(
        &self,
        owner: OwnerStamp,
        plan: PlanBinding,
        root: RootIdentity,
    ) -> Result<PublicationPermit<'_>, Refusal> {
        self.advance(owner, plan, root, Phase::Finalizing, Phase::Publishing)?;
        Ok(PublicationPermit { gate: self })
    }

    // Revocation and cancellation are local, single-attempt actions. A
    // future trusted lifecycle must call this directly, not just set a
    // separate cancellation token that can race the publication barrier.
    fn revoke(&self) -> Result<(), Refusal> {
        let mut state = self.state.lock().map_err(|_| Refusal::Unavailable)?;
        match state.phase {
            Phase::Publishing | Phase::Committed | Phase::Uncertain => Err(Refusal::TooLate),
            Phase::Revoked => Ok(()),
            _ => {
                state.phase = Phase::Revoked;
                Ok(())
            }
        }
    }

    fn phase(&self) -> Result<Phase, Refusal> {
        Ok(self.state.lock().map_err(|_| Refusal::Unavailable)?.phase)
    }
}

// One-use, nonclone, nonserializable permit; only a future native caller
// may consume it at the exact no-replace/journal boundary. No IO in here.
struct PublicationPermit<'a> {
    gate: &'a Gate,
}

impl PublicationPermit<'_> {
    // Must follow actual native no-replace rename AND durable journal
    // success. No bool argument or success inferred from transport.
    fn committed(self) -> Result<(), Refusal> {
        let mut state = self.gate.state.lock().map_err(|_| Refusal::Unavailable)?;
        if state.phase != Phase::Publishing {
            return Err(Refusal::WrongPhase);
        }
        state.phase = Phase::Committed;
        Ok(())
    }
}

impl Drop for PublicationPermit<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.gate.state.lock() {
            if state.phase == Phase::Publishing {
                // Publication may have occurred. Never clean up or retry.
                state.phase = Phase::Uncertain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Barrier, thread};

    const OWNER: OwnerStamp = OwnerStamp {
        window_key: 10,
        process: 11,
        thread: 12,
        generation: 1,
    };
    const PLAN: PlanBinding = PlanBinding {
        pairing_nonce: [1; 32],
        local_pin: [2; 32],
        peer_pin: [3; 32],
        scope_digest: [4; 32],
        source: [5; 32],
        version: 1,
        plan_digest: [6; 32],
        whole_sha256: [7; 32],
        output_name_digest: [8; 32],
        total: 64 * 1024,
        quota: MAX_RECEIVE_BYTES,
        revocation_epoch: 1,
    };
    const ROOT: RootIdentity = RootIdentity(1, 2);

    fn selected(gate: &Gate) {
        gate.reserve_picker(OWNER, PLAN).unwrap();
        gate.select(OWNER, PLAN, ROOT).unwrap();
    }
    fn finalizing(gate: &Gate) {
        selected(gate);
        gate.confirm(OWNER, PLAN, ROOT).unwrap();
        gate.begin_staging(OWNER, PLAN, ROOT).unwrap();
        gate.finalize(OWNER, PLAN, ROOT).unwrap();
    }

    #[test]
    fn exact_plan_binding_and_one_use_phase() {
        let mut plan = PLAN;
        plan.total = plan.quota + 1;
        assert!(matches!(Gate::new(OWNER, plan), Err(Refusal::InvalidPlan)));
        plan = PLAN;
        plan.peer_pin = plan.local_pin;
        assert!(matches!(Gate::new(OWNER, plan), Err(Refusal::InvalidPlan)));
        assert!(matches!(
            Gate::new(
                OWNER,
                PlanBinding {
                    version: MAX_REVISION + 1,
                    ..PLAN
                }
            ),
            Err(Refusal::InvalidPlan)
        ));
        assert!(matches!(
            Gate::new(
                OWNER,
                PlanBinding {
                    revocation_epoch: MAX_REVISION + 1,
                    ..PLAN
                }
            ),
            Err(Refusal::InvalidPlan)
        ));
        let gate = Gate::new(OWNER, PLAN).unwrap();
        let stale = OwnerStamp {
            generation: 2,
            ..OWNER
        };
        assert_eq!(gate.reserve_picker(stale, PLAN), Err(Refusal::Stale));
        assert_eq!(gate.confirm(OWNER, PLAN, ROOT), Err(Refusal::WrongRoot));
        gate.reserve_picker(OWNER, PLAN).unwrap();
        assert_eq!(gate.reserve_picker(OWNER, PLAN), Err(Refusal::WrongPhase));
        gate.select(OWNER, PLAN, ROOT).unwrap();
        assert_eq!(gate.select(OWNER, PLAN, ROOT), Err(Refusal::WrongPhase));
        assert_eq!(
            gate.begin_staging(OWNER, PLAN, ROOT),
            Err(Refusal::WrongPhase)
        );
        assert_eq!(
            gate.confirm(OWNER, PLAN, RootIdentity(1, 3)),
            Err(Refusal::WrongRoot)
        );
        let changed = [
            PlanBinding {
                pairing_nonce: [10; 32],
                ..PLAN
            },
            PlanBinding {
                local_pin: [10; 32],
                ..PLAN
            },
            PlanBinding {
                peer_pin: [10; 32],
                ..PLAN
            },
            PlanBinding {
                scope_digest: [10; 32],
                ..PLAN
            },
            PlanBinding {
                source: [10; 32],
                ..PLAN
            },
            PlanBinding { version: 2, ..PLAN },
            PlanBinding {
                plan_digest: [10; 32],
                ..PLAN
            },
            PlanBinding {
                whole_sha256: [10; 32],
                ..PLAN
            },
            PlanBinding {
                output_name_digest: [10; 32],
                ..PLAN
            },
            PlanBinding { total: 1, ..PLAN },
            PlanBinding {
                quota: PLAN.total,
                ..PLAN
            },
            PlanBinding {
                revocation_epoch: 2,
                ..PLAN
            },
        ];
        for other in changed {
            assert_eq!(gate.confirm(OWNER, other, ROOT), Err(Refusal::Stale));
        }
        gate.confirm(OWNER, PLAN, ROOT).unwrap();
        assert_eq!(gate.confirm(OWNER, PLAN, ROOT), Err(Refusal::WrongPhase));
        gate.begin_staging(OWNER, PLAN, ROOT).unwrap();
        gate.finalize(OWNER, PLAN, ROOT).unwrap();
        let permit = gate.begin_publication(OWNER, PLAN, ROOT).unwrap();
        assert!(matches!(
            gate.begin_publication(OWNER, PLAN, ROOT),
            Err(Refusal::WrongPhase)
        ));
        assert_eq!(gate.revoke(), Err(Refusal::TooLate));
        permit.committed().unwrap();
        assert_eq!(gate.phase().unwrap(), Phase::Committed);
        assert_eq!(gate.revoke(), Err(Refusal::TooLate));
    }

    #[test]
    fn revocation_before_barrier_is_terminal_at_every_phase() {
        for phase in [
            Phase::Preparing,
            Phase::Choosing,
            Phase::Selected,
            Phase::Confirmed,
            Phase::Staging,
            Phase::Finalizing,
        ] {
            let gate = Gate::new(OWNER, PLAN).unwrap();
            if phase == Phase::Choosing {
                gate.reserve_picker(OWNER, PLAN).unwrap();
            } else if phase != Phase::Preparing {
                selected(&gate);
                if phase != Phase::Selected {
                    gate.confirm(OWNER, PLAN, ROOT).unwrap();
                    if phase != Phase::Confirmed {
                        gate.begin_staging(OWNER, PLAN, ROOT).unwrap();
                        if phase == Phase::Finalizing {
                            gate.finalize(OWNER, PLAN, ROOT).unwrap();
                        }
                    }
                }
            }
            assert_eq!(gate.phase().unwrap(), phase);
            gate.revoke().unwrap();
            gate.revoke().unwrap();
            assert_eq!(gate.phase().unwrap(), Phase::Revoked);
            assert_eq!(gate.confirm(OWNER, PLAN, ROOT), Err(Refusal::Revoked));
            assert!(matches!(
                gate.begin_publication(OWNER, PLAN, ROOT),
                Err(Refusal::Revoked)
            ));
        }
    }

    #[test]
    fn drop_after_publication_never_claims_rollback() {
        let gate = Gate::new(OWNER, PLAN).unwrap();
        finalizing(&gate);
        let permit = gate.begin_publication(OWNER, PLAN, ROOT).unwrap();
        drop(permit);
        assert_eq!(gate.phase().unwrap(), Phase::Uncertain);
        assert_eq!(gate.revoke(), Err(Refusal::TooLate));
        assert!(matches!(
            gate.begin_publication(OWNER, PLAN, ROOT),
            Err(Refusal::WrongPhase)
        ));
    }

    #[test]
    fn two_threads_serialize_revocation_against_publication() {
        for _ in 0..64 {
            let gate = Gate::new(OWNER, PLAN).unwrap();
            finalizing(&gate);
            let start = Barrier::new(2);
            let (revoke, publish) = thread::scope(|scope| {
                let cancel = scope.spawn(|| {
                    start.wait();
                    gate.revoke()
                });
                let publish = scope.spawn(|| {
                    start.wait();
                    gate.begin_publication(OWNER, PLAN, ROOT).map(drop)
                });
                (cancel.join().unwrap(), publish.join().unwrap())
            });
            match (revoke, publish) {
                (Ok(()), Err(Refusal::Revoked)) => {
                    assert_eq!(gate.phase().unwrap(), Phase::Revoked)
                }
                (Err(Refusal::TooLate), Ok(())) => {
                    assert_eq!(gate.phase().unwrap(), Phase::Uncertain)
                }
                other => panic!("contradictory local outcome: {other:?}"),
            }
        }
    }

    #[test]
    fn expired_local_attempt_cannot_publish() {
        let mut gate = Gate::new(OWNER, PLAN).unwrap();
        finalizing(&gate);
        gate.deadline = Instant::now();
        assert!(matches!(
            gate.begin_publication(OWNER, PLAN, ROOT),
            Err(Refusal::Stale)
        ));
        gate.revoke().unwrap();
        assert_eq!(gate.phase().unwrap(), Phase::Revoked);
    }

    #[test]
    fn poisoned_mutex_fails_closed_before_any_publication() {
        let gate = Gate::new(OWNER, PLAN).unwrap();
        finalizing(&gate);
        let _ = thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _lock = gate.state.lock().unwrap();
                    panic!("fixture poison");
                })
                .join()
        });
        assert!(matches!(
            gate.begin_publication(OWNER, PLAN, ROOT),
            Err(Refusal::Unavailable)
        ));
        assert_eq!(gate.revoke(), Err(Refusal::Unavailable));
    }
}
