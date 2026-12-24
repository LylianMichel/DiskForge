//! Rust-side read-only explorer adapter for an already authenticated native
//! client. Not registered as a Tauri command. The renderer never supplies
//! credentials, endpoint, certificate, remote IDs or arbitrary paths.
use crate::remote_client::{ClientError, HomeCloudClient, RemoteRoot};
use rand_core::{OsRng, RngCore};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplorerError {
    Disconnected,
    Stale,
    Refused,
    Offline,
    Trust,
    Protocol,
    Integrity,
    Limit,
    Busy,
}
impl From<ClientError> for ExplorerError {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Refused => Self::Refused,
            ClientError::Offline => Self::Offline,
            ClientError::Trust => Self::Trust,
            ClientError::Protocol => Self::Protocol,
            ClientError::Integrity => Self::Integrity,
            ClientError::Limit => Self::Limit,
            ClientError::Busy => Self::Busy,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplorerKind {
    Root,
    File,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerEntry {
    /// Display slot within this one current snapshot; never a remote ID.
    pub slot: usize,
    pub kind: ExplorerKind,
    pub label: String,
    pub size_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplorerAccess {
    /// Capability of this adapter, NOT a claim about the full account rights.
    ReadOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplorerSource {
    HomeCloudLoopback,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerPage {
    pub revision: String,
    pub source: ExplorerSource,
    pub access: ExplorerAccess,
    pub folder_label: Option<String>,
    pub entries: Vec<ExplorerEntry>,
}

/// One adapter owns one authenticated client. It cannot change account or
/// trust settings. Mutable exclusive access serializes native operations.
/// A fresh random snapshot revision fences queued UI selections across
/// reconnects and refreshes. It is not a bearer token or a grant.
pub struct HomeCloudExplorer {
    client: HomeCloudClient,
    roots: Option<(String, Vec<RemoteRoot>)>,
}
impl HomeCloudExplorer {
    /// Called only by trusted Rust after explicit native confirmation and
    /// TLS-authenticated login; credentials are not accepted here.
    pub fn from_authenticated(client: HomeCloudClient) -> Result<Self, ExplorerError> {
        if !client.has_session() {
            return Err(ExplorerError::Disconnected);
        }
        Ok(Self {
            client,
            roots: None,
        })
    }

    fn revision() -> Result<String, ExplorerError> {
        let mut bytes = [0u8; 16];
        OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|_| ExplorerError::Refused)?;
        Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    fn page(
        revision: String,
        folder_label: Option<String>,
        entries: Vec<ExplorerEntry>,
    ) -> ExplorerPage {
        ExplorerPage {
            revision,
            source: ExplorerSource::HomeCloudLoopback,
            access: ExplorerAccess::ReadOnly,
            folder_label,
            entries,
        }
    }

    pub fn has_session(&self) -> bool {
        self.client.has_session()
    }

    /// The listing is always freshly authorized by the actual server.
    pub async fn roots(&mut self) -> Result<ExplorerPage, ExplorerError> {
        self.roots = None;
        if !self.has_session() {
            return Err(ExplorerError::Disconnected);
        }
        let revision = Self::revision()?;
        let roots = self.client.roots().await?;
        let entries = roots
            .iter()
            .enumerate()
            .map(|(slot, root)| ExplorerEntry {
                slot,
                kind: ExplorerKind::Root,
                label: root.label.as_str().to_owned(),
                size_bytes: None,
            })
            .collect();
        self.roots = Some((revision.clone(), roots));
        Ok(Self::page(revision, None, entries))
    }

    /// Only a slot observed in this adapter's latest root listing can be
    /// opened. Consume that snapshot even on refusal or cancellation.
    /// No server ID supplied by the renderer can reach the client.
    pub async fn open_root(
        &mut self,
        revision: &str,
        slot: usize,
    ) -> Result<ExplorerPage, ExplorerError> {
        let observation = self.roots.take();
        if !self.has_session() {
            return Err(ExplorerError::Disconnected);
        }
        let (current, roots) = observation.ok_or(ExplorerError::Stale)?;
        if revision != current {
            return Err(ExplorerError::Stale);
        }
        let root = roots.get(slot).ok_or(ExplorerError::Refused)?;
        let revision = Self::revision()?;
        let files = self.client.files(&root.id).await?;
        let entries = files
            .into_iter()
            .enumerate()
            .map(|(slot, file)| ExplorerEntry {
                slot,
                kind: ExplorerKind::File,
                label: file.label.as_str().to_owned(),
                size_bytes: file.size_bytes,
            })
            .collect();
        Ok(Self::page(
            revision,
            Some(root.label.as_str().to_owned()),
            entries,
        ))
    }

    /// Ends the native session; no reusable renderer state is returned.
    /// Offline logout cannot confirm server revocation.
    pub async fn disconnect(mut self) -> Result<(), ExplorerError> {
        self.roots = None;
        self.client.disconnect().await.map_err(Into::into)
    }
}
