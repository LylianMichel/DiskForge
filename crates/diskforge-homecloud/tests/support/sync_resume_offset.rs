//! Session-scoped synthetic resume proof over duplex memory or ephemeral
//! IPv4 localhost sockets. No persisted checkpoint, native path, runtime,
//! IPC or remote authority. Reuse the exact S18 geometry, grant observation,
//! TLS-bound header/challenge and independent SHA helpers.
use super::*;

const RESUME_ALPN: &[u8] = b"diskforge-sync-resume-fixture/1";
const RESUME_EXPORTER: &[u8] = b"EXPORTER-diskforge-sync-resume-fixture-v1";
const WIRE_BLOCK: usize = 2 * CHUNK;
const MAX_CAPTURE: usize = 3 * WIRE_BLOCK;

#[derive(Clone, Copy, Eq, PartialEq)]
struct SourceIdentity {
    object: [u8; 32],
    version: u64,
}

const IDENTITY: SourceIdentity = SourceIdentity {
    object: [71; 32],
    version: 1,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Status {
    Planned,
    Interrupted,
    Sealed,
    Complete,
}

struct Checkpoint {
    binding: DeviceBinding,
    scope: DirectoryScope,
    source: SourceIdentity,
    plan_hash: [u8; 32],
    nonce: [u8; 32],
    last_session: Option<[u8; 32]>,
    // Only the fresh-authorization fixture can establish this from its
    // independent owner observation; never read it as an authority.
    owner_anchor_context: Option<([u8; 32], u64)>,
    prefix: Zeroizing<Vec<u8>>,
    status: Status,
}

impl Checkpoint {
    fn new(binding: DeviceBinding, scope: DirectoryScope, plan: &Plan) -> Self {
        Self {
            binding,
            scope,
            source: IDENTITY,
            plan_hash: plan.hash(),
            nonce: fresh_pair_nonce().unwrap(),
            last_session: None,
            owner_anchor_context: None,
            prefix: Zeroizing::new(Vec::new()),
            status: Status::Planned,
        }
    }

    /// Native identity is not represented by this fixture. The caller
    /// provides an independently observed fixed source version and bytes.
    /// No claimed offset, stored receipt or hash state is trusted.
    fn rehash(
        &self,
        plan: &Plan,
        observed_source: &[u8],
        identity: SourceIdentity,
        current_scope: DirectoryScope,
    ) -> Result<(usize, Sha256, ReceiptLedger), Failure> {
        let ledger = ReceiptLedger::new(plan.validate()?);
        if plan.total > MAX_CAPTURE as u64
            || plan.blocks.len() > 3
            || self.prefix.len() as u64 >= plan.total
            || self.scope != current_scope
            || self.source != identity
            || self.plan_hash != plan.hash()
            || observed_source.len() as u64 != plan.total
            || digest(observed_source) != plan.independently_expected
        {
            return Err(Failure::Binding);
        }
        let mut whole = Sha256::new();
        let mut end = 0usize;
        let mut count = 0usize;
        for block in &plan.blocks {
            if end == self.prefix.len() {
                break;
            }
            let end_next = end
                .checked_add(block.size_bytes as usize)
                .ok_or(Failure::Binding)?;
            if block.offset != end as u64 || end_next > self.prefix.len() {
                return Err(Failure::Binding);
            }
            let retained = &self.prefix[end..end_next];
            if digest(retained) != block.digest_label || retained != &observed_source[end..end_next]
            {
                return Err(Failure::BlockHash);
            }
            whole.update(retained);
            end = end_next;
            count += 1;
        }
        if end != self.prefix.len()
            || self
                .owner_anchor_context
                .is_some_and(|(_, generation)| generation != count as u64)
        {
            return Err(Failure::Binding);
        }
        Ok((count, whole, ledger))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum SegmentFault {
    None,
    CutMidSecond,
    CutMidThird,
    WrongPin,
    Corrupt,
    ReplayChallenge([u8; 32]),
}

#[derive(Default)]
struct SegmentAudit {
    received: u64,
    sent: u64,
    first_offset: Option<u64>,
    sender_challenge: Option<[u8; 32]>,
    // Observed only after a successful mutual TLS handshake, before the
    // exact retained-pin/ALPN/protocol guard. Evidence, not authorization.
    observed_peer_pin: Option<[u8; 32]>,
    // Independently observed by the sender *after* verifying each
    // block-ack MAC. An ACK for offset N follows receiver acceptance of
    // every preceding complete block in this fixture.
    authenticated_ack_offset: Option<u64>,
    authenticated_ack_context: Option<[u8; 32]>,
}

fn segment_context(checkpoint: &Checkpoint, plan: &Plan, session_nonce: [u8; 32]) -> Vec<u8> {
    let mut body = context(checkpoint.binding, checkpoint.scope, session_nonce, plan);
    body.extend_from_slice(b"verified-prefix-resume-fixture/1");
    body.extend_from_slice(&checkpoint.nonce);
    body.extend_from_slice(&checkpoint.source.object);
    body.extend_from_slice(&checkpoint.source.version.to_be_bytes());
    body.extend_from_slice(&(checkpoint.prefix.len() as u64).to_be_bytes());
    body.extend_from_slice(digest(&checkpoint.prefix).as_str().as_bytes());
    if let Some((old_context, generation)) = checkpoint.owner_anchor_context {
        body.extend_from_slice(b"fresh-owner-anchor-fixture-v1");
        body.extend_from_slice(&old_context);
        body.extend_from_slice(&generation.to_be_bytes());
    }
    body
}

async fn segment_receive<S: AsyncRead + AsyncWrite + Unpin>(
    mut tls: S,
    key: hmac::Key,
    transcript: &[u8],
    current_scope: DirectoryScope,
    policy: &mut GrantPolicy,
    plan: &Plan,
    checkpoint: &mut Checkpoint,
    start: usize,
    mut whole: Sha256,
    mut ledger: ReceiptLedger,
    audit: &mut SegmentAudit,
) -> Result<(), Failure> {
    let mut mac = [0; 32];
    write_fixed(&mut tls, &tag(&key, b"receiver", transcript, b"")).await?;
    read_fixed(&mut tls, &mut mac).await?;
    verify_tag(&key, b"sender", transcript, b"", &mac)?;
    let ready = tag(&key, b"ready-request", transcript, b"");
    let decision = check_grant(
        policy,
        checkpoint.binding,
        checkpoint.scope,
        current_scope,
        ready,
    )?;
    // Reconstruct bookkeeping from independently rehashed contiguous prefix
    // only after the current grant. The prior ledger gives no authority.
    for block in &plan.blocks[..start] {
        let receipt = MockReceipt {
            plan_id: plan_id(),
            generation: EPOCH,
            block: block.clone(),
        };
        if ledger.record(&receipt, decision).map_err(Failure::Plan)?
            != ReceiptDecision::RecordedFixture
        {
            return Err(Failure::Replay);
        }
    }
    write_fixed(&mut tls, &tag(&key, b"ready-ack", transcript, b"")).await?;

    let mut buffer = Zeroizing::new(vec![0u8; CHUNK]);
    for block in &plan.blocks[start..] {
        let mut frame = [0; 48];
        read_fixed(&mut tls, &mut frame).await?;
        if frame[..16] != header(&key, transcript, block)[..16] {
            return Err(Failure::Header);
        }
        let nonce: [u8; 32] = frame[16..].try_into().unwrap();
        verify_tag(&key, b"block-request", transcript, &frame[..16], &nonce)
            .map_err(|_| Failure::Replay)?;
        let decision = check_grant(
            policy,
            checkpoint.binding,
            checkpoint.scope,
            current_scope,
            nonce,
        )?;
        write_fixed(&mut tls, &tag(&key, b"block-ack", transcript, &frame)).await?;

        audit.first_offset.get_or_insert(block.offset);
        let mut candidate = Zeroizing::new(Vec::with_capacity(block.size_bytes as usize));
        let mut remaining = block.size_bytes;
        while remaining != 0 {
            let bound = remaining.min(CHUNK as u64) as usize;
            let count = tls
                .read(&mut buffer[..bound])
                .await
                .map_err(|_| Failure::Interrupted)?;
            if count == 0 {
                return Err(Failure::Truncated);
            }
            audit.received += count as u64;
            candidate.extend_from_slice(&buffer[..count]);
            remaining -= count as u64;
        }
        if digest(&candidate) != block.digest_label {
            return Err(Failure::BlockHash);
        }
        if checkpoint.prefix.len() as u64 != block.offset
            || checkpoint.prefix.len() + candidate.len() > MAX_CAPTURE
        {
            return Err(Failure::Binding);
        }
        let receipt = MockReceipt {
            plan_id: plan_id(),
            generation: EPOCH,
            block: block.clone(),
        };
        if ledger.record(&receipt, decision).map_err(Failure::Plan)?
            != ReceiptDecision::RecordedFixture
        {
            return Err(Failure::Replay);
        }
        // Only complete authenticated blocks are retained. Any mid-block
        // read error drops candidate without appending it to the prefix.
        checkpoint.prefix.extend_from_slice(&candidate);
        whole.update(candidate.as_slice());
    }
    let mut extra = [0; 1];
    if tls
        .read(&mut extra)
        .await
        .map_err(|_| Failure::Interrupted)?
        != 0
    {
        return Err(Failure::Suffix);
    }
    if !ledger.complete()
        || checkpoint.prefix.len() as u64 != plan.total
        || digest_hasher(whole) != plan.independently_expected
        || digest(&checkpoint.prefix) != plan.independently_expected
    {
        return Err(Failure::FinalHash);
    }
    Ok(())
}

async fn segment_send<S: AsyncRead + AsyncWrite + Unpin>(
    mut tls: S,
    key: hmac::Key,
    transcript: &[u8],
    plan: &Plan,
    source: &[u8],
    start: usize,
    fault: SegmentFault,
    audit: &mut SegmentAudit,
) -> Result<(), Failure> {
    let mut mac = [0; 32];
    read_fixed(&mut tls, &mut mac).await?;
    verify_tag(&key, b"receiver", transcript, b"", &mac)?;
    let fresh = tag(&key, b"sender", transcript, b"");
    audit.sender_challenge = Some(fresh);
    let response = match fault {
        SegmentFault::ReplayChallenge(old) => old,
        _ => fresh,
    };
    write_fixed(&mut tls, &response).await?;
    read_fixed(&mut tls, &mut mac).await?;
    verify_tag(&key, b"ready-ack", transcript, b"", &mac)?;
    for (index, block) in plan.blocks.iter().enumerate().skip(start) {
        let frame = header(&key, transcript, block);
        write_fixed(&mut tls, &frame).await?;
        read_fixed(&mut tls, &mut mac).await?;
        verify_tag(&key, b"block-ack", transcript, &frame, &mac)?;
        audit.authenticated_ack_offset = Some(block.offset);
        audit.authenticated_ack_context = Some(Sha256::digest(transcript).into());
        let begin = block.offset as usize;
        let end = begin + block.size_bytes as usize;
        audit.first_offset.get_or_insert(block.offset);
        if (fault == SegmentFault::CutMidSecond && index == 1)
            || (fault == SegmentFault::CutMidThird && index == 2)
        {
            assert!(end - begin > 17);
            write_fixed(&mut tls, &source[begin..begin + 17]).await?;
            audit.sent += 17;
            return Ok(());
        }
        let mut bytes = Zeroizing::new(source[begin..end].to_vec());
        if fault == SegmentFault::Corrupt {
            bytes[0] ^= 1;
        }
        write_fixed(&mut tls, &bytes).await?;
        audit.sent += bytes.len() as u64;
    }
    tls.shutdown().await.map_err(|_| Failure::Interrupted)
}

#[derive(Clone, Copy)]
enum SegmentTransport {
    Duplex,
    TcpLoopback,
}

async fn attempt(
    fixture: &Fixture,
    plan: &Plan,
    source: &[u8],
    observed_identity: SourceIdentity,
    current_scope: DirectoryScope,
    owner_confirmed: bool,
    checkpoint: &mut Checkpoint,
    policy: &mut GrantPolicy,
    fault: SegmentFault,
    rx: &mut SegmentAudit,
    tx: &mut SegmentAudit,
) -> Result<(), Failure> {
    attempt_with_transport(
        SegmentTransport::Duplex,
        fixture,
        plan,
        source,
        observed_identity,
        current_scope,
        owner_confirmed,
        checkpoint,
        policy,
        fault,
        rx,
        tx,
    )
    .await
}

async fn attempt_with_transport(
    transport: SegmentTransport,
    fixture: &Fixture,
    plan: &Plan,
    source: &[u8],
    observed_identity: SourceIdentity,
    current_scope: DirectoryScope,
    owner_confirmed: bool,
    checkpoint: &mut Checkpoint,
    policy: &mut GrantPolicy,
    fault: SegmentFault,
    rx: &mut SegmentAudit,
    tx: &mut SegmentAudit,
) -> Result<(), Failure> {
    match transport {
        SegmentTransport::Duplex => {
            attempt_on(
                fixture,
                plan,
                source,
                observed_identity,
                current_scope,
                owner_confirmed,
                checkpoint,
                policy,
                fault,
                rx,
                tx,
                || async { duplex(8192) },
            )
            .await
        }
        SegmentTransport::TcpLoopback => {
            attempt_on(
                fixture,
                plan,
                source,
                observed_identity,
                current_scope,
                owner_confirmed,
                checkpoint,
                policy,
                fault,
                rx,
                tx,
                super::super::isolated_tcp_pair,
            )
            .await
        }
    }
}

async fn attempt_on<S, F, Fut>(
    fixture: &Fixture,
    plan: &Plan,
    source: &[u8],
    observed_identity: SourceIdentity,
    current_scope: DirectoryScope,
    owner_confirmed: bool,
    checkpoint: &mut Checkpoint,
    policy: &mut GrantPolicy,
    fault: SegmentFault,
    rx: &mut SegmentAudit,
    tx: &mut SegmentAudit,
    make_pair: F,
) -> Result<(), Failure>
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = (S, S)>,
{
    let status = checkpoint.status;
    checkpoint.status = Status::Sealed;
    if !matches!(status, Status::Planned | Status::Interrupted)
        || (status == Status::Interrupted && checkpoint.prefix.is_empty())
    {
        return Err(Failure::Binding);
    }
    if !owner_confirmed {
        return Err(Failure::Grant(Refusal::OwnerConfirmationRequired));
    }
    let (start, whole, ledger) =
        checkpoint.rehash(plan, source, observed_identity, current_scope)?;
    let session_nonce = fresh_pair_nonce().map_err(|_| Failure::Binding)?;
    if session_nonce == checkpoint.nonce
        || session_nonce == checkpoint.binding.pairing_nonce
        || checkpoint.last_session == Some(session_nonce)
    {
        return Err(Failure::Binding);
    }
    checkpoint.last_session = Some(session_nonce);
    let transcript = segment_context(checkpoint, plan, session_nonce);

    // Independent fresh TLS1.3, both certificate chains and exact retained
    // pairing pins, no resumption or early data. The old GrantPolicy is
    // borrowed, never reconstructed from a receipt or renewed after revoke.
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut client = ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| Failure::Tls)?
        .with_root_certificates(fixture.trust("root"))
        .with_client_auth_cert(vec![fixture.certificate("client")], fixture.key("client"))
        .map_err(|_| Failure::Tls)?;
    client.alpn_protocols = vec![RESUME_ALPN.to_vec()];
    client.enable_early_data = false;
    client.resumption = rustls::client::Resumption::disabled();
    let verifier = WebPkiClientVerifier::builder_with_provider(
        Arc::new(fixture.trust("root")),
        provider.clone(),
    )
    .build()
    .map_err(|_| Failure::Tls)?;
    let server_identity = if fault == SegmentFault::WrongPin {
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
    server.alpn_protocols = vec![RESUME_ALPN.to_vec()];
    server.max_early_data_size = 0;
    server.send_tls13_tickets = 0;
    let (a, b) = make_pair().await;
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
    rx.observed_peer_pin = client_pin;
    tx.observed_peer_pin = server_pin;
    if client_pin != Some(checkpoint.binding.peer_pin)
        || server_pin != Some(checkpoint.binding.local_pin)
        || cc.protocol_version() != Some(ProtocolVersion::TLSv1_3)
        || sc.protocol_version() != Some(ProtocolVersion::TLSv1_3)
        || cc.alpn_protocol() != Some(RESUME_ALPN)
        || sc.alpn_protocol() != Some(RESUME_ALPN)
    {
        return Err(Failure::Binding);
    }
    let ckey = Zeroizing::new(
        cc.export_keying_material([0; 32], RESUME_EXPORTER, Some(&transcript))
            .map_err(|_| Failure::Binding)?,
    );
    let skey = Zeroizing::new(
        sc.export_keying_material([0; 32], RESUME_EXPORTER, Some(&transcript))
            .map_err(|_| Failure::Binding)?,
    );
    let (received, sent) = timeout(Duration::from_secs(8), async {
        tokio::join!(
            segment_receive(
                client,
                hmac::Key::new(hmac::HMAC_SHA256, &ckey[..]),
                &transcript,
                current_scope,
                policy,
                plan,
                checkpoint,
                start,
                whole,
                ledger,
                rx
            ),
            segment_send(
                server,
                hmac::Key::new(hmac::HMAC_SHA256, &skey[..]),
                &transcript,
                plan,
                source,
                start,
                fault,
                tx
            )
        )
    })
    .await
    .map_err(|_| Failure::Interrupted)?;
    if matches!(received, Err(Failure::Interrupted))
        && sent.is_ok()
        && matches!(
            fault,
            SegmentFault::CutMidSecond | SegmentFault::CutMidThird
        )
        && !checkpoint.prefix.is_empty()
    {
        checkpoint.status = Status::Interrupted;
        return Err(Failure::Interrupted);
    }
    received?;
    sent?;
    checkpoint.status = Status::Complete;
    Ok(())
}

struct Scenario {
    fixture: Fixture,
    source: Vec<u8>,
    plan: Plan,
    checkpoint: Checkpoint,
    policy: GrantPolicy,
    old_challenge: [u8; 32],
}

async fn interrupted_scenario() -> Scenario {
    interrupted_scenario_with_ttl(Duration::from_secs(30)).await
}

async fn interrupted_scenario_with_ttl(ttl: Duration) -> Scenario {
    let fixture = Fixture::new();
    let mut source = vec![b'a'; WIRE_BLOCK];
    source.extend(vec![b'b'; WIRE_BLOCK]);
    source.extend_from_slice(b"trusted third tail");
    let plan = Plan::from_source(&source, WIRE_BLOCK, source.len() as u64);
    let pair_nonce = fresh_pair_nonce().unwrap();
    let (binding, receipt, _) = grant_receipts(&fixture, pair_nonce, "server").await;
    let scope = scope();
    let owner =
        OwnerApproval::from_owner_confirmation(binding, scope, EPOCH, scope.maximum, ttl, true)
            .unwrap();
    let mut policy = GrantPolicy::new(EPOCH).unwrap();
    policy.register(receipt, owner, scope).unwrap();
    let mut checkpoint = Checkpoint::new(binding, scope, &plan);
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        attempt(
            &fixture,
            &plan,
            &source,
            IDENTITY,
            scope,
            true,
            &mut checkpoint,
            &mut policy,
            SegmentFault::CutMidSecond,
            &mut rx,
            &mut tx
        )
        .await,
        Err(Failure::Interrupted)
    );
    assert_eq!(checkpoint.status, Status::Interrupted);
    assert_eq!(checkpoint.prefix.len(), WIRE_BLOCK);
    assert_eq!(checkpoint.prefix.as_slice(), &source[..WIRE_BLOCK]);
    assert_eq!(tx.sent, WIRE_BLOCK as u64 + 17);
    assert_eq!(rx.received, tx.sent);
    assert_eq!(rx.first_offset, Some(0));
    Scenario {
        fixture,
        source,
        plan,
        checkpoint,
        policy,
        old_challenge: tx.sender_challenge.unwrap(),
    }
}

#[tokio::test]
async fn p14_024_actual_mtls_verified_offset_continuation() {
    let mut s = interrupted_scenario().await;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    attempt(
        &s.fixture,
        &s.plan,
        &s.source,
        IDENTITY,
        scope(),
        true,
        &mut s.checkpoint,
        &mut s.policy,
        SegmentFault::None,
        &mut rx,
        &mut tx,
    )
    .await
    .unwrap();
    assert_eq!(s.checkpoint.status, Status::Complete);
    assert_eq!(s.checkpoint.prefix.as_slice(), s.source.as_slice());
    assert_eq!(rx.first_offset, Some(WIRE_BLOCK as u64));
    assert_eq!(tx.first_offset, rx.first_offset);
    assert_eq!(rx.received, (s.source.len() - WIRE_BLOCK) as u64);
    assert_eq!(tx.sent, rx.received);
    assert_ne!(tx.sender_challenge, Some(s.old_challenge));
    // Completed checkpoint cannot authorize another segment.
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        attempt(
            &s.fixture,
            &s.plan,
            &s.source,
            IDENTITY,
            scope(),
            true,
            &mut s.checkpoint,
            &mut s.policy,
            SegmentFault::None,
            &mut rx,
            &mut tx
        )
        .await,
        Err(Failure::Binding)
    );
    assert_eq!(rx.received, 0);
    assert_eq!(tx.sent, 0);
}

#[tokio::test]
async fn p14_024_verified_offset_resume_refuses_changed_state_and_revocation() {
    for case in 0..12 {
        let mut s = interrupted_scenario().await;
        let mut identity = IDENTITY;
        let mut observed_scope = scope();
        let mut owner = true;
        let mut fault = SegmentFault::None;
        let expected = match case {
            0 => {
                s.checkpoint.prefix[0] ^= 1;
                Failure::BlockHash
            }
            1 => {
                s.plan.quota = s.plan.total - 1;
                Failure::Plan(BlockError::Quota)
            }
            2 => {
                identity.version += 1;
                Failure::Binding
            }
            3 => {
                observed_scope.directory_generation += 1;
                Failure::Binding
            }
            4 => {
                owner = false;
                Failure::Grant(Refusal::OwnerConfirmationRequired)
            }
            5 => {
                s.policy.revoke(s.checkpoint.binding.pairing_nonce).unwrap();
                Failure::Grant(Refusal::RevokedOrUnknown)
            }
            6 => {
                s.policy.advance_epoch(EPOCH + 1).unwrap();
                Failure::Grant(Refusal::StaleEpoch)
            }
            7 => {
                fault = SegmentFault::WrongPin;
                Failure::Binding
            }
            8 => {
                fault = SegmentFault::ReplayChallenge(s.old_challenge);
                Failure::Binding
            }
            9 => {
                s.source[0] ^= 1;
                Failure::Binding
            }
            10 => {
                s.plan.quota += 1;
                Failure::Binding
            }
            11 => {
                s.checkpoint.prefix.pop();
                Failure::Binding
            }
            _ => unreachable!(),
        };
        let prefix_before = s.checkpoint.prefix.len();
        let mut rx = SegmentAudit::default();
        let mut tx = SegmentAudit::default();
        assert_eq!(
            attempt(
                &s.fixture,
                &s.plan,
                &s.source,
                identity,
                observed_scope,
                owner,
                &mut s.checkpoint,
                &mut s.policy,
                fault,
                &mut rx,
                &mut tx
            )
            .await,
            Err(expected)
        );
        assert_eq!(s.checkpoint.status, Status::Sealed);
        assert_eq!(rx.received, 0);
        assert_eq!(tx.sent, 0);
        assert_eq!(s.checkpoint.prefix.len(), prefix_before);
    }
    let mut s = interrupted_scenario().await;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        attempt(
            &s.fixture,
            &s.plan,
            &s.source,
            IDENTITY,
            scope(),
            true,
            &mut s.checkpoint,
            &mut s.policy,
            SegmentFault::Corrupt,
            &mut rx,
            &mut tx
        )
        .await,
        Err(Failure::BlockHash)
    );
    assert_eq!(s.checkpoint.status, Status::Sealed);
    assert_eq!(s.checkpoint.prefix.len(), WIRE_BLOCK);
    assert_eq!(rx.first_offset, Some(WIRE_BLOCK as u64));
}

#[tokio::test]
async fn p14_024_verified_offset_resume_expired_grant_reads_nothing() {
    let ttl = Duration::from_secs(5);
    let mut s = interrupted_scenario_with_ttl(ttl).await;
    tokio::time::sleep(ttl).await;
    let mut rx = SegmentAudit::default();
    let mut tx = SegmentAudit::default();
    assert_eq!(
        attempt(
            &s.fixture,
            &s.plan,
            &s.source,
            IDENTITY,
            scope(),
            true,
            &mut s.checkpoint,
            &mut s.policy,
            SegmentFault::None,
            &mut rx,
            &mut tx
        )
        .await,
        Err(Failure::Grant(Refusal::Expired))
    );
    assert_eq!(s.checkpoint.status, Status::Sealed);
    assert_eq!(rx.received, 0);
    assert_eq!(tx.sent, 0);
}

#[path = "sync_resume_offset/fresh_authorization.rs"]
mod fresh_authorization;
