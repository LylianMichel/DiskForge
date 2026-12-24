//! Optional native read-only connector to an explicitly selected HTTPS loopback
//! instance. No desktop activation, DNS, proxy, redirects, file paths or secret storage.
use diskforge_domain::{
    homecloud::contract::{AccountId, DisplayName, FileId, FolderId},
    syncforge::sync_contract::Digest,
};
use http_body_util::{BodyExt, Full};
use hyper::{
    body::Bytes,
    client::conn::http1,
    header::{self, HeaderMap, HeaderValue},
    Method, Request, StatusCode,
};
use hyper_util::rt::TokioIo;
use rustls::{pki_types::ServerName, ClientConfig, RootCertStore};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{net::TcpStream, time::timeout};
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

const MAX_CERT: usize = 64 * 1024;
const MAX_JSON: usize = 64 * 1024;
const MAX_ROWS: usize = 128;
const MAX_FILE: usize = 16 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientError {
    Refused,
    Offline,
    Trust,
    Protocol,
    Integrity,
    Limit,
    Busy,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteRoot {
    pub id: FolderId,
    pub label: DisplayName,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteFile {
    pub id: FileId,
    pub label: DisplayName,
    pub size_bytes: Option<u64>,
}
// Never Debug or serialize payload. Caller must choose a separate verified local destination.
pub struct VerifiedDownload {
    pub size_bytes: u64,
    pub digest: Digest,
    pub bytes: Zeroizing<Vec<u8>>,
}
struct Session {
    bearer: Zeroizing<[u8; 32]>,
    roots: BTreeSet<FolderId>,
    files: BTreeMap<FileId, RemoteFile>,
}
pub struct HomeCloudClient {
    address: SocketAddr,
    connector: TlsConnector,
    session: Option<Session>,
}
struct SecretBody(Zeroizing<Vec<u8>>);
impl AsRef<[u8]> for SecretBody {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}
struct NetworkResponse {
    headers: HeaderMap,
    body: Zeroizing<Vec<u8>>,
}
struct ConnectionTask(tokio::task::JoinHandle<()>);
impl Drop for ConnectionTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}
fn encode_hex(bytes: &[u8]) -> Zeroizing<String> {
    use std::fmt::Write;
    let mut result = Zeroizing::new(String::with_capacity(bytes.len() * 2));
    for byte in bytes {
        write!(&mut *result, "{byte:02x}").expect("String format");
    }
    result
}
fn decode_token(raw: &str) -> Result<Zeroizing<[u8; 32]>, ClientError> {
    if raw.len() != 64 {
        return Err(ClientError::Protocol);
    }
    fn nibble(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        }
    }
    let mut token = Zeroizing::new([0u8; 32]);
    for (i, pair) in raw.as_bytes().chunks_exact(2).enumerate() {
        token[i] = (nibble(pair[0]).ok_or(ClientError::Protocol)? << 4)
            | nibble(pair[1]).ok_or(ClientError::Protocol)?;
    }
    Ok(token)
}
fn one<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, ClientError> {
    let mut values = headers.get_all(name).iter();
    let value = values.next().ok_or(ClientError::Protocol)?;
    if values.next().is_some() {
        return Err(ClientError::Protocol);
    }
    value.to_str().map_err(|_| ClientError::Protocol)
}
fn status_error(status: StatusCode) -> ClientError {
    match status {
        StatusCode::UNAUTHORIZED
        | StatusCode::FORBIDDEN
        | StatusCode::BAD_REQUEST
        | StatusCode::NOT_FOUND => ClientError::Refused,
        StatusCode::PAYLOAD_TOO_LARGE => ClientError::Limit,
        StatusCode::TOO_MANY_REQUESTS => ClientError::Busy,
        StatusCode::CONFLICT => ClientError::Integrity,
        StatusCode::SERVICE_UNAVAILABLE => ClientError::Offline,
        _ => ClientError::Protocol,
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Health<'a> {
    status: &'a str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginReply<'a> {
    token: &'a str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RootWire {
    id: String,
    label: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RootsWire {
    roots: Vec<RootWire>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileWire {
    id: String,
    label: String,
    #[serde(deserialize_with = "required_size")]
    size: Option<u64>,
}
fn required_size<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u64>, D::Error> {
    Option::<u64>::deserialize(deserializer)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilesWire {
    files: Vec<FileWire>,
}
fn parse_roots(body: &[u8]) -> Result<Vec<RemoteRoot>, ClientError> {
    let raw: RootsWire = serde_json::from_slice(body).map_err(|_| ClientError::Protocol)?;
    if raw.roots.len() > MAX_ROWS {
        return Err(ClientError::Limit);
    }
    let mut ids = BTreeSet::new();
    let mut labels = BTreeSet::new();
    let mut result = Vec::new();
    for row in raw.roots {
        let id = FolderId::new(&row.id).map_err(|_| ClientError::Protocol)?;
        let label = DisplayName::new(&row.label).map_err(|_| ClientError::Protocol)?;
        if !ids.insert(id.clone()) || !labels.insert(label.as_str().to_ascii_lowercase()) {
            return Err(ClientError::Protocol);
        }
        result.push(RemoteRoot { id, label });
    }
    Ok(result)
}
fn parse_files(body: &[u8]) -> Result<Vec<RemoteFile>, ClientError> {
    let raw: FilesWire = serde_json::from_slice(body).map_err(|_| ClientError::Protocol)?;
    if raw.files.len() > MAX_ROWS {
        return Err(ClientError::Limit);
    }
    let mut ids = BTreeSet::new();
    let mut labels = BTreeSet::new();
    let mut result = Vec::new();
    for row in raw.files {
        let id = FileId::new(&row.id).map_err(|_| ClientError::Protocol)?;
        let label = DisplayName::new(&row.label).map_err(|_| ClientError::Protocol)?;
        if !ids.insert(id.clone())
            || !labels.insert(label.as_str().to_ascii_lowercase())
            || row.size.is_some_and(|n| n > MAX_FILE as u64)
        {
            return Err(ClientError::Protocol);
        }
        result.push(RemoteFile {
            id,
            label,
            size_bytes: row.size,
        });
    }
    Ok(result)
}
fn verify_download(r: NetworkResponse, expected: u64) -> Result<VerifiedDownload, ClientError> {
    if one(&r.headers, "content-type")? != "application/octet-stream"
        || r.body.len() as u64 != expected
    {
        return Err(ClientError::Integrity);
    }
    let digest =
        Digest::new(one(&r.headers, "x-homecloud-sha256")?).map_err(|_| ClientError::Integrity)?;
    if digest.as_str() != encode_hex(&Sha256::digest(&r.body)).as_str() {
        return Err(ClientError::Integrity);
    }
    Ok(VerifiedDownload {
        size_bytes: expected,
        digest,
        bytes: r.body,
    })
}
impl HomeCloudClient {
    /// Explicit, CA PEM bytes supplied through trusted local UI/setup. No
    /// system roots, self-asserted certificate validity, or TLS bypass.
    pub fn new(address: SocketAddr, ca_pem: &[u8], confirmed: bool) -> Result<Self, ClientError> {
        if !confirmed || address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            return Err(ClientError::Refused);
        }
        if ca_pem.is_empty() || ca_pem.len() > MAX_CERT {
            return Err(ClientError::Trust);
        }
        let mut roots = RootCertStore::empty();
        let mut count = 0;
        for cert in rustls_pemfile::read_all(&mut Cursor::new(ca_pem)) {
            match cert.map_err(|_| ClientError::Trust)? {
                rustls_pemfile::Item::X509Certificate(cert) => {
                    count += 1;
                    if count > 4 {
                        return Err(ClientError::Trust);
                    }
                    roots.add(cert).map_err(|_| ClientError::Trust)?;
                }
                _ => return Err(ClientError::Trust),
            }
        }
        if count == 0 {
            return Err(ClientError::Trust);
        }
        let mut config =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .map_err(|_| ClientError::Trust)?
                .with_root_certificates(roots)
                .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        config.resumption = rustls::client::Resumption::disabled();
        config.enable_early_data = false;
        Ok(Self {
            address,
            connector: TlsConnector::from(Arc::new(config)),
            session: None,
        })
    }
    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }
    async fn request(
        &self,
        method: Method,
        path: &str,
        bearer: Option<&[u8]>,
        body: Zeroizing<Vec<u8>>,
        json: bool,
        expected: StatusCode,
        max: usize,
    ) -> Result<NetworkResponse, ClientError> {
        // Only internal typed callers construct routes; never expose raw route API.
        if !path.starts_with("/v1/") || path.contains(['?', '#', '%', '\\']) {
            return Err(ClientError::Refused);
        }
        let operation = async {
            let tcp = TcpStream::connect(self.address)
                .await
                .map_err(|_| ClientError::Offline)?;
            let name = ServerName::from(self.address.ip());
            let stream = self
                .connector
                .connect(name, tcp)
                .await
                .map_err(|_| ClientError::Trust)?;
            if stream.get_ref().1.alpn_protocol() != Some(b"http/1.1".as_slice()) {
                return Err(ClientError::Trust);
            }
            let mut builder = http1::Builder::new();
            builder.max_headers(32).max_buf_size(16 * 1024);
            let (mut sender, connection) = builder
                .handshake(TokioIo::new(stream))
                .await
                .map_err(|_| ClientError::Protocol)?;
            let _task = ConnectionTask(tokio::spawn(async move {
                let _ = connection.await;
            }));
            let mut request = Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, self.address.to_string())
                .header(header::CONNECTION, "close");
            if json {
                request = request.header(header::CONTENT_TYPE, "application/json");
            }
            if let Some(bearer) = bearer {
                let hex = encode_hex(bearer);
                let mut value = Zeroizing::new(String::from("Bearer "));
                value.push_str(&hex);
                let mut hdr = HeaderValue::from_str(&value).map_err(|_| ClientError::Protocol)?;
                hdr.set_sensitive(true);
                request = request.header(header::AUTHORIZATION, hdr);
            }
            let request = request
                .body(Full::new(Bytes::from_owner(SecretBody(body))))
                .map_err(|_| ClientError::Protocol)?;
            let response = sender
                .send_request(request)
                .await
                .map_err(|_| ClientError::Offline)?;
            if response.status() != expected {
                return Err(status_error(response.status()));
            }
            if one(response.headers(), "cache-control")? != "no-store"
                || response.headers().contains_key(header::CONTENT_ENCODING)
            {
                return Err(ClientError::Protocol);
            }
            let length = if response.headers().contains_key(header::CONTENT_LENGTH) {
                let n = one(response.headers(), "content-length")?
                    .parse::<usize>()
                    .map_err(|_| ClientError::Protocol)?;
                if n > max {
                    return Err(ClientError::Limit);
                }
                Some(n)
            } else {
                None
            };
            let (parts, mut stream) = response.into_parts();
            let mut bytes = Zeroizing::new(Vec::new());
            while let Some(frame) = stream.frame().await {
                let frame = frame.map_err(|_| ClientError::Offline)?;
                let data = frame.into_data().map_err(|_| ClientError::Protocol)?;
                if bytes.len().checked_add(data.len()).is_none_or(|n| n > max) {
                    return Err(ClientError::Limit);
                }
                bytes.extend_from_slice(&data);
            }
            if length.is_some_and(|n| n != bytes.len()) {
                return Err(ClientError::Protocol);
            }
            Ok(NetworkResponse {
                headers: parts.headers,
                body: bytes,
            })
        };
        timeout(REQUEST_TIMEOUT, operation)
            .await
            .map_err(|_| ClientError::Offline)?
    }
    fn json_response(response: &NetworkResponse) -> Result<(), ClientError> {
        if one(&response.headers, "content-type")? != "application/json" {
            return Err(ClientError::Protocol);
        }
        Ok(())
    }
    fn guard<T>(&mut self, result: Result<T, ClientError>) -> Result<T, ClientError> {
        if matches!(
            &result,
            Err(ClientError::Offline
                | ClientError::Trust
                | ClientError::Refused
                | ClientError::Integrity
                | ClientError::Protocol)
        ) {
            self.session = None;
        }
        result
    }
    pub async fn health(&mut self) -> Result<(), ClientError> {
        let result = async {
            let r = self
                .request(
                    Method::GET,
                    "/v1/health",
                    None,
                    Zeroizing::new(vec![]),
                    false,
                    StatusCode::OK,
                    MAX_JSON,
                )
                .await?;
            Self::json_response(&r)?;
            let h: Health = serde_json::from_slice(&r.body).map_err(|_| ClientError::Protocol)?;
            if h.status != "ok" {
                return Err(ClientError::Protocol);
            }
            Ok(())
        }
        .await;
        self.guard(result)
    }
    pub async fn login(&mut self, account: &AccountId, password: &[u8]) -> Result<(), ClientError> {
        if self.session.is_some() || !(12..=128).contains(&password.len()) {
            return Err(ClientError::Refused);
        }
        let password = std::str::from_utf8(password).map_err(|_| ClientError::Refused)?;
        #[derive(serde::Serialize)]
        struct Login<'a> {
            account: &'a str,
            password: &'a str,
        }
        let body = Zeroizing::new(
            serde_json::to_vec(&Login {
                account: account.as_str(),
                password,
            })
            .map_err(|_| ClientError::Protocol)?,
        );
        if body.len() > 512 {
            return Err(ClientError::Limit);
        }
        let r = self
            .request(
                Method::POST,
                "/v1/login",
                None,
                body,
                true,
                StatusCode::OK,
                1024,
            )
            .await?;
        Self::json_response(&r)?;
        let raw: LoginReply = serde_json::from_slice(&r.body).map_err(|_| ClientError::Protocol)?;
        let bearer = decode_token(raw.token)?;
        self.session = Some(Session {
            bearer,
            roots: BTreeSet::new(),
            files: BTreeMap::new(),
        });
        Ok(())
    }
    pub async fn roots(&mut self) -> Result<Vec<RemoteRoot>, ClientError> {
        if let Some(session) = self.session.as_mut() {
            session.roots.clear();
            session.files.clear();
        }
        let result = async {
            let session = self.session.as_ref().ok_or(ClientError::Refused)?;
            let r = self
                .request(
                    Method::GET,
                    "/v1/roots",
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    false,
                    StatusCode::OK,
                    MAX_JSON,
                )
                .await?;
            Self::json_response(&r)?;
            parse_roots(&r.body)
        }
        .await;
        let result = self.guard(result)?;
        let session = self.session.as_mut().ok_or(ClientError::Refused)?;
        session.roots = result.iter().map(|r| r.id.clone()).collect();
        session.files.clear();
        Ok(result)
    }
    pub async fn files(&mut self, folder: &FolderId) -> Result<Vec<RemoteFile>, ClientError> {
        // A raw opaque ID is not a scope grant: require observed root in
        // current session before sending a request at all.
        if !self
            .session
            .as_ref()
            .is_some_and(|s| s.roots.contains(folder))
        {
            return Err(ClientError::Refused);
        }
        self.session
            .as_mut()
            .ok_or(ClientError::Refused)?
            .files
            .clear();
        let result = async {
            let session = self.session.as_ref().ok_or(ClientError::Refused)?;
            let path = format!("/v1/folders/{}", folder.as_str());
            let r = self
                .request(
                    Method::GET,
                    &path,
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    false,
                    StatusCode::OK,
                    MAX_JSON,
                )
                .await?;
            Self::json_response(&r)?;
            parse_files(&r.body)
        }
        .await;
        let result = self.guard(result)?;
        self.session.as_mut().ok_or(ClientError::Refused)?.files =
            result.iter().map(|r| (r.id.clone(), r.clone())).collect();
        Ok(result)
    }
    pub async fn download(&mut self, file: &FileId) -> Result<VerifiedDownload, ClientError> {
        let expected = self
            .session
            .as_ref()
            .and_then(|s| s.files.get(file))
            .and_then(|row| row.size_bytes)
            .ok_or(ClientError::Refused)?;
        let result = async {
            let session = self.session.as_ref().ok_or(ClientError::Refused)?;
            let path = format!("/v1/files/{}", file.as_str());
            let r = self
                .request(
                    Method::GET,
                    &path,
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    false,
                    StatusCode::OK,
                    expected as usize,
                )
                .await?;
            verify_download(r, expected)
        }
        .await;
        self.guard(result)
    }
    /// Clear local bearer even if logout request fails. An offline server
    /// cannot confirm revocation; its old session expires by server policy.
    pub async fn disconnect(&mut self) -> Result<(), ClientError> {
        let Some(session) = self.session.take() else {
            return Ok(());
        };
        let r = self
            .request(
                Method::POST,
                "/v1/logout",
                Some(&*session.bearer),
                Zeroizing::new(vec![]),
                false,
                StatusCode::NO_CONTENT,
                0,
            )
            .await?;
        if !r.body.is_empty() {
            return Err(ClientError::Protocol);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_response_refuses_traversal_duplicates_unknown_fields_and_limits() {
        assert_eq!(
            parse_roots(br#"{"roots":[{"id":"../x","label":"ok"}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            parse_roots(br#"{"roots":[{"id":"a","label":"x"},{"id":"a","label":"y"}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            parse_files(br#"{"files":[{"id":"a","label":"bad/name","size":1}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            parse_files(br#"{"files":[{"id":"a","label":"x","size":99999999}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            parse_files(br#"{"files":[{"id":"a","label":"x","size":1,"extra":true}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            parse_files(br#"{"files":[{"id":"a","label":"x","size":null}]}"#).unwrap()[0]
                .size_bytes,
            None
        );
        assert!(HomeCloudClient::new("0.0.0.0:443".parse().unwrap(), b"", true).is_err());
        assert!(HomeCloudClient::new("127.0.0.1:0".parse().unwrap(), b"", true).is_err());
        assert!(HomeCloudClient::new("127.0.0.1:443".parse().unwrap(), b"invalid", true).is_err());
    }
    #[test]
    fn download_response_integrity_and_status_refusal() {
        fn response(data: &[u8], hash: &str) -> NetworkResponse {
            let mut headers = HeaderMap::new();
            headers.insert(
                "content-type",
                HeaderValue::from_static("application/octet-stream"),
            );
            headers.insert("x-homecloud-sha256", HeaderValue::from_str(hash).unwrap());
            NetworkResponse {
                headers,
                body: Zeroizing::new(data.to_vec()),
            }
        }
        let hash = encode_hex(&Sha256::digest(b"abc"));
        assert!(verify_download(response(b"abc", &hash), 3).is_ok());
        assert!(matches!(
            verify_download(response(b"abd", &hash), 3),
            Err(ClientError::Integrity)
        ));
        assert!(matches!(
            verify_download(response(b"abc", &hash), 2),
            Err(ClientError::Integrity)
        ));
        assert!(matches!(
            verify_download(response(b"abc", "invalid"), 3),
            Err(ClientError::Integrity)
        ));
        assert_eq!(
            parse_files(br#"{"files":[{"id":"a","label":"x"}]}"#),
            Err(ClientError::Protocol)
        );
        assert_eq!(
            status_error(StatusCode::PAYLOAD_TOO_LARGE),
            ClientError::Limit
        );
        assert_eq!(
            status_error(StatusCode::TEMPORARY_REDIRECT),
            ClientError::Protocol
        );
    }
}
