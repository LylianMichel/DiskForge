#![cfg(all(target_os = "linux", feature = "loopback-server"))]
use diskforge_domain::homecloud::contract::{AccountId, DisplayName};
use diskforge_homecloud::{durable::DurableService, loopback::LoopbackServer};
use rustls::{
    pki_types::{CertificateDer, ServerName},
    ClientConfig, RootCertStore,
};
use rustls_pki_types::pem::PemObject;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::BufReader,
    net::SocketAddr,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
    time::timeout,
};
use tokio_rustls::{client::TlsStream, TlsConnector};
use zeroize::Zeroizing;

// These independent fixtures spawn OpenSSL and/or a service subprocess.
// A concurrent fork can briefly inherit an open-file-description flock,
// even with CLOEXEC, until exec closes that descriptor. Serialize only
// the independent fixture lifetimes, not the concurrent TLS operations
// within each test. Production locking and Busy regressions are unchanged.
static PROCESS_FIXTURE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const PASSWORD_A: &str = "fixture-loopback-secret-A";
const PASSWORD_B: &str = "fixture-loopback-secret-B";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "df-hc-https-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        Self(root)
    }
    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn openssl(root: &Path, args: &[&str]) {
    let result = Command::new("openssl")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    // Never log generated secret/key material, even if the command fails.
    assert!(
        result.status.success(),
        "fixture certificate generation failed"
    );
}
fn certs(fixture: &Fixture) -> PathBuf {
    let dir = fixture.dir("certs");
    // All keys and CA are generated for this disposable fixture only.
    openssl(
        &dir,
        &[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=DiskForge-test-CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
        ],
    );
    openssl(
        &dir,
        &[
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-subj",
            "/CN=localhost",
            "-keyout",
            "server.key",
            "-out",
            "server.csr",
        ],
    );
    fs::write(dir.join("extensions.cnf"),"basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1,DNS:localhost\n").unwrap();
    openssl(
        &dir,
        &[
            "x509",
            "-req",
            "-in",
            "server.csr",
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-days",
            "1",
            "-extfile",
            "extensions.cnf",
            "-out",
            "server.pem",
        ],
    );
    for name in ["ca.pem", "ca.key", "server.pem", "server.key"] {
        fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o600)).unwrap();
    }
    dir
}
fn connector(ca: Option<&Path>) -> TlsConnector {
    let mut roots = RootCertStore::empty();
    if let Some(path) = ca {
        let certs = CertificateDer::pem_reader_iter(BufReader::new(fs::File::open(path).unwrap()))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        for cert in certs {
            roots.add(cert).unwrap();
        }
    }
    let mut config =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    TlsConnector::from(Arc::new(config))
}
async fn tls_connect(
    connector: &TlsConnector,
    address: SocketAddr,
    name: &str,
) -> std::io::Result<TlsStream<TcpStream>> {
    let tcp = TcpStream::connect(address).await?;
    connector
        .connect(ServerName::try_from(name.to_owned()).unwrap(), tcp)
        .await
}
struct Reply {
    status: u16,
    body: Vec<u8>,
    headers: String,
}
async fn request(
    connector: &TlsConnector,
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Reply {
    let mut stream = timeout(
        Duration::from_secs(8),
        tls_connect(connector, address, "127.0.0.1"),
    )
    .await
    .unwrap()
    .unwrap();
    let mut message=Zeroizing::new(format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: {}\r\n",body.len()));
    for (name, value) in headers {
        message.push_str(name);
        message.push_str(": ");
        message.push_str(value);
        message.push_str("\r\n");
    }
    message.push_str("\r\n");
    stream.write_all(message.as_bytes()).await.unwrap();
    stream.write_all(body).await.unwrap();
    stream.flush().await.unwrap();
    read_reply(stream).await
}
async fn read_reply(mut stream: TlsStream<TcpStream>) -> Reply {
    let mut response = Vec::new();
    let result = timeout(Duration::from_secs(12), stream.read_to_end(&mut response))
        .await
        .unwrap();
    if let Err(e) = result {
        assert_eq!(e.kind(), std::io::ErrorKind::UnexpectedEof);
    }
    let end = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP response header terminator");
    let headers = std::str::from_utf8(&response[..end]).unwrap();
    let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = response[end + 4..].to_vec();
    let content_length = headers.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().unwrap())
    });
    if let Some(len) = content_length {
        assert_eq!(len, body.len());
    }
    Reply {
        status,
        body,
        headers: headers.to_owned(),
    }
}
async fn login(
    connector: &TlsConnector,
    address: SocketAddr,
    account: &str,
    password: &str,
) -> Zeroizing<String> {
    let body = Zeroizing::new(
        serde_json::to_string(&serde_json::json!({"account":account,"password":password})).unwrap(),
    );
    let reply = request(
        connector,
        address,
        "POST",
        "/v1/login",
        &[("Content-Type", "application/json")],
        body.as_bytes(),
    )
    .await;
    assert_eq!(reply.status, 200);
    let response: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    Zeroizing::new(format!("Bearer {}", response["token"].as_str().unwrap()))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn begin_streamed_request(
    trusted: &TlsConnector,
    address: SocketAddr,
    authorization: &str,
    folder: &str,
    declared: usize,
    digest: &str,
) -> TlsStream<TcpStream> {
    let mut stream = timeout(
        Duration::from_secs(8),
        tls_connect(trusted, address, "127.0.0.1"),
    )
    .await
    .unwrap()
    .unwrap();
    let headers = Zeroizing::new(format!(
        "POST /v1/upload HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: {declared}\r\nContent-Type: application/octet-stream\r\nAuthorization: {authorization}\r\nX-HomeCloud-Folder: {folder}\r\nX-HomeCloud-Label: stream.bin\r\nX-HomeCloud-SHA256: {digest}\r\n\r\n"
    ));
    stream.write_all(headers.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
    stream
}

async fn observe_store_worker(
    trusted: &TlsConnector,
    address: SocketAddr,
    authorization: &str,
    folder: &str,
    expected_status: u16,
) -> Reply {
    // The test observes the existing bounded worker admission over real TLS,
    // not an injected test hook or timing-derived claim of progress.
    for _ in 0..30 {
        let reply = request(
            trusted,
            address,
            "GET",
            &format!("/v1/folders/{folder}"),
            &[("Authorization", authorization)],
            b"",
        )
        .await;
        if reply.status == expected_status {
            return reply;
        }
        assert!(matches!(reply.status, 200 | 429));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("expected bounded worker state not observed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn streamed_https_body_is_verified_before_any_named_stage_or_quota() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    // Over three 64-KiB chunks, deliberately fragmented on the wire.
    let payload: Vec<u8> = (0..196_625usize).map(|i| (i % 251) as u8).collect();
    let digest = hex(&Sha256::digest(&payload));
    let account = AccountId::new("fixture-stream-a").unwrap();
    let foreign = AccountId::new("fixture-stream-b").unwrap();
    let mut store = DurableService::initialize(&root).unwrap();
    let folder = store
        .provision_account(
            &account,
            PASSWORD_A.as_bytes(),
            &DisplayName::new("fixture-stream-a").unwrap(),
            payload.len() as u64,
        )
        .unwrap();
    store
        .provision_account(
            &foreign,
            PASSWORD_B.as_bytes(),
            &DisplayName::new("fixture-stream-b").unwrap(),
            payload.len() as u64,
        )
        .unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let trusted = connector(Some(&certificates.join("ca.pem")));
    let auth = login(&trusted, address, account.as_str(), PASSWORD_A).await;
    let other = login(&trusted, address, foreign.as_str(), PASSWORD_B).await;
    let assert_no_named_stage = || assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 0);
    // Foreign or oversize requests are rejected even when the peer sends only
    // headers. No request-body collection before authorization or size guard.
    let unauthorized = begin_streamed_request(
        &trusted,
        address,
        &other,
        folder.as_str(),
        payload.len(),
        &digest,
    )
    .await;
    assert_eq!(read_reply(unauthorized).await.status, 403);
    let oversized = begin_streamed_request(
        &trusted,
        address,
        &auth,
        folder.as_str(),
        1024 * 1024 + 1,
        &digest,
    )
    .await;
    assert_eq!(read_reply(oversized).await.status, 413);
    assert_no_named_stage();
    // Drop a real TLS connection mid-body. The worker must discard the
    // unnamed verification spool, not send a synthetic successful EOF or
    // reserve quota. This body is larger than the first partial chunk.
    let mut interrupted = begin_streamed_request(
        &trusted,
        address,
        &auth,
        folder.as_str(),
        payload.len(),
        &digest,
    )
    .await;
    interrupted.write_all(&payload[..65_537]).await.unwrap();
    interrupted.flush().await.unwrap();
    observe_store_worker(&trusted, address, &auth, folder.as_str(), 429).await;
    assert_no_named_stage();
    drop(interrupted);
    let empty = observe_store_worker(&trusted, address, &auth, folder.as_str(), 200).await;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&empty.body).unwrap(),
        serde_json::json!({"files":[]})
    );
    assert_no_named_stage();
    // A complete body with wrong digest must also leave no named stage or
    // permanently charged reservation (the account quota is exactly one payload).
    let wrong = hex(&Sha256::digest(b"not the payload"));
    let mut corrupt = begin_streamed_request(
        &trusted,
        address,
        &auth,
        folder.as_str(),
        payload.len(),
        &wrong,
    )
    .await;
    for chunk in payload.chunks(17_017) {
        corrupt.write_all(chunk).await.unwrap();
    }
    corrupt.flush().await.unwrap();
    assert_eq!(read_reply(corrupt).await.status, 409);
    assert_no_named_stage();
    let mut complete = begin_streamed_request(
        &trusted,
        address,
        &auth,
        folder.as_str(),
        payload.len(),
        &digest,
    )
    .await;
    complete.write_all(&payload[..65_537]).await.unwrap();
    complete.flush().await.unwrap();
    observe_store_worker(&trusted, address, &auth, folder.as_str(), 429).await;
    assert_no_named_stage();
    for chunk in payload[65_537..].chunks(17_017) {
        complete.write_all(chunk).await.unwrap();
    }
    complete.flush().await.unwrap();
    let receipt = read_reply(complete).await;
    assert_eq!(receipt.status, 201);
    let raw: serde_json::Value = serde_json::from_slice(&receipt.body).unwrap();
    assert_eq!(raw["size"].as_u64(), Some(payload.len() as u64));
    let id =
        diskforge_domain::homecloud::contract::FileId::new(raw["id"].as_str().unwrap()).unwrap();
    let names = fs::read_dir(root.join("blobs"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(names.len(), 1);
    assert!(names[0].file_name().to_str().unwrap().ends_with(".blob"));
    // Exact quota is now consumed. Refuse on headers alone rather than
    // spending temporary disk space on a request already over quota.
    let quota_refused = begin_streamed_request(
        &trusted,
        address,
        &auth,
        folder.as_str(),
        1,
        &hex(&Sha256::digest(b"x")),
    )
    .await;
    assert_eq!(read_reply(quota_refused).await.status, 413);
    assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 1);
    let downloaded = request(
        &trusted,
        address,
        "GET",
        &format!("/v1/files/{}", id.as_str()),
        &[("Authorization", &auth)],
        b"",
    )
    .await;
    assert_eq!(downloaded.status, 200);
    assert_eq!(downloaded.body, payload);
    assert_eq!(hex(&Sha256::digest(&downloaded.body)), digest);
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    // No hidden reservations: exact quota admitted the good stream, and
    // durable reopen would refuse any orphaned reservation or stray name.
    let mut reopened = DurableService::reopen(&root).unwrap();
    let token = reopened
        .service()
        .login(&account, PASSWORD_A.as_bytes())
        .unwrap();
    let mut restored = Vec::new();
    reopened
        .service()
        .download(token.bearer(), &id, &mut restored)
        .unwrap();
    assert_eq!(restored, payload);
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pem_migration_actual_tls_chain_and_reject_mixed_duplicate_or_malformed() {
    use diskforge_homecloud::{
        loopback::LoopbackError,
        remote_client::{ClientError, HomeCloudClient},
    };
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let certificates = certs(&fixture);
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let leaf = fs::read(certificates.join("server.pem")).unwrap();
    let key = Zeroizing::new(fs::read(certificates.join("server.key")).unwrap());
    let malformed = b"-----BEGIN CERTIFICATE-----\n!bad-base64!\n-----END CERTIFICATE-----\n";
    let public = b"-----BEGIN PUBLIC KEY-----\nYQ==\n-----END PUBLIC KEY-----\n";
    // Deliberately synthetic DER of one byte, not private key material.
    let synthetic_section = |label: &str, body: &str| {
        format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
    };
    let extra_private = synthetic_section("PRIVATE KEY", "YQ==").into_bytes();
    let truncated_private = format!("-----BEGIN {}-----\nYQ==\n", "PRIVATE KEY");
    let private_file = |name: &str, bytes: &[u8]| {
        let path = certificates.join(name);
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        path
    };
    // All rejected candidates are newly generated fixture material. No port
    // is opened on these refusals because TLS material is checked first.
    let invalid_certs = [
        [leaf.as_slice(), public.as_slice()].concat(),
        [leaf.as_slice(), extra_private.as_slice()].concat(),
        [leaf.as_slice(), malformed.as_slice()].concat(),
        leaf.repeat(5),
    ];
    for (i, invalid) in invalid_certs.iter().enumerate() {
        let path = private_file(&format!("bad-cert-{i}.pem"), invalid);
        let store = DurableService::initialize(&fixture.dir(&format!("invalid-cert-{i}"))).unwrap();
        assert!(matches!(
            LoopbackServer::bind(store, &path, &certificates.join("server.key")).await,
            Err(LoopbackError::Refused)
        ));
    }
    let invalid_keys = [
        Zeroizing::new([key.as_slice(), key.as_slice()].concat()),
        Zeroizing::new([key.as_slice(), leaf.as_slice()].concat()),
        Zeroizing::new([key.as_slice(), truncated_private.as_bytes()].concat()),
    ];
    for (i, invalid) in invalid_keys.iter().enumerate() {
        let path = private_file(&format!("bad-key-{i}.pem"), invalid);
        let store = DurableService::initialize(&fixture.dir(&format!("invalid-key-{i}"))).unwrap();
        assert!(matches!(
            LoopbackServer::bind(store, &certificates.join("server.pem"), &path).await,
            Err(LoopbackError::Refused)
        ));
    }
    // Correct chain (leaf then issuer), one key, and independently selected
    // CA still establish actual authenticated TLS to 127.0.0.1 only.
    let full_chain = private_file("chain.pem", &[leaf.as_slice(), ca.as_slice()].concat());
    let store = DurableService::initialize(&fixture.dir("valid-chain")).unwrap();
    let server = LoopbackServer::bind(store, &full_chain, &certificates.join("server.key"))
        .await
        .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    for bad_ca in [
        [ca.as_slice(), public.as_slice()].concat(),
        [ca.as_slice(), extra_private.as_slice()].concat(),
        [ca.as_slice(), malformed.as_slice()].concat(),
        ca.repeat(5),
        Vec::new(),
    ] {
        assert!(matches!(
            HomeCloudClient::new(address, &bad_ca, true),
            Err(ClientError::Trust)
        ));
    }
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    client.health().await.unwrap();
    assert!(tx.send(()).is_ok());
    task.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_https_loopback_acl_upload_download_and_verified_certificate() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let mut store = DurableService::initialize(&root).unwrap();
    for (id, pw) in [("fixture-a", PASSWORD_A), ("fixture-b", PASSWORD_B)] {
        store
            .provision_account(
                &AccountId::new(id).unwrap(),
                pw.as_bytes(),
                &DisplayName::new(id).unwrap(),
                256,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let addr = server.address();
    assert_eq!(addr.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_ne!(addr.port(), 0);
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let trusted = connector(Some(&certificates.join("ca.pem")));
    assert!(timeout(
        Duration::from_secs(8),
        tls_connect(&trusted, addr, "wrong.invalid")
    )
    .await
    .unwrap()
    .is_err());
    let untrusted = connector(None);
    assert!(timeout(
        Duration::from_secs(8),
        tls_connect(&untrusted, addr, "127.0.0.1")
    )
    .await
    .unwrap()
    .is_err());

    // A plaintext TCP request cannot reach the application health endpoint.
    let mut plain = TcpStream::connect(addr).await.unwrap();
    plain
        .write_all(format!("GET /v1/health HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut bytes = Vec::new();
    let _ = timeout(Duration::from_secs(6), plain.read_to_end(&mut bytes)).await;
    assert!(!bytes.windows(4).any(|w| w == b"HTTP"));
    assert!(!bytes.windows(6).any(|w| w == b"status"));
    drop(plain);

    assert_eq!(
        request(&trusted, addr, "GET", "/v1/health", &[], b"")
            .await
            .status,
        200
    );
    assert_eq!(
        request(&trusted, addr, "GET", "/v1/roots", &[], b"")
            .await
            .status,
        401
    );
    assert_eq!(
        request(&trusted, addr, "GET", "/v1/health?token=fixture", &[], b"")
            .await
            .status,
        400
    );
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            "/v1/health",
            &[("Origin", "https://example.invalid")],
            b""
        )
        .await
        .status,
        400
    );
    assert_eq!(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[("Content-Type", "text/plain")],
            b"{}"
        )
        .await
        .status,
        415
    );
    assert_eq!(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[("Content-Type", "application/json")],
            &vec![b'a'; 513]
        )
        .await
        .status,
        413
    );
    let bad = serde_json::to_vec(&serde_json::json!({"account":"fixture-a","password":PASSWORD_B}))
        .unwrap();
    assert_eq!(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[("Content-Type", "application/json")],
            &bad
        )
        .await
        .status,
        401
    );
    let a = login(&trusted, addr, "fixture-a", PASSWORD_A).await;
    let b = login(&trusted, addr, "fixture-b", PASSWORD_B).await;
    assert_ne!(a.as_str(), b.as_str());
    let ar = request(
        &trusted,
        addr,
        "GET",
        "/v1/roots",
        &[("Authorization", a.as_str())],
        b"",
    )
    .await;
    let br = request(
        &trusted,
        addr,
        "GET",
        "/v1/roots",
        &[("Authorization", b.as_str())],
        b"",
    )
    .await;
    assert_eq!(ar.status, 200);
    assert_eq!(br.status, 200);
    let ar: serde_json::Value = serde_json::from_slice(&ar.body).unwrap();
    let br: serde_json::Value = serde_json::from_slice(&br.body).unwrap();
    let a_folder = ar["roots"][0]["id"].as_str().unwrap();
    let b_folder = br["roots"][0]["id"].as_str().unwrap();
    assert_ne!(a_folder, b_folder);
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            &format!("/v1/folders/{a_folder}"),
            &[("Authorization", b.as_str())],
            b""
        )
        .await
        .status,
        403
    );
    let data = b"fixture HTTPS data";
    let digest = hex(&Sha256::digest(data));
    let header = |authorization: &str| {
        vec![
            ("Authorization", authorization.to_owned()),
            ("Content-Type", "application/octet-stream".to_owned()),
            ("X-HomeCloud-Folder", a_folder.to_owned()),
            ("X-HomeCloud-Label", "document.txt".to_owned()),
            ("X-HomeCloud-SHA256", digest.clone()),
        ]
    };
    let wrong = header(b.as_str());
    let wrong = wrong
        .iter()
        .map(|(k, v)| (*k, v.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        request(&trusted, addr, "POST", "/v1/upload", &wrong, data)
            .await
            .status,
        403
    );
    let good = header(a.as_str());
    let good = good
        .iter()
        .map(|(k, v)| (*k, v.as_str()))
        .collect::<Vec<_>>();
    let tamper = request(&trusted, addr, "POST", "/v1/upload", &good, b"wrong").await;
    assert_eq!(tamper.status, 409);
    let uploaded = request(&trusted, addr, "POST", "/v1/upload", &good, data).await;
    assert_eq!(uploaded.status, 201);
    let result: serde_json::Value = serde_json::from_slice(&uploaded.body).unwrap();
    let id = result["id"].as_str().unwrap().to_string();
    let path = format!("/v1/files/{id}");
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            &path,
            &[("Authorization", b.as_str())],
            b""
        )
        .await
        .status,
        403
    );
    let downloaded = request(
        &trusted,
        addr,
        "GET",
        &path,
        &[("Authorization", a.as_str())],
        b"",
    )
    .await;
    assert_eq!(downloaded.status, 200);
    assert_eq!(downloaded.body, data);
    // Metadata and actual data are separate authenticated requests. An
    // independent expectation is scoped to the current revision, not the
    // digest header of the same download response.
    let proof_path = format!("{path}/proof");
    let foreign = request(
        &trusted,
        addr,
        "GET",
        &proof_path,
        &[("Authorization", b.as_str())],
        b"",
    )
    .await;
    assert_eq!(foreign.status, 403);
    let meta = request(
        &trusted,
        addr,
        "GET",
        &proof_path,
        &[("Authorization", a.as_str())],
        b"",
    )
    .await;
    assert_eq!(meta.status, 200);
    let meta: serde_json::Value = serde_json::from_slice(&meta.body).unwrap();
    assert_eq!(meta["id"].as_str(), Some(id.as_str()));
    assert_eq!(meta["label"].as_str(), Some("document.txt"));
    assert_eq!(meta["sha256"].as_str(), Some(digest.as_str()));
    assert_eq!(meta["size"].as_u64(), Some(data.len() as u64));
    let revision = meta["revision"].as_u64().unwrap();
    let stale = format!("{path}/revision/{}", revision + 1);
    let exact = format!("{path}/revision/{revision}");
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            &stale,
            &[("Authorization", a.as_str())],
            b""
        )
        .await
        .status,
        403
    );
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            &exact,
            &[("Authorization", b.as_str())],
            b""
        )
        .await
        .status,
        403
    );
    for invalid in [
        "0".to_string(),
        format!("0{revision}"),
        "9007199254740992".to_string(),
    ] {
        let invalid = format!("{path}/revision/{invalid}");
        assert_eq!(
            request(
                &trusted,
                addr,
                "GET",
                &invalid,
                &[("Authorization", a.as_str())],
                b""
            )
            .await
            .status,
            403
        );
    }
    let checked = request(
        &trusted,
        addr,
        "GET",
        &exact,
        &[("Authorization", a.as_str())],
        b"",
    )
    .await;
    assert_eq!(checked.status, 200);
    assert_eq!(checked.body, data);
    assert_eq!(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/logout",
            &[("Authorization", a.as_str())],
            b""
        )
        .await
        .status,
        204
    );
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            &path,
            &[("Authorization", a.as_str())],
            b""
        )
        .await
        .status,
        403
    );
    for revoked_path in [&proof_path, &exact] {
        assert_eq!(
            request(
                &trusted,
                addr,
                "GET",
                revoked_path,
                &[("Authorization", a.as_str())],
                b""
            )
            .await
            .status,
            403
        );
    }
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    // Real persistent bytes after the server process lifetime. No stale token.
    let mut store = DurableService::reopen(&root).unwrap();
    let fresh = store
        .service()
        .login(&AccountId::new("fixture-a").unwrap(), PASSWORD_A.as_bytes())
        .unwrap();
    let mut bytes = Vec::new();
    store
        .service()
        .download(
            fresh.bearer(),
            &diskforge_domain::homecloud::contract::FileId::new(&id).unwrap(),
            &mut bytes,
        )
        .unwrap();
    assert_eq!(bytes, data);
}

// Shared, bounded lifecycle for the real optional service binary in its
// disposable fixture only. No command, address, PID or path from a renderer.
struct FixtureServiceChild {
    child: std::process::Child,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Drop for FixtureServiceChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl FixtureServiceChild {
    fn start(root: &Path, certificates: &Path) -> (Self, SocketAddr) {
        use std::{io::BufRead, process::Stdio, sync::mpsc};
        // Only the two sibling directories created by Fixture::dir.
        assert!(root.is_absolute() && certificates.is_absolute());
        assert_eq!(root.file_name().unwrap(), "store");
        assert_eq!(certificates.file_name().unwrap(), "certs");
        assert_eq!(root.parent(), certificates.parent());
        assert!(root
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("df-hc-https-"));
        for directory in [root, certificates] {
            let meta = fs::symlink_metadata(directory).unwrap();
            assert!(meta.is_dir() && !meta.file_type().is_symlink());
            assert_eq!(meta.permissions().mode() & 0o777, 0o700);
        }
        let mut guard = Self {
            child: Command::new(env!("CARGO_BIN_EXE_homecloud-service"))
                .arg("serve")
                .arg(root)
                .arg(certificates.join("server.pem"))
                .arg(certificates.join("server.key"))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
            reader: None,
        };
        let stdout = guard.child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        guard.reader = Some(std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let _ = sender.send(line);
            // Keep the child stdout pipe open until its graceful shutdown.
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
        }));
        let line = receiver
            .recv_timeout(Duration::from_secs(8))
            .expect("service must announce a loopback address");
        let address = line
            .trim()
            .strip_prefix("HomeCloud HTTPS loopback: https://")
            .unwrap()
            .parse::<SocketAddr>()
            .unwrap();
        assert_eq!(address.ip(), std::net::Ipv4Addr::LOCALHOST);
        assert_ne!(address.port(), 0);
        (guard, address)
    }

    async fn stop(&mut self) {
        assert!(self.child.try_wait().unwrap().is_none());
        // Signal only the exact child spawned by this fixture.
        let pid = rustix::process::Pid::from_raw(i32::try_from(self.child.id()).unwrap()).unwrap();
        rustix::process::kill_process(pid, rustix::process::Signal::INT).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(std::time::Instant::now() < deadline, "service did not stop");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        if let Some(reader) = self.reader.take() {
            reader.join().unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_service_binary_tls_and_explicit_private_key() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    drop(DurableService::initialize(&root).unwrap());

    // A symlink or world-readable key must refuse before creating a listener.
    let key = certificates.join("server.key");
    let alias = certificates.join("key-alias");
    std::os::unix::fs::symlink(&key, &alias).unwrap();
    let store = DurableService::reopen(&root).unwrap();
    assert!(
        LoopbackServer::bind(store, &certificates.join("server.pem"), &alias)
            .await
            .is_err()
    );
    fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
    let store = DurableService::reopen(&root).unwrap();
    assert!(
        LoopbackServer::bind(store, &certificates.join("server.pem"), &key)
            .await
            .is_err()
    );
    fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();

    let (mut child, address) = FixtureServiceChild::start(&root, &certificates);
    let trusted = connector(Some(&certificates.join("ca.pem")));
    assert_eq!(
        request(&trusted, address, "GET", "/v1/health", &[], b"")
            .await
            .status,
        200
    );
    assert!(DurableService::reopen(&root).is_err());
    child.stop().await;
    assert!(DurableService::reopen(&root).is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_service_restart_refuses_unrevoked_bearers_over_tls() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let a = AccountId::new("fixture-restart-a").unwrap();
    let b = AccountId::new("fixture-restart-b").unwrap();
    let mut store = DurableService::initialize(&root).unwrap();
    let folder_a = store
        .provision_account(
            &a,
            PASSWORD_A.as_bytes(),
            &DisplayName::new("RestartA").unwrap(),
            256,
        )
        .unwrap();
    let folder_b = store
        .provision_account(
            &b,
            PASSWORD_B.as_bytes(),
            &DisplayName::new("RestartB").unwrap(),
            256,
        )
        .unwrap();
    assert_ne!(folder_a, folder_b);
    drop(store);
    let trusted = connector(Some(&certificates.join("ca.pem")));
    let (mut first, first_addr) = FixtureServiceChild::start(&root, &certificates);
    let first_pid = first.child.id();
    let old_a = login(&trusted, first_addr, a.as_str(), PASSWORD_A).await;
    let old_b = login(&trusted, first_addr, b.as_str(), PASSWORD_B).await;
    assert!(old_a.as_str() != old_b.as_str());
    let path_a = format!("/v1/folders/{}", folder_a.as_str());
    let path_b = format!("/v1/folders/{}", folder_b.as_str());
    for (token, path) in [(&old_a, &path_a), (&old_b, &path_b)] {
        assert_eq!(
            request(
                &trusted,
                first_addr,
                "GET",
                path,
                &[("Authorization", token.as_str())],
                b"",
            )
            .await
            .status,
            200
        );
    }

    let data = b"fixture restart immutable";
    let digest = hex(&Sha256::digest(data));
    let posted = request(
        &trusted,
        first_addr,
        "POST",
        "/v1/upload",
        &[
            ("Authorization", old_a.as_str()),
            ("Content-Type", "application/octet-stream"),
            ("X-HomeCloud-Folder", folder_a.as_str()),
            ("X-HomeCloud-Label", "restart.txt"),
            ("X-HomeCloud-SHA256", &digest),
        ],
        data,
    )
    .await;
    assert_eq!(posted.status, 201);
    let uploaded: serde_json::Value = serde_json::from_slice(&posted.body).unwrap();
    let id = uploaded["id"].as_str().unwrap();
    let file = format!("/v1/files/{id}");
    let proof = format!("{file}/proof");
    let observed = request(
        &trusted,
        first_addr,
        "GET",
        &proof,
        &[("Authorization", old_a.as_str())],
        b"",
    )
    .await;
    assert_eq!(observed.status, 200);
    let observed: serde_json::Value = serde_json::from_slice(&observed.body).unwrap();
    assert_eq!(observed["sha256"].as_str(), Some(digest.as_str()));
    let checked = format!("{file}/revision/{}", observed["revision"].as_u64().unwrap());
    let accepted = request(
        &trusted,
        first_addr,
        "GET",
        &checked,
        &[("Authorization", old_a.as_str())],
        b"",
    )
    .await;
    assert_eq!(accepted.status, 200);
    assert_eq!(hex(&Sha256::digest(&accepted.body)), digest);
    assert_eq!(accepted.body, data);
    let denied = request(
        &trusted,
        first_addr,
        "GET",
        &file,
        &[("Authorization", old_b.as_str())],
        b"",
    )
    .await;
    assert_eq!(denied.status, 403);
    assert!(denied.body.is_empty());

    // Do not logout either bearer. Stop the actual first process and
    // verify its one immutable blob before starting another process.
    first.stop().await;
    let check_blob = || {
        let entries: Vec<_> = fs::read_dir(root.join("blobs"))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        let meta = fs::symlink_metadata(entry.path()).unwrap();
        assert!(meta.is_file() && !meta.file_type().is_symlink());
        assert_eq!(meta.len(), data.len() as u64);
        let actual = fs::read(entry.path()).unwrap();
        assert_eq!(hex(&Sha256::digest(&actual)), digest);
        assert_eq!(actual, data);
    };
    check_blob();

    let (mut second, second_addr) = FixtureServiceChild::start(&root, &certificates);
    assert_ne!(second.child.id(), first_pid);
    // Raw requests bypass typed-client cache/Offline checks. A stale
    // token must fail even against its own previously authorized root.
    for (token, own_path) in [(&old_a, &path_a), (&old_b, &path_b)] {
        for path in ["/v1/roots", own_path, &proof, &file, &checked] {
            let denied = request(
                &trusted,
                second_addr,
                "GET",
                path,
                &[("Authorization", token.as_str())],
                b"",
            )
            .await;
            assert_eq!(denied.status, 403);
            assert!(denied.body.is_empty());
            assert!(!denied
                .headers
                .to_ascii_lowercase()
                .contains("x-homecloud-sha256:"));
        }
    }

    let fresh_a = login(&trusted, second_addr, a.as_str(), PASSWORD_A).await;
    let fresh_b = login(&trusted, second_addr, b.as_str(), PASSWORD_B).await;
    assert!(fresh_a.as_str() != old_a.as_str());
    assert!(fresh_b.as_str() != old_b.as_str());
    for (token, own_path) in [(&fresh_a, &path_a), (&fresh_b, &path_b)] {
        let allowed = request(
            &trusted,
            second_addr,
            "GET",
            own_path,
            &[("Authorization", token.as_str())],
            b"",
        )
        .await;
        assert_eq!(allowed.status, 200);
    }
    for path in [&path_a, &proof, &file, &checked] {
        let denied = request(
            &trusted,
            second_addr,
            "GET",
            path,
            &[("Authorization", fresh_b.as_str())],
            b"",
        )
        .await;
        assert_eq!(denied.status, 403);
        assert!(denied.body.is_empty());
    }
    let accepted = request(
        &trusted,
        second_addr,
        "GET",
        &checked,
        &[("Authorization", fresh_a.as_str())],
        b"",
    )
    .await;
    assert_eq!(accepted.status, 200);
    assert_eq!(hex(&Sha256::digest(&accepted.body)), digest);
    assert_eq!(accepted.body, data);
    second.stop().await;
    check_blob();
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typed_client_real_tls_scope_quota_logout_offline_readonly() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    use diskforge_domain::homecloud::contract::{FileId, FolderId};
    use diskforge_homecloud::remote_client::{ClientError, HomeCloudClient};
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let unrelated = Fixture::new();
    let wrong_certificates = certs(&unrelated);
    let mut store = DurableService::initialize(&root).unwrap();
    let a = AccountId::new("fixture-a").unwrap();
    let b = AccountId::new("fixture-b").unwrap();
    for (account, pw) in [(&a, PASSWORD_A), (&b, PASSWORD_B)] {
        store
            .provision_account(
                account,
                pw.as_bytes(),
                &DisplayName::new(account.as_str()).unwrap(),
                3,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let wrong_ca = fs::read(wrong_certificates.join("ca.pem")).unwrap();
    let mut wrong = HomeCloudClient::new(address, &wrong_ca, true).unwrap();
    assert_eq!(wrong.health().await, Err(ClientError::Trust));
    assert!(!wrong.has_session());
    assert!(matches!(
        HomeCloudClient::new(address, &ca, false),
        Err(ClientError::Refused)
    ));
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    client.health().await.unwrap();
    assert_eq!(
        client.login(&a, PASSWORD_B.as_bytes()).await,
        Err(ClientError::Refused)
    );
    assert!(!client.has_session());
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    let root_a = client.roots().await.unwrap()[0].id.clone();
    assert!(client.files(&root_a).await.unwrap().is_empty());
    assert_eq!(
        client
            .files(&FolderId::new("unknown-fixture").unwrap())
            .await,
        Err(ClientError::Refused)
    );
    assert!(FolderId::new("../private").is_err());
    let mut client_b = HomeCloudClient::new(address, &ca, true).unwrap();
    client_b.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    let root_b = client_b.roots().await.unwrap()[0].id.clone();
    assert_ne!(root_a, root_b);
    assert_eq!(client_b.files(&root_a).await, Err(ClientError::Refused));
    // Keep this historical read-only regression independent: the raw fixture
    // transport provisions content and tests the server quota separately.
    // The explicit typed upload has its own integration test below.
    let trusted = connector(Some(&certificates.join("ca.pem")));
    let auth = login(&trusted, address, a.as_str(), PASSWORD_A).await;
    let data = b"abc";
    let digest = hex(&Sha256::digest(data));
    let ok = request(
        &trusted,
        address,
        "POST",
        "/v1/upload",
        &[
            ("Authorization", auth.as_str()),
            ("Content-Type", "application/octet-stream"),
            ("X-HomeCloud-Folder", root_a.as_str()),
            ("X-HomeCloud-Label", "document.txt"),
            ("X-HomeCloud-SHA256", &digest),
        ],
        data,
    )
    .await;
    assert_eq!(ok.status, 201);
    let extra = hex(&Sha256::digest(b"x"));
    let quota = request(
        &trusted,
        address,
        "POST",
        "/v1/upload",
        &[
            ("Authorization", auth.as_str()),
            ("Content-Type", "application/octet-stream"),
            ("X-HomeCloud-Folder", root_a.as_str()),
            ("X-HomeCloud-Label", "too-many.txt"),
            ("X-HomeCloud-SHA256", &extra),
        ],
        b"x",
    )
    .await;
    assert_eq!(quota.status, 413);
    let raw: serde_json::Value = serde_json::from_slice(&ok.body).unwrap();
    let id = FileId::new(raw["id"].as_str().unwrap()).unwrap();
    let files = client.files(&root_a).await.unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, id);
    assert_eq!(files[0].size_bytes, Some(3));
    assert!(matches!(
        client_b.download(&id).await,
        Err(ClientError::Refused)
    ));
    let download = client.download(&id).await.unwrap();
    assert_eq!(&download.bytes[..], data);
    assert_eq!(download.digest.as_str(), digest);
    assert_eq!(download.independent_source_digest().as_str(), digest);
    assert_eq!(download.observed_file(), &id);
    assert_eq!(download.observed_label().as_str(), files[0].label.as_str());
    assert!(download.observed_revision() > 0);
    client.disconnect().await.unwrap();
    assert!(!client.has_session());
    assert!(matches!(
        client.download(&id).await,
        Err(ClientError::Refused)
    ));
    // A disconnected client has no cached listing authority. Re-login explicit.
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    assert!(matches!(
        client.download(&id).await,
        Err(ClientError::Refused)
    ));
    client.roots().await.unwrap();
    client.files(&root_a).await.unwrap();
    // Server stops: the next real request fails offline and invalidates local state.
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(matches!(
        client.download(&id).await,
        Err(ClientError::Offline)
    ));
    assert!(!client.has_session());
    assert!(matches!(
        client_b.disconnect().await,
        Err(ClientError::Offline)
    ));
    assert!(!client_b.has_session());
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explorer_bridge_real_tls_read_only_snapshot_scope() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    use diskforge_homecloud::{
        explorer_bridge::{ExplorerAccess, ExplorerError, ExplorerKind, HomeCloudExplorer},
        remote_client::HomeCloudClient,
    };
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let mut store = DurableService::initialize(&root).unwrap();
    let a = AccountId::new("fixture-a").unwrap();
    let b = AccountId::new("fixture-b").unwrap();
    for (account, pw) in [(&a, PASSWORD_A), (&b, PASSWORD_B)] {
        store
            .provision_account(
                account,
                pw.as_bytes(),
                &DisplayName::new(if account == &a {
                    "Espace-A"
                } else {
                    "Espace-B"
                })
                .unwrap(),
                10,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    assert!(matches!(
        HomeCloudExplorer::from_authenticated(HomeCloudClient::new(address, &ca, true).unwrap()),
        Err(ExplorerError::Disconnected)
    ));
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    let root_a = client.roots().await.unwrap()[0].id.clone();
    let mut client_b = HomeCloudClient::new(address, &ca, true).unwrap();
    client_b.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    let root_b = client_b.roots().await.unwrap()[0].id.clone();
    let trusted = connector(Some(&certificates.join("ca.pem")));
    let auth = login(&trusted, address, a.as_str(), PASSWORD_A).await;
    let data = b"abc";
    let digest = hex(&Sha256::digest(data));
    let result = request(
        &trusted,
        address,
        "POST",
        "/v1/upload",
        &[
            ("Authorization", auth.as_str()),
            ("Content-Type", "application/octet-stream"),
            ("X-HomeCloud-Folder", root_a.as_str()),
            ("X-HomeCloud-Label", "document.txt"),
            ("X-HomeCloud-SHA256", &digest),
        ],
        data,
    )
    .await;
    assert_eq!(result.status, 201);
    let file_id = serde_json::from_slice::<serde_json::Value>(&result.body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let mut first = HomeCloudExplorer::from_authenticated(client).unwrap();
    let mut second = HomeCloudExplorer::from_authenticated(client_b).unwrap();
    let old = first.roots().await.unwrap();
    let other = second.roots().await.unwrap();
    assert_ne!(old.revision, other.revision);
    assert_eq!(old.access, ExplorerAccess::ReadOnly);
    assert_eq!(old.entries.len(), 1);
    assert_eq!(old.entries[0].kind, ExplorerKind::Root);
    let serialized = serde_json::to_string(&old).unwrap();
    assert!(!serialized.contains(root_a.as_str()) && !serialized.contains(root_b.as_str()));
    assert!(!serialized.contains("token") && !serialized.contains("password"));
    assert_eq!(
        second.open_root(&old.revision, 0).await,
        Err(ExplorerError::Stale)
    );
    assert_eq!(
        second.open_root(&other.revision, 0).await,
        Err(ExplorerError::Stale)
    );
    let other = second.roots().await.unwrap();
    assert!(second
        .open_root(&other.revision, 0)
        .await
        .unwrap()
        .entries
        .is_empty());
    let current = first.roots().await.unwrap();
    assert_ne!(current.revision, old.revision);
    assert_eq!(
        first.open_root(&old.revision, 0).await,
        Err(ExplorerError::Stale)
    );
    let current = first.roots().await.unwrap();
    assert_eq!(
        first.open_root(&current.revision, 128).await,
        Err(ExplorerError::Refused)
    );
    let current = first.roots().await.unwrap();
    let page = first.open_root(&current.revision, 0).await.unwrap();
    assert_eq!(page.access, ExplorerAccess::ReadOnly);
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].kind, ExplorerKind::File);
    assert_eq!(page.entries[0].label, "document.txt");
    assert_eq!(page.entries[0].size_bytes, Some(3));
    assert!(!serde_json::to_string(&page).unwrap().contains(&file_id));
    assert_eq!(
        first.open_root(&current.revision, 0).await,
        Err(ExplorerError::Stale)
    );
    second.disconnect().await.unwrap();
    let current = first.roots().await.unwrap();
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(
        first.open_root(&current.revision, 0).await,
        Err(ExplorerError::Offline)
    );
    assert!(!first.has_session());
    assert_eq!(first.roots().await, Err(ExplorerError::Disconnected));
    first.disconnect().await.unwrap();
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn desktop_session_real_tls_never_displays_stale_catalogue() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    use diskforge_homecloud::{
        desktop_session::{DesktopSession, SessionStatus},
        explorer_bridge::HomeCloudExplorer,
        remote_client::HomeCloudClient,
    };
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let mut store = DurableService::initialize(&root).unwrap();
    let a = AccountId::new("fixture-a").unwrap();
    let b = AccountId::new("fixture-b").unwrap();
    for (account, pw) in [(&a, PASSWORD_A), (&b, PASSWORD_B)] {
        store
            .provision_account(
                account,
                pw.as_bytes(),
                &DisplayName::new(account.as_str()).unwrap(),
                10,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    let mut first =
        DesktopSession::from_authenticated(HomeCloudExplorer::from_authenticated(client).unwrap())
            .unwrap();
    assert_eq!(first.view().status, SessionStatus::Authenticated);
    assert!(first.view().page.is_none());
    let initial = first.roots().await.clone();
    assert_eq!(initial.status, SessionStatus::ReadOnly);
    let initial = initial.page.unwrap();
    assert_eq!(initial.entries.len(), 1);
    let current = first.roots().await.page.clone().unwrap();
    assert_ne!(initial.revision, current.revision);
    let refused = first.open_root(&initial.revision, 0).await;
    assert_eq!(refused.status, SessionStatus::RequestRefused);
    assert!(refused.page.is_none());
    assert!(first.open_root(&current.revision, 0).await.page.is_none());
    let refreshed = first.roots().await.page.clone().unwrap();
    let listing = first.open_root(&refreshed.revision, 0).await;
    assert_eq!(listing.status, SessionStatus::ReadOnly);
    assert!(listing.page.as_ref().unwrap().entries.is_empty());
    assert!(!serde_json::to_string(listing).unwrap().contains(PASSWORD_A));

    let mut client_b = HomeCloudClient::new(address, &ca, true).unwrap();
    client_b.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    let mut other = DesktopSession::from_authenticated(
        HomeCloudExplorer::from_authenticated(client_b).unwrap(),
    )
    .unwrap();
    assert_eq!(other.roots().await.status, SessionStatus::ReadOnly);
    let logout = other.disconnect().await;
    assert_eq!(logout.status, SessionStatus::Disconnected);
    assert!(logout.page.is_none());
    assert_eq!(other.roots().await.status, SessionStatus::Disconnected);
    let current = first.roots().await.page.clone().unwrap();
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    let offline = first.open_root(&current.revision, 0).await;
    assert_eq!(offline.status, SessionStatus::Offline);
    assert!(offline.page.is_none());
    assert_eq!(first.roots().await.status, SessionStatus::Offline);
    assert!(first.view().page.is_none());
}

/// DFU-032 (#195): real authenticated TLS transfer and recovery of immutable
/// fixture bytes. The two version/restore administrative actions are direct
/// service calls while the listener is stopped, not fictitious HTTP routes.
#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_backup_rehearsal_verified_restore_retention_and_refusal() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    use diskforge_domain::homecloud::contract::FileId;
    use diskforge_homecloud::{
        metadata::OrganizationError,
        remote_client::{ClientError, HomeCloudClient, VerifiedDownload},
        storage_service::StorageError,
    };
    use std::{io::Write, os::unix::fs::OpenOptionsExt};

    // Test-only writer. The exact synthetic path lives inside a new private
    // target directory outside the server store. No arbitrary path or fallback.
    fn persist_fixture(path: &Path, download: &VerifiedDownload) -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(&download.bytes)?;
        file.sync_all()
    }

    let fixture = Fixture::new();
    let source_dir = fixture.dir("source");
    let target_dir = fixture.dir("recovered");
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let source = source_dir.join("document.txt");
    let target = target_dir.join("restored.txt");
    let occupied = target_dir.join("occupied.txt");
    let v1 = b"fixture revision one";
    let v2 = b"fixture revision two (changed)";
    let h1 = hex(&Sha256::digest(v1));
    let h2 = hex(&Sha256::digest(v2));
    fs::write(&source, v1).unwrap();
    fs::write(&occupied, b"preserve this target").unwrap();

    let a = AccountId::new("fixture-a").unwrap();
    let b = AccountId::new("fixture-b").unwrap();
    let mut store = DurableService::initialize(&root).unwrap();
    let original_folder = store
        .provision_account(
            &a,
            PASSWORD_A.as_bytes(),
            &DisplayName::new("Original").unwrap(),
            256,
        )
        .unwrap();
    store
        .provision_account(
            &b,
            PASSWORD_B.as_bytes(),
            &DisplayName::new("Foreign").unwrap(),
            256,
        )
        .unwrap();

    let trusted = connector(Some(&certificates.join("ca.pem")));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    assert_eq!(address.ip(), std::net::Ipv4Addr::LOCALHOST);
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let authorization = login(&trusted, address, a.as_str(), PASSWORD_A).await;
    let original_bytes = fs::read(&source).unwrap();
    let posted = request(
        &trusted,
        address,
        "POST",
        "/v1/upload",
        &[
            ("Authorization", authorization.as_str()),
            ("Content-Type", "application/octet-stream"),
            ("X-HomeCloud-Folder", original_folder.as_str()),
            ("X-HomeCloud-Label", "document.txt"),
            ("X-HomeCloud-SHA256", &h1),
        ],
        &original_bytes,
    )
    .await;
    assert_eq!(posted.status, 201);
    let id = FileId::new(
        serde_json::from_slice::<serde_json::Value>(&posted.body).unwrap()["id"]
            .as_str()
            .unwrap(),
    )
    .unwrap();

    let mut first = HomeCloudClient::new(address, &ca, true).unwrap();
    first.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    first.roots().await.unwrap();
    first.files(&original_folder).await.unwrap();
    let first_bytes = first.download(&id).await.unwrap();
    assert_eq!(&first_bytes.bytes[..], v1);
    assert_eq!(first_bytes.digest.as_str(), h1);
    drop(first_bytes);
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(matches!(
        first.download(&id).await,
        Err(ClientError::Offline)
    ));
    assert!(!first.has_session());
    assert!(!target.exists());

    // No HTTP version route exists. Use the actual durable service, with a
    // fresh authenticated session, then shut it down again before TLS reopen.
    let mut store = DurableService::reopen(&root).unwrap();
    let token = store.service().login(&a, PASSWORD_A.as_bytes()).unwrap();
    let foreign = store.service().login(&b, PASSWORD_B.as_bytes()).unwrap();
    let service = store.service();
    let observed = service.observe_file(token.bearer(), &id).unwrap();
    assert_eq!(
        service.begin_version_upload(
            foreign.bearer(),
            &id,
            observed.revision,
            v2.len() as u64,
            &h2
        ),
        Err(StorageError::Refused)
    );
    let staged = service
        .begin_version_upload(token.bearer(), &id, observed.revision, v2.len() as u64, &h2)
        .unwrap();
    service
        .append_upload(
            token.bearer(),
            &staged.reference,
            0,
            &staged.prefix_sha256,
            &mut &v2[..],
        )
        .unwrap();
    assert_eq!(
        service
            .finish_upload(token.bearer(), &staged.reference)
            .unwrap()
            .file,
        id
    );
    let versions = service.list_versions(token.bearer(), &id).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(!versions[0].current && versions[1].current);
    let old = versions[0].id.clone();
    let new = versions[1].id.clone();
    drop(store);

    // Independent TLS session observes and retrieves the new revision.
    let store = DurableService::reopen(&root).unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let mut second = HomeCloudClient::new(address, &ca, true).unwrap();
    second.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    second.roots().await.unwrap();
    second.files(&original_folder).await.unwrap();
    let latest = second.download(&id).await.unwrap();
    assert_eq!(&latest.bytes[..], v2);
    assert_eq!(latest.digest.as_str(), h2);
    second.disconnect().await.unwrap();
    assert!(matches!(
        second.download(&id).await,
        Err(ClientError::Refused)
    ));
    drop(latest);
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();

    // Explicit, confirmed logical trash + restoration of the old version.
    // The existing service moves metadata to a distinct chosen root; it
    // never deletes either immutable blob. No auto-delete or retention job.
    let mut store = DurableService::reopen(&root).unwrap();
    let token = store.service().login(&a, PASSWORD_A.as_bytes()).unwrap();
    let foreign = store.service().login(&b, PASSWORD_B.as_bytes()).unwrap();
    let service = store.service();
    let before = service.observe_file(token.bearer(), &id).unwrap();
    let recovery_folder = service
        .create_folder(token.bearer(), None, "Recovery")
        .unwrap()
        .id;
    assert_ne!(before.folder, recovery_folder);
    assert_eq!(
        service.trash_file(token.bearer(), &id, before.revision, false),
        Err(OrganizationError::Refused)
    );
    let trash = service
        .trash_file(token.bearer(), &id, before.revision, true)
        .unwrap();
    assert_eq!(
        service.restore_trash(
            token.bearer(),
            &id,
            trash.file.revision,
            &old,
            &recovery_folder,
            "restored.txt",
            false
        ),
        Err(OrganizationError::Refused)
    );
    assert_eq!(
        service.restore_trash(
            foreign.bearer(),
            &id,
            trash.file.revision,
            &old,
            &recovery_folder,
            "restored.txt",
            true
        ),
        Err(OrganizationError::Refused)
    );
    let restored = service
        .restore_trash(
            token.bearer(),
            &id,
            trash.file.revision,
            &old,
            &recovery_folder,
            "restored.txt",
            true,
        )
        .unwrap();
    assert_eq!(restored.folder, recovery_folder);
    let retained = service.list_versions(token.bearer(), &id).unwrap();
    assert_eq!(retained.len(), 2);
    assert_eq!(retained[0].id, old);
    assert_eq!(retained[1].id, new);
    assert!(retained[0].current && !retained[1].current);
    drop(store);

    // Real remote download using the exact typed observed ID. Old and new
    // bytes are physically retained in the private fixture store.
    let store = DurableService::reopen(&root).unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    client.roots().await.unwrap();
    assert!(client.files(&original_folder).await.unwrap().is_empty());
    assert_eq!(client.files(&recovery_folder).await.unwrap()[0].id, id);
    let mut unauthorized = HomeCloudClient::new(address, &ca, true).unwrap();
    unauthorized.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    unauthorized.roots().await.unwrap();
    assert!(matches!(
        unauthorized.files(&recovery_folder).await,
        Err(ClientError::Refused)
    ));
    assert!(matches!(
        unauthorized.download(&id).await,
        Err(ClientError::Refused)
    ));
    let download = client.download(&id).await.unwrap();
    assert_eq!(download.digest.as_str(), h1);
    assert_eq!(&download.bytes[..], v1);
    assert_eq!(
        persist_fixture(&occupied, &download).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&occupied).unwrap(), b"preserve this target");
    persist_fixture(&target, &download).unwrap();
    let restored_bytes = fs::read(&target).unwrap();
    assert_eq!(hex(&Sha256::digest(&restored_bytes)), h1);
    assert_eq!(restored_bytes, v1);
    assert_eq!(fs::read(&source).unwrap(), v1);
    client.disconnect().await.unwrap();
    assert!(matches!(
        client.download(&id).await,
        Err(ClientError::Refused)
    ));
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();

    let mut blobs: Vec<_> = fs::read_dir(root.join("blobs"))
        .unwrap()
        .map(|e| fs::read(e.unwrap().path()).unwrap())
        .collect();
    blobs.sort();
    let mut expected = vec![v1.to_vec(), v2.to_vec()];
    expected.sort();
    assert_eq!(blobs, expected);
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typed_client_real_tls_explicit_upload_roundtrip_scope_and_uncertainty() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    use diskforge_homecloud::remote_client::{
        ClientError, HomeCloudClient, PreparedUpload, UploadError,
    };
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let mut store = DurableService::initialize(&root).unwrap();
    let a = AccountId::new("fixture-upload-a").unwrap();
    let b = AccountId::new("fixture-upload-b").unwrap();
    for (account, pw) in [(&a, PASSWORD_A), (&b, PASSWORD_B)] {
        store
            .provision_account(
                account,
                pw.as_bytes(),
                &DisplayName::new(account.as_str()).unwrap(),
                3,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    let mut other = HomeCloudClient::new(address, &ca, true).unwrap();
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    other.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    let root_a = client.roots().await.unwrap()[0].id.clone();
    let root_b = other.roots().await.unwrap()[0].id.clone();
    assert_ne!(root_a, root_b);
    let payload = |data: &[u8]| {
        let digest =
            diskforge_domain::syncforge::sync_contract::Digest::new(&hex(&Sha256::digest(data)))
                .unwrap();
        PreparedUpload::from_verified_bytes(Zeroizing::new(data.to_vec()), digest).unwrap()
    };
    let label = DisplayName::new("document.txt").unwrap();
    let refused = UploadError::Rejected(ClientError::Refused);
    // Root ID alone is insufficient. Neither current list nor transfer
    // approval can be synthesized from a foreign account's opaque ID.
    assert_eq!(
        client.upload_new(&root_a, &label, payload(b"abc")).await,
        Err(refused)
    );
    assert!(client.files(&root_a).await.unwrap().is_empty());
    assert!(other.files(&root_b).await.unwrap().is_empty());
    assert_eq!(
        other.upload_new(&root_a, &label, payload(b"abc")).await,
        Err(refused)
    );
    assert!(DisplayName::new("../private.txt").is_err());
    let original = b"abc";
    let independent = hex(&Sha256::digest(original));
    // The test uses only the typed client to upload the payload, not the
    // earlier raw HTTP provisioning helper.
    let receipt = client
        .upload_new(&root_a, &label, payload(original))
        .await
        .unwrap();
    assert_eq!(receipt.size_bytes, 3);
    assert_eq!(receipt.source_digest.as_str(), independent);
    assert!(matches!(
        client.download(&receipt.id).await,
        Err(ClientError::Refused)
    ));
    assert_eq!(
        client.upload_new(&root_a, &label, payload(original)).await,
        Err(refused),
        "old folder observation was consumed"
    );
    let files = client.files(&root_a).await.unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, receipt.id);
    assert_eq!(files[0].label, label);
    assert_eq!(files[0].size_bytes, Some(3));
    assert!(matches!(
        other.download(&receipt.id).await,
        Err(ClientError::Refused)
    ));
    let download = client.download(&receipt.id).await.unwrap();
    assert_eq!(&download.bytes[..], original);
    assert_eq!(download.digest.as_str(), independent);
    assert_eq!(
        hex(&Sha256::digest(&*download.bytes)),
        independent,
        "roundtrip hash matches the independent original"
    );
    let collision = DisplayName::new("DOCUMENT.txt").unwrap();
    assert_eq!(
        client.upload_new(&root_a, &collision, payload(b"x")).await,
        Err(refused)
    );
    let extra = DisplayName::new("too-many.txt").unwrap();
    assert_eq!(
        client.upload_new(&root_a, &extra, payload(b"x")).await,
        Err(UploadError::Rejected(ClientError::Limit))
    );
    assert!(!client.has_session());
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    client.roots().await.unwrap();
    assert_eq!(client.files(&root_a).await.unwrap().len(), 1);
    assert!(other.files(&root_b).await.unwrap().is_empty());
    // Lost transport is not proof of rollback. No automatic replay; a
    // later explicit login/list must establish fresh authority.
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(
        other.upload_new(&root_b, &label, payload(b"abc")).await,
        Err(UploadError::OutcomeUnconfirmed)
    );
    assert!(!other.has_session());
    assert_eq!(
        other.upload_new(&root_b, &label, payload(b"abc")).await,
        Err(refused)
    );
    let mut reopened = DurableService::reopen(&root).unwrap();
    let token = reopened.service().login(&a, PASSWORD_A.as_bytes()).unwrap();
    let mut restored = Vec::new();
    reopened
        .service()
        .download(token.bearer(), &receipt.id, &mut restored)
        .unwrap();
    assert_eq!(restored, original);
    assert_eq!(hex(&Sha256::digest(&restored)), independent);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_https_admission_counts_before_body_and_ignores_spoofed_peer() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let mut store = DurableService::initialize(&root).unwrap();
    store
        .provision_account(
            &AccountId::new("fixture-a").unwrap(),
            PASSWORD_A.as_bytes(),
            &DisplayName::new("fixture-a").unwrap(),
            256,
        )
        .unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let addr = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let trusted = connector(Some(&certificates.join("ca.pem")));
    for n in 1..=3 {
        let spoof = format!("192.0.2.{n}");
        let forwarded = format!("for={spoof}");
        let reply = request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[
                ("Content-Type", "application/json"),
                ("Forwarded", &forwarded),
                ("X-Forwarded-For", &spoof),
            ],
            b"not-json",
        )
        .await;
        assert_eq!(reply.status, 400);
    }
    let large = request(
        &trusted,
        addr,
        "POST",
        "/v1/login",
        &[("Content-Type", "application/json")],
        &vec![b'a'; 513],
    )
    .await;
    assert_eq!(large.status, 413);
    let bad = serde_json::to_vec(&serde_json::json!({"account":"fixture-a","password":PASSWORD_B}))
        .unwrap();
    assert_eq!(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[("Content-Type", "application/json")],
            &bad
        )
        .await
        .status,
        401
    );
    let token = login(&trusted, addr, "fixture-a", PASSWORD_A).await;
    let assert_limited = |reply: Reply| {
        assert_eq!(reply.status, 429);
        let headers = reply.headers.to_ascii_lowercase();
        assert!(headers.lines().any(|line| line == "retry-after: 60"));
        assert!(headers
            .lines()
            .any(|line| line == "cache-control: no-store"));
        assert!(reply.body.is_empty());
    };
    assert_limited(
        request(
            &trusted,
            addr,
            "POST",
            "/v1/login",
            &[
                ("Content-Type", "application/json"),
                ("Forwarded", "for=192.0.2.222"),
                ("X-Forwarded-For", "192.0.2.221"),
            ],
            &bad,
        )
        .await,
    );
    // Send only headers declaring a permitted-size body, and keep the TLS
    // write side open. A handler-level limiter would wait for Bytes (or the
    // 15-second request timeout). The boundary must reject before any body
    // byte arrives, without trusting the spoofed address.
    let mut withheld = tls_connect(&trusted, addr, "127.0.0.1").await.unwrap();
    withheld.write_all(format!(
        "POST /v1/login HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: 128\r\nForwarded: for=192.0.2.240\r\nX-Forwarded-For: 192.0.2.241\r\n\r\n"
    ).as_bytes()).await.unwrap();
    withheld.flush().await.unwrap();
    let reply = timeout(Duration::from_secs(8), read_reply(withheld))
        .await
        .expect("admission must not wait for withheld body");
    assert_limited(reply);
    // Authentication and content windows are independent; even an unknown
    // route and unauthenticated health call consume the content budget.
    assert_eq!(
        request(
            &trusted,
            addr,
            "GET",
            "/v1/roots",
            &[("Authorization", token.as_str())],
            b""
        )
        .await
        .status,
        200
    );
    assert_eq!(
        request(&trusted, addr, "GET", "/unknown", &[], b"")
            .await
            .status,
        404
    );
    for _ in 2..120 {
        assert_eq!(
            request(&trusted, addr, "GET", "/v1/health", &[], b"")
                .await
                .status,
            200
        );
    }
    assert_limited(
        request(
            &trusted,
            addr,
            "GET",
            "/v1/roots",
            &[
                ("Authorization", token.as_str()),
                ("X-Forwarded-For", "192.0.2.123"),
            ],
            b"",
        )
        .await,
    );
    assert!(tx.send(()).is_ok());
    task.await.unwrap().unwrap();
}

#[cfg(feature = "loopback-client")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typed_reader_upload_tls_bounds_eof_hash_cancel_and_acl() {
    use diskforge_domain::syncforge::sync_contract::Digest as SourceDigest;
    use diskforge_homecloud::remote_client::{
        ClientError, HomeCloudClient, PreparedUpload, UploadError, MAX_UPLOAD_BYTES,
    };
    use std::{
        pin::Pin,
        task::{Context, Poll},
    };
    use tokio::io::{AsyncRead, ReadBuf};

    // A genuinely incremental fixture source, including short reads and a
    // pending source that never reaches EOF. It opens no ambient path.
    struct Reader {
        bytes: Vec<u8>,
        offset: usize,
        stall: Option<oneshot::Sender<()>>,
        pending: bool,
    }
    impl AsyncRead for Reader {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            out: &mut ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            assert!(out.remaining() <= 64 * 1024, "bounded reader request");
            if self.pending {
                return Poll::Pending;
            }
            if self.offset >= 64 * 1024 && self.stall.is_some() {
                self.pending = true;
                self.stall.take().unwrap().send(()).unwrap();
                return Poll::Pending;
            }
            let end = (self.offset + out.remaining().min(17_017)).min(self.bytes.len());
            out.put_slice(&self.bytes[self.offset..end]);
            self.offset = end;
            Poll::Ready(Ok(()))
        }
    }
    let reader = |bytes, stall| Reader {
        bytes,
        offset: 0,
        stall,
        pending: false,
    };
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let bytes: Vec<u8> = (0..196_625usize).map(|i| (i % 251) as u8).collect();
    let size = bytes.len() as u64;
    let digest = SourceDigest::new(&hex(&Sha256::digest(&bytes))).unwrap();
    let wrong = SourceDigest::new(&hex(&Sha256::digest(b"independently wrong"))).unwrap();
    let a = AccountId::new("fixture-reader-a").unwrap();
    let b = AccountId::new("fixture-reader-b").unwrap();
    let mut store = DurableService::initialize(&root).unwrap();
    for (account, pw) in [(&a, PASSWORD_A), (&b, PASSWORD_B)] {
        store
            .provision_account(
                account,
                pw.as_bytes(),
                &DisplayName::new(account.as_str()).unwrap(),
                size,
            )
            .unwrap();
    }
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let ca = fs::read(certificates.join("ca.pem")).unwrap();
    let mut client = HomeCloudClient::new(address, &ca, true).unwrap();
    let mut other = HomeCloudClient::new(address, &ca, true).unwrap();
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    other.login(&b, PASSWORD_B.as_bytes()).await.unwrap();
    let root_a = client.roots().await.unwrap()[0].id.clone();
    let root_b = other.roots().await.unwrap()[0].id.clone();
    let label = DisplayName::new("stream.bin").unwrap();
    let payload =
        |data, expected| PreparedUpload::from_reader(reader(data, None), size, expected).unwrap();
    assert!(matches!(
        PreparedUpload::from_reader(
            tokio::io::empty(),
            (MAX_UPLOAD_BYTES + 1) as u64,
            digest.clone()
        ),
        Err(ClientError::Limit)
    ));
    assert_eq!(
        client
            .upload_new(&root_a, &label, payload(bytes.clone(), digest.clone()))
            .await,
        Err(UploadError::Rejected(ClientError::Refused))
    );
    assert!(client.files(&root_a).await.unwrap().is_empty());
    assert!(other.files(&root_b).await.unwrap().is_empty());
    assert_eq!(
        other
            .upload_new(&root_a, &label, payload(bytes.clone(), digest.clone()))
            .await,
        Err(UploadError::Rejected(ClientError::Refused))
    );
    // Three failures, each before the final Content-Length byte. Reconnect
    // explicitly; no staged named file, metadata or quota may remain.
    let mut extra = bytes.clone();
    extra.push(0);
    for (data, hash) in [
        (bytes[..bytes.len() - 1].to_vec(), digest.clone()),
        (extra, digest.clone()),
        (bytes.clone(), wrong),
    ] {
        assert_eq!(
            client
                .upload_new(&root_a, &label, payload(data, hash))
                .await,
            Err(UploadError::OutcomeUnconfirmed)
        );
        assert!(!client.has_session());
        // Observe worker release without spending another auth attempt.
        for attempt in 0..50 {
            match other.files(&root_b).await {
                Ok(files) => {
                    assert!(files.is_empty());
                    break;
                }
                Err(ClientError::Busy) if attempt < 49 => {
                    tokio::time::sleep(Duration::from_millis(20)).await
                }
                other => panic!("expected idle worker, got {other:?}"),
            }
        }
        assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 0);
        client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
        client.roots().await.unwrap();
        assert!(client.files(&root_a).await.unwrap().is_empty());
    }
    let (reached, stopped) = oneshot::channel();
    let payload =
        PreparedUpload::from_reader(reader(bytes.clone(), Some(reached)), size, digest.clone())
            .unwrap();
    let mut operation = Box::pin(client.upload_new(&root_a, &label, payload));
    tokio::select! {
        result = &mut operation => panic!("unexpected early result {result:?}"),
        reached = timeout(Duration::from_secs(5), stopped) => reached.unwrap().unwrap(),
    }
    drop(operation);
    assert!(!client.has_session());
    for attempt in 0..50 {
        match other.files(&root_b).await {
            Ok(files) => {
                assert!(files.is_empty());
                break;
            }
            Err(ClientError::Busy) if attempt < 49 => {
                tokio::time::sleep(Duration::from_millis(20)).await
            }
            other => panic!("expected idle worker, got {other:?}"),
        }
    }
    assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 0);
    client.login(&a, PASSWORD_A.as_bytes()).await.unwrap();
    client.roots().await.unwrap();
    assert!(client.files(&root_a).await.unwrap().is_empty());
    let committed =
        PreparedUpload::from_reader(reader(bytes.clone(), None), size, digest.clone()).unwrap();
    let receipt = client.upload_new(&root_a, &label, committed).await.unwrap();
    assert_eq!(receipt.size_bytes, size);
    assert_eq!(receipt.source_digest, digest);
    assert_eq!(client.files(&root_a).await.unwrap().len(), 1);
    let download = client.download(&receipt.id).await.unwrap();
    assert_eq!(&download.bytes[..], &bytes[..]);
    assert_eq!(download.digest, digest);
    assert!(other.files(&root_b).await.unwrap().is_empty());
    assert!(matches!(
        other.download(&receipt.id).await,
        Err(ClientError::Refused)
    ));
    let one = SourceDigest::new(&hex(&Sha256::digest(b"x"))).unwrap();
    let overflow = PreparedUpload::from_reader(reader(vec![b'x'], None), 1, one).unwrap();
    assert_eq!(
        client
            .upload_new(
                &root_a,
                &DisplayName::new("overquota.bin").unwrap(),
                overflow
            )
            .await,
        Err(UploadError::Rejected(ClientError::Limit))
    );
    assert!(!client.has_session());
    assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 1);
    tx.send(()).unwrap();
    task.await.unwrap().unwrap();
    // Reopen refuses orphaned named stages or reservations; exact quota
    // success demonstrates the interrupted requests consumed none.
    let mut reopened = DurableService::reopen(&root).unwrap();
    let token = reopened.service().login(&a, PASSWORD_A.as_bytes()).unwrap();
    let mut restored = Vec::new();
    reopened
        .service()
        .download(token.bearer(), &receipt.id, &mut restored)
        .unwrap();
    assert_eq!(restored, bytes);
}

// Exercise the global admission boundary through the actual accepted peer
// socket. All addresses are IPv4 loopback; a caller cannot supply an
// external source or destination. The malformed login carries no credential.
async fn global_admission_fixture_request(
    trusted: &TlsConnector,
    address: SocketAddr,
    peer_octet: u8,
    auth: bool,
    withhold: bool,
) -> Reply {
    use std::net::{Ipv4Addr, SocketAddrV4};
    use tokio::net::TcpSocket;

    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(address.port(), 0);
    assert!((2..=7).contains(&peer_octet));
    assert!(!withhold || auth);
    let source = Ipv4Addr::new(127, 0, 0, peer_octet);
    let socket = TcpSocket::new_v4().unwrap();
    socket
        .bind(SocketAddr::V4(SocketAddrV4::new(source, 0)))
        .unwrap();
    let tcp = timeout(Duration::from_secs(8), socket.connect(address))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tcp.local_addr().unwrap().ip(), source);
    assert_eq!(tcp.peer_addr().unwrap(), address);
    let mut tls = timeout(
        Duration::from_secs(8),
        trusted.connect(ServerName::try_from("127.0.0.1").unwrap(), tcp),
    )
    .await
    .unwrap()
    .unwrap();
    let message = if auth {
        format!(
            "POST /v1/login HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: 8\r\nForwarded: for=192.0.2.240\r\nX-Forwarded-For: 192.0.2.241\r\n\r\n"
        )
    } else {
        format!(
            "GET /v1/health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        )
    };
    tls.write_all(message.as_bytes()).await.unwrap();
    if auth && !withhold {
        tls.write_all(b"not-json").await.unwrap();
    }
    tls.flush().await.unwrap();
    timeout(Duration::from_secs(8), read_reply(tls))
        .await
        .expect("fixture admission must not wait for withheld body")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_https_global_auth_budget_from_distinct_loopback_peers() {
    let _fixture_guard = PROCESS_FIXTURE.lock().await;
    let fixture = Fixture::new();
    let root = fixture.dir("store");
    let certificates = certs(&fixture);
    let store = DurableService::initialize(&root).unwrap();
    let server = LoopbackServer::bind(
        store,
        &certificates.join("server.pem"),
        &certificates.join("server.key"),
    )
    .await
    .unwrap();
    let address = server.address();
    let (tx, rx) = oneshot::channel();
    let task = tokio::spawn(server.serve(rx));
    let trusted = connector(Some(&certificates.join("ca.pem")));
    let limited = |reply: Reply| {
        assert_eq!(reply.status, 429);
        let headers = reply.headers.to_ascii_lowercase();
        assert!(headers.lines().any(|line| line == "retry-after: 60"));
        assert!(headers
            .lines()
            .any(|line| line == "cache-control: no-store"));
        assert!(reply.body.is_empty());
    };
    // Finish within one 60-second limiter window. Only two requests
    // are concurrent (the actual listener cap is four); server capacity
    // is not being stress tested or treated as a rate-limiter refusal.
    timeout(Duration::from_secs(40), async {
        let mut global_count = 0;
        for peer in 2..=6 {
            let mut peer_count = 0;
            let mut peer_limited = 0;
            for _ in 0..4 {
                let (a, b) = tokio::join!(
                    global_admission_fixture_request(&trusted, address, peer, true, false),
                    global_admission_fixture_request(&trusted, address, peer, true, false),
                );
                for response in [a, b] {
                    match response.status {
                        400 => peer_count += 1,
                        429 => {
                            limited(response);
                            peer_limited += 1;
                        }
                        status => panic!("unexpected admission fixture status {status}"),
                    }
                }
            }
            assert_eq!(peer_count, 6);
            assert_eq!(peer_limited, 2);
            global_count += peer_count;
        }
        assert_eq!(global_count, 30);
        // This peer has never made an authentication request. The global
        // bucket, not its individual bucket, must reject its first request
        // before any declared login-body bytes are transmitted.
        limited(global_admission_fixture_request(&trusted, address, 7, true, true).await);
        for peer in [2, 7] {
            let health =
                global_admission_fixture_request(&trusted, address, peer, false, false).await;
            assert_eq!(health.status, 200);
        }
    })
    .await
    .expect("fixture must complete inside the fixed admission window");
    assert!(tx.send(()).is_ok());
    task.await.unwrap().unwrap();
    // There are no accounts, payloads or published data in this fixture.
    assert_eq!(fs::read_dir(root.join("blobs")).unwrap().count(), 0);
}
