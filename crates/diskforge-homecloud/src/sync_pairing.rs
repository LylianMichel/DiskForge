//! SyncForge P14-020: dormant TLS 1.3 pairing primitive.
//! No socket, IPC, transport activation, filesystem grant or persisted trust.
//! The caller must receive both expected certificate fingerprints through an
//! independently confirmed channel; a fingerprint learned from this stream
//! is not a trusted approval.
use rand_core::{OsRng, RngCore};
use ring::hmac;
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, ServerName},
    server::WebPkiClientVerifier,
    ClientConfig, ProtocolVersion, RootCertStore, ServerConfig,
};
use sha2::{Digest, Sha256};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::{timeout_at, Instant as TokioInstant},
};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use zeroize::Zeroizing;

const PROTOCOL: &[u8] = b"diskforge-sync-pair/1";
const EXPORT_LABEL: &[u8] = b"EXPORTER-diskforge-sync-pair-v1";
const MAX_APPROVAL_AGE: Duration = Duration::from_secs(120);
const MAX_HANDSHAKE: Duration = Duration::from_secs(8);
const MAX_REVISION: u64 = 9_007_199_254_740_991;
const BODY_LEN: usize = 108;
const FRAME_LEN: usize = BODY_LEN + 32;

pub type Fingerprint = [u8; 32];

/// Static categories only; no key, certificate, path or transport details.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairingError {
    NotConfirmed,
    InvalidApproval,
    UsedOrRevoked,
    Expired,
    StaleRevision,
    Configuration,
    Entropy,
    Handshake,
    PeerIdentity,
    Protocol,
    Binding,
    Interrupted,
    Timeout,
}

/// Generate a fresh public pairing challenge using the OS entropy source.
/// The trusted native owner must keep it scoped and distribute it with the
/// independently confirmed certificate fingerprints. It is not a password.
pub fn fresh_pair_nonce() -> Result<[u8; 32], PairingError> {
    let mut nonce = [0; 32];
    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| PairingError::Entropy)?;
    if nonce == [0; 32] {
        return Err(PairingError::Entropy);
    }
    Ok(nonce)
}

pub fn leaf_fingerprint(certificate: &CertificateDer<'_>) -> Fingerprint {
    Sha256::digest(certificate.as_ref()).into()
}

/// An explicit, short-lived, **one-attempt** local approval. Not Clone or
/// serializable. Invalidation by the native owner must update the shared
/// policy revision, even if a connection attempt is currently suspended.
/// No durable replay ledger or trusted UI is implemented here.
pub struct PairingApproval {
    nonce: [u8; 32],
    local_pin: Fingerprint,
    peer_pin: Fingerprint,
    revision: u64,
    expires: Instant,
    consumed: bool,
}

impl PairingApproval {
    pub fn from_confirmed_fingerprints(
        nonce: [u8; 32],
        local_pin: Fingerprint,
        peer_pin: Fingerprint,
        revision: u64,
        ttl: Duration,
        independently_confirmed: bool,
    ) -> Result<Self, PairingError> {
        if !independently_confirmed {
            return Err(PairingError::NotConfirmed);
        }
        if nonce == [0; 32]
            || local_pin == [0; 32]
            || peer_pin == [0; 32]
            || local_pin == peer_pin
            || revision == 0
            || revision > MAX_REVISION
            || ttl.is_zero()
            || ttl > MAX_APPROVAL_AGE
        {
            return Err(PairingError::InvalidApproval);
        }
        let expires = Instant::now()
            .checked_add(ttl)
            .ok_or(PairingError::InvalidApproval)?;
        Ok(Self {
            nonce,
            local_pin,
            peer_pin,
            revision,
            expires,
            consumed: false,
        })
    }

    pub fn revoke(&mut self) {
        self.consumed = true;
    }

    fn live(&self, revision: &AtomicU64) -> Result<(), PairingError> {
        if Instant::now() >= self.expires {
            return Err(PairingError::Expired);
        }
        if revision.load(Ordering::Acquire) != self.revision {
            return Err(PairingError::StaleRevision);
        }
        Ok(())
    }

    fn begin(&mut self, revision: &AtomicU64) -> Result<(), PairingError> {
        if self.consumed {
            return Err(PairingError::UsedOrRevoked);
        }
        // Consume before configuration, any await or network input. A
        // rejected, cancelled or successful attempt can never be retried
        // with this approval; a new independent confirmation is necessary.
        self.consumed = true;
        self.live(revision)
    }

    fn deadline(&self) -> TokioInstant {
        TokioInstant::from_std(self.expires.min(Instant::now() + MAX_HANDSHAKE))
    }

    fn verify_local(&self, chain: &[CertificateDer<'static>]) -> Result<(), PairingError> {
        if chain.is_empty()
            || chain.len() > 8
            || chain
                .iter()
                .any(|cert| cert.is_empty() || cert.len() > 64 * 1024)
            || leaf_fingerprint(&chain[0]) != self.local_pin
        {
            return Err(PairingError::PeerIdentity);
        }
        Ok(())
    }

    fn verify_peer(
        &self,
        certificates: Option<&[CertificateDer<'static>]>,
        version: Option<ProtocolVersion>,
        alpn: Option<&[u8]>,
    ) -> Result<(), PairingError> {
        if version != Some(ProtocolVersion::TLSv1_3) || alpn != Some(PROTOCOL) {
            return Err(PairingError::Protocol);
        }
        let leaf = certificates
            .and_then(|chain| chain.first())
            .ok_or(PairingError::PeerIdentity)?;
        if leaf_fingerprint(leaf) != self.peer_pin {
            return Err(PairingError::PeerIdentity);
        }
        Ok(())
    }

    fn body(&self, outgoing: bool) -> [u8; BODY_LEN] {
        let (sender, recipient) = if outgoing {
            (self.local_pin, self.peer_pin)
        } else {
            (self.peer_pin, self.local_pin)
        };
        let mut bytes = [0; BODY_LEN];
        bytes[..4].copy_from_slice(b"DFP1");
        bytes[4..36].copy_from_slice(&self.nonce);
        bytes[36..44].copy_from_slice(&self.revision.to_be_bytes());
        bytes[44..76].copy_from_slice(&sender);
        bytes[76..108].copy_from_slice(&recipient);
        bytes
    }
}

/// A local cryptographic observation only, **not** a filesystem grant or
/// proof that the other peer has durably saved consent. No stream is
/// returned; no data transfer can be authorized by this type.
pub struct PairingReceipt {
    revision: u64,
    nonce: [u8; 32],
    local_pin: Fingerprint,
    peer_pin: Fingerprint,
    expires: Instant,
}

impl std::fmt::Debug for PairingReceipt {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PairingReceipt")
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

impl PairingReceipt {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn matches_binding(
        &self,
        nonce: &[u8; 32],
        local_pin: &Fingerprint,
        peer_pin: &Fingerprint,
    ) -> bool {
        &self.nonce == nonce && &self.local_pin == local_pin && &self.peer_pin == peer_pin
    }

    pub(crate) fn expires_at(&self) -> Instant {
        self.expires
    }

    #[cfg(test)]
    pub(crate) fn fixture(
        revision: u64,
        nonce: [u8; 32],
        local_pin: Fingerprint,
        peer_pin: Fingerprint,
        expires: Instant,
    ) -> Self {
        Self {
            revision,
            nonce,
            local_pin,
            peer_pin,
            expires,
        }
    }
}

fn send_frame(approval: &PairingApproval, key: &hmac::Key) -> [u8; FRAME_LEN] {
    let body = approval.body(true);
    let tag = hmac::sign(key, &body);
    let mut frame = [0; FRAME_LEN];
    frame[..BODY_LEN].copy_from_slice(&body);
    frame[BODY_LEN..].copy_from_slice(tag.as_ref());
    frame
}

fn verify_frame(
    approval: &PairingApproval,
    key: &hmac::Key,
    frame: &[u8; FRAME_LEN],
) -> Result<(), PairingError> {
    hmac::verify(key, &frame[..BODY_LEN], &frame[BODY_LEN..]).map_err(|_| PairingError::Binding)?;
    if frame[..BODY_LEN] != approval.body(false) {
        return Err(PairingError::Binding);
    }
    Ok(())
}

async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    approval: &PairingApproval,
    revision: &AtomicU64,
    exporter: Zeroizing<[u8; 32]>,
    initiator: bool,
) -> Result<PairingReceipt, PairingError> {
    // Bind the nonce, policy revision and direction to the actual encrypted
    // session; a frame from another TLS session cannot authenticate here.
    let key = hmac::Key::new(hmac::HMAC_SHA256, &exporter[..]);
    let outgoing = send_frame(approval, &key);
    let mut incoming = [0; FRAME_LEN];
    approval.live(revision)?;
    if initiator {
        stream
            .write_all(&outgoing)
            .await
            .map_err(|_| PairingError::Interrupted)?;
        stream
            .flush()
            .await
            .map_err(|_| PairingError::Interrupted)?;
    }
    stream
        .read_exact(&mut incoming)
        .await
        .map_err(|_| PairingError::Interrupted)?;
    verify_frame(approval, &key, &incoming)?;
    approval.live(revision)?;
    if !initiator {
        stream
            .write_all(&outgoing)
            .await
            .map_err(|_| PairingError::Interrupted)?;
        stream
            .flush()
            .await
            .map_err(|_| PairingError::Interrupted)?;
    }
    approval.live(revision)?;
    Ok(PairingReceipt {
        revision: approval.revision,
        nonce: approval.nonce,
        local_pin: approval.local_pin,
        peer_pin: approval.peer_pin,
        expires: approval.expires,
    })
}

// Private paired stream: always constructed by the same TLS handshake and
// authenticated exchange as the receipt. No caller-supplied exporter, stream
// or receipt can be combined after the fact. Public pairing remains receipt-only.
struct PairedChannel<S> {
    stream: S,
    receipt: PairingReceipt,
    receive_key: Zeroizing<[u8; 32]>,
}

const RECEIVE_EXPORT_LABEL: &[u8] = b"EXPORTER-diskforge-sync-receive-v1";
mod receive;

/// Candidate initiator: caller supplies an already-established I/O object,
/// explicit trust roots/identity and an independently confirmed approval.
/// Only WebPKI verification, TLS 1.3 and exact leaf fingerprint accepted.
pub async fn pair_as_client<S: AsyncRead + AsyncWrite + Unpin>(
    io: S,
    approval: &mut PairingApproval,
    revision: &AtomicU64,
    trust: RootCertStore,
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    server_name: ServerName<'static>,
) -> Result<PairingReceipt, PairingError> {
    Ok(
        paired_client(io, approval, revision, trust, chain, key, server_name)
            .await?
            .receipt,
    )
}

async fn paired_client<S: AsyncRead + AsyncWrite + Unpin>(
    io: S,
    approval: &mut PairingApproval,
    revision: &AtomicU64,
    trust: RootCertStore,
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    server_name: ServerName<'static>,
) -> Result<PairedChannel<tokio_rustls::client::TlsStream<S>>, PairingError> {
    approval.begin(revision)?;
    approval.verify_local(&chain)?;
    let mut config =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| PairingError::Configuration)?
            .with_root_certificates(trust)
            .with_client_auth_cert(chain, key)
            .map_err(|_| PairingError::Configuration)?;
    config.alpn_protocols = vec![PROTOCOL.to_vec()];
    // Never use an existing client's trust override, cached session or 0-RTT.
    config.enable_early_data = false;
    config.resumption = rustls::client::Resumption::disabled();
    timeout_at(approval.deadline(), async {
        let mut stream = TlsConnector::from(Arc::new(config))
            .connect(server_name, io)
            .await
            .map_err(|_| PairingError::Handshake)?;
        let connection = stream.get_ref().1;
        approval.verify_peer(
            connection.peer_certificates(),
            connection.protocol_version(),
            connection.alpn_protocol(),
        )?;
        let exporter = connection
            .export_keying_material([0; 32], EXPORT_LABEL, Some(&approval.nonce))
            .map_err(|_| PairingError::Binding)?;
        let receive_key = Zeroizing::new(
            connection
                .export_keying_material([0; 32], RECEIVE_EXPORT_LABEL, Some(&approval.nonce))
                .map_err(|_| PairingError::Binding)?,
        );
        let receipt = exchange(
            &mut stream,
            approval,
            revision,
            Zeroizing::new(exporter),
            true,
        )
        .await?;
        Ok(PairedChannel {
            stream,
            receipt,
            receive_key,
        })
    })
    .await
    .map_err(|_| PairingError::Timeout)?
}

/// Candidate acceptor: client certificates are mandatory and checked using
/// WebPKI, followed by the independently confirmed client leaf fingerprint.
pub async fn pair_as_server<S: AsyncRead + AsyncWrite + Unpin>(
    io: S,
    approval: &mut PairingApproval,
    revision: &AtomicU64,
    trust: RootCertStore,
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<PairingReceipt, PairingError> {
    Ok(paired_server(io, approval, revision, trust, chain, key)
        .await?
        .receipt)
}

async fn paired_server<S: AsyncRead + AsyncWrite + Unpin>(
    io: S,
    approval: &mut PairingApproval,
    revision: &AtomicU64,
    trust: RootCertStore,
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<PairedChannel<tokio_rustls::server::TlsStream<S>>, PairingError> {
    approval.begin(revision)?;
    approval.verify_local(&chain)?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(trust), provider.clone())
        .build()
        .map_err(|_| PairingError::Configuration)?;
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| PairingError::Configuration)?
        .with_client_cert_verifier(verifier)
        .with_single_cert(chain, key)
        .map_err(|_| PairingError::Configuration)?;
    config.alpn_protocols = vec![PROTOCOL.to_vec()];
    config.max_early_data_size = 0;
    config.send_tls13_tickets = 0;
    timeout_at(approval.deadline(), async {
        let mut stream = TlsAcceptor::from(Arc::new(config))
            .accept(io)
            .await
            .map_err(|_| PairingError::Handshake)?;
        let connection = stream.get_ref().1;
        approval.verify_peer(
            connection.peer_certificates(),
            connection.protocol_version(),
            connection.alpn_protocol(),
        )?;
        let exporter = connection
            .export_keying_material([0; 32], EXPORT_LABEL, Some(&approval.nonce))
            .map_err(|_| PairingError::Binding)?;
        let receive_key = Zeroizing::new(
            connection
                .export_keying_material([0; 32], RECEIVE_EXPORT_LABEL, Some(&approval.nonce))
                .map_err(|_| PairingError::Binding)?,
        );
        let receipt = exchange(
            &mut stream,
            approval,
            revision,
            Zeroizing::new(exporter),
            false,
        )
        .await?;
        Ok(PairedChannel {
            stream,
            receipt,
            receive_key,
        })
    })
    .await
    .map_err(|_| PairingError::Timeout)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approval(local: u8, peer: u8) -> PairingApproval {
        PairingApproval::from_confirmed_fingerprints(
            [1; 32],
            [local; 32],
            [peer; 32],
            7,
            Duration::from_secs(10),
            true,
        )
        .unwrap()
    }

    #[test]
    fn unconfirmed_expired_stale_and_replayed_refused() {
        assert!(matches!(
            PairingApproval::from_confirmed_fingerprints(
                [1; 32],
                [2; 32],
                [3; 32],
                7,
                Duration::from_secs(10),
                false,
            ),
            Err(PairingError::NotConfirmed)
        ));
        let epoch = AtomicU64::new(7);
        let mut old = approval(2, 3);
        old.expires = Instant::now();
        assert_eq!(old.begin(&epoch), Err(PairingError::Expired));
        let mut stale = approval(2, 3);
        epoch.store(8, Ordering::Release);
        assert_eq!(stale.begin(&epoch), Err(PairingError::StaleRevision));
        let mut fresh = approval(2, 3);
        epoch.store(7, Ordering::Release);
        fresh.begin(&epoch).unwrap();
        assert_eq!(fresh.begin(&epoch), Err(PairingError::UsedOrRevoked));
        epoch.store(8, Ordering::Release);
        assert_eq!(fresh.live(&epoch), Err(PairingError::StaleRevision));
        let mut revoked = approval(2, 3);
        revoked.revoke();
        assert_eq!(revoked.begin(&epoch), Err(PairingError::UsedOrRevoked));
    }

    #[test]
    fn frame_wrong_session_revision_direction_and_mutation_refused() {
        let sender = approval(2, 3);
        let receiver = approval(3, 2);
        let a = hmac::Key::new(hmac::HMAC_SHA256, &[4; 32]);
        let b = hmac::Key::new(hmac::HMAC_SHA256, &[5; 32]);
        let frame = send_frame(&sender, &a);
        assert_eq!(verify_frame(&receiver, &a, &frame), Ok(()));
        assert_eq!(
            verify_frame(&receiver, &b, &frame),
            Err(PairingError::Binding)
        );
        assert_eq!(
            verify_frame(&sender, &a, &frame),
            Err(PairingError::Binding)
        );
        let mut stale = approval(3, 2);
        stale.revision = 8;
        assert_eq!(verify_frame(&stale, &a, &frame), Err(PairingError::Binding));
        let mut altered = frame;
        altered[10] ^= 1;
        assert_eq!(
            verify_frame(&receiver, &a, &altered),
            Err(PairingError::Binding)
        );
    }
}
