#![cfg(all(target_os = "linux", feature = "loopback-server"))]
use diskforge_domain::homecloud::contract::{AccountId, DisplayName};
use diskforge_homecloud::{durable::DurableService, loopback::LoopbackServer};
use rustls::{pki_types::ServerName, ClientConfig, RootCertStore};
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
        let certs = rustls_pemfile::certs(&mut BufReader::new(fs::File::open(path).unwrap()))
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
    Reply { status, body }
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_https_loopback_acl_upload_download_and_verified_certificate() {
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actual_service_binary_tls_and_explicit_private_key() {
    use std::{
        io::BufRead,
        process::{Child, Stdio},
        sync::mpsc,
    };
    struct ChildGuard(Child);
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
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

    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_homecloud-service"))
            .arg("serve")
            .arg(&root)
            .arg(certificates.join("server.pem"))
            .arg(&key)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = sender.send(line);
        // Keep the child stdout pipe open until its graceful shutdown message.
        let _ = std::io::copy(&mut reader, &mut std::io::sink());
    });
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
    let trusted = connector(Some(&certificates.join("ca.pem")));
    assert_eq!(
        request(&trusted, address, "GET", "/v1/health", &[], b"")
            .await
            .status,
        200
    );
    assert!(DurableService::reopen(&root).is_err());
    // Send SIGINT only to the uniquely spawned fixture binary.
    let pid = rustix::process::Pid::from_raw(i32::try_from(child.0.id()).unwrap()).unwrap();
    rustix::process::kill_process(pid, rustix::process::Signal::INT).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(std::time::Instant::now() < deadline, "service did not stop");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(DurableService::reopen(&root).is_ok());
}
