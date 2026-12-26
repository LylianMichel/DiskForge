//! Candidate proof only: fresh mTLS over duplex memory, no live transport.
//! Reuse native S17/S18 fixture geometry and ledger by source, not a second
//! mover or authority. Real payload bytes exist only in the synthetic stream.
#[path = "sync_resume_offset.rs"]
mod sync_resume_offset;

use super::{fresh_pair_nonce, grant_receipts, leaf_fingerprint, server_name, Fixture};
use diskforge_domain::syncforge::{fixture_scope, sync_contract};
use diskforge_homecloud::sync_device_grant::{
    DeviceBinding, DirectoryScope, Eligibility, GrantPolicy, Intent, OwnerApproval, Refusal,
    Request, Rights,
};
use ring::hmac;
use rustls::{server::WebPkiClientVerifier, ClientConfig, ProtocolVersion, ServerConfig};
use sha2::{Digest as _, Sha256};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{duplex, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::timeout,
};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use zeroize::Zeroizing;

#[path = "../../../diskforge-native/tests/support/syncforge_transport_mock/block_receipts_mock.rs"]
mod block_receipts_mock;
#[path = "../../../diskforge-native/tests/support/syncforge_transport_mock/grant_mock.rs"]
mod grant_mock;
#[path = "../../../diskforge-native/tests/support/syncforge_transport_mock/pairing_mock.rs"]
mod pairing_mock;

use block_receipts_mock::{
    BlockError, BlockEvidence, BlockPlan, MockReceipt, ReceiptDecision, ReceiptLedger,
    FIXTURE_MAX_BLOCK_BYTES,
};
use grant_mock::FixtureDecision;
use sync_contract::{Digest, Identifier};

// Test-only mirror; a static source guard checks the shared worker's exact
// buffer definition without introducing a HomeCloud -> native dependency.
const CHUNK: usize = 64 * 1024;
const ALPN: &[u8] = b"diskforge-sync-payload-fixture/1";
const EXPORTER: &[u8] = b"EXPORTER-diskforge-sync-payload-fixture-v1";
const EPOCH: u64 = 7;
// One grant observation for readiness, then one per block; a 256-entry
// request ledger admits at most 255 blocks for this candidate session.
const GRANT_REQUEST_LIMIT: usize = 256;
const PIPE_TAIL: &[u8] = b"fixed synthetic pipe fixture";
const PIPE_LENGTH: usize = FIXTURE_MAX_BLOCK_BYTES as usize + PIPE_TAIL.len();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Failure {
    Plan(BlockError),
    Grant(Refusal),
    Tls,
    Binding,
    Header,
    Replay,
    Interrupted,
    Truncated,
    Suffix,
    BlockHash,
    FinalHash,
    Cancelled,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Fault {
    None,
    BadChallenge,
    WrongScope,
    WrongPeer,
    NoOwner,
    RevokeBeforeBlock,
    Truncated,
    Corrupt,
    Suffix,
    WrongFinal,
    Replay,
    Interrupted,
    InterruptedAfterVerifiedBlock,
    Cancel,
}

fn digest(bytes: &[u8]) -> Digest {
    digest_hasher({
        let mut h = Sha256::new();
        h.update(bytes);
        h
    })
}

fn digest_hasher(h: Sha256) -> Digest {
    Digest::new(
        &h.finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    )
    .unwrap()
}

fn plan_id() -> Identifier {
    Identifier::new("fixture-mtls-payload").unwrap()
}

struct Plan {
    total: u64,
    quota: u64,
    blocks: Vec<BlockEvidence>,
    independently_expected: Digest,
}

impl Plan {
    fn from_source(source: &[u8], block_size: usize, quota: u64) -> Self {
        let blocks = source
            .chunks(block_size)
            .enumerate()
            .map(|(index, block)| BlockEvidence {
                offset: (index * block_size) as u64,
                size_bytes: block.len() as u64,
                digest_label: digest(block),
            })
            .collect();
        Self {
            total: source.len() as u64,
            quota,
            blocks,
            independently_expected: digest(source),
        }
    }

    fn validate(&self) -> Result<BlockPlan, Failure> {
        BlockPlan::new(
            plan_id(),
            EPOCH,
            self.total,
            self.quota,
            self.blocks.clone(),
        )
        .map_err(Failure::Plan)
    }

    fn hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"fixture-plan-v1");
        h.update(EPOCH.to_be_bytes());
        h.update(self.total.to_be_bytes());
        h.update(self.quota.to_be_bytes());
        h.update((self.blocks.len() as u64).to_be_bytes());
        for block in &self.blocks {
            h.update(block.offset.to_be_bytes());
            h.update(block.size_bytes.to_be_bytes());
            h.update(block.digest_label.as_str().as_bytes());
        }
        h.update(self.independently_expected.as_str().as_bytes());
        h.finalize().into()
    }
}

fn scope() -> DirectoryScope {
    DirectoryScope {
        share: [41; 32],
        share_generation: 1,
        directory: [42; 32],
        directory_generation: 1,
        maximum: Rights {
            metadata: false,
            send: false,
            receive: true,
        },
    }
}

fn context(
    binding: DeviceBinding,
    scope: DirectoryScope,
    session_nonce: [u8; 32],
    plan: &Plan,
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"fixture-session-v1");
    body.extend_from_slice(&binding.pairing_nonce);
    body.extend_from_slice(&session_nonce);
    body.extend_from_slice(&binding.local_pin);
    body.extend_from_slice(&binding.peer_pin);
    body.extend_from_slice(&EPOCH.to_be_bytes());
    body.extend_from_slice(&scope.share);
    body.extend_from_slice(&scope.share_generation.to_be_bytes());
    body.extend_from_slice(&scope.directory);
    body.extend_from_slice(&scope.directory_generation.to_be_bytes());
    body.extend_from_slice(&[
        u8::from(scope.maximum.metadata),
        u8::from(scope.maximum.send),
        u8::from(scope.maximum.receive),
        1, // ReceiveIntoDirectory, fixed candidate direction.
    ]);
    body.extend_from_slice(&plan.hash());
    body
}

fn tag(key: &hmac::Key, role: &[u8], context: &[u8], extra: &[u8]) -> [u8; 32] {
    let mut mac = hmac::Context::with_key(key);
    mac.update(role);
    mac.update(context);
    mac.update(extra);
    mac.sign().as_ref().try_into().unwrap()
}

fn verify_tag(
    key: &hmac::Key,
    role: &[u8],
    context: &[u8],
    extra: &[u8],
    observed: &[u8; 32],
) -> Result<(), Failure> {
    let mut message = Vec::new();
    message.extend_from_slice(role);
    message.extend_from_slice(context);
    message.extend_from_slice(extra);
    hmac::verify(key, &message, observed).map_err(|_| Failure::Binding)
}

fn header(key: &hmac::Key, context: &[u8], block: &BlockEvidence) -> [u8; 48] {
    let mut header = [0; 48];
    header[..8].copy_from_slice(&block.offset.to_be_bytes());
    header[8..16].copy_from_slice(&block.size_bytes.to_be_bytes());
    let nonce = tag(key, b"block-request", context, &header[..16]);
    header[16..].copy_from_slice(&nonce);
    header
}

fn check_grant(
    policy: &mut GrantPolicy,
    binding: DeviceBinding,
    requested_scope: DirectoryScope,
    owner_scope: DirectoryScope,
    nonce: [u8; 32],
) -> Result<FixtureDecision, Failure> {
    match policy
        .observe(
            Request {
                binding,
                scope: requested_scope,
                epoch: EPOCH,
                request_nonce: nonce,
                intent: Intent::ReceiveIntoDirectory,
            },
            owner_scope,
        )
        .map_err(Failure::Grant)?
    {
        Eligibility::EligibleCandidateOnly => Ok(FixtureDecision::EligibleFixtureOnly),
    }
}

async fn read_fixed<R: AsyncRead + Unpin>(reader: &mut R, bytes: &mut [u8]) -> Result<(), Failure> {
    reader.read_exact(bytes).await.map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            Failure::Truncated
        } else {
            Failure::Interrupted
        }
    })?;
    Ok(())
}

async fn write_fixed<W: AsyncWrite + Unpin>(writer: &mut W, bytes: &[u8]) -> Result<(), Failure> {
    writer
        .write_all(bytes)
        .await
        .map_err(|_| Failure::Interrupted)?;
    writer.flush().await.map_err(|_| Failure::Interrupted)
}

struct Proof {
    bytes: u64,
    reads: usize,
    verified_capture: Option<Zeroizing<Vec<u8>>>,
}

#[derive(Default)]
struct Audit {
    payload_reads: usize,
    accepted_bytes: u64,
}

async fn receive<S: AsyncRead + AsyncWrite + Unpin>(
    mut tls: S,
    key: hmac::Key,
    context: &[u8],
    binding: DeviceBinding,
    request_scope: DirectoryScope,
    owner_scope: DirectoryScope,
    policy: &mut GrantPolicy,
    plan: &Plan,
    mut ledger: ReceiptLedger,
    fault: Fault,
    audit: &mut Audit,
    capture: bool,
) -> Result<Proof, Failure> {
    let mut mac = [0; 32];
    write_fixed(&mut tls, &tag(&key, b"receiver", context, b"")).await?;
    read_fixed(&mut tls, &mut mac).await?;
    verify_tag(&key, b"sender", context, b"", &mac)?;

    // No payload header or data read before owner grant eligibility and
    // fresh, same-session TLS exporter challenge proof.
    let ready = tag(&key, b"ready-request", context, b"");
    check_grant(policy, binding, request_scope, owner_scope, ready)?;
    write_fixed(&mut tls, &tag(&key, b"ready-ack", context, b"")).await?;

    let mut whole = Sha256::new();
    let mut verified_capture = capture.then(|| Zeroizing::new(Vec::with_capacity(PIPE_LENGTH)));
    let mut buffer = vec![0u8; CHUNK];
    let mut reads = 0usize;
    let cancelled = AtomicBool::new(false);
    for expected in &plan.blocks {
        let mut actual_header = [0; 48];
        read_fixed(&mut tls, &mut actual_header).await?;
        let expected_header = header(&key, context, expected);
        if actual_header[..16] != expected_header[..16] {
            return Err(Failure::Header);
        }
        let nonce: [u8; 32] = actual_header[16..].try_into().unwrap();
        verify_tag(
            &key,
            b"block-request",
            context,
            &actual_header[..16],
            &nonce,
        )
        .map_err(|_| Failure::Replay)?;
        if fault == Fault::RevokeBeforeBlock {
            policy
                .revoke(binding.pairing_nonce)
                .map_err(Failure::Grant)?;
        }
        let decision = check_grant(policy, binding, request_scope, owner_scope, nonce)?;
        // The sender withholds every payload block until this authenticated
        // acknowledgement follows the current grant decision.
        write_fixed(&mut tls, &tag(&key, b"block-ack", context, &actual_header)).await?;
        let mut remaining = expected.size_bytes;
        let mut block_hash = Sha256::new();
        let mut candidate = whole.clone();
        while remaining != 0 {
            if cancelled.load(Ordering::Acquire) {
                return Err(Failure::Cancelled);
            }
            let bound = remaining.min(CHUNK as u64) as usize;
            audit.payload_reads += 1;
            let count = tls
                .read(&mut buffer[..bound])
                .await
                .map_err(|_| Failure::Interrupted)?;
            reads += 1;
            if fault == Fault::Cancel {
                cancelled.store(true, Ordering::Release);
            }
            if cancelled.load(Ordering::Acquire) {
                return Err(Failure::Cancelled);
            }
            if count == 0 {
                return Err(Failure::Truncated);
            }
            if count > bound {
                return Err(Failure::Interrupted);
            }
            block_hash.update(&buffer[..count]);
            candidate.update(&buffer[..count]);
            if let Some(bytes) = verified_capture.as_mut() {
                if bytes
                    .len()
                    .checked_add(count)
                    .is_none_or(|len| len > PIPE_LENGTH)
                {
                    return Err(Failure::Binding);
                }
                bytes.extend_from_slice(&buffer[..count]);
            }
            remaining -= count as u64;
        }
        let actual_digest = digest_hasher(block_hash);
        if actual_digest != expected.digest_label {
            return Err(Failure::BlockHash);
        }
        let receipt = MockReceipt {
            plan_id: plan_id(),
            generation: EPOCH,
            block: BlockEvidence {
                offset: expected.offset,
                size_bytes: expected.size_bytes,
                digest_label: actual_digest,
            },
        };
        if ledger.record(&receipt, decision).map_err(Failure::Plan)?
            != ReceiptDecision::RecordedFixture
        {
            return Err(Failure::Replay);
        }
        whole = candidate;
        audit.accepted_bytes = ledger.accepted_bytes();
    }
    if !ledger.complete() {
        return Err(Failure::Truncated);
    }
    let mut extra = [0u8; 1];
    if tls
        .read(&mut extra)
        .await
        .map_err(|_| Failure::Interrupted)?
        != 0
    {
        return Err(Failure::Suffix);
    }
    if digest_hasher(whole) != plan.independently_expected {
        return Err(Failure::FinalHash);
    }
    Ok(Proof {
        bytes: ledger.accepted_bytes(),
        reads,
        verified_capture,
    })
}

async fn send<S: AsyncRead + AsyncWrite + Unpin>(
    mut tls: S,
    key: hmac::Key,
    context: &[u8],
    plan: &Plan,
    source: &[u8],
    fault: Fault,
) -> Result<(), Failure> {
    let mut receiver_mac = [0; 32];
    read_fixed(&mut tls, &mut receiver_mac).await?;
    verify_tag(&key, b"receiver", context, b"", &receiver_mac)?;
    let mut sender_mac = tag(&key, b"sender", context, b"");
    if fault == Fault::BadChallenge {
        sender_mac[0] ^= 1;
    }
    write_fixed(&mut tls, &sender_mac).await?;
    let mut ready = [0; 32];
    read_fixed(&mut tls, &mut ready).await?;
    verify_tag(&key, b"ready-ack", context, b"", &ready)?;
    let mut previous: Option<[u8; 32]> = None;
    for block in &plan.blocks {
        let mut frame = header(&key, context, block);
        if fault == Fault::Replay {
            if let Some(prior) = previous {
                frame[16..].copy_from_slice(&prior);
            }
        }
        previous = Some(frame[16..].try_into().unwrap());
        write_fixed(&mut tls, &frame).await?;
        let mut ack = [0; 32];
        read_fixed(&mut tls, &mut ack).await?;
        verify_tag(&key, b"block-ack", context, &frame, &ack)?;
        let start = block.offset as usize;
        let end = start + block.size_bytes as usize;
        let mut bytes = source[start..end].to_vec();
        if fault == Fault::Truncated {
            bytes.pop();
            write_fixed(&mut tls, &bytes).await?;
            tls.shutdown().await.map_err(|_| Failure::Interrupted)?;
            return Ok(());
        }
        if fault == Fault::Interrupted
            || (fault == Fault::InterruptedAfterVerifiedBlock && block.offset != 0)
        {
            // Drop this synthetic TLS duplex without close_notify.
            return Ok(());
        }
        if fault == Fault::Corrupt {
            bytes[0] ^= 1;
        }
        write_fixed(&mut tls, &bytes).await?;
    }
    if fault == Fault::Suffix {
        write_fixed(&mut tls, b"x").await?;
    }
    tls.shutdown().await.map_err(|_| Failure::Interrupted)
}

async fn run(
    fixture: &Fixture,
    plan: &Plan,
    payload: &[u8],
    fault: Fault,
    audit: &mut Audit,
) -> Result<Proof, Failure> {
    run_inner(fixture, plan, payload, fault, audit, false).await
}

async fn run_inner(
    fixture: &Fixture,
    plan: &Plan,
    payload: &[u8],
    fault: Fault,
    audit: &mut Audit,
    capture: bool,
) -> Result<Proof, Failure> {
    if capture && plan.total != PIPE_LENGTH as u64 {
        return Err(Failure::Binding);
    }
    // Quota/geometry and grant ledger capacity before any payload handshake or I/O.
    let ledger = ReceiptLedger::new(plan.validate()?);
    if plan.blocks.len() >= GRANT_REQUEST_LIMIT {
        return Err(Failure::Grant(Refusal::LimitReached));
    }
    let nonce = fresh_pair_nonce().map_err(|_| Failure::Binding)?;
    let (binding, receipt, _) = grant_receipts(fixture, nonce, "server").await;
    let owner_scope = scope();
    let request_scope = if fault == Fault::WrongScope {
        DirectoryScope {
            directory_generation: 2,
            ..owner_scope
        }
    } else {
        owner_scope
    };
    let mut policy = GrantPolicy::new(EPOCH).map_err(Failure::Grant)?;
    if fault != Fault::NoOwner {
        let owner = OwnerApproval::from_owner_confirmation(
            binding,
            owner_scope,
            EPOCH,
            owner_scope.maximum,
            Duration::from_secs(30),
            true,
        )
        .map_err(Failure::Grant)?;
        policy
            .register(receipt, owner, owner_scope)
            .map_err(Failure::Grant)?;
    }
    // A new pairing nonce identifies the owner grant. A distinct fresh
    // session nonce and TLS exporter bind this newly authenticated stream;
    // no old receipt is reused as authority for the stream.
    let session_nonce = fresh_pair_nonce().map_err(|_| Failure::Binding)?;
    if session_nonce == nonce {
        return Err(Failure::Binding);
    }
    let context = context(binding, request_scope, session_nonce, plan);

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut client = ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| Failure::Tls)?
        .with_root_certificates(fixture.trust("root"))
        .with_client_auth_cert(vec![fixture.certificate("client")], fixture.key("client"))
        .map_err(|_| Failure::Tls)?;
    client.alpn_protocols = vec![ALPN.to_vec()];
    client.enable_early_data = false;
    client.resumption = rustls::client::Resumption::disabled();
    let verifier = WebPkiClientVerifier::builder_with_provider(
        Arc::new(fixture.trust("root")),
        provider.clone(),
    )
    .build()
    .map_err(|_| Failure::Tls)?;
    let server_identity = if fault == Fault::WrongPeer {
        "server-alt"
    } else {
        "server"
    };
    let mut server = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| Failure::Tls)?
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![fixture.certificate(server_identity)],
            fixture.key(server_identity),
        )
        .map_err(|_| Failure::Tls)?;
    server.alpn_protocols = vec![ALPN.to_vec()];
    server.max_early_data_size = 0;
    server.send_tls13_tickets = 0;

    // Exact fixture identities, in-memory only, actual encrypted byte stream.
    let (a, b) = duplex(8192);
    let (client, server) = timeout(Duration::from_secs(8), async {
        tokio::join!(
            TlsConnector::from(Arc::new(client)).connect(server_name(), a),
            TlsAcceptor::from(Arc::new(server)).accept(b)
        )
    })
    .await
    .map_err(|_| Failure::Tls)?;
    let client = client.map_err(|_| Failure::Tls)?;
    let server = server.map_err(|_| Failure::Tls)?;
    let cc = client.get_ref().1;
    let sc = server.get_ref().1;
    let client_pin = cc
        .peer_certificates()
        .and_then(|certs| certs.first())
        .map(leaf_fingerprint);
    let server_pin = sc
        .peer_certificates()
        .and_then(|certs| certs.first())
        .map(leaf_fingerprint);
    if client_pin != Some(binding.peer_pin)
        || server_pin != Some(binding.local_pin)
        || cc.protocol_version() != Some(ProtocolVersion::TLSv1_3)
        || sc.protocol_version() != Some(ProtocolVersion::TLSv1_3)
        || cc.alpn_protocol() != Some(ALPN)
        || sc.alpn_protocol() != Some(ALPN)
    {
        return Err(Failure::Binding);
    }
    let client_exporter = Zeroizing::new(
        cc.export_keying_material([0; 32], EXPORTER, Some(&context))
            .map_err(|_| Failure::Binding)?,
    );
    let server_exporter = Zeroizing::new(
        sc.export_keying_material([0; 32], EXPORTER, Some(&context))
            .map_err(|_| Failure::Binding)?,
    );
    let (received, sent) = timeout(Duration::from_secs(8), async {
        tokio::join!(
            receive(
                client,
                hmac::Key::new(hmac::HMAC_SHA256, &client_exporter[..]),
                &context,
                binding,
                request_scope,
                owner_scope,
                &mut policy,
                plan,
                ledger,
                fault,
                audit,
                capture
            ),
            send(
                server,
                hmac::Key::new(hmac::HMAC_SHA256, &server_exporter[..]),
                &context,
                plan,
                payload,
                fault
            )
        )
    })
    .await
    .map_err(|_| Failure::Interrupted)?;
    // A receiver refusal is authoritative for the fixture; sender failure
    // cannot convert it to success. Positive proof requires both endpoints.
    let proof = received?;
    sent?;
    Ok(proof)
}

#[tokio::test]
async fn p14_022_actual_mtls_bounded_payload_and_independent_digest() {
    // The test mirror must remain identical to the native worker constant.
    assert!(include_str!("../../../diskforge-native/src/transfer.rs")
        .contains("pub const BLOCK_BYTES: usize = 64 * 1024;"));
    assert!(
        include_str!("../../src/sync_device_grant.rs").contains("const MAX_REQUESTS: usize = 256;")
    );
    let fixture = Fixture::new();
    let mut source = vec![b'a'; FIXTURE_MAX_BLOCK_BYTES as usize];
    source.extend_from_slice(b"trusted synthetic tail");
    let plan = Plan::from_source(
        &source,
        FIXTURE_MAX_BLOCK_BYTES as usize,
        source.len() as u64,
    );
    let transmitted = source.clone();
    let mut audit = Audit::default();
    let proof = run(&fixture, &plan, &transmitted, Fault::None, &mut audit)
        .await
        .unwrap();
    assert_eq!(proof.bytes, source.len() as u64);
    assert!(proof.reads > source.len() / CHUNK);
    assert_eq!(audit.accepted_bytes, proof.bytes);
    assert_eq!(audit.payload_reads, proof.reads);
}

#[tokio::test]
async fn p14_022_actual_mtls_refuses_quota_scope_replay_digest_and_interruption() {
    let fixture = Fixture::new();
    let source = b"abcdefg";
    let quota = Plan::from_source(source, 4, 6);
    let mut audit = Audit::default();
    assert!(matches!(
        run(&fixture, &quota, source, Fault::None, &mut audit).await,
        Err(Failure::Plan(BlockError::Quota))
    ));
    assert_eq!(audit.payload_reads, 0);
    let excessive = vec![b'a'; FIXTURE_MAX_BLOCK_BYTES as usize + 1];
    let oversized = Plan::from_source(&excessive, excessive.len(), excessive.len() as u64);
    assert!(matches!(
        run(&fixture, &oversized, &excessive, Fault::None, &mut audit).await,
        Err(Failure::Plan(BlockError::Geometry))
    ));
    assert_eq!(audit.payload_reads, 0);
    let many = vec![b'a'; GRANT_REQUEST_LIMIT];
    let ledger_overflow = Plan::from_source(&many, 1, many.len() as u64);
    assert!(matches!(
        run(&fixture, &ledger_overflow, &many, Fault::None, &mut audit).await,
        Err(Failure::Grant(Refusal::LimitReached))
    ));
    assert_eq!(audit.payload_reads, 0);
    for (fault, expected) in [
        (Fault::NoOwner, Failure::Grant(Refusal::RevokedOrUnknown)),
        (Fault::WrongScope, Failure::Grant(Refusal::WrongDirectory)),
        (Fault::WrongPeer, Failure::Binding),
        (Fault::BadChallenge, Failure::Binding),
        (
            Fault::RevokeBeforeBlock,
            Failure::Grant(Refusal::RevokedOrUnknown),
        ),
        (Fault::Replay, Failure::Replay),
        (Fault::Truncated, Failure::Truncated),
        (Fault::Corrupt, Failure::BlockHash),
        (Fault::Suffix, Failure::Suffix),
        (Fault::WrongFinal, Failure::FinalHash),
        (Fault::Interrupted, Failure::Interrupted),
        (Fault::Cancel, Failure::Cancelled),
    ] {
        let mut plan = Plan::from_source(source, 4, source.len() as u64);
        if fault == Fault::WrongFinal {
            plan.independently_expected = digest(b"independent different source");
        }
        let mut audit = Audit::default();
        match run(&fixture, &plan, source, fault, &mut audit).await {
            Err(actual) => assert_eq!(actual, expected),
            Ok(_) => panic!("a negative fixture unexpectedly succeeded"),
        }
        if matches!(
            fault,
            Fault::NoOwner
                | Fault::WrongScope
                | Fault::WrongPeer
                | Fault::BadChallenge
                | Fault::RevokeBeforeBlock
        ) {
            assert_eq!(audit.payload_reads, 0);
        }
        if !matches!(fault, Fault::Suffix | Fault::WrongFinal | Fault::Replay) {
            assert_eq!(audit.accepted_bytes, 0);
        }
    }
}

fn fixture_pipe_writer() -> std::fs::File {
    use std::os::{fd::FromRawFd, unix::fs::FileTypeExt};
    assert_eq!(
        std::env::var("DF_SYNC_PIPE_FIXTURE").as_deref(),
        Ok("hosted-v1")
    );
    let fd: u32 = std::env::var("DF_SYNC_DATA_FD").unwrap().parse().unwrap();
    assert!((3..=1024).contains(&fd));
    let descriptor = format!("/proc/self/fd/{fd}");
    assert!(std::fs::read_link(&descriptor)
        .unwrap()
        .to_string_lossy()
        .starts_with("pipe:["));
    assert!(std::fs::metadata(&descriptor)
        .unwrap()
        .file_type()
        .is_fifo());
    // SAFETY: the isolated supervisor passes this dedicated anonymous pipe
    // descriptor, owned exclusively by this child, exactly once. FIFO and
    // descriptor range are checked above. No second File owns this handle.
    let file = unsafe { std::fs::File::from_raw_fd(fd as i32) };
    assert!(file.metadata().unwrap().file_type().is_fifo());
    file
}

async fn emit_pipe_fixture(fault: Fault, truncate: bool) {
    use std::io::Write;
    let fixture = Fixture::new();
    let mut source = Zeroizing::new(vec![b'd'; FIXTURE_MAX_BLOCK_BYTES as usize]);
    source.extend_from_slice(PIPE_TAIL);
    let plan = Plan::from_source(
        &source,
        FIXTURE_MAX_BLOCK_BYTES as usize,
        PIPE_LENGTH as u64,
    );
    let mut audit = Audit::default();
    let result = run_inner(&fixture, &plan, &source, fault, &mut audit, true).await;
    if fault == Fault::NoOwner {
        assert!(matches!(
            result,
            Err(Failure::Grant(Refusal::RevokedOrUnknown))
        ));
        assert_eq!(audit.payload_reads, 0);
        assert_eq!(audit.accepted_bytes, 0);
        return;
    }
    let proof = result.unwrap();
    let received = proof.verified_capture.unwrap();
    assert_eq!(proof.bytes, PIPE_LENGTH as u64);
    assert_eq!(received.as_slice(), source.as_slice());
    let end = if truncate {
        received.len() - 1
    } else {
        received.len()
    };
    // Emit only actual successfully authenticated, SHA-verified receiver
    // bytes, never the trusted source, certificate or exporter material.
    fixture_pipe_writer().write_all(&received[..end]).unwrap();
}

#[tokio::test]
#[ignore = "isolated hosted pipe supervisor only"]
async fn dfu_020_emit_authenticated_fixture() {
    emit_pipe_fixture(Fault::None, false).await;
}

#[tokio::test]
#[ignore = "isolated hosted pipe supervisor only"]
async fn dfu_020_emit_truncated_fixture() {
    emit_pipe_fixture(Fault::None, true).await;
}

#[tokio::test]
#[ignore = "isolated hosted pipe supervisor only"]
async fn dfu_020_refused_fixture_emits_nothing() {
    emit_pipe_fixture(Fault::NoOwner, false).await;
}

#[tokio::test]
async fn p14_024_actual_mtls_fresh_retry_after_first_verified_block() {
    let fixture = Fixture::new();
    let mut source = vec![b'a'; FIXTURE_MAX_BLOCK_BYTES as usize];
    source.extend_from_slice(b"fresh retry tail");
    let plan = Plan::from_source(
        &source,
        FIXTURE_MAX_BLOCK_BYTES as usize,
        source.len() as u64,
    );

    let mut denied = Audit::default();
    assert!(matches!(
        run(&fixture, &plan, &source, Fault::NoOwner, &mut denied).await,
        Err(Failure::Grant(Refusal::RevokedOrUnknown))
    ));
    assert_eq!(denied.payload_reads, 0);
    assert_eq!(denied.accepted_bytes, 0);

    let mut interrupted = Audit::default();
    assert!(matches!(
        run(
            &fixture,
            &plan,
            &source,
            Fault::InterruptedAfterVerifiedBlock,
            &mut interrupted,
        )
        .await,
        Err(Failure::Interrupted)
    ));
    assert_eq!(interrupted.accepted_bytes, FIXTURE_MAX_BLOCK_BYTES);
    assert!(interrupted.payload_reads > 0);

    // Independent pairing receipt, approval, exporter nonce and ledger.
    // Retry from byte zero, not persisted continuation or offset resume.
    let mut retry = Audit::default();
    let proof = run(&fixture, &plan, &source, Fault::None, &mut retry)
        .await
        .unwrap();
    // run validates each block and the independent final SHA-256,
    // with an exact EOF and successful sender before returning proof.
    assert_eq!(proof.bytes, source.len() as u64);
    assert_eq!(retry.accepted_bytes, source.len() as u64);
    assert!(retry.payload_reads >= 2);
}
