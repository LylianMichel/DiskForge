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
/// A deliberately narrow IPv4 LAN recipe proposal. All fields are intent, not
/// observations of the OS or evidence of trust; never use them to grant access.
#[derive(Clone, Copy)]
pub struct PrivateLanPair {
    pub server: SocketAddr,
    pub client: IpAddr,
    pub prefix_len: u8,
    pub expected_server_ip: IpAddr,
    pub expected_ca_sha256: [u8; 32],
}

/// Review one explicitly selected private interface and one exact client host.
/// This cannot create a listener, make a connection, or authenticate a peer.
/// TLS certificate verification and account/folder ACLs remain mandatory in
/// the future native adapter, independent of this review result.
pub fn review_private_lan_pair(
    pair: PrivateLanPair,
    selected: bool,
    tls: TlsRequirement,
) -> Result<TransportPlan, TransportRefusal> {
    review_transport(TransportMode::LanReview, Some(pair.server), selected, tls)?;
    let (SocketAddr::V4(server), IpAddr::V4(client), IpAddr::V4(expected)) =
        (pair.server, pair.client, pair.expected_server_ip)
    else {
        return Err(TransportRefusal::Scope);
    };
    let server = *server.ip();
    if !client.is_private() || client == server {
        return Err(TransportRefusal::Scope);
    }
    if expected != server || pair.expected_ca_sha256 == [0; 32] {
        return Err(TransportRefusal::Insecure);
    }
    // Require the whole proposed subnet to remain inside its RFC1918 block.
    // IPv4 only in this recipe; /31 and /32 have different host semantics.
    let minimum = match server.octets() {
        [10, ..] => 8,
        [172, 16..=31, ..] => 12,
        [192, 168, ..] => 16,
        _ => return Err(TransportRefusal::Scope),
    };
    if !(minimum..=30).contains(&pair.prefix_len) {
        return Err(TransportRefusal::Scope);
    }
    let mask = u32::MAX << (32 - u32::from(pair.prefix_len));
    let server = u32::from(server);
    let client = u32::from(client);
    let network = server & mask;
    let broadcast = network | !mask;
    if client & mask != network
        || [network, broadcast].contains(&server)
        || [network, broadcast].contains(&client)
    {
        return Err(TransportRefusal::Scope);
    }
    Ok(TransportPlan::LanReviewRequired)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn addr(raw: &str) -> Option<SocketAddr> {
        Some(raw.parse().unwrap())
    }
    fn pair() -> PrivateLanPair {
        PrivateLanPair {
            server: "192.168.10.2:8443".parse().unwrap(),
            client: "192.168.10.3".parse().unwrap(),
            prefix_len: 24,
            expected_server_ip: "192.168.10.2".parse().unwrap(),
            expected_ca_sha256: [1; 32],
        }
    }

    #[test]
    fn private_lan_pair_is_review_only() {
        use TlsRequirement::*;
        assert_eq!(
            review_private_lan_pair(pair(), true, Tls13VerifiedPeer),
            Ok(TransportPlan::LanReviewRequired)
        );
        assert_eq!(
            review_private_lan_pair(pair(), false, Tls13VerifiedPeer),
            Err(TransportRefusal::ExplicitSelectionRequired)
        );
        for insecure in [Plaintext, SkipVerification] {
            assert_eq!(
                review_private_lan_pair(pair(), true, insecure),
                Err(TransportRefusal::Insecure)
            );
        }
    }

    #[test]
    fn private_lan_pair_rejects_bad_server_or_peer() {
        for raw in [
            "0.0.0.0:8443",
            "127.0.0.1:8443",
            "169.254.1.1:8443",
            "203.0.113.1:8443",
            "[fd12::2]:8443",
            "[::ffff:192.168.10.2]:8443",
            "192.168.10.2:0",
            "192.168.10.0:8443",
            "192.168.10.255:8443",
        ] {
            let mut input = pair();
            input.server = raw.parse().unwrap();
            input.expected_server_ip = input.server.ip();
            assert_eq!(
                review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
                Err(TransportRefusal::Scope)
            );
        }
        for raw in [
            "0.0.0.0",
            "127.0.0.1",
            "169.254.1.1",
            "203.0.113.2",
            "192.168.10.2",
            "192.168.10.0",
            "192.168.10.255",
            "192.168.11.3",
            "10.0.0.2",
            "fd12::2",
            "::ffff:192.168.10.3",
        ] {
            let mut input = pair();
            input.client = raw.parse().unwrap();
            assert_eq!(
                review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
                Err(TransportRefusal::Scope)
            );
        }
    }

    #[test]
    fn private_lan_pair_rejects_bad_prefix_and_trust_intent() {
        for prefix_len in [0, 15, 31, 32, 255] {
            let mut input = pair();
            input.prefix_len = prefix_len;
            assert_eq!(
                review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
                Err(TransportRefusal::Scope)
            );
        }

        let mut input = pair();
        input.expected_server_ip = "192.168.10.4".parse().unwrap();
        assert_eq!(
            review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
            Err(TransportRefusal::Insecure)
        );

        let mut input = pair();
        input.expected_ca_sha256 = [0; 32];
        assert_eq!(
            review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
            Err(TransportRefusal::Insecure)
        );
    }

    #[test]
    fn private_lan_pair_keeps_exact_network_boundaries() {
        for (server, client, prefix_len) in [
            ("10.0.0.2:8443", "10.0.0.3", 8),
            ("172.16.0.2:8443", "172.16.0.3", 12),
            ("192.168.10.2:8443", "192.168.10.1", 30),
        ] {
            let mut input = pair();
            input.server = server.parse().unwrap();
            input.client = client.parse().unwrap();
            input.prefix_len = prefix_len;
            input.expected_server_ip = input.server.ip();
            assert_eq!(
                review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
                Ok(TransportPlan::LanReviewRequired)
            );
            input.prefix_len = match prefix_len {
                8 => 7,
                12 => 11,
                _ => 15,
            };
            assert_eq!(
                review_private_lan_pair(input, true, TlsRequirement::Tls13VerifiedPeer),
                Err(TransportRefusal::Scope)
            );
        }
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
