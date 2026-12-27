#![cfg(all(target_os = "linux", feature = "loopback-client"))]
//! Test-only private-IP TLS identity recipe, over memory duplex exclusively.
//! No OS interface, socket, trust-store change, application login, ACL or LAN.
use diskforge_homecloud::transport_policy::{
    review_private_lan_pair, PrivateLanPair, TlsRequirement, TransportPlan,
};
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName},
    ClientConfig, ProtocolVersion, RootCertStore, ServerConfig,
};
use rustls_pki_types::pem::PemObject;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufReader, Cursor},
    net::IpAddr,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::duplex, time::timeout};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use zeroize::Zeroizing;

static NEXT: AtomicU64 = AtomicU64::new(0);
const LEAVES: &[&str] = &["exact", "other_ip", "numeric_dns"];

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!(
                "df-hc-private-ip-duplex-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        Self(root)
    }
    fn issuer(&self, name: &str) -> PathBuf {
        assert!(matches!(name, "trusted" | "unrelated"));
        let dir = self.0.join(name);
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        ssl(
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
                "/CN=DiskForge-memory-fixture-CA",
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
        private(&dir.join("ca.key"));
        dir
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only fixed fixture paths in directories created exclusively above.
        for issuer in ["trusted", "unrelated"] {
            let dir = self.0.join(issuer);
            for leaf in LEAVES {
                for ext in ["key", "csr", "ext", "pem", "der"] {
                    let _ = fs::remove_file(dir.join(format!("{leaf}.{ext}")));
                }
            }
            for file in ["ca.key", "ca.pem"] {
                let _ = fs::remove_file(dir.join(file));
            }
            let _ = fs::remove_dir(dir);
        }
        let _ = fs::remove_dir(&self.0);
    }
}
fn ssl(dir: &Path, args: &[&str]) {
    let output = Command::new("openssl")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    // Never emit key/CSR/certificate process output.
    assert!(
        output.status.success(),
        "synthetic certificate generation failed"
    );
}
fn private(path: &Path) {
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
fn issue(dir: &Path, name: &str, san: &str, serial: &str) {
    assert!(LEAVES.contains(&name));
    let key = format!("{name}.key");
    let csr = format!("{name}.csr");
    let ext = format!("{name}.ext");
    let pem = format!("{name}.pem");
    let der = format!("{name}.der");
    ssl(
        dir,
        &[
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-subj",
            "/CN=DiskForge-memory-fixture-leaf",
            "-keyout",
            &key,
            "-out",
            &csr,
        ],
    );
    private(&dir.join(&key));
    fs::write(
        dir.join(&ext),
        format!(
            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName={san}\n"
        ),
    )
    .unwrap();
    ssl(
        dir,
        &[
            "x509",
            "-req",
            "-in",
            &csr,
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-set_serial",
            serial,
            "-days",
            "1",
            "-extfile",
            &ext,
            "-out",
            &pem,
        ],
    );
    ssl(
        dir,
        &[
            "pkcs8",
            "-topk8",
            "-nocrypt",
            "-in",
            &key,
            "-outform",
            "DER",
            "-out",
            &der,
        ],
    );
    private(&dir.join(&der));
}
fn certs(pem: &[u8]) -> Vec<CertificateDer<'static>> {
    CertificateDer::pem_reader_iter(BufReader::new(Cursor::new(pem)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}
fn sha(pem: &[u8]) -> [u8; 32] {
    Sha256::digest(pem).into()
}
fn pair(expected_ca_sha256: [u8; 32]) -> PrivateLanPair {
    PrivateLanPair {
        server: "192.168.10.2:8443".parse().unwrap(),
        client: "192.168.10.3".parse().unwrap(),
        prefix_len: 24,
        expected_server_ip: "192.168.10.2".parse().unwrap(),
        expected_ca_sha256,
    }
}

// Fixture adapter only, deliberately not the production HomeCloudClient.
// An independent expected digest attests exact PEM bytes, not a certificate
// derived from the candidate itself, and the sole root is selected explicitly.
fn connector(p: PrivateLanPair, candidate_ca: &[u8]) -> Result<TlsConnector, &'static str> {
    if review_private_lan_pair(p, true, TlsRequirement::Tls13VerifiedPeer)
        != Ok(TransportPlan::LanReviewRequired)
    {
        return Err("scope");
    }
    if candidate_ca.is_empty()
        || candidate_ca.len() > 64 * 1024
        || sha(candidate_ca) != p.expected_ca_sha256
    {
        return Err("ca-fingerprint");
    }
    let mut roots = RootCertStore::empty();
    let roots_pem = certs(candidate_ca);
    if roots_pem.len() != 1 {
        return Err("ca-count");
    }
    roots
        .add(roots_pem.into_iter().next().unwrap())
        .map_err(|_| "ca-parse")?;
    let cfg =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(cfg)))
}

fn acceptor(dir: &Path, leaf: &str) -> TlsAcceptor {
    let chain = certs(&fs::read(dir.join(format!("{leaf}.pem"))).unwrap());
    assert_eq!(chain.len(), 1);
    let mut der = Zeroizing::new(fs::read(dir.join(format!("{leaf}.der"))).unwrap());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(std::mem::take(&mut *der)));
    let cfg =
        ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .unwrap();
    TlsAcceptor::from(Arc::new(cfg))
}

async fn verified_memory_tls(client: TlsConnector, server: TlsAcceptor, ip: IpAddr) -> bool {
    // The string/IpAddr is solely an expected TLS identity. No connection
    // request is made to that IP or port. Both byte streams live in memory.
    let name = ServerName::from(ip);
    let (a, b) = duplex(16 * 1024);
    let (client, server) = timeout(Duration::from_secs(8), async {
        tokio::join!(client.connect(name, a), server.accept(b))
    })
    .await
    .expect("memory-only TLS fixture timed out");
    match (client, server) {
        (Ok(c), Ok(s)) => {
            assert_eq!(
                c.get_ref().1.protocol_version(),
                Some(ProtocolVersion::TLSv1_3)
            );
            assert_eq!(
                s.get_ref().1.protocol_version(),
                Some(ProtocolVersion::TLSv1_3)
            );
            true
        }
        (Err(error), _) => {
            assert!(
                matches!(
                    error
                        .get_ref()
                        .and_then(|source| source.downcast_ref::<rustls::Error>()),
                    Some(rustls::Error::InvalidCertificate(_))
                ),
                "TLS fixture failed for a reason other than certificate verification"
            );
            false
        }
        (Ok(_), Err(_)) => panic!("inconsistent TLS verification outcome"),
    }
    // No HTTP requests, account credentials or application payloads.
}

#[tokio::test]
async fn p29_038_private_ip_identity_and_independent_ca_memory_only() {
    let fx = Fixture::new();
    let trusted = fx.issuer("trusted");
    let unrelated = fx.issuer("unrelated");
    issue(&trusted, "exact", "IP:192.168.10.2", "1");
    issue(&trusted, "other_ip", "IP:192.168.10.4", "2");
    issue(&trusted, "numeric_dns", "DNS:192.168.10.2", "3");
    issue(&unrelated, "exact", "IP:192.168.10.2", "1");

    // Retain expected digest before the separate candidate selection step.
    let expected = sha(&fs::read(trusted.join("ca.pem")).unwrap());
    let p = pair(expected);
    let ca = fs::read(trusted.join("ca.pem")).unwrap();
    let foreign_ca = fs::read(unrelated.join("ca.pem")).unwrap();
    assert_ne!(sha(&foreign_ca), expected);
    assert_eq!(connector(p, &foreign_ca).err(), Some("ca-fingerprint"));
    let bad_p = PrivateLanPair {
        expected_ca_sha256: [0; 32],
        ..p
    };
    assert_eq!(connector(bad_p, &ca).err(), Some("scope"));

    assert!(
        verified_memory_tls(
            connector(p, &ca).unwrap(),
            acceptor(&trusted, "exact"),
            p.expected_server_ip
        )
        .await
    );
    // Same trusted issuer but a different IP SAN.
    assert!(
        !verified_memory_tls(
            connector(p, &ca).unwrap(),
            acceptor(&trusted, "other_ip"),
            p.expected_server_ip
        )
        .await
    );
    // Numerically identical spelling, wrong SAN *type* (DNS instead of IP).
    assert!(
        !verified_memory_tls(
            connector(p, &ca).unwrap(),
            acceptor(&trusted, "numeric_dns"),
            p.expected_server_ip
        )
        .await
    );
    // Correct private IP, independently untrusted issuer.
    assert!(
        !verified_memory_tls(
            connector(p, &ca).unwrap(),
            acceptor(&unrelated, "exact"),
            p.expected_server_ip
        )
        .await
    );
}
