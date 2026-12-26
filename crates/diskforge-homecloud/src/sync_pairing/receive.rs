//! Dormant receive coordinator. No sockets, path, native write, IPC, or
//! authority. The only input stream comes from the private paired channel.
//! The owner scope/plan must be independently selected by a future host;
//! no remote field becomes a native path or rights grant.
use super::*;
use crate::sync_device_grant::{
    DeviceBinding, DirectoryScope, GrantPolicy, Intent, OwnerApproval, Refusal, Request,
};
use std::sync::{atomic::AtomicBool, Mutex};

// GrantPolicy ledger has 256 unique requests. Readiness + 2 checks per
// block + final seal <=256. Never allocate beyond this geometry.
const CHUNK: usize = 64 * 1024;
const MAX_BLOCKS: usize = 127;
const MAX_BYTES: usize = MAX_BLOCKS * CHUNK;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReceiveError {
    Plan,
    Integrity,
    Binding,
    Interrupted,
    Truncated,
    Suffix,
    Cancelled,
    Stale,
    Expired,
    Grant(Refusal),
}

struct ReceivePlan {
    source: [u8; 32],
    version: u64,
    total: usize,
    quota: usize,
    expected: [u8; 32],
    blocks: Vec<[u8; 32]>,
}

impl ReceivePlan {
    fn new(
        source: [u8; 32],
        version: u64,
        total: usize,
        quota: usize,
        expected: [u8; 32],
        blocks: Vec<[u8; 32]>,
    ) -> Result<Self, ReceiveError> {
        if source == [0; 32]
            || version == 0
            || version > MAX_REVISION
            || total == 0
            || total > quota
            || quota > MAX_BYTES
            || blocks.len() != total.div_ceil(CHUNK)
            || blocks.len() > MAX_BLOCKS
        {
            return Err(ReceiveError::Plan);
        }
        Ok(Self {
            source,
            version,
            total,
            quota,
            expected,
            blocks,
        })
    }

    fn digest(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"diskforge-receive-plan-v1");
        h.update(self.source);
        h.update(self.version.to_be_bytes());
        h.update((self.total as u64).to_be_bytes());
        h.update((self.quota as u64).to_be_bytes());
        h.update(self.expected);
        for block in &self.blocks {
            h.update(block);
        }
        h.finalize().into()
    }
}

// This is an independently maintained owner observation, NOT a filesystem
// capability. The receiver never learns it from the peer. Future integration
// must use a native identity/consent boundary and atomic publication policy.
struct OwnerState {
    scope: DirectoryScope,
    quota: usize,
    policy: GrantPolicy,
}

// Receipt registration belongs to one channel attempt. On normal return,
// error, timeout or dropped future, revoke it and keep its existing
// tombstone. A poisoned owner mutex is inaccessible and fails closed.
struct RegisteredGrant<'a> {
    owner: &'a Mutex<OwnerState>,
    binding: DeviceBinding,
}

impl Drop for RegisteredGrant<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.owner.lock() {
            let _ = state.policy.revoke(self.binding.pairing_nonce);
        }
    }
}

// Historical channel/plan identity. It intentionally retains only metadata:
// no stream, receipt capability, live grant, request MAC/key or deadline.
// The DirectoryScope includes its *ceiling*, not a grant for every right;
// the only successful observed intent here was ReceiveIntoDirectory.
// This descriptor alone is not evidence that a transfer even occurred.
#[derive(Clone, Copy, Eq, PartialEq)]
struct HistoricalBinding {
    pair: DeviceBinding,
    epoch: u64,
    scope: DirectoryScope,
    intent: Intent,
    source: [u8; 32],
    version: u64,
    total: usize,
    quota: usize,
    plan_digest: [u8; 32],
    independent_source_sha256: [u8; 32],
    // Digest of the exact direction-specific canonical context used in
    // this stream's HMACs. No exported TLS key or request tag.
    context_sha256: [u8; 32],
}

// Opaque historical byte proof only. The successful seal is the final
// transition that constructs this value; the RegisteredGrant still drops
// and is tombstoned on return. No live authority, even for an exact match.
struct VerifiedReceive {
    bytes: Zeroizing<Vec<u8>>,
    digest: [u8; 32],
    binding: HistoricalBinding,
}

impl VerifiedReceive {
    /// Compare to an independently reconstructed *original* context.
    /// This read-only check neither creates nor consumes a permission,
    /// validates a current epoch, renews a grant nor authorizes reuse of
    /// the received bytes. Any later effect requires its own live native
    /// selection, independently trusted source and fresh authorization.
    fn check_historical_evidence(&self, expected: &HistoricalBinding) -> Result<(), ReceiveError> {
        if self.binding != *expected {
            return Err(ReceiveError::Binding);
        }
        let rehashed: [u8; 32] = Sha256::digest(&self.bytes[..]).into();
        if self.bytes.len() != expected.total
            || self.digest != expected.independent_source_sha256
            || self.digest != rehashed
        {
            return Err(ReceiveError::Integrity);
        }
        Ok(())
    }
}

fn context(
    receipt: &PairingReceipt,
    as_receiver: bool,
    scope: DirectoryScope,
    plan: &ReceivePlan,
) -> Vec<u8> {
    let (receiver, sender) = if as_receiver {
        (receipt.local_pin, receipt.peer_pin)
    } else {
        (receipt.peer_pin, receipt.local_pin)
    };
    let mut body = Vec::new();
    body.extend_from_slice(b"diskforge-receive-context-v1");
    body.extend_from_slice(&receipt.nonce);
    body.extend_from_slice(&receipt.revision.to_be_bytes());
    body.extend_from_slice(&receiver);
    body.extend_from_slice(&sender);
    body.extend_from_slice(&scope.share);
    body.extend_from_slice(&scope.share_generation.to_be_bytes());
    body.extend_from_slice(&scope.directory);
    body.extend_from_slice(&scope.directory_generation.to_be_bytes());
    body.extend_from_slice(&[
        u8::from(scope.maximum.metadata),
        u8::from(scope.maximum.send),
        u8::from(scope.maximum.receive),
    ]);
    body.extend_from_slice(&plan.digest());
    body
}

fn tag(key: &hmac::Key, role: &[u8], context: &[u8], index: u64) -> [u8; 32] {
    let mut mac = hmac::Context::with_key(key);
    mac.update(role);
    mac.update(context);
    mac.update(&index.to_be_bytes());
    mac.sign().as_ref().try_into().expect("HMAC SHA-256 length")
}

fn tag_matches(
    key: &hmac::Key,
    role: &[u8],
    context: &[u8],
    index: u64,
    actual: &[u8; 32],
) -> Result<(), ReceiveError> {
    let mut data = Vec::new();
    data.extend_from_slice(role);
    data.extend_from_slice(context);
    data.extend_from_slice(&index.to_be_bytes());
    hmac::verify(key, &data, actual).map_err(|_| ReceiveError::Binding)
}

fn currently_live(
    revision: &AtomicU64,
    cancel: &AtomicBool,
    epoch: u64,
    expires: Instant,
) -> Result<(), ReceiveError> {
    if cancel.load(Ordering::Acquire) {
        return Err(ReceiveError::Cancelled);
    }
    if revision.load(Ordering::Acquire) != epoch {
        return Err(ReceiveError::Stale);
    }
    if Instant::now() >= expires {
        return Err(ReceiveError::Expired);
    }
    Ok(())
}

fn observe(
    owner: &mut OwnerState,
    requested_scope: DirectoryScope,
    plan: &ReceivePlan,
    binding: DeviceBinding,
    epoch: u64,
    request_nonce: [u8; 32],
) -> Result<(), ReceiveError> {
    if plan.total > owner.quota || plan.quota > owner.quota {
        return Err(ReceiveError::Plan);
    }
    let scope = owner.scope;
    owner
        .policy
        .observe(
            Request {
                binding,
                scope: requested_scope,
                epoch,
                request_nonce,
                intent: Intent::ReceiveIntoDirectory,
            },
            scope,
        )
        .map_err(ReceiveError::Grant)?;
    Ok(())
}

async fn read_fixed<S: AsyncRead + Unpin>(
    stream: &mut S,
    bytes: &mut [u8],
) -> Result<(), ReceiveError> {
    stream.read_exact(bytes).await.map_err(|error| {
        if error.kind() == std::io::ErrorKind::UnexpectedEof {
            ReceiveError::Truncated
        } else {
            ReceiveError::Interrupted
        }
    })?;
    Ok(())
}

async fn write_fixed<S: AsyncWrite + Unpin>(
    stream: &mut S,
    bytes: &[u8],
) -> Result<(), ReceiveError> {
    stream
        .write_all(bytes)
        .await
        .map_err(|_| ReceiveError::Interrupted)?;
    stream.flush().await.map_err(|_| ReceiveError::Interrupted)
}

async fn receive<S: AsyncRead + AsyncWrite + Unpin>(
    channel: PairedChannel<S>,
    approval: OwnerApproval,
    owner: &Mutex<OwnerState>,
    requested_scope: DirectoryScope,
    plan: ReceivePlan,
    revision: &AtomicU64,
    cancel: &AtomicBool,
) -> Result<VerifiedReceive, ReceiveError> {
    let PairedChannel {
        mut stream,
        receipt,
        receive_key,
    } = channel;
    let binding = DeviceBinding {
        pairing_nonce: receipt.nonce,
        local_pin: receipt.local_pin,
        peer_pin: receipt.peer_pin,
    };
    let epoch = receipt.revision;
    let expires = receipt.expires;
    let context = context(&receipt, true, requested_scope, &plan);
    let historical_binding = HistoricalBinding {
        pair: binding,
        epoch,
        scope: requested_scope,
        intent: Intent::ReceiveIntoDirectory,
        source: plan.source,
        version: plan.version,
        total: plan.total,
        quota: plan.quota,
        plan_digest: plan.digest(),
        independent_source_sha256: plan.expected,
        context_sha256: Sha256::digest(&context).into(),
    };
    let key = hmac::Key::new(hmac::HMAC_SHA256, &receive_key[..]);
    let live = || currently_live(revision, cancel, epoch, expires);
    let check = |role: &[u8], index| {
        live()?;
        let mut state = owner.lock().map_err(|_| ReceiveError::Stale)?;
        // Recheck local epoch/cancellation inside the same lock as owner
        // changes. No await while the lock is held.
        live()?;
        observe(
            &mut state,
            requested_scope,
            &plan,
            binding,
            epoch,
            tag(&key, role, &context, index),
        )
    };
    live()?;
    {
        let mut state = owner.lock().map_err(|_| ReceiveError::Stale)?;
        live()?;
        if plan.total > state.quota || plan.quota > state.quota {
            return Err(ReceiveError::Plan);
        }
        let current = state.scope;
        state
            .policy
            .register(receipt, approval, current)
            .map_err(ReceiveError::Grant)?;
    }

    let _grant = RegisteredGrant { owner, binding };

    // Consume this exact channel and approval; no retry on any failure.
    timeout_at(TokioInstant::from_std(expires), async {
        let mut proof = [0; 32];
        write_fixed(&mut stream, &tag(&key, b"receiver", &context, 0)).await?;
        read_fixed(&mut stream, &mut proof).await?;
        tag_matches(&key, b"sender", &context, 0, &proof)?;
        check(b"ready-grant", 0)?;
        write_fixed(&mut stream, &tag(&key, b"ready-ack", &context, 0)).await?;

        let mut bytes = Zeroizing::new(Vec::new());
        bytes
            .try_reserve_exact(plan.total)
            .map_err(|_| ReceiveError::Plan)?;
        let mut chunk = Zeroizing::new(vec![0; CHUNK]);
        let mut whole = Sha256::new();
        for (index, expected) in plan.blocks.iter().enumerate() {
            let index = index as u64;
            read_fixed(&mut stream, &mut proof).await?;
            tag_matches(&key, b"block-request", &context, index, &proof)?;
            check(b"before-block", index)?;
            write_fixed(&mut stream, &tag(&key, b"block-ack", &context, index)).await?;
            live()?;
            let n = (plan.total - bytes.len()).min(CHUNK);
            read_fixed(&mut stream, &mut chunk[..n]).await?;
            let observed: [u8; 32] = Sha256::digest(&chunk[..n]).into();
            if observed != *expected {
                return Err(ReceiveError::Integrity);
            }
            // Never retain an accepted block after a revocation observed
            // during its read. The pending chunk is zeroized on error.
            // Application buffers only; not a native write or durable offset.
            {
                live()?;
                let mut state = owner.lock().map_err(|_| ReceiveError::Stale)?;
                live()?;
                observe(
                    &mut state,
                    requested_scope,
                    &plan,
                    binding,
                    epoch,
                    tag(&key, b"after-block", &context, index),
                )?;
                whole.update(&chunk[..n]);
                bytes.extend_from_slice(&chunk[..n]);
            }
            write_fixed(&mut stream, &tag(&key, b"block-done", &context, index)).await?;
        }
        let mut extra = [0; 1];
        live()?;
        if stream
            .read(&mut extra)
            .await
            .map_err(|_| ReceiveError::Interrupted)?
            != 0
        {
            return Err(ReceiveError::Suffix);
        }
        let digest: [u8; 32] = whole.finalize().into();
        if bytes.len() != plan.total || digest != plan.expected {
            return Err(ReceiveError::Integrity);
        }
        check(b"seal-grant", 0)?;
        Ok(VerifiedReceive {
            bytes,
            digest,
            binding: historical_binding,
        })
    })
    .await
    .map_err(|_| ReceiveError::Expired)?
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
