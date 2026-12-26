//! Tests use ephemeral certificates and real TLS over duplex memory. No
//! filesystem effects outside certificate generation in this owned fixture.
use super::*;
use crate::sync_device_grant::Rights;
use rustls::pki_types::PrivatePkcs8KeyDer;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::io::duplex;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "df-sync-coordinator-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let fixture = Self(path);
        ca(&fixture.0, "root");
        leaf(&fixture.0, "client", "clientAuth", "client");
        leaf(&fixture.0, "server", "serverAuth", "server");
        fixture
    }

    fn trust(&self, name: &str) -> RootCertStore {
        let mut trust = RootCertStore::empty();
        trust.add(self.certificate(name)).unwrap();
        trust
    }

    fn certificate(&self, name: &str) -> CertificateDer<'static> {
        CertificateDer::from(fs::read(self.0.join(format!("{name}.der"))).unwrap())
    }

    fn key(&self, name: &str) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
            fs::read(self.0.join(format!("{name}.pk8"))).unwrap(),
        ))
    }

    fn pin(&self, name: &str) -> Fingerprint {
        leaf_fingerprint(&self.certificate(name))
    }

    fn approvals(&self, nonce: [u8; 32]) -> (PairingApproval, PairingApproval) {
        let client = approved(nonce, self.pin("client"), self.pin("server"));
        let server = approved(nonce, self.pin("server"), self.pin("client"));
        (client, server)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn openssl(root: &Path, args: &[&str]) {
    let output = Command::new("openssl")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    // Generated fixture keys and vendor diagnostics are never printed.
    assert!(
        output.status.success(),
        "fixture certificate generation failed"
    );
}

fn ca(root: &Path, name: &str) {
    openssl(
        root,
        &[
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-days",
            "1",
            "-subj",
            &format!("/CN=DiskForge-test-{name}"),
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
            "-keyout",
            &format!("{name}.key"),
            "-out",
            &format!("{name}.pem"),
        ],
    );
    openssl(
        root,
        &[
            "x509",
            "-in",
            &format!("{name}.pem"),
            "-outform",
            "DER",
            "-out",
            &format!("{name}.der"),
        ],
    );
}

fn leaf(root: &Path, name: &str, usage: &str, san: &str) {
    openssl(
        root,
        &[
            "req",
            "-new",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-subj",
            &format!("/CN={name}.fixture.invalid"),
            "-keyout",
            &format!("{name}.key"),
            "-out",
            &format!("{name}.csr"),
        ],
    );
    let extensions = format!("{name}.cnf");
    fs::write(
        root.join(&extensions),
        format!(
            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage={usage}\nsubjectAltName=DNS:{san}.fixture.invalid\n"
        ),
    )
    .unwrap();
    openssl(
        root,
        &[
            "x509",
            "-req",
            "-in",
            &format!("{name}.csr"),
            "-CA",
            "root.pem",
            "-CAkey",
            "root.key",
            "-CAcreateserial",
            "-days",
            "1",
            "-extfile",
            &extensions,
            "-out",
            &format!("{name}.pem"),
        ],
    );
    openssl(
        root,
        &[
            "x509",
            "-in",
            &format!("{name}.pem"),
            "-outform",
            "DER",
            "-out",
            &format!("{name}.der"),
        ],
    );
    openssl(
        root,
        &[
            "pkcs8",
            "-topk8",
            "-nocrypt",
            "-in",
            &format!("{name}.key"),
            "-outform",
            "DER",
            "-out",
            &format!("{name}.pk8"),
        ],
    );
}

fn approved(nonce: [u8; 32], local: Fingerprint, peer: Fingerprint) -> PairingApproval {
    PairingApproval::from_confirmed_fingerprints(
        nonce,
        local,
        peer,
        7,
        Duration::from_secs(30),
        true,
    )
    .unwrap()
}

fn directory_scope() -> DirectoryScope {
    DirectoryScope {
        share: [41; 32],
        directory: [42; 32],
        share_generation: 1,
        directory_generation: 1,
        maximum: Rights {
            metadata: true,
            send: false,
            receive: true,
        },
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Fault {
    None,
    WrongSession,
    NoRight,
    Corrupt,
    WrongFinal,
    RevokeBeforeWrite,
    RevokeBeforeSeal,
    ChangedScope,
    Cancel,
    Quota,
    Suffix,
    Truncated,
    Replay,
    StaleEpoch,
}

fn plan(data: &[u8], fault: Fault) -> ReceivePlan {
    let expected = if fault == Fault::WrongFinal {
        [57; 32]
    } else {
        Sha256::digest(data).into()
    };
    ReceivePlan::new(
        [51; 32],
        1,
        data.len(),
        MAX_BYTES,
        expected,
        data.chunks(CHUNK)
            .map(|b| Sha256::digest(b).into())
            .collect(),
    )
    .unwrap()
}

async fn send<S: AsyncRead + AsyncWrite + Unpin>(
    channel: PairedChannel<S>,
    scope: DirectoryScope,
    plan: ReceivePlan,
    data: &[u8],
    owner: &Mutex<OwnerState>,
    cancel: &AtomicBool,
    revision: &AtomicU64,
    fault: Fault,
) -> Result<(), ReceiveError> {
    let PairedChannel {
        mut stream,
        receipt,
        receive_key,
    } = channel;
    let context = context(&receipt, false, scope, &plan);
    let key = hmac::Key::new(hmac::HMAC_SHA256, &receive_key[..]);
    let mut tag_bytes = [0; 32];
    read_fixed(&mut stream, &mut tag_bytes).await?;
    tag_matches(&key, b"receiver", &context, 0, &tag_bytes)?;
    let wrong = hmac::Key::new(hmac::HMAC_SHA256, &[99; 32]);
    let selected_key = if fault == Fault::WrongSession {
        &wrong
    } else {
        &key
    };
    write_fixed(&mut stream, &tag(selected_key, b"sender", &context, 0)).await?;
    read_fixed(&mut stream, &mut tag_bytes).await?;
    tag_matches(&key, b"ready-ack", &context, 0, &tag_bytes)?;
    for (index, block) in data.chunks(CHUNK).enumerate() {
        let index = index as u64;
        let requested_index = if fault == Fault::Replay && index == 1 {
            0
        } else {
            index
        };
        write_fixed(
            &mut stream,
            &tag(&key, b"block-request", &context, requested_index),
        )
        .await?;
        read_fixed(&mut stream, &mut tag_bytes).await?;
        tag_matches(&key, b"block-ack", &context, index, &tag_bytes)?;
        if fault == Fault::RevokeBeforeWrite {
            owner.lock().unwrap().policy.revoke(receipt.nonce).unwrap();
        }
        if fault == Fault::ChangedScope {
            owner.lock().unwrap().scope.directory_generation = 2;
        }
        if fault == Fault::Cancel {
            cancel.store(true, Ordering::Release);
        }
        if fault == Fault::StaleEpoch {
            revision.store(8, Ordering::Release);
        }
        if fault == Fault::Truncated {
            write_fixed(&mut stream, &block[..block.len() - 1]).await?;
            return stream
                .shutdown()
                .await
                .map_err(|_| ReceiveError::Interrupted);
        }
        if fault == Fault::Corrupt {
            let mut corrupted = Zeroizing::new(block.to_vec());
            corrupted[0] ^= 1;
            write_fixed(&mut stream, &corrupted).await?;
        } else {
            write_fixed(&mut stream, block).await?;
        }
        read_fixed(&mut stream, &mut tag_bytes).await?;
        tag_matches(&key, b"block-done", &context, index, &tag_bytes)?;
    }
    // A block-done acknowledgement confirms that every block was verified
    // and retained in memory, not that any file has been published.
    if fault == Fault::RevokeBeforeSeal {
        owner.lock().unwrap().policy.revoke(receipt.nonce).unwrap();
    }
    if fault == Fault::Suffix {
        write_fixed(&mut stream, b"x").await?;
    }
    stream
        .shutdown()
        .await
        .map_err(|_| ReceiveError::Interrupted)
}

async fn case(fixture: &Fixture, fault: Fault) -> Result<VerifiedReceive, ReceiveError> {
    let nonce = fresh_pair_nonce().unwrap();
    let (mut client_approval, mut server_approval) = fixture.approvals(nonce);
    let rev = AtomicU64::new(7);
    let (a, b) = duplex(1024);
    let (client, server) = tokio::join!(
        paired_client(
            a,
            &mut client_approval,
            &rev,
            fixture.trust("root"),
            vec![fixture.certificate("client")],
            fixture.key("client"),
            ServerName::try_from("server.fixture.invalid").unwrap()
        ),
        paired_server(
            b,
            &mut server_approval,
            &rev,
            fixture.trust("root"),
            vec![fixture.certificate("server")],
            fixture.key("server")
        ),
    );
    let client = client.unwrap();
    let server = server.unwrap();
    let scope = directory_scope();
    let owner = Mutex::new(OwnerState {
        scope,
        quota: if fault == Fault::Quota {
            CHUNK
        } else {
            MAX_BYTES
        },
        policy: GrantPolicy::new(7).unwrap(),
    });
    let approval = OwnerApproval::from_owner_confirmation(
        DeviceBinding {
            pairing_nonce: nonce,
            local_pin: fixture.pin("server"),
            peer_pin: fixture.pin("client"),
        },
        scope,
        7,
        Rights {
            receive: fault != Fault::NoRight,
            ..scope.maximum
        },
        Duration::from_secs(30),
        true,
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let data = Zeroizing::new(vec![25; CHUNK + 17]);
    // Assemble the expected receiver binding independently of the
    // returned VerifiedReceive. The sender-side authenticated receipt
    // yields the same canonical direction context. The expected source
    // hash is independently calculated from the untouched fixture bytes.
    let independent_plan = plan(&data, Fault::None);
    let historical_expected = HistoricalBinding {
        pair: DeviceBinding {
            pairing_nonce: nonce,
            local_pin: fixture.pin("server"),
            peer_pin: fixture.pin("client"),
        },
        epoch: 7,
        scope,
        intent: Intent::ReceiveIntoDirectory,
        source: [51; 32],
        version: 1,
        total: data.len(),
        quota: MAX_BYTES,
        plan_digest: independent_plan.digest(),
        independent_source_sha256: Sha256::digest(&data[..]).into(),
        context_sha256: Sha256::digest(context(&client.receipt, false, scope, &independent_plan))
            .into(),
    };
    let (result, sender) = tokio::join!(
        receive(
            server,
            approval,
            &owner,
            scope,
            plan(&data, fault),
            &rev,
            &cancel
        ),
        send(
            client,
            scope,
            plan(&data, fault),
            &data,
            &owner,
            &cancel,
            &rev,
            fault
        ),
    );
    if fault == Fault::None {
        assert_eq!(sender, Ok(()));
        let proof = result.as_ref().unwrap();
        assert_eq!(&proof.bytes[..], &data[..]);
        let expected: [u8; 32] = Sha256::digest(&data[..]).into();
        assert_eq!(proof.digest, expected);
        assert!(proof.binding == historical_expected);
        assert_eq!(
            proof.check_historical_evidence(&historical_expected),
            Ok(())
        );
    }
    let observed = owner.lock().unwrap().policy.observe(
        Request {
            binding: DeviceBinding {
                pairing_nonce: nonce,
                local_pin: fixture.pin("server"),
                peer_pin: fixture.pin("client"),
            },
            scope,
            epoch: 7,
            request_nonce: [98; 32],
            intent: Intent::ReceiveIntoDirectory,
        },
        scope,
    );
    assert_eq!(observed, Err(Refusal::RevokedOrUnknown));
    if fault == Fault::None {
        // Historical consistency survives the observed tombstone, but
        // does not change it. This is intentionally a read-only check.
        let proof = result.as_ref().unwrap();
        assert_eq!(
            proof.check_historical_evidence(&historical_expected),
            Ok(())
        );
        assert_eq!(
            owner.lock().unwrap().policy.observe(
                Request {
                    binding: historical_expected.pair,
                    scope,
                    epoch: historical_expected.epoch,
                    request_nonce: [97; 32],
                    intent: Intent::ReceiveIntoDirectory,
                },
                scope,
            ),
            Err(Refusal::RevokedOrUnknown)
        );
    }
    result
}

#[tokio::test]
async fn dormant_coordinator_actual_tls_success_and_boundary_refusals() {
    let fixture = Fixture::new();
    assert!(case(&fixture, Fault::None).await.is_ok());
    for (fault, expected) in [
        (Fault::WrongSession, ReceiveError::Binding),
        (Fault::NoRight, ReceiveError::Grant(Refusal::Denied)),
        (Fault::Corrupt, ReceiveError::Integrity),
        (Fault::WrongFinal, ReceiveError::Integrity),
        (
            Fault::RevokeBeforeWrite,
            ReceiveError::Grant(Refusal::RevokedOrUnknown),
        ),
        (
            Fault::RevokeBeforeSeal,
            ReceiveError::Grant(Refusal::RevokedOrUnknown),
        ),
        (
            Fault::ChangedScope,
            ReceiveError::Grant(Refusal::WrongDirectory),
        ),
        (Fault::Cancel, ReceiveError::Cancelled),
        (Fault::Quota, ReceiveError::Plan),
        (Fault::Suffix, ReceiveError::Suffix),
        (Fault::Truncated, ReceiveError::Truncated),
        (Fault::Replay, ReceiveError::Binding),
        (Fault::StaleEpoch, ReceiveError::Stale),
    ] {
        assert!(matches!(case(&fixture, fault).await, Err(actual) if actual == expected));
    }
}

#[tokio::test]
async fn historical_binding_refuses_other_successful_tls_attempt_and_plan_mutations() {
    let fixture = Fixture::new();
    let mut first = case(&fixture, Fault::None).await.unwrap();
    let second = case(&fixture, Fault::None).await.unwrap();
    // Two actual, independently paired channels carried identical bytes.
    // The historical proof is not interchangeable merely because SHA-256,
    // source, peer pins, byte count and scope are the same.
    assert_eq!(&first.bytes[..], &second.bytes[..]);
    assert_eq!(first.digest, second.digest);
    assert_ne!(
        first.binding.pair.pairing_nonce,
        second.binding.pair.pairing_nonce
    );
    assert_ne!(first.binding.context_sha256, second.binding.context_sha256);
    assert_eq!(
        first.check_historical_evidence(&second.binding),
        Err(ReceiveError::Binding)
    );
    assert_eq!(
        second.check_historical_evidence(&first.binding),
        Err(ReceiveError::Binding)
    );

    let actual = first.binding;
    // Each mismatch isolates exactly one committed field, including the
    // context digest and scope ceiling. Rejection never changes the
    // sealed historical binding or constitutes an authority check.
    let mut changed = Vec::new();
    let mut value = actual;
    value.pair.pairing_nonce[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.pair.local_pin[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.pair.peer_pin[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.epoch += 1;
    changed.push(value);
    let mut value = actual;
    value.scope.share[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.scope.share_generation += 1;
    changed.push(value);
    let mut value = actual;
    value.scope.directory[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.scope.directory_generation += 1;
    changed.push(value);
    let mut value = actual;
    value.scope.maximum.metadata = !value.scope.maximum.metadata;
    changed.push(value);
    let mut value = actual;
    value.scope.maximum.send = !value.scope.maximum.send;
    changed.push(value);
    let mut value = actual;
    value.scope.maximum.receive = !value.scope.maximum.receive;
    changed.push(value);
    let mut value = actual;
    value.intent = Intent::SendFromDirectory;
    changed.push(value);
    let mut value = actual;
    value.source[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.version += 1;
    changed.push(value);
    let mut value = actual;
    value.total -= 1;
    changed.push(value);
    let mut value = actual;
    value.quota -= 1;
    changed.push(value);
    let mut value = actual;
    value.plan_digest[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.independent_source_sha256[0] ^= 1;
    changed.push(value);
    let mut value = actual;
    value.context_sha256[0] ^= 1;
    changed.push(value);
    assert_eq!(changed.len(), 19);
    for expected in changed {
        assert_eq!(
            first.check_historical_evidence(&expected),
            Err(ReceiveError::Binding)
        );
    }
    assert_eq!(first.check_historical_evidence(&actual), Ok(()));

    // Inject in-memory corruption solely in this fixture. Matching
    // historical metadata cannot conceal altered retained bytes/length.
    first.bytes[0] ^= 1;
    assert_eq!(
        first.check_historical_evidence(&actual),
        Err(ReceiveError::Integrity)
    );
    first.bytes[0] ^= 1;
    assert_eq!(first.check_historical_evidence(&actual), Ok(()));
    first.bytes.pop();
    assert_eq!(
        first.check_historical_evidence(&actual),
        Err(ReceiveError::Integrity)
    );
    assert_eq!(second.check_historical_evidence(&second.binding), Ok(()));
}

#[test]
fn plan_geometry_and_quota_reject_before_channel() {
    assert!(ReceivePlan::new(
        [1; 32],
        1,
        MAX_BYTES + 1,
        MAX_BYTES,
        [2; 32],
        vec![[3; 32]; MAX_BLOCKS + 1]
    )
    .is_err());
    assert!(ReceivePlan::new([1; 32], 1, CHUNK + 1, CHUNK, [2; 32], vec![[3; 32]; 2]).is_err());
    assert!(ReceivePlan::new([1; 32], 1, CHUNK + 1, MAX_BYTES, [2; 32], vec![[3; 32]; 1]).is_err());
}
