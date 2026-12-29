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

/// Addresses supplied by a future trusted local OS observer, never by HTTP
/// headers or a renderer. This value itself attests nothing. No OS inspection
/// or listener construction is performed by this review module.
#[derive(Clone, Copy, Debug)]
pub struct PrivateLanSocketObservation {
    pub interface_ip: IpAddr,
    pub interface_prefix_len: u8,
    /// Number of exact interface address/prefix matches in the fresh inventory.
    pub matching_interfaces: usize,
    /// Address reported by the selected listener, not its requested bind.
    pub listener: SocketAddr,
    /// Addresses reported for the accepted connection.
    pub accepted_local: SocketAddr,
    pub accepted_peer: SocketAddr,
}

const MAX_PRIVATE_LAN_CA_PEM_BYTES: usize = 64 * 1024;

/// Compare the selected IPv4 pair with an exact socket/interface observation
/// and independently selected CA bytes. This is a fail-closed review only:
/// a match neither proves the provenance of these inputs nor verifies TLS.
/// A future authorized native owner must obtain them from a fresh OS
/// inventory/actual sockets and revalidate the interface and owner lifecycle.
/// Certificate parsing, chain and SAN checks, authenticated application
/// sessions and ACLs remain mandatory; this cannot grant file access.
pub fn review_private_lan_socket_observation(
    pair: PrivateLanPair,
    selected: bool,
    tls: TlsRequirement,
    observation: PrivateLanSocketObservation,
    candidate_ca_pem: &[u8],
) -> Result<TransportPlan, TransportRefusal> {
    use sha2::{Digest, Sha256};

    review_private_lan_pair(pair, selected, tls)?;
    if observation.interface_ip != pair.server.ip()
        || observation.interface_prefix_len != pair.prefix_len
        || observation.matching_interfaces != 1
        || observation.listener != pair.server
        || observation.accepted_local != pair.server
        || observation.accepted_peer.ip() != pair.client
        || observation.accepted_peer.port() == 0
    {
        return Err(TransportRefusal::Scope);
    }
    if candidate_ca_pem.is_empty() || candidate_ca_pem.len() > MAX_PRIVATE_LAN_CA_PEM_BYTES {
        return Err(TransportRefusal::Insecure);
    }
    let digest: [u8; 32] = Sha256::digest(candidate_ca_pem).into();
    if digest != pair.expected_ca_sha256 {
        return Err(TransportRefusal::Insecure);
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

    const CA_FIXTURE: &[u8] = b"synthetic independent CA byte selection";
    const MAX_CA_PEM: usize = 64 * 1024;

    fn observed_pair() -> (PrivateLanPair, PrivateLanSocketObservation) {
        use sha2::{Digest, Sha256};
        let mut proposal = pair();
        proposal.expected_ca_sha256 = Sha256::digest(CA_FIXTURE).into();
        let observation = PrivateLanSocketObservation {
            interface_ip: proposal.server.ip(),
            interface_prefix_len: proposal.prefix_len,
            matching_interfaces: 1,
            listener: proposal.server,
            accepted_local: proposal.server,
            accepted_peer: SocketAddr::new(proposal.client, 49152),
        };
        (proposal, observation)
    }

    fn observe(
        proposal: PrivateLanPair,
        observation: PrivateLanSocketObservation,
        ca: &[u8],
    ) -> Result<TransportPlan, TransportRefusal> {
        review_private_lan_socket_observation(
            proposal,
            true,
            TlsRequirement::Tls13VerifiedPeer,
            observation,
            ca,
        )
    }

    #[test]
    fn exact_private_observation_remains_review_only() {
        let (proposal, mut observation) = observed_pair();
        assert_eq!(
            observe(proposal, observation, CA_FIXTURE),
            Ok(TransportPlan::LanReviewRequired)
        );
        observation.accepted_peer.set_port(65535);
        assert_eq!(
            observe(proposal, observation, CA_FIXTURE),
            Ok(TransportPlan::LanReviewRequired)
        );
        assert_eq!(
            review_private_lan_socket_observation(
                proposal,
                false,
                TlsRequirement::Tls13VerifiedPeer,
                observation,
                CA_FIXTURE
            ),
            Err(TransportRefusal::ExplicitSelectionRequired)
        );
        assert_eq!(
            review_private_lan_socket_observation(
                proposal,
                true,
                TlsRequirement::Plaintext,
                observation,
                CA_FIXTURE
            ),
            Err(TransportRefusal::Insecure)
        );
    }

    #[test]
    fn changed_or_ambiguous_interface_and_listener_refused() {
        let (proposal, original) = observed_pair();
        for count in [0, 2, usize::MAX] {
            let mut observed = original;
            observed.matching_interfaces = count;
            assert_eq!(
                observe(proposal, observed, CA_FIXTURE),
                Err(TransportRefusal::Scope)
            );
        }
        let mut changed_prefix = original;
        changed_prefix.interface_prefix_len = 25;
        assert_eq!(
            observe(proposal, changed_prefix, CA_FIXTURE),
            Err(TransportRefusal::Scope)
        );
        let mut changed_ip = original;
        changed_ip.interface_ip = "192.168.10.4".parse().unwrap();
        assert_eq!(
            observe(proposal, changed_ip, CA_FIXTURE),
            Err(TransportRefusal::Scope)
        );
        for raw in [
            "0.0.0.0:8443",
            "192.168.10.4:8443",
            "192.168.10.2:8444",
            "127.0.0.1:8443",
            "[::ffff:192.168.10.2]:8443",
        ] {
            let mut observed = original;
            observed.listener = raw.parse().unwrap();
            assert_eq!(
                observe(proposal, observed, CA_FIXTURE),
                Err(TransportRefusal::Scope)
            );
            let mut observed = original;
            observed.accepted_local = raw.parse().unwrap();
            assert_eq!(
                observe(proposal, observed, CA_FIXTURE),
                Err(TransportRefusal::Scope)
            );
        }
    }

    #[test]
    fn only_exact_client_ip_on_accepted_connection_allowed_for_review() {
        let (proposal, original) = observed_pair();
        for raw in [
            "192.168.10.4:49152",
            "192.168.11.3:49152",
            "127.0.0.1:49152",
            "203.0.113.1:49152",
            "[::ffff:192.168.10.3]:49152",
            "192.168.10.3:0",
        ] {
            let mut observed = original;
            observed.accepted_peer = raw.parse().unwrap();
            assert_eq!(
                observe(proposal, observed, CA_FIXTURE),
                Err(TransportRefusal::Scope)
            );
        }
    }

    #[test]
    fn ca_bytes_match_independent_selection_without_claiming_tls() {
        use sha2::{Digest, Sha256};
        let (mut proposal, observation) = observed_pair();
        for ca in [
            &b""[..],
            &CA_FIXTURE[..CA_FIXTURE.len() - 1],
            b"substituted CA bytes",
        ] {
            assert_eq!(
                observe(proposal, observation, ca),
                Err(TransportRefusal::Insecure)
            );
        }
        let max = vec![b'x'; MAX_CA_PEM];
        proposal.expected_ca_sha256 = Sha256::digest(&max).into();
        assert_eq!(
            observe(proposal, observation, &max),
            Ok(TransportPlan::LanReviewRequired)
        );
        let over = vec![b'x'; MAX_CA_PEM + 1];
        proposal.expected_ca_sha256 = Sha256::digest(&over).into();
        assert_eq!(
            observe(proposal, observation, &over),
            Err(TransportRefusal::Insecure)
        );
        // Even a matching digest of non-certificate synthetic bytes is only
        // a byte-selection review. Parsing and TLS identity remain separate.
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
