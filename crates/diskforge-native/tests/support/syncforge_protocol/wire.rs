use diskforge_domain::syncforge::sync_contract::{
    Digest, EntryKind, Error as ContractError, FileVersion, Identifier, Manifest, RelativeName,
    MAX_FIXTURE_ENTRIES, MAX_SAFE_INTEGER,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROTOCOL_VERSION: u8 = 1;
pub const MAX_MESSAGE_BYTES: usize = 512 * 1024;
pub const MAX_BLOCK_BYTES: u64 = 1024 * 1024;
pub const MAX_BLOCKS_PER_FILE: usize = 256;
pub const MAX_BLOCKS_TOTAL: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    PayloadLimit,
    Malformed,
    Version,
    Id,
    Scope,
    Revision,
    Fingerprint,
    Evidence,
    Blocks,
    Path,
    Contract(ContractError),
    Duplicate,
    Nonce,
    Permission,
    Incomplete,
    Stale,
    Refusal,
}
impl From<ContractError> for ProtocolError {
    fn from(value: ContractError) -> Self {
        Self::Contract(value)
    }
}
pub(crate) fn valid_counter(n: u64) -> bool {
    n > 0 && n <= MAX_SAFE_INTEGER
}
pub(crate) fn fixture_fingerprint(s: &str) -> bool {
    s.starts_with("fixture-fp-") && s.len() > 11 && Identifier::new(s).is_ok()
}

/// Conservative literal wire names: reuse S15 validation and restrict to
/// ASCII safe characters + precomposed Latin-1 letters for Unicode fixtures.
/// No normalization, percent decoding, or native path construction.
pub(crate) fn safe_wire_name(parts: &[String]) -> Result<RelativeName, ProtocolError> {
    if parts.iter().any(|part| {
        part.starts_with([' ', '.'])
            || part.chars().any(|c| {
                let latin = matches!(c,'À'..='Ö'|'Ø'..='Þ'|'à'..='ö'|'ø'..='ÿ') && c != 'ß';
                !(c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') || latin)
            })
    }) {
        return Err(ProtocolError::Path);
    }
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    RelativeName::new(&parts).map_err(|_| ProtocolError::Path)
}
pub(crate) fn folded(name: &RelativeName) -> Vec<String> {
    name.segments().iter().map(|s| s.to_uppercase()).collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireKind {
    File,
    Directory,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireBlock {
    pub offset: u64,
    pub size_bytes: u64,
    pub sha256_fixture_label: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireEntry {
    pub segments: Vec<String>,
    pub version_id: String,
    pub base_revision: Option<String>,
    pub kind: WireKind,
    pub size_bytes: Option<u64>,
    pub sha256_fixture_label: Option<String>,
    pub blocks: Option<Vec<WireBlock>>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireManifest {
    pub share_id: String,
    pub device_id: String,
    pub generation: u64,
    pub complete: bool,
    pub entries: Vec<WireEntry>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    Unavailable,
    Permission,
    Stale,
    Incompatible,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireRefusal {
    pub code: RefusalCode,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum WireBody {
    Manifest(WireManifest),
    Refusal(WireRefusal),
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireEnvelope {
    pub schema_version: u8,
    pub pair_id: String,
    pub sender_device: String,
    pub recipient_device: String,
    pub share_id: String,
    pub folder_id: String,
    pub scope_generation: u64,
    pub policy_revision: u64,
    pub nonce: String,
    pub fingerprint_label: String,
    pub body: WireBody,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockEvidence {
    offset: u64,
    size_bytes: u64,
    digest: Digest,
}
impl BlockEvidence {
    pub fn offset(&self) -> u64 {
        self.offset
    }
    pub fn size_bytes(&self) -> u64 {
        self.size_bytes
    }
    pub fn digest(&self) -> &Digest {
        &self.digest
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedIndex {
    manifest: Manifest,
    blocks: BTreeMap<RelativeName, Vec<BlockEvidence>>,
}
impl ValidatedIndex {
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn blocks(&self, name: &RelativeName) -> Option<&[BlockEvidence]> {
        self.blocks.get(name).map(Vec::as_slice)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Header {
    pub(crate) pair: Identifier,
    pub(crate) sender: Identifier,
    pub(crate) recipient: Identifier,
    pub(crate) share: Identifier,
    pub(crate) folder: Identifier,
    pub(crate) scope_generation: u64,
    pub(crate) policy_revision: u64,
    pub(crate) nonce: Identifier,
    pub(crate) fingerprint_label: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MessageBody {
    Manifest(ValidatedIndex),
    Refusal(RefusalCode),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedMessage {
    pub(crate) header: Header,
    pub(crate) body: MessageBody,
}
impl ValidatedMessage {
    pub fn body(&self) -> &MessageBody {
        &self.body
    }
}

fn blocks(
    entry: &WireEntry,
    size: Option<u64>,
    hash: Option<&Digest>,
) -> Result<Option<Vec<BlockEvidence>>, ProtocolError> {
    let Some(wire) = &entry.blocks else {
        return Ok(None);
    };
    let total = size
        .filter(|_| entry.kind == WireKind::File && hash.is_some())
        .ok_or(ProtocolError::Evidence)?;
    if wire.len() > MAX_BLOCKS_PER_FILE {
        return Err(ProtocolError::Blocks);
    }
    let mut offset = 0u64;
    let mut result = Vec::new();
    for block in wire {
        if block.offset != offset || block.size_bytes == 0 || block.size_bytes > MAX_BLOCK_BYTES {
            return Err(ProtocolError::Blocks);
        }
        offset = offset
            .checked_add(block.size_bytes)
            .filter(|n| *n <= total)
            .ok_or(ProtocolError::Blocks)?;
        result.push(BlockEvidence {
            offset: block.offset,
            size_bytes: block.size_bytes,
            digest: Digest::new(&block.sha256_fixture_label)?,
        });
    }
    if offset != total {
        return Err(ProtocolError::Blocks);
    }
    Ok(Some(result))
}
fn index(wire: WireManifest, header: &Header) -> Result<ValidatedIndex, ProtocolError> {
    if wire.share_id != header.share.as_str() || wire.device_id != header.sender.as_str() {
        return Err(ProtocolError::Scope);
    }
    if !valid_counter(wire.generation) {
        return Err(ProtocolError::Revision);
    }
    if wire.entries.len() > MAX_FIXTURE_ENTRIES {
        return Err(ProtocolError::PayloadLimit);
    }
    let mut entries = Vec::new();
    let mut block_index = BTreeMap::new();
    let mut block_count = 0usize;
    for entry in wire.entries {
        let name = safe_wire_name(&entry.segments)?;
        let hash = entry
            .sha256_fixture_label
            .as_deref()
            .map(Digest::new)
            .transpose()?;
        if let Some(evidence) = blocks(&entry, entry.size_bytes, hash.as_ref())? {
            block_count = block_count
                .checked_add(evidence.len())
                .filter(|n| *n <= MAX_BLOCKS_TOTAL)
                .ok_or(ProtocolError::Blocks)?;
            block_index.insert(name.clone(), evidence);
        }
        let kind = match entry.kind {
            WireKind::File => EntryKind::File,
            WireKind::Directory => EntryKind::Directory,
        };
        entries.push(FileVersion::new(
            name,
            Identifier::new(&entry.version_id)?,
            entry
                .base_revision
                .as_deref()
                .map(Identifier::new)
                .transpose()?,
            kind,
            entry.size_bytes,
            hash,
        )?);
    }
    Ok(ValidatedIndex {
        manifest: Manifest::new(
            header.share.clone(),
            header.sender.clone(),
            wire.generation,
            wire.complete,
            entries,
        )?,
        blocks: block_index,
    })
}

/// Strict byte boundary. No decoder allocates past a bounded input, no
/// malformed message enters validated types. No file/network I/O here.
pub fn decode(bytes: &[u8]) -> Result<ValidatedMessage, ProtocolError> {
    if bytes.is_empty() || bytes.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::PayloadLimit);
    }
    let wire: WireEnvelope = serde_json::from_slice(bytes).map_err(|_| ProtocolError::Malformed)?;
    if wire.schema_version != PROTOCOL_VERSION {
        return Err(ProtocolError::Version);
    }
    if !valid_counter(wire.scope_generation) || !valid_counter(wire.policy_revision) {
        return Err(ProtocolError::Revision);
    }
    if !fixture_fingerprint(&wire.fingerprint_label) {
        return Err(ProtocolError::Fingerprint);
    }
    let header = Header {
        pair: Identifier::new(&wire.pair_id)?,
        sender: Identifier::new(&wire.sender_device)?,
        recipient: Identifier::new(&wire.recipient_device)?,
        share: Identifier::new(&wire.share_id)?,
        folder: Identifier::new(&wire.folder_id)?,
        scope_generation: wire.scope_generation,
        policy_revision: wire.policy_revision,
        nonce: Identifier::new(&wire.nonce)?,
        fingerprint_label: wire.fingerprint_label,
    };
    if header.sender == header.recipient {
        return Err(ProtocolError::Scope);
    }
    let body = match wire.body {
        WireBody::Manifest(m) => MessageBody::Manifest(index(m, &header)?),
        WireBody::Refusal(r) => MessageBody::Refusal(r.code),
    };
    Ok(ValidatedMessage { header, body })
}
/// Serialization is fixture-only; validate the exact serialized form before use.
pub fn encode_fixture(message: &WireEnvelope) -> Result<Vec<u8>, ProtocolError> {
    let bytes = serde_json::to_vec(message).map_err(|_| ProtocolError::Malformed)?;
    decode(&bytes)?;
    Ok(bytes)
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture(sender: &str, recipient: &str) -> WireEnvelope {
        let entry = WireEntry {
            segments: vec!["épreuve.txt".into()],
            version_id: format!("v-{sender}"),
            base_revision: None,
            kind: WireKind::File,
            size_bytes: Some(7),
            sha256_fixture_label: Some("a".repeat(64)),
            blocks: Some(vec![WireBlock {
                offset: 0,
                size_bytes: 7,
                sha256_fixture_label: "b".repeat(64),
            }]),
        };
        WireEnvelope {
            schema_version: 1,
            pair_id: "fixture-pair".into(),
            sender_device: sender.into(),
            recipient_device: recipient.into(),
            share_id: "fixture-share".into(),
            folder_id: format!("folder-{sender}"),
            scope_generation: 1,
            policy_revision: 1,
            nonce: format!("nonce-{sender}"),
            fingerprint_label: format!("fixture-fp-{sender}"),
            body: WireBody::Manifest(WireManifest {
                share_id: "fixture-share".into(),
                device_id: sender.into(),
                generation: 1,
                complete: true,
                entries: vec![entry],
            }),
        }
    }
    #[test]
    fn roundtrip_unicode_and_known_synthetic_evidence() {
        let bytes = encode_fixture(&fixture("a", "b")).unwrap();
        let value = decode(&bytes).unwrap();
        let MessageBody::Manifest(index) = value.body() else {
            panic!("manifest")
        };
        let entry = &index.manifest().entries()[0];
        assert_eq!(entry.name().segments(), &["épreuve.txt"]);
        assert_eq!(entry.size_bytes(), Some(7));
        assert_eq!(index.blocks(entry.name()).unwrap().len(), 1);
    }
    #[test]
    fn rejects_unknown_fields_version_scope_and_invalid_blocks() {
        let mut wire = fixture("a", "b");
        wire.schema_version = 2;
        assert_eq!(encode_fixture(&wire), Err(ProtocolError::Version));
        let mut wire = fixture("a", "b");
        wire.share_id = "foreign".into();
        assert_eq!(encode_fixture(&wire), Err(ProtocolError::Scope));
        let mut wire = fixture("a", "b");
        if let WireBody::Manifest(m) = &mut wire.body {
            m.entries[0].blocks.as_mut().unwrap()[0].offset = 1;
        }
        assert_eq!(encode_fixture(&wire), Err(ProtocolError::Blocks));
        let mut value = serde_json::to_value(fixture("a", "b")).unwrap();
        value["raw_path"] = serde_json::json!("X:\\private");
        assert_eq!(
            decode(&serde_json::to_vec(&value).unwrap()),
            Err(ProtocolError::Malformed)
        );
        assert_eq!(
            decode(&vec![0; MAX_MESSAGE_BYTES + 1]),
            Err(ProtocolError::PayloadLimit)
        );
    }
    #[test]
    fn partial_unknown_stays_unknown_and_cannot_claim_complete() {
        let mut wire = fixture("a", "b");
        if let WireBody::Manifest(m) = &mut wire.body {
            m.complete = false;
            m.entries[0].size_bytes = None;
            m.entries[0].sha256_fixture_label = None;
            m.entries[0].blocks = None;
        }
        let value = decode(&encode_fixture(&wire).unwrap()).unwrap();
        let MessageBody::Manifest(index) = value.body() else {
            panic!()
        };
        assert!(!index.manifest().complete());
        assert_eq!(index.manifest().entries()[0].size_bytes(), None);
        if let WireBody::Manifest(m) = &mut wire.body {
            m.complete = true;
        }
        assert!(encode_fixture(&wire).is_err());
    }
}
