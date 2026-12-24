//! Pure fixture contract proposal P14-006. No paths resolved, cryptography, I/O,
//! permissions, persistence or network. A value never authorizes an OS operation.
use std::collections::{BTreeMap, BTreeSet};
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub const MAX_FIXTURE_ENTRIES: usize = 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Id,
    Revision,
    RelativeName,
    Digest,
    Measure,
    Kind,
    Duplicate,
    Hierarchy,
    Limit,
    MissingEvidence,
    Scope,
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Identifier(String);
impl Identifier {
    pub fn new(s: &str) -> Result<Self, Error> {
        if !(1..=64).contains(&s.len())
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(Error::Id);
        }
        Ok(Self(s.into()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RelativeName(Vec<String>);
fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c,'/'|'\\'|':'|'<'|'>'|'"'|'|'|'?'|'*'|'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'|'\u{2029}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
}
fn valid_segment(s: &str) -> bool {
    if s.is_empty()
        || s == "."
        || s == ".."
        || s.ends_with(['.', ' '])
        || s.encode_utf16().count() > 255
        || s.chars().any(unsafe_char)
    {
        return false;
    }
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p).is_some_and(|x| {
            matches!(
                x,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}
impl RelativeName {
    pub fn new(parts: &[&str]) -> Result<Self, Error> {
        if parts.is_empty()
            || parts.len() > 64
            || !parts.iter().all(|s| valid_segment(s))
            || parts.iter().map(|s| s.len() + 1).sum::<usize>() > 4096
        {
            return Err(Error::RelativeName);
        }
        Ok(Self(parts.iter().map(|s| (*s).into()).collect()))
    }
    pub fn segments(&self) -> &[String] {
        &self.0
    }
    // Conservative fixture duplicate detection, not Windows filesystem identity.
    fn key(&self) -> Vec<String> {
        self.0.iter().map(|s| s.to_uppercase()).collect()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Digest(String);
impl Digest {
    /// SHA-256-shaped fixture label only; no hash computed and no authenticity.
    pub fn new(s: &str) -> Result<Self, Error> {
        if s.len() != 64
            || !s
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(Error::Digest);
        }
        Ok(Self(s.into()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    File,
    Directory,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileVersion {
    name: RelativeName,
    version_id: Identifier,
    base_revision: Option<Identifier>,
    kind: EntryKind,
    size_bytes: Option<u64>,
    hash: Option<Digest>,
}
impl FileVersion {
    pub fn new(
        name: RelativeName,
        version_id: Identifier,
        base_revision: Option<Identifier>,
        kind: EntryKind,
        size_bytes: Option<u64>,
        hash: Option<Digest>,
    ) -> Result<Self, Error> {
        if size_bytes.is_some_and(|n| n > MAX_SAFE_INTEGER) {
            return Err(Error::Measure);
        }
        if kind == EntryKind::Directory && (size_bytes.is_some() || hash.is_some()) {
            return Err(Error::Kind);
        }
        if base_revision.as_ref() == Some(&version_id) {
            return Err(Error::Revision);
        }
        Ok(Self {
            name,
            version_id,
            base_revision,
            kind,
            size_bytes,
            hash,
        })
    }
    pub fn name(&self) -> &RelativeName {
        &self.name
    }
    pub fn version_id(&self) -> &Identifier {
        &self.version_id
    }
    pub fn base_revision(&self) -> Option<&Identifier> {
        self.base_revision.as_ref()
    }
    pub fn kind(&self) -> EntryKind {
        self.kind
    }
    pub fn size_bytes(&self) -> Option<u64> {
        self.size_bytes
    }
    pub fn hash(&self) -> Option<&Digest> {
        self.hash.as_ref()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    share_id: Identifier,
    device_id: Identifier,
    generation: u64,
    complete: bool,
    entries: Vec<FileVersion>,
}
impl Manifest {
    pub fn new(
        share_id: Identifier,
        device_id: Identifier,
        generation: u64,
        complete: bool,
        entries: Vec<FileVersion>,
    ) -> Result<Self, Error> {
        if generation == 0 || generation > MAX_SAFE_INTEGER {
            return Err(Error::Revision);
        }
        if entries.len() > MAX_FIXTURE_ENTRIES {
            return Err(Error::Limit);
        }
        let mut names = BTreeMap::new();
        let mut versions = BTreeSet::new();
        for e in &entries {
            if !versions.insert(e.version_id.clone())
                || names.insert(e.name.key(), e.kind).is_some()
            {
                return Err(Error::Duplicate);
            }
            if complete && e.kind == EntryKind::File && (e.size_bytes.is_none() || e.hash.is_none())
            {
                return Err(Error::MissingEvidence);
            }
        }
        for path in names.keys() {
            for len in 1..path.len() {
                if names.get(&path[..len]) == Some(&EntryKind::File) {
                    return Err(Error::Hierarchy);
                }
            }
        }
        Ok(Self {
            share_id,
            device_id,
            generation,
            complete,
            entries,
        })
    }
    pub fn share_id(&self) -> &Identifier {
        &self.share_id
    }
    pub fn device_id(&self) -> &Identifier {
        &self.device_id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn complete(&self) -> bool {
        self.complete
    }
    pub fn entries(&self) -> &[FileVersion] {
        &self.entries
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    AToB,
    BToA,
    Bidirectional,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixturePolicy {
    direction: Direction,
}
impl FixturePolicy {
    pub fn new(direction: Direction) -> Self {
        Self { direction }
    }
    pub fn direction(&self) -> Direction {
        self.direction
    }
    pub fn dry_run(&self) -> bool {
        true
    }
    pub fn can_apply(&self) -> bool {
        false
    }
    pub fn allows_remote_delete(&self) -> bool {
        false
    }
    pub fn auto(&self) -> bool {
        false
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixturePair {
    a: Manifest,
    b: Manifest,
    policy: FixturePolicy,
}
impl FixturePair {
    pub fn new(a: Manifest, b: Manifest, policy: FixturePolicy) -> Result<Self, Error> {
        if a.share_id != b.share_id || a.device_id == b.device_id {
            return Err(Error::Scope);
        }
        Ok(Self { a, b, policy })
    }
    pub fn a(&self) -> &Manifest {
        &self.a
    }
    pub fn b(&self) -> &Manifest {
        &self.b
    }
    pub fn policy(&self) -> FixturePolicy {
        self.policy
    }
}
