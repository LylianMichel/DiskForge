//! Actual TLS fixtures on duplex memory and ephemeral local TCP only.
#![cfg(all(
    target_os = "linux",
    any(feature = "loopback-server", feature = "loopback-client")
))]
use diskforge_homecloud::sync_pairing::{
    fresh_pair_nonce, leaf_fingerprint, pair_as_client, pair_as_server, Fingerprint,
    PairingApproval, PairingError, PairingReceipt,
};
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName},
    ClientConfig, RootCertStore,
};
use std::{
    fs,
    future::{poll_fn, Future},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    task::Poll,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::duplex,
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_rustls::TlsConnector;

#[path = "../../diskforge-native/tests/support/syncforge_protocol/wire.rs"]
mod syncforge_protocol;
#[path = "support/sync_payload_bridge.rs"]
mod sync_payload_bridge;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "df-sync-pair-{}-{}-{}",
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
        ca(&fixture.0, "foreign");
        leaf(&fixture.0, "client", "clientAuth", "client");
        leaf(&fixture.0, "server", "serverAuth", "server");
        leaf(&fixture.0, "client-alt", "clientAuth", "client");
        leaf(&fixture.0, "server-alt", "serverAuth", "server");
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

fn server_name() -> ServerName<'static> {
    ServerName::try_from("server.fixture.invalid").unwrap()
}

async fn attempt(
    fixture: &Fixture,
    client: &mut PairingApproval,
    server: &mut PairingApproval,
    client_trust: RootCertStore,
    server_trust: RootCertStore,
) -> (
    Result<PairingReceipt, PairingError>,
    Result<PairingReceipt, PairingError>,
) {
    attempt_with_identity(
        fixture,
        client,
        server,
        client_trust,
        server_trust,
        "client",
        "server",
    )
    .await
}

async fn attempt_with_identity(
    fixture: &Fixture,
    client: &mut PairingApproval,
    server: &mut PairingApproval,
    client_trust: RootCertStore,
    server_trust: RootCertStore,
    client_identity: &str,
    server_identity: &str,
) -> (
    Result<PairingReceipt, PairingError>,
    Result<PairingReceipt, PairingError>,
) {
    let (a, b) = duplex(8192);
    let client_epoch = AtomicU64::new(7);
    let server_epoch = AtomicU64::new(7);
    tokio::join!(
        pair_as_client(
            a,
            client,
            &client_epoch,
            client_trust,
            vec![fixture.certificate(client_identity)],
            fixture.key(client_identity),
            server_name(),
        ),
        pair_as_server(
            b,
            server,
            &server_epoch,
            server_trust,
            vec![fixture.certificate(server_identity)],
            fixture.key(server_identity),
        ),
    )
}

#[tokio::test]
async fn sync_pair_actual_tls13_mutual_pins_and_one_shot_approval() {
    let fixture = Fixture::new();
    let nonce = fresh_pair_nonce().unwrap();
    assert_ne!(nonce, [0; 32]);
    let (mut client, mut server) = fixture.approvals(nonce);
    let (c, s) = attempt(
        &fixture,
        &mut client,
        &mut server,
        fixture.trust("root"),
        fixture.trust("root"),
    )
    .await;
    assert_eq!(c.unwrap().revision(), 7);
    assert_eq!(s.unwrap().revision(), 7);

    let (replay_c, replay_s) = attempt(
        &fixture,
        &mut client,
        &mut server,
        fixture.trust("root"),
        fixture.trust("root"),
    )
    .await;
    assert!(matches!(replay_c, Err(PairingError::UsedOrRevoked)));
    assert!(matches!(replay_s, Err(PairingError::UsedOrRevoked)));
}

#[tokio::test]
async fn sync_pair_actual_tls_refuses_wrong_pins_wrong_ca_and_anonymous_peer() {
    let fixture = Fixture::new();
    // The certificate is valid under the CA but not the independently
    // approved fingerprint. Test this boundary in both roles.
    for wrong_client_view in [true, false] {
        let client_identity = if wrong_client_view {
            "client"
        } else {
            "client-alt"
        };
        let server_identity = if wrong_client_view {
            "server-alt"
        } else {
            "server"
        };
        let mut client = approved([2; 32], fixture.pin(client_identity), fixture.pin("server"));
        let mut server = approved([2; 32], fixture.pin(server_identity), fixture.pin("client"));
        let (c, s) = attempt_with_identity(
            &fixture,
            &mut client,
            &mut server,
            fixture.trust("root"),
            fixture.trust("root"),
            client_identity,
            server_identity,
        )
        .await;
        if wrong_client_view {
            assert!(matches!(c, Err(PairingError::PeerIdentity)));
            assert!(s.is_err());
        } else {
            assert!(matches!(s, Err(PairingError::PeerIdentity)));
            assert!(c.is_err());
        }
    }

    for client_foreign in [true, false] {
        let (mut client, mut server) = fixture.approvals([3; 32]);
        let (c, s) = attempt(
            &fixture,
            &mut client,
            &mut server,
            fixture.trust(if client_foreign { "foreign" } else { "root" }),
            fixture.trust(if client_foreign { "root" } else { "foreign" }),
        )
        .await;
        if client_foreign {
            assert!(matches!(c, Err(PairingError::Handshake)));
        } else {
            assert!(matches!(s, Err(PairingError::Handshake)));
        }
        assert!(c.is_err() && s.is_err());
    }

    let (a, b) = duplex(8192);
    let (_, mut server) = fixture.approvals([4; 32]);
    let server_epoch = AtomicU64::new(7);
    let mut anonymous =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(fixture.trust("root"))
            .with_no_client_auth();
    anonymous.alpn_protocols = vec![b"diskforge-sync-pair/1".to_vec()];
    let connector = TlsConnector::from(Arc::new(anonymous));
    let (_, s) = tokio::join!(
        connector.connect(server_name(), a),
        pair_as_server(
            b,
            &mut server,
            &server_epoch,
            fixture.trust("root"),
            vec![fixture.certificate("server")],
            fixture.key("server"),
        ),
    );
    assert!(matches!(s, Err(PairingError::Handshake)));
}

#[tokio::test]
async fn sync_pair_actual_tls_refuses_mismatched_binding_and_rechecks_epoch() {
    let fixture = Fixture::new();
    let mut client = approved([5; 32], fixture.pin("client"), fixture.pin("server"));
    let mut server = approved([6; 32], fixture.pin("server"), fixture.pin("client"));
    let (c, s) = attempt(
        &fixture,
        &mut client,
        &mut server,
        fixture.trust("root"),
        fixture.trust("root"),
    )
    .await;
    assert!(matches!(s, Err(PairingError::Binding)));
    assert!(c.is_err());

    let (a, b) = duplex(8192);
    let (mut client, mut server) = fixture.approvals([7; 32]);
    let client_epoch = AtomicU64::new(7);
    let server_epoch = AtomicU64::new(7);
    let client_attempt = pair_as_client(
        a,
        &mut client,
        &client_epoch,
        fixture.trust("root"),
        vec![fixture.certificate("client")],
        fixture.key("client"),
        server_name(),
    );
    tokio::pin!(client_attempt);
    // Poll until the client has entered the actual handshake and is
    // awaiting the as-yet-unpolled server. Then revoke via the epoch.
    poll_fn(|cx| match client_attempt.as_mut().poll(cx) {
        Poll::Pending => Poll::Ready(()),
        Poll::Ready(_) => panic!("handshake unexpectedly finished without peer"),
    })
    .await;
    client_epoch.store(8, Ordering::Release);
    let (c, s) = tokio::join!(
        client_attempt,
        pair_as_server(
            b,
            &mut server,
            &server_epoch,
            fixture.trust("root"),
            vec![fixture.certificate("server")],
            fixture.key("server"),
        ),
    );
    assert!(matches!(c, Err(PairingError::StaleRevision)));
    assert!(s.is_err());
}

#[tokio::test]
async fn sync_pair_interrupted_attempt_consumes_approval() {
    let fixture = Fixture::new();
    let (a, _unpolled_peer) = duplex(8192);
    let (mut client, _) = fixture.approvals([8; 32]);
    let epoch = AtomicU64::new(7);
    let attempt = pair_as_client(
        a,
        &mut client,
        &epoch,
        fixture.trust("root"),
        vec![fixture.certificate("client")],
        fixture.key("client"),
        server_name(),
    );
    // Poll once, then deliberately drop the suspended handshake.
    {
        tokio::pin!(attempt);
        poll_fn(|cx| match attempt.as_mut().poll(cx) {
            Poll::Pending => Poll::Ready(()),
            Poll::Ready(_) => panic!("handshake unexpectedly finished without peer"),
        })
        .await;
    }
    let (a, _) = duplex(8192);
    let refused = pair_as_client(
        a,
        &mut client,
        &epoch,
        fixture.trust("root"),
        vec![fixture.certificate("client")],
        fixture.key("client"),
        server_name(),
    )
    .await;
    assert!(matches!(refused, Err(PairingError::UsedOrRevoked)));
}

// Test only: no production listener, configurable bind address, DNS
// lookup, service, firewall changes or routable interface. Close the
// listener immediately after exactly one connection. Both endpoints
// are verified against the actual OS-created socket addresses.
async fn isolated_tcp_pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    assert_eq!(address.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_ne!(address.port(), 0);
    let (client, accepted) = timeout(Duration::from_secs(3), async {
        tokio::join!(TcpStream::connect(address), listener.accept())
    })
    .await
    .expect("local TCP fixture timed out");
    let client = client.unwrap();
    let (server, peer) = accepted.unwrap();
    drop(listener);
    assert_eq!(server.local_addr().unwrap(), address);
    assert_eq!(client.peer_addr().unwrap(), address);
    assert_eq!(client.local_addr().unwrap(), peer);
    assert_eq!(server.peer_addr().unwrap(), peer);
    assert_eq!(peer.ip(), std::net::Ipv4Addr::LOCALHOST);
    (client, server)
}

#[tokio::test]
async fn sync_pair_tcp_tls13_distinct_identities_and_refused_pin() {
    let fixture = Fixture::new();
    for server_identity in ["server", "server-alt"] {
        let nonce = fresh_pair_nonce().unwrap();
        let mut client = approved(nonce, fixture.pin("client"), fixture.pin("server"));
        let mut server = approved(nonce, fixture.pin(server_identity), fixture.pin("client"));
        let client_epoch = AtomicU64::new(7);
        let server_epoch = AtomicU64::new(7);
        let (a, b) = isolated_tcp_pair().await;
        let (c, s) = tokio::join!(
            pair_as_client(
                a,
                &mut client,
                &client_epoch,
                fixture.trust("root"),
                vec![fixture.certificate("client")],
                fixture.key("client"),
                server_name(),
            ),
            pair_as_server(
                b,
                &mut server,
                &server_epoch,
                fixture.trust("root"),
                vec![fixture.certificate(server_identity)],
                fixture.key(server_identity),
            ),
        );
        if server_identity == "server" {
            assert_eq!(c.unwrap().revision(), 7);
            assert_eq!(s.unwrap().revision(), 7);
        } else {
            // Same trusted CA, correct DNS SAN, distinct leaf: refuse.
            assert!(matches!(c, Err(PairingError::PeerIdentity)));
            assert!(s.is_err());
        }
    }
}

#[tokio::test]
async fn sync_pair_tcp_tls13_cancel_disconnect_and_no_reuse() {
    let fixture = Fixture::new();
    let (mut client, mut server) = fixture.approvals(fresh_pair_nonce().unwrap());
    let client_epoch = AtomicU64::new(7);
    let server_epoch = AtomicU64::new(7);
    let (a, b) = isolated_tcp_pair().await;
    {
        let cancelled = pair_as_client(
            a,
            &mut client,
            &client_epoch,
            fixture.trust("root"),
            vec![fixture.certificate("client")],
            fixture.key("client"),
            server_name(),
        );
        tokio::pin!(cancelled);
        poll_fn(|cx| match cancelled.as_mut().poll(cx) {
            Poll::Pending => Poll::Ready(()),
            Poll::Ready(_) => panic!("handshake unexpectedly completed without peer"),
        })
        .await;
        // Dropping the suspended future closes the actual TCP stream.
    }
    let failure = pair_as_server(
        b,
        &mut server,
        &server_epoch,
        fixture.trust("root"),
        vec![fixture.certificate("server")],
        fixture.key("server"),
    )
    .await;
    assert!(matches!(
        failure,
        Err(PairingError::Handshake | PairingError::Interrupted)
    ));
    // A real reconnection is not authorization to retry. New consent
    // would be required on both sides, even after transport failure.
    let (a, b) = isolated_tcp_pair().await;
    let (c, s) = tokio::join!(
        pair_as_client(
            a,
            &mut client,
            &client_epoch,
            fixture.trust("root"),
            vec![fixture.certificate("client")],
            fixture.key("client"),
            server_name(),
        ),
        pair_as_server(
            b,
            &mut server,
            &server_epoch,
            fixture.trust("root"),
            vec![fixture.certificate("server")],
            fixture.key("server"),
        ),
    );
    assert!(matches!(c, Err(PairingError::UsedOrRevoked)));
    assert!(matches!(s, Err(PairingError::UsedOrRevoked)));
}

// Isolated process test: only the official integration-test executable is
// launched. The child has its own approval and TLS state, and reads only
// its fixture certificates/key, never an application path or user data.
const CHILD_ROOT: &str = "DF_SYNC_PAIR_CHILD_ROOT";
const CHILD_NONCE: &str = "DF_SYNC_PAIR_CHILD_NONCE";
const CHILD_CASE: &str = "DF_SYNC_PAIR_CHILD_CASE";

fn fixture_child_nonce(raw: &str) -> [u8; 32] {
    assert_eq!(raw.len(), 64);
    assert!(raw.is_ascii());
    let mut nonce = [0; 32];
    for (index, byte) in nonce.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[index * 2..index * 2 + 2], 16).unwrap();
    }
    assert_ne!(nonce, [0; 32]);
    nonce
}

fn read_child_material(root: &Path, name: &str) -> Vec<u8> {
    let path = root.join(name);
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
    assert!(meta.len() > 0 && meta.len() <= 64 * 1024);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len() as u64, meta.len());
    bytes
}

// Spawned only by the independent-process recipe. Ignored in an ordinary
// test run; no configurable interface, production service or file protocol.
#[tokio::test]
#[ignore = "child of the isolated process recipe only"]
async fn sync_pair_process_child_server() {
    let root = PathBuf::from(std::env::var_os(CHILD_ROOT).expect("fixture root required"));
    assert!(root.is_absolute());
    assert_eq!(root.file_name().unwrap(), "server-process");
    assert!(root
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("df-sync-pair-"));
    let meta = fs::symlink_metadata(&root).unwrap();
    assert!(meta.is_dir() && !meta.file_type().is_symlink());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(meta.permissions().mode() & 0o777, 0o700);

    let case = std::env::var(CHILD_CASE).expect("fixture case required");
    assert!(matches!(
        case.as_str(),
        "ok" | "pin" | "nonce" | "expired" | "disconnect"
    ));
    let mut nonce = fixture_child_nonce(&std::env::var(CHILD_NONCE).unwrap());
    if case == "nonce" {
        // Keep the nonce nonzero and bind a different challenge.
        nonce[0] ^= 1;
        nonce[1] |= 1;
    }
    let root_cert = CertificateDer::from(read_child_material(&root, "root.der"));
    let own_cert = CertificateDer::from(read_child_material(&root, "server.der"));
    let peer_cert = CertificateDer::from(read_child_material(&root, "client.der"));
    let mut trust = RootCertStore::empty();
    trust.add(root_cert).unwrap();
    let ttl = if case == "expired" {
        Duration::from_millis(1)
    } else {
        Duration::from_secs(30)
    };
    let mut approval = PairingApproval::from_confirmed_fingerprints(
        nonce,
        leaf_fingerprint(&own_cert),
        leaf_fingerprint(&peer_cert),
        7,
        ttl,
        true,
    )
    .unwrap();
    if case == "expired" {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let epoch = AtomicU64::new(7);
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let addr = listener.local_addr().unwrap();
    assert_eq!(addr.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_ne!(addr.port(), 0);
    // Control output contains only the ephemeral loopback port. The
    // pairing frames and private key never traverse the control pipe.
    println!("\nDF_PAIR_READY {}", addr.port());
    use std::io::Write;
    std::io::stdout().flush().unwrap();
    let (stream, peer) = timeout(Duration::from_secs(8), listener.accept())
        .await
        .unwrap()
        .unwrap();
    drop(listener);
    assert_eq!(stream.local_addr().unwrap(), addr);
    assert_eq!(stream.peer_addr().unwrap(), peer);
    assert_eq!(peer.ip(), std::net::Ipv4Addr::LOCALHOST);
    let result = pair_as_server(
        stream,
        &mut approval,
        &epoch,
        trust.clone(),
        vec![own_cert.clone()],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(read_child_material(
            &root,
            "server.pk8",
        ))),
    )
    .await;
    match case.as_str() {
        "ok" => assert_eq!(result.unwrap().revision(), 7),
        "nonce" => assert!(matches!(result, Err(PairingError::Binding))),
        "expired" => assert!(matches!(result, Err(PairingError::Expired))),
        "pin" | "disconnect" => assert!(matches!(
            result,
            Err(PairingError::Handshake | PairingError::Interrupted)
        )),
        _ => unreachable!(),
    }
    // A fail or success is a consumed approval in this process, too.
    let (io, _unused) = duplex(1);
    let replay = pair_as_server(
        io,
        &mut approval,
        &epoch,
        trust,
        vec![own_cert],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(read_child_material(
            &root,
            "server.pk8",
        ))),
    )
    .await;
    assert!(matches!(replay, Err(PairingError::UsedOrRevoked)));
    println!("DF_PAIR_CHILD_PASS");
}

// A bounded subprocess guard also handles a panic or failed assertion.
struct PairChild(std::process::Child);
impl Drop for PairChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn sync_pair_process_tcp_tls13_success_refusal_expiry_and_interruption() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Instant;
    for case in ["ok", "pin", "nonce", "expired", "disconnect"] {
        let fixture = Fixture::new();
        // Keep the server's material separate: only its key and required
        // trust/peer certificates are handed to the child fixture folder.
        // Same UID is not a sandbox/security boundary.
        let child_root = fixture.0.join("server-process");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&child_root)
            .unwrap();
        for (src, dst) in [
            ("root.der", "root.der"),
            ("client.der", "client.der"),
            (
                if case == "pin" {
                    "server-alt.der"
                } else {
                    "server.der"
                },
                "server.der",
            ),
            (
                if case == "pin" {
                    "server-alt.pk8"
                } else {
                    "server.pk8"
                },
                "server.pk8",
            ),
        ] {
            let from = fixture.0.join(src);
            let to = child_root.join(dst);
            fs::copy(from, to).unwrap();
        }
        let nonce = fresh_pair_nonce().unwrap();
        let nonce_hex: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
        let mut child = PairChild(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "sync_pair_process_child_server",
                    "--ignored",
                    "--nocapture",
                ])
                .env(CHILD_ROOT, &child_root)
                .env(CHILD_CASE, case)
                .env(CHILD_NONCE, nonce_hex)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        assert_ne!(child.0.id(), std::process::id());
        let stdout = child.0.stdout.take().unwrap();
        let (send, receive) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            // Only our child writes this pipe. Keep the protocol and
            // output limited to test control, never raw vendor logs.
            for line in BufReader::new(stdout).lines().take(100) {
                let line = line.unwrap();
                if let Some(port) = line.strip_prefix("DF_PAIR_READY ") {
                    let port: u16 = port.parse().unwrap();
                    assert_ne!(port, 0);
                    send.send(Ok(port)).unwrap();
                } else if line == "DF_PAIR_CHILD_PASS" {
                    send.send(Err(())).unwrap();
                }
            }
        });
        let port = receive
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .unwrap();
        let target = std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, port);
        let stream = timeout(Duration::from_secs(3), TcpStream::connect(target))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            stream.peer_addr().unwrap(),
            std::net::SocketAddr::V4(target)
        );
        assert_eq!(
            stream.local_addr().unwrap().ip(),
            std::net::Ipv4Addr::LOCALHOST
        );
        let mut approval = approved(nonce, fixture.pin("client"), fixture.pin("server"));
        let epoch = AtomicU64::new(7);
        let attempt = pair_as_client(
            stream,
            &mut approval,
            &epoch,
            fixture.trust("root"),
            vec![fixture.certificate("client")],
            fixture.key("client"),
            server_name(),
        );
        if case == "disconnect" {
            {
                tokio::pin!(attempt);
                poll_fn(|cx| match attempt.as_mut().poll(cx) {
                    Poll::Pending => Poll::Ready(()),
                    Poll::Ready(_) => panic!("handshake unexpectedly completed"),
                })
                .await;
            }
        } else {
            let result = attempt.await;
            match case {
                "ok" => assert_eq!(result.unwrap().revision(), 7),
                "pin" => assert!(matches!(result, Err(PairingError::PeerIdentity))),
                "nonce" | "expired" => assert!(result.is_err()),
                _ => unreachable!(),
            }
        }
        // Every attempt, including the cancelled future, consumes the
        // parent approval. No second TCP connection/transfer is permitted.
        let (io, _unused) = duplex(1);
        let reused = pair_as_client(
            io,
            &mut approval,
            &epoch,
            fixture.trust("root"),
            vec![fixture.certificate("client")],
            fixture.key("client"),
            server_name(),
        )
        .await;
        assert!(matches!(reused, Err(PairingError::UsedOrRevoked)));
        assert_eq!(
            receive.recv_timeout(Duration::from_secs(10)).unwrap(),
            Err(())
        );
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "independent server fixture failed");
                break;
            }
            assert!(Instant::now() < end, "child did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
        reader.join().unwrap();
        // There is no data protocol or file authority on either side.
        // Check the child material is unchanged after each attempt.
        for (src, dst) in [
            ("root.der", "root.der"),
            ("client.der", "client.der"),
            (
                if case == "pin" {
                    "server-alt.der"
                } else {
                    "server.der"
                },
                "server.der",
            ),
            (
                if case == "pin" {
                    "server-alt.pk8"
                } else {
                    "server.pk8"
                },
                "server.pk8",
            ),
        ] {
            // Compare in memory without printing key bytes on failure.
            assert!(
                fs::read(fixture.0.join(src)).unwrap() == fs::read(child_root.join(dst)).unwrap()
            );
        }
        println!("DF_PAIR_PROCESS_CASE_PASS {case}");
    }
}

// Pairing uses actual mutually authenticated TLS over the existing in-memory
// duplex fixture. The owner decisions, directory identifiers and scope are
// independent test fixtures, not native authorizations or filesystem access.
async fn grant_receipts(
    fixture: &Fixture,
    nonce: [u8; 32],
    server_identity: &str,
) -> (
    diskforge_homecloud::sync_device_grant::DeviceBinding,
    PairingReceipt,
    PairingReceipt,
) {
    use diskforge_homecloud::sync_device_grant::DeviceBinding;

    let binding = DeviceBinding {
        pairing_nonce: nonce,
        local_pin: fixture.pin("client"),
        peer_pin: fixture.pin(server_identity),
    };
    let mut client = approved(nonce, binding.local_pin, binding.peer_pin);
    let mut server = approved(nonce, binding.peer_pin, binding.local_pin);
    let (client, server) = attempt_with_identity(
        fixture,
        &mut client,
        &mut server,
        fixture.trust("root"),
        fixture.trust("root"),
        "client",
        server_identity,
    )
    .await;
    (binding, client.unwrap(), server.unwrap())
}

#[tokio::test]
async fn p14_021_actual_tls_receipts_into_distinct_owner_grants() {
    use diskforge_homecloud::sync_device_grant::{
        DirectoryScope, Eligibility, GrantPolicy, Intent, OwnerApproval, Refusal, Request, Rights,
    };

    let fixture = Fixture::new();
    let scope_a = DirectoryScope {
        share: [41; 32],
        share_generation: 1,
        directory: [42; 32],
        directory_generation: 1,
        maximum: Rights {
            metadata: true,
            send: true,
            receive: false,
        },
    };
    let scope_b = DirectoryScope {
        share: [51; 32],
        share_generation: 1,
        directory: [52; 32],
        directory_generation: 1,
        maximum: Rights {
            metadata: true,
            send: false,
            receive: true,
        },
    };
    let owner = |binding, scope: DirectoryScope| {
        OwnerApproval::from_owner_confirmation(
            binding,
            scope,
            7,
            scope.maximum,
            Duration::from_secs(30),
            true,
        )
        .unwrap()
    };
    let nonce_a = fresh_pair_nonce().unwrap();
    let nonce_b = fresh_pair_nonce().unwrap();
    assert_ne!(nonce_a, nonce_b);
    let (a, receipt_a, opposite_a) = grant_receipts(&fixture, nonce_a, "server").await;
    let (b, receipt_b, _) = grant_receipts(&fixture, nonce_b, "server-alt").await;
    assert_ne!(a.peer_pin, b.peer_pin);

    let mut policy = GrantPolicy::new(7).unwrap();
    let request_a = Request {
        binding: a,
        scope: scope_a,
        epoch: 7,
        request_nonce: [61; 32],
        intent: Intent::SendFromDirectory,
    };
    let request_b = Request {
        binding: b,
        scope: scope_b,
        epoch: 7,
        request_nonce: [62; 32],
        intent: Intent::ReceiveIntoDirectory,
    };
    assert!(matches!(
        OwnerApproval::from_owner_confirmation(
            a,
            scope_a,
            7,
            scope_a.maximum,
            Duration::from_secs(30),
            false,
        ),
        Err(Refusal::OwnerConfirmationRequired)
    ));
    assert_eq!(
        policy.observe(request_a, scope_a),
        Err(Refusal::RevokedOrUnknown)
    );
    // The opposite party's authentic receipt has the same nonce and epoch,
    // yet the pins are in the opposite direction. It cannot grant local scope.
    assert_eq!(
        policy.register(opposite_a, owner(a, scope_a), scope_a),
        Err(Refusal::WrongBinding)
    );
    policy
        .register(receipt_a, owner(a, scope_a), scope_a)
        .unwrap();
    policy
        .register(receipt_b, owner(b, scope_b), scope_b)
        .unwrap();

    assert_eq!(
        policy.observe(
            Request {
                scope: scope_b,
                ..request_a
            },
            scope_b
        ),
        Err(Refusal::WrongDirectory)
    );
    assert_eq!(
        policy.observe(
            Request {
                binding: diskforge_homecloud::sync_device_grant::DeviceBinding {
                    peer_pin: b.peer_pin,
                    ..a
                },
                ..request_a
            },
            scope_a
        ),
        Err(Refusal::WrongBinding)
    );
    assert_eq!(
        policy.observe(
            Request {
                intent: Intent::SendFromDirectory,
                ..request_b
            },
            scope_b
        ),
        Err(Refusal::Denied)
    );
    assert_eq!(
        policy.observe(
            request_a,
            DirectoryScope {
                directory_generation: 2,
                ..scope_a
            }
        ),
        Err(Refusal::WrongDirectory)
    );
    assert_eq!(
        policy.observe(request_a, scope_a),
        Ok(Eligibility::EligibleCandidateOnly)
    );
    assert_eq!(policy.observe(request_a, scope_a), Err(Refusal::Replayed));
    assert_eq!(
        policy.observe(request_b, scope_b),
        Ok(Eligibility::EligibleCandidateOnly)
    );

    // A real, later receipt from an independently re-created approval but
    // reused nonce cannot register again, including after owner revocation.
    policy.revoke(a.pairing_nonce).unwrap();
    assert_eq!(
        policy.observe(request_a, scope_a),
        Err(Refusal::RevokedOrUnknown)
    );
    let (_, replay, _) = grant_receipts(&fixture, nonce_a, "server").await;
    assert_eq!(
        policy.register(replay, owner(a, scope_a), scope_a),
        Err(Refusal::Replayed)
    );

    // Revoke while an authenticated receipt is still pending registration.
    let nonce_pending = fresh_pair_nonce().unwrap();
    let (pending, late, _) = grant_receipts(&fixture, nonce_pending, "server").await;
    let pending_owner = owner(pending, scope_a);
    policy.revoke(nonce_pending).unwrap();
    assert_eq!(
        policy.register(late, pending_owner, scope_a),
        Err(Refusal::Replayed)
    );

    // The shorter independently confirmed owner deadline wins even when
    // the actual TLS receipt remains fresh.
    let (expiring, valid_receipt, _) =
        grant_receipts(&fixture, fresh_pair_nonce().unwrap(), "server").await;
    let expired_owner = OwnerApproval::from_owner_confirmation(
        expiring,
        scope_a,
        7,
        scope_a.maximum,
        Duration::from_nanos(1),
        true,
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(1));
    assert_eq!(
        policy.register(valid_receipt, expired_owner, scope_a),
        Err(Refusal::Expired)
    );
    policy.advance_epoch(8).unwrap();
    assert_eq!(policy.observe(request_b, scope_b), Err(Refusal::StaleEpoch));
    // Results are eligibility observations only. No path, handle, file or
    // native transfer API is present or called by this test.
}
