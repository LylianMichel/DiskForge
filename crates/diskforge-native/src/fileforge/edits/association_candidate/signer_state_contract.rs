//! P11-013: test-only contract for signer state lifetime and extraction order.
//! All providers, file observations and pins here are fixtures. No WinTrust
//! calls, pointers, certificate, trusted publisher, process, path or runtime.
//! This does not construct ReaderEvidence or enable an OS association.
use sha2::{Digest, Sha256};

const MAX_SPKI_DER: usize = 64 * 1024;
const MAX_CHAIN_CERTS: u32 = 16;
type Hash = [u8; 32];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    ExpectedPin,
    Source,
    Verify,
    State,
    SignatureSelection,
    Signer,
    Encoding,
    SignerPin,
    Close,
    Changed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Outcome {
    FixturePinComparedRuntimeBlocked,
}

#[derive(Clone, Copy)]
struct FixturePin {
    full_pe_sha: Hash,
    signer_spki_sha: Hash,
}

// In the future only the strict LockedReader can supply this observation.
// The identity field is opaque fixture data, not a filesystem capability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HeldSnapshot {
    full_pe_sha: Hash,
    identity: u128,
    single_embedded_primary: bool,
}

trait FixtureSource {
    fn observe(&mut self) -> Option<HeldSnapshot>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SignatureRequest {
    index: u32,
    request_secondary_count: bool,
}

const PRIMARY_ONLY: SignatureRequest = SignatureRequest {
    index: 0,
    request_secondary_count: true,
};

#[derive(Clone, Copy)]
struct VerifyReply {
    status: i32,
    state_present: bool,
    verified_index: Option<u32>,
    secondary_count: Option<u32>,
    // Must refer to the exact embedded signature, not a catalog fallback.
    embedded_primary_confirmed: bool,
}

// A future adapter must derive these only from the same VERIFY state,
// inside its lifetime. In this module they are intentionally fake.
#[derive(Clone, Copy)]
struct SignerFacts {
    provider_error: u32,
    final_error: u32,
    signer_count: u32,
    chain_cert_count: u32,
    selected_primary_leaf: bool,
    leaf_error: u32,
    code_signing_eku_explicit: bool,
}

trait FixtureProvider {
    fn verify(&mut self, request: SignatureRequest) -> VerifyReply;
    fn primary_signer(&mut self) -> Option<SignerFacts>;

    // Future encoder: query length, refuse unknown/oversize, then encode
    // into the given caller-owned bound. Never return provider pointers.
    fn encode_leaf_spki(&mut self, output: &mut [u8]) -> Option<(usize, usize)>;
    fn close(&mut self) -> i32;
}

// Install this guard before a VERIFY attempt so that early refusal or
// unwinding cannot skip CLOSE. An explicit close marks the guard spent
// before calling the fixture provider, so Drop cannot close twice.
struct CloseGuard<'a, P: FixtureProvider> {
    provider: &'a mut P,
    closed: bool,
}

impl<'a, P: FixtureProvider> CloseGuard<'a, P> {
    fn new(provider: &'a mut P) -> Self {
        Self {
            provider,
            closed: false,
        }
    }

    fn finish(mut self) -> i32 {
        self.closed = true;
        self.provider.close()
    }
}

impl<P: FixtureProvider> Drop for CloseGuard<'_, P> {
    fn drop(&mut self) {
        if !self.closed {
            self.closed = true;
            let _ = self.provider.close();
        }
    }
}

fn inspect_verified_state(
    provider: &mut impl FixtureProvider,
    reply: VerifyReply,
    expected: FixturePin,
) -> Result<Outcome, Refusal> {
    if reply.status != 0 {
        return Err(Refusal::Verify);
    }
    if !reply.state_present {
        return Err(Refusal::State);
    }
    if reply.verified_index != Some(0)
        || reply.secondary_count != Some(0)
        || !reply.embedded_primary_confirmed
    {
        return Err(Refusal::SignatureSelection);
    }
    let leaf = provider.primary_signer().ok_or(Refusal::Signer)?;
    if leaf.provider_error != 0
        || leaf.final_error != 0
        || leaf.signer_count != 1
        || !(1..=MAX_CHAIN_CERTS).contains(&leaf.chain_cert_count)
        || !leaf.selected_primary_leaf
        || leaf.leaf_error != 0
        || !leaf.code_signing_eku_explicit
    {
        return Err(Refusal::Signer);
    }

    // Only the fixture encoder writes fake bytes here. This does not parse
    // or attest DER. A real Windows adapter must validate X509 encoding.
    let mut der = vec![0u8; MAX_SPKI_DER];
    let (queried, length) = provider
        .encode_leaf_spki(&mut der)
        .ok_or(Refusal::Encoding)?;
    if length == 0 || length > der.len() || queried != length {
        return Err(Refusal::Encoding);
    }
    let observed: Hash = Sha256::digest(&der[..length]).into();
    if observed != expected.signer_spki_sha {
        return Err(Refusal::SignerPin);
    }
    Ok(Outcome::FixturePinComparedRuntimeBlocked)
}

fn compare_fixture(
    source: &mut impl FixtureSource,
    provider: &mut impl FixtureProvider,
    expected: Option<FixturePin>,
) -> Result<Outcome, Refusal> {
    let expected = expected.ok_or(Refusal::ExpectedPin)?;
    if expected.full_pe_sha == [0; 32] || expected.signer_spki_sha == [0; 32] {
        return Err(Refusal::ExpectedPin);
    }
    let before = source.observe().ok_or(Refusal::Source)?;
    if before.identity == 0
        || before.full_pe_sha != expected.full_pe_sha
        || !before.single_embedded_primary
    {
        return Err(Refusal::Source);
    }

    let guard = CloseGuard::new(provider);
    let reply = guard.provider.verify(PRIMARY_ONLY);
    // Do not return early while the guard owns provider state.
    let comparison = inspect_verified_state(&mut *guard.provider, reply, expected);
    let close_status = guard.finish();
    // The second observation follows CLOSE even for an expected refusal.
    let after = source.observe();
    if close_status != 0 {
        return Err(Refusal::Close);
    }
    if after != Some(before) {
        return Err(Refusal::Changed);
    }
    comparison
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Trace = Rc<RefCell<Vec<&'static str>>>;
    const DER_FIXTURE: &[u8] = b"fixture bytes; not an actual DER key";
    const SOURCE: HeldSnapshot = HeldSnapshot {
        full_pe_sha: [19; 32],
        identity: 42,
        single_embedded_primary: true,
    };

    fn pin() -> FixturePin {
        FixturePin {
            full_pe_sha: SOURCE.full_pe_sha,
            signer_spki_sha: Sha256::digest(DER_FIXTURE).into(),
        }
    }

    struct Source {
        trace: Trace,
        before: Option<HeldSnapshot>,
        after: Option<HeldSnapshot>,
        observed_once: bool,
    }

    impl FixtureSource for Source {
        fn observe(&mut self) -> Option<HeldSnapshot> {
            if self.observed_once {
                self.trace.borrow_mut().push("after");
                self.after
            } else {
                self.observed_once = true;
                self.trace.borrow_mut().push("before");
                self.before
            }
        }
    }

    struct Provider {
        trace: Trace,
        verify: VerifyReply,
        leaf: Option<SignerFacts>,
        spki: Option<Vec<u8>>,
        reported_length: Option<usize>,
        close_status: i32,
        panic_in_signer: bool,
        panic_in_verify: bool,
    }

    impl FixtureProvider for Provider {
        fn verify(&mut self, request: SignatureRequest) -> VerifyReply {
            self.trace.borrow_mut().push("verify");
            assert_eq!(request, PRIMARY_ONLY);
            assert!(!self.panic_in_verify, "fixture verify panic");
            self.verify
        }

        fn primary_signer(&mut self) -> Option<SignerFacts> {
            self.trace.borrow_mut().push("signer");
            assert!(!self.panic_in_signer, "fixture extraction panic");
            self.leaf
        }

        fn encode_leaf_spki(&mut self, output: &mut [u8]) -> Option<(usize, usize)> {
            self.trace.borrow_mut().push("encode");
            assert_eq!(output.len(), MAX_SPKI_DER);
            let spki = self.spki.as_ref()?;
            if spki.len() <= output.len() {
                output[..spki.len()].copy_from_slice(spki);
            }
            Some((self.reported_length.unwrap_or(spki.len()), spki.len()))
        }

        fn close(&mut self) -> i32 {
            self.trace.borrow_mut().push("close");
            self.close_status
        }
    }

    fn setup() -> (Trace, Source, Provider) {
        let trace = Rc::new(RefCell::new(Vec::new()));
        (
            trace.clone(),
            Source {
                trace: trace.clone(),
                before: Some(SOURCE),
                after: Some(SOURCE),
                observed_once: false,
            },
            Provider {
                trace,
                verify: VerifyReply {
                    status: 0,
                    state_present: true,
                    verified_index: Some(0),
                    secondary_count: Some(0),
                    embedded_primary_confirmed: true,
                },
                leaf: Some(SignerFacts {
                    provider_error: 0,
                    final_error: 0,
                    signer_count: 1,
                    chain_cert_count: 3,
                    selected_primary_leaf: true,
                    leaf_error: 0,
                    code_signing_eku_explicit: true,
                }),
                spki: Some(DER_FIXTURE.to_vec()),
                reported_length: None,
                close_status: 0,
                panic_in_signer: false,
                panic_in_verify: false,
            },
        )
    }

    const FULL: &[&str] = &["before", "verify", "signer", "encode", "close", "after"];

    fn check_case(
        change: impl FnOnce(&mut Source, &mut Provider),
        expected: Result<Outcome, Refusal>,
        steps: &[&str],
    ) {
        let (trace, mut source, mut provider) = setup();
        change(&mut source, &mut provider);
        assert_eq!(
            compare_fixture(&mut source, &mut provider, Some(pin())),
            expected
        );
        assert_eq!(trace.borrow().as_slice(), steps);
    }

    #[test]
    fn p11_013_state_fixture_order_and_runtime_block() {
        check_case(
            |_, _| {},
            Ok(Outcome::FixturePinComparedRuntimeBlocked),
            FULL,
        );
    }

    #[test]
    fn p11_013_state_fixture_no_expected_pin_or_source_no_verify() {
        let (trace, mut source, mut provider) = setup();
        assert_eq!(
            compare_fixture(&mut source, &mut provider, None),
            Err(Refusal::ExpectedPin)
        );
        assert!(trace.borrow().is_empty());
        for invalid in [
            FixturePin {
                full_pe_sha: [0; 32],
                ..pin()
            },
            FixturePin {
                signer_spki_sha: [0; 32],
                ..pin()
            },
            FixturePin {
                full_pe_sha: [0; 32],
                signer_spki_sha: [0; 32],
            },
        ] {
            let (trace, mut source, mut provider) = setup();
            assert_eq!(
                compare_fixture(&mut source, &mut provider, Some(invalid)),
                Err(Refusal::ExpectedPin)
            );
            assert!(trace.borrow().is_empty());
        }

        for invalid in [
            None,
            Some(HeldSnapshot {
                identity: 0,
                ..SOURCE
            }),
            Some(HeldSnapshot {
                full_pe_sha: [18; 32],
                ..SOURCE
            }),
            Some(HeldSnapshot {
                single_embedded_primary: false,
                ..SOURCE
            }),
        ] {
            check_case(
                |source, _| source.before = invalid,
                Err(Refusal::Source),
                &["before"],
            );
        }
    }

    #[test]
    fn p11_013_state_fixture_verify_failure_or_ambiguous_signature_never_extracts() {
        let steps = &["before", "verify", "close", "after"];
        let cases: [(fn(&mut VerifyReply), Refusal); 7] = [
            (|r| r.status = 1, Refusal::Verify),
            (|r| r.state_present = false, Refusal::State),
            (|r| r.verified_index = None, Refusal::SignatureSelection),
            (|r| r.verified_index = Some(1), Refusal::SignatureSelection),
            (|r| r.secondary_count = None, Refusal::SignatureSelection),
            (|r| r.secondary_count = Some(1), Refusal::SignatureSelection),
            (
                |r| r.embedded_primary_confirmed = false,
                Refusal::SignatureSelection,
            ),
        ];
        for (change, refusal) in cases {
            check_case(|_, p| change(&mut p.verify), Err(refusal), steps);
        }
    }

    #[test]
    fn p11_013_state_fixture_invalid_primary_leaf_never_encodes() {
        let steps = &["before", "verify", "signer", "close", "after"];
        check_case(|_, p| p.leaf = None, Err(Refusal::Signer), steps);
        let cases: [fn(&mut SignerFacts); 9] = [
            |r| r.provider_error = 1,
            |r| r.final_error = 1,
            |r| r.signer_count = 0,
            |r| r.signer_count = 2,
            |r| r.chain_cert_count = 0,
            |r| r.chain_cert_count = MAX_CHAIN_CERTS + 1,
            |r| r.selected_primary_leaf = false,
            |r| r.leaf_error = 1,
            |r| r.code_signing_eku_explicit = false,
        ];
        for change in cases {
            check_case(
                |_, p| change(p.leaf.as_mut().unwrap()),
                Err(Refusal::Signer),
                steps,
            );
        }
    }

    #[test]
    fn p11_013_state_fixture_bounded_encoder_failure_and_mismatched_pin_close() {
        let cases: [(fn(&mut Provider), Refusal); 6] = [
            (|p| p.spki = None, Refusal::Encoding),
            (|p| p.spki = Some(vec![]), Refusal::Encoding),
            (
                |p| p.spki = Some(vec![0; MAX_SPKI_DER + 1]),
                Refusal::Encoding,
            ),
            (
                |p| p.reported_length = Some(MAX_SPKI_DER + 1),
                Refusal::Encoding,
            ),
            (
                |p| p.reported_length = Some(DER_FIXTURE.len() - 1),
                Refusal::Encoding,
            ),
            (
                |p| p.spki = Some(b"different fixture".to_vec()),
                Refusal::SignerPin,
            ),
        ];
        for (change, refusal) in cases {
            check_case(|_, p| change(p), Err(refusal), FULL);
        }
    }

    #[test]
    fn p11_013_state_fixture_failed_close_or_changed_source_invalidates_comparison() {
        check_case(|_, p| p.close_status = 1, Err(Refusal::Close), FULL);
        check_case(
            |_, p| {
                p.verify.status = 1;
                p.close_status = 1;
            },
            Err(Refusal::Close),
            &["before", "verify", "close", "after"],
        );
        for after in [
            None,
            Some(HeldSnapshot {
                identity: 43,
                ..SOURCE
            }),
            Some(HeldSnapshot {
                full_pe_sha: [20; 32],
                ..SOURCE
            }),
            Some(HeldSnapshot {
                single_embedded_primary: false,
                ..SOURCE
            }),
        ] {
            check_case(|s, _| s.after = after, Err(Refusal::Changed), FULL);
        }
    }

    #[test]
    fn p11_013_state_fixture_unwinding_closes_exactly_once() {
        let (trace, mut source, mut provider) = setup();
        provider.panic_in_signer = true;
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            compare_fixture(&mut source, &mut provider, Some(pin()))
        }));
        assert!(caught.is_err());
        assert_eq!(
            trace.borrow().as_slice(),
            ["before", "verify", "signer", "close"]
        );
        let (trace, mut source, mut provider) = setup();
        provider.panic_in_verify = true;
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            compare_fixture(&mut source, &mut provider, Some(pin()))
        }));
        assert!(caught.is_err());
        assert_eq!(trace.borrow().as_slice(), ["before", "verify", "close"]);
    }
}
