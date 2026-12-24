//! Configuration review only. A candidate is NOT a TLS proof, permission,
//! listener, connection or public server. The real adapter must validate
//! peer identity and chain itself, and require separate activation consent.
use std::net::{IpAddr, SocketAddr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportMode {
    Disabled,
    LoopbackFixture,
    LanReview,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsRequirement {
    Tls13VerifiedPeer,
    Plaintext,
    SkipVerification,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportPlan {
    Disabled,
    LoopbackFixtureOnly,
    LanReviewRequired,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportRefusal {
    ExplicitSelectionRequired,
    Scope,
    Insecure,
}
fn private_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() && !v.is_loopback(),
        IpAddr::V6(v) => v.is_unique_local(),
    }
}
/// Review bounded address/transport intent. All accepted results remain
/// dormant; no API accepts a user supplied "certificate valid" boolean.
pub fn review_transport(
    mode: TransportMode,
    endpoint: Option<SocketAddr>,
    selected: bool,
    tls: TlsRequirement,
) -> Result<TransportPlan, TransportRefusal> {
    if mode == TransportMode::Disabled {
        return if endpoint.is_none() {
            Ok(TransportPlan::Disabled)
        } else {
            Err(TransportRefusal::Scope)
        };
    }
    if !selected {
        return Err(TransportRefusal::ExplicitSelectionRequired);
    }
    let addr = endpoint.ok_or(TransportRefusal::Scope)?;
    if tls != TlsRequirement::Tls13VerifiedPeer {
        return Err(TransportRefusal::Insecure);
    }
    match mode {
        TransportMode::LoopbackFixture if addr.ip().is_loopback() => {
            Ok(TransportPlan::LoopbackFixtureOnly)
        }
        TransportMode::LanReview if private_lan(addr.ip()) && addr.port() != 0 => {
            Ok(TransportPlan::LanReviewRequired)
        }
        _ => Err(TransportRefusal::Scope),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn addr(raw: &str) -> Option<SocketAddr> {
        Some(raw.parse().unwrap())
    }
    #[test]
    fn disabled_default_and_private_lan_review_never_enable() {
        use TlsRequirement::*;
        use TransportMode::*;
        assert_eq!(
            review_transport(Disabled, None, false, Plaintext),
            Ok(TransportPlan::Disabled)
        );
        assert_eq!(
            review_transport(Disabled, addr("127.0.0.1:0"), false, Tls13VerifiedPeer),
            Err(TransportRefusal::Scope)
        );
        assert_eq!(
            review_transport(
                LoopbackFixture,
                addr("127.0.0.1:0"),
                true,
                Tls13VerifiedPeer
            ),
            Ok(TransportPlan::LoopbackFixtureOnly)
        );
        assert_eq!(
            review_transport(
                LanReview,
                addr("192.168.10.2:8443"),
                true,
                Tls13VerifiedPeer
            ),
            Ok(TransportPlan::LanReviewRequired)
        );
        assert_eq!(
            review_transport(LanReview, addr("[fd12::2]:8443"), true, Tls13VerifiedPeer),
            Ok(TransportPlan::LanReviewRequired)
        );
        assert_eq!(
            review_transport(
                LanReview,
                addr("192.168.10.2:8443"),
                false,
                Tls13VerifiedPeer
            ),
            Err(TransportRefusal::ExplicitSelectionRequired)
        );
        for insecure in [Plaintext, SkipVerification] {
            assert_eq!(
                review_transport(LanReview, addr("192.168.10.2:8443"), true, insecure),
                Err(TransportRefusal::Insecure)
            );
        }
        for raw in [
            "0.0.0.0:8443",
            "[::]:8443",
            "203.0.113.1:8443",
            "169.254.1.1:8443",
            "224.0.0.1:8443",
            "[fe80::1]:8443",
            "[::ffff:192.168.10.2]:8443",
            "192.168.10.2:0",
            "127.0.0.1:8443",
        ] {
            assert_eq!(
                review_transport(LanReview, addr(raw), true, Tls13VerifiedPeer),
                Err(TransportRefusal::Scope)
            );
        }
        assert_eq!(
            review_transport(
                LoopbackFixture,
                addr("192.168.10.2:8443"),
                true,
                Tls13VerifiedPeer
            ),
            Err(TransportRefusal::Scope)
        );
    }
}
