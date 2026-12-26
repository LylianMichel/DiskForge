//! Optional native connector to an explicitly selected HTTPS loopback instance.
//! Read-only exploration and one explicit bounded upload from trusted Rust.
//! No desktop activation, DNS, proxy, redirects, file paths or secret storage.
use diskforge_domain::{
    homecloud::contract::{AccountId, DisplayName, FileId, FolderId},
    syncforge::sync_contract::Digest,
};
use http_body_util::{combinators::UnsyncBoxBody, BodyExt, Full};
use hyper::{
    body::{Body, Bytes, Frame, SizeHint},
    client::conn::http1,
    header::{self, HeaderMap, HeaderValue},
    Method, Request, StatusCode,
};
use hyper_util::rt::TokioIo;
use rustls::{
    pki_types::{CertificateDer, ServerName},
    ClientConfig, RootCertStore,
};
use rustls_pki_types::pem::SectionKind;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::{Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, ReadBuf},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

const MAX_CERT: usize = 64 * 1024;
const MAX_JSON: usize = 64 * 1024;
const MAX_ROWS: usize = 128;
const MAX_FILE: usize = 16 * 1024 * 1024;
/// Same conservative size bound as the existing loopback upload route.
pub const MAX_UPLOAD_BYTES: usize = 1024 * 1024;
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
    proof: ObservedDownloadProof,
}
impl VerifiedDownload {
    /// Expected digest obtained from a separate authenticated metadata
    /// request, not the digest header of the payload response.
    pub fn independent_source_digest(&self) -> &Digest {
        &self.proof.digest
    }
    pub fn observed_revision(&self) -> u64 {
        self.proof.revision
    }
    pub fn observed_file(&self) -> &FileId {
        &self.proof.file
    }
    pub fn observed_label(&self) -> &DisplayName {
        &self.proof.label
    }
}
struct VerifiedPayload {
    digest: Digest,
    bytes: Zeroizing<Vec<u8>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ObservedDownloadProof {
    file: FileId,
    label: DisplayName,
    revision: u64,
    size_bytes: u64,
    digest: Digest,
}
/// A consumed, bounded payload (memory or trusted asynchronous reader). The
/// caller must acquire the source through an independently authorized native
/// selection; this type never opens a path.
/// A renderer cannot deserialize this as a source permission.
pub struct PreparedUpload {
    source: UploadSource,
    size: usize,
    source_digest: Digest,
}
enum UploadSource {
    Bytes(Zeroizing<Vec<u8>>),
    Reader(Box<dyn AsyncRead + Send + Unpin>),
}
impl PreparedUpload {
    pub fn from_verified_bytes(
        bytes: Zeroizing<Vec<u8>>,
        expected: Digest,
    ) -> Result<Self, ClientError> {
        if bytes.len() > MAX_UPLOAD_BYTES {
            return Err(ClientError::Limit);
        }
        if encode_hex(&Sha256::digest(&*bytes)).as_str() != expected.as_str() {
            return Err(ClientError::Integrity);
        }
        Ok(Self {
            size: bytes.len(),
            source: UploadSource::Bytes(bytes),
            source_digest: expected,
        })
    }

    /// A one-shot reader supplied by trusted Rust after independently
    /// authorizing/revalidating its source and obtaining the expected size
    /// and digest. This method never opens a path. Reader must start at byte
    /// zero; it is consumed and re-verified during the transfer. No rewind,
    /// retry, path or renderer authority is inferred from this type.
    pub fn from_reader<R>(reader: R, size: u64, expected: Digest) -> Result<Self, ClientError>
    where
        R: AsyncRead + Send + Unpin + 'static,
    {
        if size > MAX_UPLOAD_BYTES as u64 {
            return Err(ClientError::Limit);
        }
        Ok(Self {
            size: size as usize,
            source: UploadSource::Reader(Box::new(reader)),
            source_digest: expected,
        })
    }
}

/// A valid 201 reply acknowledges the server's reported ID and size.
/// source_digest is the locally verified SOURCE hash, not a server signature
/// or an independent proof of persistence. A fresh read can check it again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadReceipt {
    pub id: FileId,
    pub size_bytes: u64,
    pub source_digest: Digest,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UploadError {
    /// Local preflight refusal, or explicit refusal from the server. Does not
    /// imply rollback of every possible server-side staging/quota side effect.
    Rejected(ClientError),
    /// Lost/malformed response or interrupted mutation. Never retry
    /// automatically; reconnect and independently inspect the destination.
    OutcomeUnconfirmed,
}

struct Session {
    bearer: Zeroizing<[u8; 32]>,
    roots: BTreeSet<FolderId>,
    observed_folder: Option<FolderId>,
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
type RequestBody = UnsyncBoxBody<Bytes, io::Error>;
fn full_body(bytes: Zeroizing<Vec<u8>>) -> RequestBody {
    Full::new(Bytes::from_owner(SecretBody(bytes)))
        .map_err(|never| match never {})
        .boxed_unsync()
}

const UPLOAD_CHUNK: usize = 64 * 1024;
/// Yield bounded frames only under transport backpressure. In particular,
/// withhold the last frame until an independent EOF and digest check pass:
/// sending Content-Length bytes earlier would let the peer commit even if
/// this source later proved oversized or corrupt.
struct VerifiedUploadBody {
    reader: Box<dyn AsyncRead + Send + Unpin>,
    remaining: usize,
    chunk: Zeroizing<Vec<u8>>,
    filled: usize,
    hasher: Sha256,
    expected: Digest,
    completed: Arc<AtomicBool>,
    stopped: bool,
}
impl VerifiedUploadBody {
    fn new(
        reader: Box<dyn AsyncRead + Send + Unpin>,
        size: usize,
        expected: Digest,
        completed: Arc<AtomicBool>,
    ) -> Self {
        debug_assert!(size > 0);
        Self {
            reader,
            remaining: size,
            chunk: Zeroizing::new(vec![0; size.min(UPLOAD_CHUNK)]),
            filled: 0,
            hasher: Sha256::new(),
            expected,
            completed,
            stopped: false,
        }
    }
    fn failed(&mut self) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        self.stopped = true;
        // Never propagate an ambient path or arbitrary reader error text.
        Poll::Ready(Some(Err(io::Error::from(io::ErrorKind::InvalidData))))
    }
}
impl Body for VerifiedUploadBody {
    type Data = Bytes;
    type Error = io::Error;
    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        let this = self.get_mut();
        if this.stopped {
            return Poll::Ready(None);
        }
        if this.filled < this.chunk.len() {
            let mut read = ReadBuf::new(&mut this.chunk[this.filled..]);
            match Pin::new(&mut this.reader).poll_read(cx, &mut read) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(_)) => return this.failed(),
                Poll::Ready(Ok(())) => {
                    let n = read.filled().len();
                    if n == 0 {
                        return this.failed();
                    }
                    this.filled += n;
                    if this.filled < this.chunk.len() {
                        cx.waker().wake_by_ref();
                        return Poll::Pending;
                    }
                }
            }
        }
        if this.remaining == this.chunk.len() {
            let mut extra = Zeroizing::new([0u8; 1]);
            let mut read = ReadBuf::new(&mut *extra);
            match Pin::new(&mut this.reader).poll_read(cx, &mut read) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(_)) => return this.failed(),
                Poll::Ready(Ok(())) if !read.filled().is_empty() => return this.failed(),
                Poll::Ready(Ok(())) => {}
            }
            this.hasher.update(&*this.chunk);
            if encode_hex(&this.hasher.clone().finalize()).as_str() != this.expected.as_str() {
                return this.failed();
            }
            this.completed.store(true, Ordering::Release);
            this.stopped = true;
        } else {
            this.hasher.update(&*this.chunk);
        }
        this.remaining -= this.chunk.len();
        let bytes = std::mem::replace(
            &mut this.chunk,
            Zeroizing::new(vec![0; this.remaining.min(UPLOAD_CHUNK)]),
        );
        this.filled = 0;
        Poll::Ready(Some(Ok(Frame::data(Bytes::from_owner(SecretBody(bytes))))))
    }
    fn is_end_stream(&self) -> bool {
        self.stopped
    }
    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.remaining as u64)
    }
}

enum BodyFormat<'a> {
    Empty,
    Json,
    Upload {
        folder: &'a FolderId,
        label: &'a DisplayName,
        digest: &'a Digest,
    },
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UploadReply {
    id: String,
    size: u64,
}
fn parse_upload_reply(
    response: &NetworkResponse,
    expected_size: u64,
    previous: &BTreeMap<FileId, RemoteFile>,
    source_digest: Digest,
) -> Result<UploadReceipt, ClientError> {
    HomeCloudClient::json_response(response)?;
    let wire: UploadReply =
        serde_json::from_slice(&response.body).map_err(|_| ClientError::Protocol)?;
    let id = FileId::new(&wire.id).map_err(|_| ClientError::Protocol)?;
    if wire.size != expected_size || previous.contains_key(&id) {
        return Err(ClientError::Integrity);
    }
    Ok(UploadReceipt {
        id,
        size_bytes: wire.size,
        source_digest,
    })
}
fn upload_failure(error: ClientError) -> UploadError {
    match error {
        ClientError::Offline | ClientError::Protocol | ClientError::Integrity => {
            UploadError::OutcomeUnconfirmed
        }
        other => UploadError::Rejected(other),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadProofWire {
    id: String,
    label: String,
    revision: u64,
    size: u64,
    sha256: String,
}
fn parse_download_proof(
    body: &[u8],
    selected: &RemoteFile,
) -> Result<ObservedDownloadProof, ClientError> {
    let wire: DownloadProofWire =
        serde_json::from_slice(body).map_err(|_| ClientError::Protocol)?;
    let file = FileId::new(&wire.id).map_err(|_| ClientError::Protocol)?;
    let label = DisplayName::new(&wire.label).map_err(|_| ClientError::Protocol)?;
    let digest = Digest::new(&wire.sha256).map_err(|_| ClientError::Integrity)?;
    if file != selected.id
        || label != selected.label
        || Some(wire.size) != selected.size_bytes
        || wire.size > MAX_FILE as u64
        || wire.revision == 0
        || wire.revision > diskforge_domain::syncforge::sync_contract::MAX_SAFE_INTEGER
    {
        return Err(ClientError::Integrity);
    }
    Ok(ObservedDownloadProof {
        file,
        label,
        revision: wire.revision,
        size_bytes: wire.size,
        digest,
    })
}

fn bind_download_proof(
    payload: VerifiedPayload,
    proof: ObservedDownloadProof,
) -> Result<VerifiedDownload, ClientError> {
    // The transport response must match a prior independent metadata
    // observation. A valid header/hash pair alone is insufficient.
    if payload.digest != proof.digest || payload.bytes.len() as u64 != proof.size_bytes {
        return Err(ClientError::Integrity);
    }
    Ok(VerifiedDownload {
        size_bytes: proof.size_bytes,
        digest: payload.digest,
        bytes: payload.bytes,
        proof,
    })
}
fn verify_download(r: NetworkResponse, expected: u64) -> Result<VerifiedPayload, ClientError> {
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
    Ok(VerifiedPayload {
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
        for item in crate::transport_pem::sections(ca_pem) {
            let (kind, der) = item.map_err(|_| ClientError::Trust)?;
            match kind {
                SectionKind::Certificate => {
                    count += 1;
                    if count > 4 {
                        return Err(ClientError::Trust);
                    }
                    roots
                        .add(CertificateDer::from(der.into_vec()))
                        .map_err(|_| ClientError::Trust)?;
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
        format: BodyFormat<'_>,
        expected: StatusCode,
        max: usize,
    ) -> Result<NetworkResponse, ClientError> {
        let size = body.len();
        self.request_body(
            method,
            path,
            bearer,
            full_body(body),
            size,
            format,
            expected,
            max,
        )
        .await
    }
    async fn request_body(
        &self,
        method: Method,
        path: &str,
        bearer: Option<&[u8]>,
        body: RequestBody,
        size: usize,
        format: BodyFormat<'_>,
        expected: StatusCode,
        max: usize,
    ) -> Result<NetworkResponse, ClientError> {
        // Only internal typed callers construct routes; never expose raw route API.
        if !path.starts_with("/v1/") || path.contains(['?', '#', '%', '\\']) {
            return Err(ClientError::Refused);
        }
        if matches!(&format, BodyFormat::Upload { .. })
            != (method == Method::POST && path == "/v1/upload")
        {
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
            request = match format {
                BodyFormat::Empty => request,
                BodyFormat::Json => request.header(header::CONTENT_TYPE, "application/json"),
                BodyFormat::Upload {
                    folder,
                    label,
                    digest,
                } => {
                    if size > MAX_UPLOAD_BYTES {
                        return Err(ClientError::Limit);
                    }
                    request
                        .header(header::CONTENT_TYPE, "application/octet-stream")
                        .header(header::CONTENT_LENGTH, size.to_string())
                        .header("x-homecloud-folder", folder.as_str())
                        .header("x-homecloud-label", label.as_str())
                        .header("x-homecloud-sha256", digest.as_str())
                }
            };
            if let Some(bearer) = bearer {
                let hex = encode_hex(bearer);
                let mut value = Zeroizing::new(String::from("Bearer "));
                value.push_str(&hex);
                let mut hdr = HeaderValue::from_str(&value).map_err(|_| ClientError::Protocol)?;
                hdr.set_sensitive(true);
                request = request.header(header::AUTHORIZATION, hdr);
            }
            let request = request.body(body).map_err(|_| ClientError::Protocol)?;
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
            // After a 201, an oversized response is a protocol failure,
            // not a server 413/refusal: storage may already have committed.
            let response_limit = if expected == StatusCode::CREATED {
                ClientError::Protocol
            } else {
                ClientError::Limit
            };
            let length = if response.headers().contains_key(header::CONTENT_LENGTH) {
                let n = one(response.headers(), "content-length")?
                    .parse::<usize>()
                    .map_err(|_| ClientError::Protocol)?;
                if n > max {
                    return Err(response_limit);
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
                    return Err(response_limit);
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
                    BodyFormat::Empty,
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
                BodyFormat::Json,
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
            observed_folder: None,
            files: BTreeMap::new(),
        });
        Ok(())
    }
    pub async fn roots(&mut self) -> Result<Vec<RemoteRoot>, ClientError> {
        if let Some(session) = self.session.as_mut() {
            session.roots.clear();
            session.observed_folder = None;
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
                    BodyFormat::Empty,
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
        let session = self.session.as_mut().ok_or(ClientError::Refused)?;
        session.observed_folder = None;
        session.files.clear();
        if !session.roots.contains(folder) {
            return Err(ClientError::Refused);
        }
        let result = async {
            let session = self.session.as_ref().ok_or(ClientError::Refused)?;
            let path = format!("/v1/folders/{}", folder.as_str());
            let r = self
                .request(
                    Method::GET,
                    &path,
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    BodyFormat::Empty,
                    StatusCode::OK,
                    MAX_JSON,
                )
                .await?;
            Self::json_response(&r)?;
            parse_files(&r.body)
        }
        .await;
        let result = self.guard(result)?;
        let session = self.session.as_mut().ok_or(ClientError::Refused)?;
        session.observed_folder = Some(folder.clone());
        session.files = result.iter().map(|r| (r.id.clone(), r.clone())).collect();
        Ok(result)
    }

    /// Trusted native caller only, after distinct explicit write confirmation.
    /// The folder must be in the current observed roots AND be the latest
    /// successfully listed folder. An opaque ID alone is not write authority.
    /// The server independently rechecks its real ACL, name, quota and digest.
    /// This method only creates a new file, never replaces one.
    pub async fn upload_new(
        &mut self,
        folder: &FolderId,
        label: &DisplayName,
        payload: PreparedUpload,
    ) -> Result<UploadReceipt, UploadError> {
        let session = self
            .session
            .as_ref()
            .ok_or(UploadError::Rejected(ClientError::Refused))?;
        if !session.roots.contains(folder)
            || session.observed_folder.as_ref() != Some(folder)
            || session
                .files
                .values()
                .any(|row| row.label.as_str().eq_ignore_ascii_case(label.as_str()))
        {
            return Err(UploadError::Rejected(ClientError::Refused));
        }
        // Move the entire session out BEFORE the await. Dropping/cancelling
        // this future cannot resurrect a stale bearer or observation. Every
        // unsuccessful mutation attempt requires an explicit new session.
        let mut session = self
            .session
            .take()
            .ok_or(UploadError::Rejected(ClientError::Refused))?;
        session.observed_folder = None;
        let previous = std::mem::take(&mut session.files);
        let PreparedUpload {
            source,
            size,
            source_digest,
        } = payload;
        let expected_size = size as u64;
        let result = async {
            let completed = Arc::new(AtomicBool::new(false));
            let body = match source {
                UploadSource::Bytes(bytes) => {
                    completed.store(true, Ordering::Release);
                    full_body(bytes)
                }
                UploadSource::Reader(mut reader) if size == 0 => {
                    // Hyper may never poll a zero-length body. Verify EOF
                    // and the independent empty hash before any HTTP request.
                    let mut extra = Zeroizing::new([0u8; 1]);
                    let n = timeout(REQUEST_TIMEOUT, reader.read(&mut *extra))
                        .await
                        .map_err(|_| ClientError::Offline)?
                        .map_err(|_| ClientError::Integrity)?;
                    if n != 0 || encode_hex(&Sha256::digest([])).as_str() != source_digest.as_str()
                    {
                        return Err(ClientError::Integrity);
                    }
                    completed.store(true, Ordering::Release);
                    full_body(Zeroizing::new(vec![]))
                }
                UploadSource::Reader(reader) => {
                    VerifiedUploadBody::new(reader, size, source_digest.clone(), completed.clone())
                        .boxed_unsync()
                }
            };
            let response = self
                .request_body(
                    Method::POST,
                    "/v1/upload",
                    Some(&*session.bearer),
                    body,
                    size,
                    BodyFormat::Upload {
                        folder,
                        label,
                        digest: &source_digest,
                    },
                    StatusCode::CREATED,
                    MAX_JSON,
                )
                .await?;
            if !completed.load(Ordering::Acquire) {
                return Err(ClientError::Integrity);
            }
            parse_upload_reply(&response, expected_size, &previous, source_digest)
        }
        .await;
        match result {
            Ok(receipt) => {
                self.session = Some(session);
                Ok(receipt)
            }
            Err(error) => Err(upload_failure(error)),
        }
    }

    pub async fn download(&mut self, file: &FileId) -> Result<VerifiedDownload, ClientError> {
        let selected = self
            .session
            .as_ref()
            .and_then(|s| s.files.get(file))
            .filter(|row| row.size_bytes.is_some())
            .cloned()
            .ok_or(ClientError::Refused)?;
        let result = async {
            let session = self.session.as_ref().ok_or(ClientError::Refused)?;
            let meta_path = format!("/v1/files/{}/proof", file.as_str());
            let metadata = self
                .request(
                    Method::GET,
                    &meta_path,
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    BodyFormat::Empty,
                    StatusCode::OK,
                    MAX_JSON,
                )
                .await?;
            Self::json_response(&metadata)?;
            let proof = parse_download_proof(&metadata.body, &selected)?;
            let path = format!("/v1/files/{}/revision/{}", file.as_str(), proof.revision);
            let r = self
                .request(
                    Method::GET,
                    &path,
                    Some(&*session.bearer),
                    Zeroizing::new(vec![]),
                    BodyFormat::Empty,
                    StatusCode::OK,
                    proof.size_bytes as usize,
                )
                .await?;
            let payload = verify_download(r, proof.size_bytes)?;
            bind_download_proof(payload, proof)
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
                BodyFormat::Empty,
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
    use std::io::Cursor;
    #[tokio::test]
    async fn reader_body_withholds_final_frame_until_exact_eof_and_hash() {
        let bytes = vec![b'x'; UPLOAD_CHUNK + 3];
        let digest = Digest::new(encode_hex(&Sha256::digest(&bytes)).as_str()).unwrap();
        let wrong = Digest::new(encode_hex(&Sha256::digest(b"wrong")).as_str()).unwrap();
        let mut extra = bytes.clone();
        extra.push(b'y');
        for (contents, hash) in [
            (bytes[..bytes.len() - 1].to_vec(), digest.clone()),
            (extra, digest.clone()),
            (bytes.clone(), wrong),
        ] {
            let proof = Arc::new(AtomicBool::new(false));
            let mut body = VerifiedUploadBody::new(
                Box::new(Cursor::new(contents)),
                bytes.len(),
                hash,
                proof.clone(),
            );
            assert_eq!(
                body.frame()
                    .await
                    .unwrap()
                    .unwrap()
                    .into_data()
                    .unwrap()
                    .len(),
                UPLOAD_CHUNK
            );
            assert!(body.frame().await.unwrap().is_err());
            assert!(!proof.load(Ordering::Acquire));
            assert!(body.frame().await.is_none());
        }
        let proof = Arc::new(AtomicBool::new(false));
        let mut body = VerifiedUploadBody::new(
            Box::new(Cursor::new(bytes.clone())),
            bytes.len(),
            digest,
            proof.clone(),
        );
        assert_eq!(
            body.frame()
                .await
                .unwrap()
                .unwrap()
                .into_data()
                .unwrap()
                .len(),
            UPLOAD_CHUNK
        );
        assert!(!proof.load(Ordering::Acquire));
        assert_eq!(
            &body.frame().await.unwrap().unwrap().into_data().unwrap()[..],
            b"xxx"
        );
        assert!(proof.load(Ordering::Acquire));
        assert!(body.frame().await.is_none());
    }

    #[test]
    fn upload_payload_and_receipt_validate_exact_size_hash_and_id() {
        let expected = Digest::new(encode_hex(&Sha256::digest(b"abc")).as_str()).unwrap();
        assert!(PreparedUpload::from_verified_bytes(
            Zeroizing::new(b"abc".to_vec()),
            expected.clone(),
        )
        .is_ok());
        assert!(matches!(
            PreparedUpload::from_verified_bytes(Zeroizing::new(b"abd".to_vec()), expected.clone()),
            Err(ClientError::Integrity)
        ));
        assert!(matches!(
            PreparedUpload::from_verified_bytes(
                Zeroizing::new(vec![0; MAX_UPLOAD_BYTES + 1]),
                expected.clone()
            ),
            Err(ClientError::Limit)
        ));
        let mut headers = HeaderMap::new();
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        let make_response = |body: &[u8]| NetworkResponse {
            headers: headers.clone(),
            body: Zeroizing::new(body.to_vec()),
        };
        let empty = BTreeMap::new();
        let reply = make_response(br#"{"id":"new-file","size":3}"#);
        let receipt = parse_upload_reply(&reply, 3, &empty, expected.clone()).unwrap();
        assert_eq!(receipt.source_digest, expected);
        assert_eq!(receipt.size_bytes, 3);
        assert_eq!(receipt.id.as_str(), "new-file");
        for bad in [
            br#"{"id":"../private","size":3}"#.as_slice(),
            br#"{"id":"new-file","size":4}"#.as_slice(),
            br#"{"id":"new-file","size":3,"size":3}"#.as_slice(),
            br#"{"id":"new-file","size":3,"digest":"unexpected"}"#.as_slice(),
            br#"{"id":"new-file"}"#.as_slice(),
        ] {
            let error =
                parse_upload_reply(&make_response(bad), 3, &empty, expected.clone()).unwrap_err();
            assert_eq!(upload_failure(error), UploadError::OutcomeUnconfirmed);
        }
        let id = FileId::new("new-file").unwrap();
        let previous = BTreeMap::from([(
            id.clone(),
            RemoteFile {
                id,
                label: DisplayName::new("old.txt").unwrap(),
                size_bytes: Some(3),
            },
        )]);
        assert_eq!(
            parse_upload_reply(&reply, 3, &previous, expected),
            Err(ClientError::Integrity)
        );
        assert_eq!(
            upload_failure(ClientError::Offline),
            UploadError::OutcomeUnconfirmed
        );
        assert_eq!(
            upload_failure(ClientError::Limit),
            UploadError::Rejected(ClientError::Limit)
        );
    }

    #[tokio::test]
    async fn cancellation_drops_mutation_session_without_replay() {
        use std::{
            future::Future,
            task::{Context, Waker},
        };
        use tokio::net::TcpListener;

        // Test-only client and disposable bound loopback socket. No peer
        // ever accepts the socket or sends application data.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let config =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_root_certificates(RootCertStore::empty())
                .with_no_client_auth();
        let root = FolderId::new("fixture-root").unwrap();
        let mut client = HomeCloudClient {
            address: listener.local_addr().unwrap(),
            connector: TlsConnector::from(Arc::new(config)),
            session: Some(Session {
                bearer: Zeroizing::new([0; 32]),
                roots: BTreeSet::from([root.clone()]),
                observed_folder: Some(root.clone()),
                files: BTreeMap::new(),
            }),
        };
        let label = DisplayName::new("fixture.txt").unwrap();
        let payload = || {
            let hash = Digest::new(encode_hex(&Sha256::digest(b"abc")).as_str()).unwrap();
            PreparedUpload::from_verified_bytes(Zeroizing::new(b"abc".to_vec()), hash).unwrap()
        };
        let mut operation = Box::pin(client.upload_new(&root, &label, payload()));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(operation.as_mut().poll(&mut cx).is_pending());
        drop(operation);
        assert!(!client.has_session());
        assert_eq!(
            client.upload_new(&root, &label, payload()).await,
            Err(UploadError::Rejected(ClientError::Refused))
        );
        drop(listener);
    }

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
    fn independent_download_proof_rejects_consistent_wrong_payload_or_selection() {
        let selected = RemoteFile {
            id: FileId::new("one").unwrap(),
            label: DisplayName::new("safe.txt").unwrap(),
            size_bytes: Some(3),
        };
        let expected = encode_hex(&Sha256::digest(b"abc"));
        let wrong = encode_hex(&Sha256::digest(b"abd"));
        let body = format!(
            r#"{{"id":"one","label":"safe.txt","revision":1,"size":3,"sha256":"{}"}}"#,
            expected.as_str()
        );
        let proof = parse_download_proof(body.as_bytes(), &selected).unwrap();
        let other_payload = VerifiedPayload {
            digest: Digest::new(wrong.as_str()).unwrap(),
            bytes: Zeroizing::new(b"abd".to_vec()),
        };
        assert!(matches!(
            bind_download_proof(other_payload, proof.clone()),
            Err(ClientError::Integrity)
        ));
        let good = VerifiedPayload {
            digest: Digest::new(expected.as_str()).unwrap(),
            bytes: Zeroizing::new(b"abc".to_vec()),
        };
        let verified = bind_download_proof(good, proof).unwrap();
        assert_eq!(verified.observed_file(), &selected.id);
        assert_eq!(verified.observed_label(), &selected.label);
        assert_eq!(verified.observed_revision(), 1);
        assert_eq!(
            verified.independent_source_digest().as_str(),
            expected.as_str()
        );
        for bad in [
            body.replace(r#""revision":1"#, r#""revision":0"#),
            body.replace(r#""id":"one""#, r#""id":"two""#),
            body.replace(r#""label":"safe.txt""#, r#""label":"../private""#),
            body.replace(r#""size":3"#, r#""size":4"#),
        ] {
            assert!(parse_download_proof(bad.as_bytes(), &selected).is_err());
        }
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
