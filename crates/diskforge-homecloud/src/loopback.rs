//! Optional, explicit TLS-only loopback prototype. No LAN/public binding,
//! no desktop IPC, registration route, path access or request logging.
use crate::{
    durable::{read_transport_material, DurableService},
    rate_limit::{RateLimiter, RateRefusal, RequestClass},
    storage_service::{StorageError, StorageService},
};
use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path as RoutePath, State},
    http::{header, HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use diskforge_domain::{
    homecloud::contract::{AccountId, DisplayName, FileId, FolderId},
    syncforge::sync_contract::Digest,
};
use http_body_util::BodyExt;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer},
    ServerConfig,
};
use rustls_pki_types::pem::SectionKind;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::{
    io::{Seek, SeekFrom, Write},
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot, Semaphore},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::TlsAcceptor;
use zeroize::Zeroizing;

const MAX_UPLOAD: usize = 1024 * 1024;
const MAX_CONNECTIONS: usize = 4;
const REQUEST_LIMIT: Duration = Duration::from_secs(15);
const HEADER_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoopbackError {
    Refused,
    Unavailable,
}

#[derive(Clone)]
struct Api {
    store: Arc<Mutex<DurableService>>,
    worker: Arc<Semaphore>,
    limiter: Arc<Mutex<RateLimiter>>,
    address: SocketAddr,
}
type ApiResult = Result<Response, StatusCode>;

impl Api {
    async fn execute<F>(&self, action: F) -> ApiResult
    where
        F: FnOnce(&mut StorageService) -> ApiResult + Send + 'static,
    {
        // A dropped request cannot spawn further mutations while its one
        // blocking operation still runs. No queued unbounded Argon2 jobs.
        let permit = self
            .worker
            .clone()
            .try_acquire_owned()
            .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut store = store.lock().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
            action(store.service())
        })
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    }
}
fn reject_storage(e: StorageError) -> StatusCode {
    match e {
        StorageError::Limit => StatusCode::PAYLOAD_TOO_LARGE,
        StorageError::Refused => StatusCode::FORBIDDEN,
        StorageError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        StorageError::Integrity | StorageError::Interrupted => StatusCode::CONFLICT,
    }
}
fn json_response(value: serde_json::Value) -> Response {
    Json(value).into_response()
}
fn exactly_one<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, StatusCode> {
    let mut values = headers.get_all(name).iter();
    let value = values.next().ok_or(StatusCode::BAD_REQUEST)?;
    if values.next().is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    value.to_str().map_err(|_| StatusCode::BAD_REQUEST)
}
fn hex(bytes: &[u8]) -> Zeroizing<String> {
    use std::fmt::Write;
    let mut text = Zeroizing::new(String::with_capacity(bytes.len() * 2));
    for byte in bytes {
        write!(&mut *text, "{byte:02x}").expect("String format");
    }
    text
}
fn bearer(headers: &HeaderMap) -> Result<Zeroizing<[u8; 32]>, StatusCode> {
    let header = exactly_one(headers, "authorization").map_err(|_| StatusCode::UNAUTHORIZED)?;
    let raw = header
        .strip_prefix("Bearer ")
        .ok_or(StatusCode::UNAUTHORIZED)?
        .as_bytes();
    if raw.len() != 64 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    fn nibble(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        }
    }
    let mut bytes = Zeroizing::new([0u8; 32]);
    for (i, pair) in raw.chunks_exact(2).enumerate() {
        bytes[i] = (nibble(pair[0]).ok_or(StatusCode::UNAUTHORIZED)? << 4)
            | nibble(pair[1]).ok_or(StatusCode::UNAUTHORIZED)?;
    }
    Ok(bytes)
}
// Private extension populated only from the accepted TCP socket. An HTTP
// header cannot create or change this value.
#[derive(Clone, Copy)]
struct AcceptedPeer(SocketAddr);

fn admission(
    limiter: &Mutex<RateLimiter>,
    request: &Request<axum::body::Body>,
) -> Result<(), StatusCode> {
    let peer = request
        .extensions()
        .get::<AcceptedPeer>()
        .filter(|peer| peer.0.ip().is_loopback())
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let class = if request.uri().path() == "/v1/login" {
        RequestClass::Authentication
    } else {
        RequestClass::Content
    };
    limiter
        .lock()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .admit(peer.0.ip(), class)
        .map_err(|error| match error {
            RateRefusal::Limited => StatusCode::TOO_MANY_REQUESTS,
            RateRefusal::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        })
}

fn private_response(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        header::HeaderValue::from_static("nosniff"),
    );
    response
}

async fn boundary(
    State(api): State<Api>,
    request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    // Admission precedes Host validation, body extraction, Argon2 and all
    // storage operations. Malformed requests and unknown routes still count.
    // Forwarded and X-Forwarded-For are deliberately never consulted.
    if let Err(status) = admission(&api.limiter, &request) {
        let mut response = status.into_response();
        if status == StatusCode::TOO_MANY_REQUESTS {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, header::HeaderValue::from_static("60"));
        }
        return private_response(response);
    }
    // Reject DNS-rebinding/browser requests, query secrets, cookies, and any
    // supplied Host other than the exact loopback address that was bound.
    let headers = request.headers();
    let expected = api.address.to_string();
    if request.uri().query().is_some()
        || request.uri().authority().is_some()
        || headers.contains_key("origin")
        || headers.contains_key("cookie")
        || exactly_one(headers, "host").ok() != Some(expected.as_str())
    {
        return private_response(StatusCode::BAD_REQUEST.into_response());
    }
    private_response(next.run(request).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    account: String,
    password: String,
}
async fn login(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> ApiResult {
    if exactly_one(&headers, "content-type")? != "application/json" {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    // Parser failures are fixed status, never reflected input/error messages.
    if body.len() > 512 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let login: Login = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    let password = Zeroizing::new(login.password);
    let account = AccountId::new(&login.account).map_err(|_| StatusCode::UNAUTHORIZED)?;
    api.execute(move |store| {
        let token = store
            .login(&account, password.as_bytes())
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        let secret = hex(token.bearer());
        Ok(json_response(json!({"token": &*secret})))
    })
    .await
}
async fn roots(State(api): State<Api>, headers: HeaderMap) -> ApiResult {
    let key = bearer(&headers)?;
    api.execute(move|store|{
        let rows=store.roots(&*key).map_err(reject_storage)?;
        Ok(json_response(json!({"roots":rows.iter().map(|r|json!({"id":r.id.as_str(),"label":r.label.as_str()})).collect::<Vec<_>>()})))
    }).await
}
async fn files(
    State(api): State<Api>,
    headers: HeaderMap,
    RoutePath(raw): RoutePath<String>,
) -> ApiResult {
    let key = bearer(&headers)?;
    let id = FolderId::new(&raw).map_err(|_| StatusCode::FORBIDDEN)?;
    api.execute(move|store|{
        let records=store.files(&*key,&id).map_err(reject_storage)?;
        let rows=match records{crate::local_service::FolderView::Empty=>vec![],crate::local_service::FolderView::Ready(rows)=>rows};
        Ok(json_response(json!({"files":rows.iter().map(|r|json!({"id":r.id.as_str(),"label":r.label.as_str(),"size":r.size_bytes})).collect::<Vec<_>>()})))
    }).await
}
async fn download_proof(
    State(api): State<Api>,
    headers: HeaderMap,
    RoutePath(raw): RoutePath<String>,
) -> ApiResult {
    let key = bearer(&headers)?;
    let id = FileId::new(&raw).map_err(|_| StatusCode::FORBIDDEN)?;
    api.execute(move |store| {
        let proof = store.download_proof(&*key, &id).map_err(reject_storage)?;
        Ok(json_response(json!({
            "id": proof.file.as_str(),
            "label": proof.label.as_str(),
            "revision": proof.revision,
            "size": proof.size_bytes,
            "sha256": proof.digest.as_str(),
        })))
    })
    .await
}

async fn download_checked(
    State(api): State<Api>,
    headers: HeaderMap,
    RoutePath((raw, revision)): RoutePath<(String, String)>,
) -> ApiResult {
    let key = bearer(&headers)?;
    let id = FileId::new(&raw).map_err(|_| StatusCode::FORBIDDEN)?;
    let observed = revision.parse::<u64>().map_err(|_| StatusCode::FORBIDDEN)?;
    if observed == 0
        || observed > diskforge_domain::syncforge::sync_contract::MAX_SAFE_INTEGER
        || observed.to_string() != revision
    {
        return Err(StatusCode::FORBIDDEN);
    }
    api.execute(move |store| {
        let mut output = Vec::new();
        store
            .download_at_revision(&*key, &id, observed, &mut output)
            .map_err(reject_storage)?;
        download_response(output)
    })
    .await
}

async fn download(
    State(api): State<Api>,
    headers: HeaderMap,
    RoutePath(raw): RoutePath<String>,
) -> ApiResult {
    let key = bearer(&headers)?;
    let id = FileId::new(&raw).map_err(|_| StatusCode::FORBIDDEN)?;
    api.execute(move |store| {
        let mut output = Vec::new();
        store
            .download(&*key, &id, &mut output)
            .map_err(reject_storage)?;
        download_response(output)
    })
    .await
}

fn download_response(output: Vec<u8>) -> ApiResult {
    // Store already verified the committed blob. Bind exact response bytes to
    // a trusted TLS response digest, not a user-provided label.
    let digest = hex(&Sha256::digest(&output));
    let value =
        header::HeaderValue::from_str(&digest).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let mut response =
        ([(header::CONTENT_TYPE, "application/octet-stream")], output).into_response();
    response.headers_mut().insert("x-homecloud-sha256", value);
    Ok(response)
}
async fn logout(State(api): State<Api>, headers: HeaderMap) -> ApiResult {
    let key = bearer(&headers)?;
    api.execute(move |store| {
        store.logout(&*key).map_err(reject_storage)?;
        Ok(StatusCode::NO_CONTENT.into_response())
    })
    .await
}
// Keep the request-body queue at one 64-KiB chunk. Never collect the entire
// HTTP body in memory, and never signal EOF on error, cancellation or short
// input. The transport worker owns an anonymous spool until proof is complete.
const UPLOAD_CHUNK: usize = 64 * 1024;
enum UploadFrame {
    Data(Bytes),
    Complete,
}

async fn forward_upload(
    body: Body,
    expected: usize,
    sender: mpsc::Sender<UploadFrame>,
) -> Result<(), StatusCode> {
    let result = forward_upload_frames(body, expected, &sender).await;
    // Explicitly disconnect the reader before the caller awaits the worker,
    // including errors. A cancelled future drops this owned sender too.
    drop(sender);
    result
}

async fn forward_upload_frames(
    mut body: Body,
    expected: usize,
    sender: &mpsc::Sender<UploadFrame>,
) -> Result<(), StatusCode> {
    let mut received = 0usize;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| StatusCode::BAD_REQUEST)?;
        let bytes = frame.into_data().map_err(|_| StatusCode::BAD_REQUEST)?;
        received = received
            .checked_add(bytes.len())
            .ok_or(StatusCode::PAYLOAD_TOO_LARGE)?;
        if received > expected || received > MAX_UPLOAD {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        for chunk in bytes.chunks(UPLOAD_CHUNK) {
            // Do not retain the backing allocation of a larger frame in the
            // reader queue. Await backpressure before the next chunk/frame.
            sender
                .send(UploadFrame::Data(Bytes::copy_from_slice(chunk)))
                .await
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        }
    }
    if received != expected {
        return Err(StatusCode::BAD_REQUEST);
    }
    sender
        .send(UploadFrame::Complete)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

async fn upload(State(api): State<Api>, headers: HeaderMap, body: Body) -> ApiResult {
    let key = bearer(&headers)?;
    if headers.contains_key("transfer-encoding") {
        return Err(StatusCode::BAD_REQUEST);
    }
    if exactly_one(&headers, "content-type")? != "application/octet-stream" {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let expected_size = exactly_one(&headers, "content-length")?
        .parse::<usize>()
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if expected_size > MAX_UPLOAD {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let folder = FolderId::new(exactly_one(&headers, "x-homecloud-folder")?)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let label = DisplayName::new(exactly_one(&headers, "x-homecloud-label")?)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let digest = Digest::new(exactly_one(&headers, "x-homecloud-sha256")?)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let (sender, mut receiver) = mpsc::channel(1);
    let (ready, authorized) = oneshot::channel();
    // The existing one-operation semaphore remains held for the complete
    // stream. No unbounded queued workers, ambient spool paths or temporary
    // names. The connection timeout bounds a slow peer; dropping the handler
    // drops the sender and no Complete marker can follow a partial body.
    let worker = api.execute(move |store| {
        let mut spool = store
            .open_upload_spool(&*key, &folder, expected_size as u64)
            .map_err(reject_storage)?;
        ready.send(()).map_err(|_| StatusCode::CONFLICT)?;
        let mut received = 0usize;
        let mut hash = Sha256::new();
        loop {
            match receiver.blocking_recv() {
                Some(UploadFrame::Data(bytes)) => {
                    received = received
                        .checked_add(bytes.len())
                        .ok_or(StatusCode::PAYLOAD_TOO_LARGE)?;
                    if bytes.len() > UPLOAD_CHUNK
                        || received > expected_size
                        || received > MAX_UPLOAD
                    {
                        return Err(StatusCode::PAYLOAD_TOO_LARGE);
                    }
                    spool
                        .write_all(&bytes)
                        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
                    hash.update(&bytes);
                }
                Some(UploadFrame::Complete) => break,
                // Cancellation, broken TLS body or failed producer is not an
                // EOF. Closing drops the anonymous inode without a quota row.
                None => return Err(StatusCode::BAD_REQUEST),
            }
        }
        if received != expected_size || hex(&hash.finalize()).as_str() != digest.as_str() {
            return Err(StatusCode::CONFLICT);
        }
        spool
            .seek(SeekFrom::Start(0))
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        // Only a completely verified body is eligible for the existing
        // quota reservation and internal-ID stage; live bearer/folder and
        // the independent final SHA-256 are checked again by the service.
        let result = store
            .upload(
                &*key,
                &folder,
                label.as_str(),
                expected_size as u64,
                digest.as_str(),
                &mut spool,
            )
            .map_err(reject_storage)?;
        Ok((
            StatusCode::CREATED,
            Json(json!({"id":result.file.as_str(),"size": result.size_bytes})),
        )
            .into_response())
    });
    tokio::pin!(worker);
    let accepted = tokio::select! {
        result = &mut worker => return result,
        result = authorized => result,
    };
    if accepted.is_err() {
        return worker.await;
    }
    let forwarding = forward_upload(body, expected_size, sender);
    tokio::pin!(forwarding);
    tokio::select! {
        result = &mut worker => result,
        result = &mut forwarding => {
            // The producer has dropped its sender on success or error.
            // Wait for the worker to release its private inode and permit.
            let response = worker.await;
            result?;
            response
        }
    }
}

fn router(api: Api) -> Router {
    Router::new()
        .route("/v1/health", get(|| async { Json(json!({"status":"ok"})) }))
        .route("/v1/login", post(login).layer(DefaultBodyLimit::max(512)))
        .route("/v1/logout", post(logout))
        .route("/v1/roots", get(roots))
        .route("/v1/folders/{id}", get(files))
        .route("/v1/files/{id}", get(download))
        .route("/v1/files/{id}/proof", get(download_proof))
        .route("/v1/files/{id}/revision/{revision}", get(download_checked))
        .route("/v1/upload", post(upload))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .layer(middleware::from_fn_with_state(api.clone(), boundary))
        .with_state(api)
}
fn tls_config(cert: &Path, key: &Path) -> Result<ServerConfig, LoopbackError> {
    let cert = read_transport_material(cert).map_err(|_| LoopbackError::Refused)?;
    let key = read_transport_material(key).map_err(|_| LoopbackError::Refused)?;
    let mut certs = Vec::<CertificateDer<'static>>::new();
    for item in crate::transport_pem::sections(cert.as_slice()) {
        let (kind, der) = item.map_err(|_| LoopbackError::Refused)?;
        match kind {
            SectionKind::Certificate => certs.push(CertificateDer::from(der.into_vec())),
            _ => return Err(LoopbackError::Refused),
        }
        if certs.len() > 4 {
            return Err(LoopbackError::Refused);
        }
    }
    // Keep the first candidate guarded until the *entire* PEM is parsed and
    // exactly one permitted key is established. A malformed trailing section,
    // mixed material or duplicate key drops and zeroizes all decoded candidates.
    let mut private = None;
    for item in crate::transport_pem::sections(key.as_slice()) {
        let (kind, der) = item.map_err(|_| LoopbackError::Refused)?;
        match kind {
            SectionKind::RsaPrivateKey | SectionKind::PrivateKey | SectionKind::EcPrivateKey => {}
            _ => return Err(LoopbackError::Refused),
        }
        if private.is_some() {
            return Err(LoopbackError::Refused);
        }
        private = Some((kind, der));
    }
    let (kind, der) = private.ok_or(LoopbackError::Refused)?;
    let mut config =
        ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| LoopbackError::Refused)?
            .with_no_client_auth()
            .with_single_cert(
                certs,
                match kind {
                    SectionKind::RsaPrivateKey => PrivateKeyDer::Pkcs1(der.into_vec().into()),
                    SectionKind::PrivateKey => PrivateKeyDer::Pkcs8(der.into_vec().into()),
                    SectionKind::EcPrivateKey => PrivateKeyDer::Sec1(der.into_vec().into()),
                    _ => return Err(LoopbackError::Refused),
                },
            )
            .map_err(|_| LoopbackError::Refused)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

/// An explicit listener from a private durable store and private PEM files.
/// The caller cannot select a host or public port. Always bind IPv4 loopback
/// with an OS-assigned ephemeral port, even outside the test harness.
pub struct LoopbackServer {
    listener: TcpListener,
    acceptor: TlsAcceptor,
    router: Router,
    address: SocketAddr,
}
impl LoopbackServer {
    pub async fn bind(
        store: DurableService,
        certificate: &Path,
        private_key: &Path,
    ) -> Result<Self, LoopbackError> {
        let config = tls_config(certificate, private_key)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(|_| LoopbackError::Unavailable)?;
        let address = listener
            .local_addr()
            .map_err(|_| LoopbackError::Unavailable)?;
        if !address.ip().is_loopback() || address.port() == 0 {
            return Err(LoopbackError::Refused);
        }
        let api = Api {
            store: Arc::new(Mutex::new(store)),
            worker: Arc::new(Semaphore::new(1)),
            limiter: Arc::new(Mutex::new(RateLimiter::default())),
            address,
        };
        Ok(Self {
            listener,
            acceptor: TlsAcceptor::from(Arc::new(config)),
            router: router(api),
            address,
        })
    }
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    /// Bounded connections and handshake/headers/full request lifetime.
    /// No TCP plaintext handling is ever registered.
    pub async fn serve(self, mut shutdown: oneshot::Receiver<()>) -> Result<(), LoopbackError> {
        let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                _=&mut shutdown=>break,
                _=tasks.join_next(),if !tasks.is_empty()=>{},
                incoming=self.listener.accept()=>{
                    let (stream,peer)=incoming.map_err(|_|LoopbackError::Unavailable)?;
                    if !peer.ip().is_loopback(){continue;}
                    let Ok(permit)=permits.clone().try_acquire_owned() else{continue;};
                    let acceptor=self.acceptor.clone();
                    let router=self.router.clone().layer(Extension(AcceptedPeer(peer)));
                    tasks.spawn(async move{
                        let _permit=permit;
                        if let Ok(Ok(stream))=timeout(HEADER_LIMIT,acceptor.accept(stream)).await{
                            let mut builder=hyper::server::conn::http1::Builder::new();
                            builder.keep_alive(false).max_headers(32).max_buf_size(16*1024).timer(TokioTimer::new()).header_read_timeout(HEADER_LIMIT);
                            let _=timeout(REQUEST_LIMIT,builder.serve_connection(TokioIo::new(stream),TowerToHyperService::new(router))).await;
                        }
                    });
                }
            }
        }
        // Stop accepting first. Finish bounded accepted requests before
        // dropping the store; do not pretend cancellation rolls back commits.
        while tasks.join_next().await.is_some() {}
        Ok(())
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;
    #[tokio::test]
    async fn transport_frames_are_bounded_and_only_exact_body_can_complete() {
        for (len, declared, expected_error) in [
            (UPLOAD_CHUNK * 2 + 17, UPLOAD_CHUNK * 2 + 17, None),
            (
                UPLOAD_CHUNK,
                UPLOAD_CHUNK + 1,
                Some(StatusCode::BAD_REQUEST),
            ),
            (
                UPLOAD_CHUNK + 1,
                UPLOAD_CHUNK,
                Some(StatusCode::PAYLOAD_TOO_LARGE),
            ),
            (
                MAX_UPLOAD + 1,
                MAX_UPLOAD + 1,
                Some(StatusCode::PAYLOAD_TOO_LARGE),
            ),
            (0, 0, None),
        ] {
            let (sender, mut receiver) = mpsc::channel(1);
            let producer = tokio::spawn(forward_upload(
                Body::from(vec![0x31; len]),
                declared,
                sender,
            ));
            let mut observed = 0usize;
            let mut completed = false;
            while let Some(frame) = receiver.recv().await {
                assert!(!completed, "no frame may follow completion");
                match frame {
                    UploadFrame::Data(bytes) => {
                        assert!(bytes.len() <= UPLOAD_CHUNK);
                        assert!(bytes.iter().all(|b| *b == 0x31));
                        observed += bytes.len();
                    }
                    UploadFrame::Complete => completed = true,
                }
            }
            assert_eq!(producer.await.unwrap().err(), expected_error);
            assert_eq!(completed, expected_error.is_none());
            assert!(observed <= declared && observed <= MAX_UPLOAD);
            if completed {
                assert_eq!(observed, declared);
            }
        }
    }

    #[tokio::test]
    async fn cancelled_producer_closes_reader_without_completion_marker() {
        let len = UPLOAD_CHUNK * 4;
        let (sender, mut receiver) = mpsc::channel(1);
        let producer = tokio::spawn(forward_upload(Body::from(vec![0x41; len]), len, sender));
        assert!(
            matches!(receiver.recv().await, Some(UploadFrame::Data(bytes)) if bytes.len() == UPLOAD_CHUNK)
        );
        // At most one other chunk can be queued; the rest still await reader
        // backpressure. Cancelling here cannot emit a complete marker.
        producer.abort();
        assert!(producer.await.unwrap_err().is_cancelled());
        while let Some(frame) = receiver.recv().await {
            assert!(matches!(frame, UploadFrame::Data(_)));
        }
    }

    #[test]
    fn rejects_missing_nonloopback_and_poisoned_peer_context() {
        let limiter = Mutex::new(RateLimiter::default());
        let mut request = Request::builder()
            .uri("/v1/login")
            .header("Forwarded", "for=127.0.0.1")
            .header("X-Forwarded-For", "127.0.0.1")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(
            admission(&limiter, &request),
            Err(StatusCode::SERVICE_UNAVAILABLE)
        );
        request
            .extensions_mut()
            .insert(AcceptedPeer("192.0.2.1:1234".parse().unwrap()));
        assert_eq!(
            admission(&limiter, &request),
            Err(StatusCode::SERVICE_UNAVAILABLE)
        );
        request
            .extensions_mut()
            .insert(AcceptedPeer("127.0.0.1:1234".parse().unwrap()));
        assert_eq!(admission(&limiter, &request), Ok(()));
        // A panic while holding the limiter must never silently reset it.
        assert!(std::panic::catch_unwind(|| {
            let _guard = limiter.lock().unwrap();
            panic!("fixture poison");
        })
        .is_err());
        assert_eq!(
            admission(&limiter, &request),
            Err(StatusCode::SERVICE_UNAVAILABLE)
        );
    }
}
