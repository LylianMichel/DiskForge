//! Proposed v1 wire DTOs, not registered as IPC commands.
//! References are correlation data, not capabilities or filesystem authority.
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;
pub const JS_MAX_SAFE: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct SafeNumber(u64);
impl TryFrom<u64> for SafeNumber {
    type Error = &'static str;
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        (value <= JS_MAX_SAFE)
            .then_some(Self(value))
            .ok_or("unsafe integer")
    }
}
impl From<SafeNumber> for u64 {
    fn from(value: SafeNumber) -> Self {
        value.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct SafeTimestamp(i64);
impl TryFrom<i64> for SafeTimestamp {
    type Error = &'static str;
    fn try_from(value: i64) -> Result<Self, Self::Error> {
        (value.unsigned_abs() <= JS_MAX_SAFE)
            .then_some(Self(value))
            .ok_or("unsafe timestamp")
    }
}
impl From<SafeTimestamp> for i64 {
    fn from(value: SafeTimestamp) -> Self {
        value.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OpaqueId(String);
impl TryFrom<String> for OpaqueId {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if (1..=64).contains(&value.len())
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            Ok(Self(value))
        } else {
            Err("invalid opaque identifier")
        }
    }
}
impl From<OpaqueId> for String {
    fn from(value: OpaqueId) -> Self {
        value.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootOrigin {
    LiveSelection,
    CachedSnapshot,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    pub root_id: Option<OpaqueId>,
    pub display_path: String,
    pub volume_id: Option<OpaqueId>,
    pub origin: RootOrigin,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryRef {
    pub root_id: OpaqueId,
    pub id: OpaqueId,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Unknown,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub entry_ref: Option<EntryRef>,
    pub display_path: String,
    pub kind: EntryKind,
    pub size_bytes: Option<SafeNumber>,
    pub modified_unix_seconds: Option<SafeTimestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Scan,
    Duplicates,
    Transfer,
    DirectoryCompare,
    GameLibrary,
    ReportExport,
    ReportRestore,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobRef {
    pub kind: JobKind,
    pub id: OpaqueId,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Selecting,
    Running,
    Completed,
    Cancelled,
    Failed,
    Interrupted,
    Uncertain,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferOutcome {
    Verified,
    VerifiedUnpublished,
    Published,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum JobResult {
    Scan,
    Duplicates,
    Transfer { outcome: TransferOutcome },
    DirectoryCompare,
    GameLibrary,
    ReportExport,
    ReportRestore,
}
impl JobResult {
    fn kind(&self) -> JobKind {
        match self {
            Self::Scan => JobKind::Scan,
            Self::Duplicates => JobKind::Duplicates,
            Self::Transfer { .. } => JobKind::Transfer,
            Self::DirectoryCompare => JobKind::DirectoryCompare,
            Self::GameLibrary => JobKind::GameLibrary,
            Self::ReportExport => JobKind::ReportExport,
            Self::ReportRestore => JobKind::ReportRestore,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub processed_bytes: Option<SafeNumber>,
    pub total_bytes: Option<SafeNumber>,
    pub processed_entries: Option<SafeNumber>,
    pub total_entries: Option<SafeNumber>,
}
impl Progress {
    fn valid(&self) -> bool {
        let bounded = |p: Option<SafeNumber>, t: Option<SafeNumber>| match (p, t) {
            (Some(p), Some(t)) => p.0 <= t.0,
            _ => true,
        };
        bounded(self.processed_bytes, self.total_bytes)
            && bounded(self.processed_entries, self.total_entries)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidInput,
    InvalidRoot,
    UnsupportedVolume,
    AccessDenied,
    LinkForbidden,
    StaleSelection,
    Collision,
    Busy,
    Cancelled,
    LimitExceeded,
    IntegrityMismatch,
    Io,
    JournalUnavailable,
    UnknownResult,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub job_ref: JobRef,
    pub status: JobStatus,
    pub complete: bool,
    pub result: Option<JobResult>,
    pub progress: Option<Progress>,
    pub error: Option<ErrorCode>,
}
impl Job {
    fn valid(&self) -> bool {
        use JobStatus::*;
        if self.complete && self.status != Completed {
            return false;
        }
        if self.progress.as_ref().is_some_and(|p| !p.valid()) {
            return false;
        }
        if self
            .result
            .as_ref()
            .is_some_and(|r| r.kind() != self.job_ref.kind)
        {
            return false;
        }
        if self.status == Completed {
            if self.error.is_some() || self.result.is_none() {
                return false;
            }
            // Only a published transfer is a successfully completed copy.
            if self.job_ref.kind == JobKind::Transfer
                && (!self.complete
                    || !matches!(
                        self.result,
                        Some(JobResult::Transfer {
                            outcome: TransferOutcome::Published
                        })
                    ))
            {
                return false;
            }
            if matches!(
                self.job_ref.kind,
                JobKind::DirectoryCompare | JobKind::ReportExport | JobKind::ReportRestore
            ) && !self.complete
            {
                return false;
            }
        } else {
            // A transfer may preserve explicit verification information without claiming success.
            if let Some(result) = &self.result {
                match result {
                    JobResult::Transfer {
                        outcome: TransferOutcome::Verified,
                    } if matches!(self.status, Running | Interrupted | Uncertain | Failed) => {}
                    JobResult::Transfer {
                        outcome: TransferOutcome::VerifiedUnpublished,
                    } if matches!(self.status, Interrupted | Uncertain | Failed) => {}
                    _ => return false,
                }
            }
            if matches!(self.status, Selecting | Running) && self.error.is_some() {
                return false;
            }
        }
        true
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobEvent {
    pub job_ref: JobRef,
    pub seq: SafeNumber,
    pub status: JobStatus,
    pub complete: bool,
    pub progress: Option<Progress>,
    pub error: Option<ErrorCode>,
}
impl JobEvent {
    fn valid(&self) -> bool {
        // Advisory only: no result or path. Completion never replaces the authoritative poll.
        (!self.complete || self.status == JobStatus::Completed)
            && (!matches!(
                self.status,
                JobStatus::Selecting | JobStatus::Running | JobStatus::Completed
            ) || self.error.is_none())
            && self.progress.as_ref().is_none_or(Progress::valid)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Payload {
    Root(Root),
    Entry(Entry),
    Job(Job),
    Error(ErrorCode),
    JobEvent(JobEvent),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: u8,
    pub payload: Payload,
}
impl Contract {
    pub fn valid(&self) -> bool {
        let display = |s: &str| !s.is_empty() && s.len() <= 131_072 && !s.contains('\0');
        self.version == VERSION
            && match &self.payload {
                Payload::Root(r) => {
                    display(&r.display_path)
                        && match r.origin {
                            RootOrigin::LiveSelection => r.root_id.is_some(),
                            RootOrigin::CachedSnapshot => r.root_id.is_none(),
                        }
                }
                Payload::Entry(e) => display(&e.display_path),
                Payload::Job(j) => j.valid(),
                Payload::Error(_) => true,
                Payload::JobEvent(e) => e.valid(),
            }
    }
    /// Exact schema, all nullable fields present, unknown fields rejected, no localized errors.
    /// Decoding a reference does NOT authorize or look up a filesystem operation.
    pub fn decode(value: serde_json::Value) -> Result<Self, ErrorCode> {
        let dto: Self =
            serde_json::from_value(value.clone()).map_err(|_| ErrorCode::InvalidInput)?;
        if !dto.valid() || serde_json::to_value(&dto).map_err(|_| ErrorCode::InvalidInput)? != value
        {
            return Err(ErrorCode::InvalidInput);
        }
        Ok(dto)
    }
    pub fn encode(&self) -> Result<serde_json::Value, ErrorCode> {
        if !self.valid() {
            return Err(ErrorCode::InvalidInput);
        }
        serde_json::to_value(self).map_err(|_| ErrorCode::InvalidInput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_contract_fixtures() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../../tests/contracts/v1.json")).unwrap();
        for case in cases.as_array().unwrap() {
            let got = Contract::decode(case["wire"].clone());
            assert_eq!(
                got.is_ok(),
                case["valid"].as_bool().unwrap(),
                "{:?}",
                case["name"]
            );
            if let Ok(dto) = got {
                assert_eq!(dto.encode().unwrap(), case["wire"]);
            }
        }
    }
}
