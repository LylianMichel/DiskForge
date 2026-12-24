//! Offline scope and grant contract, deliberately not a permission provider.
use diskforge_domain::syncforge::sync_contract::{Identifier, RelativeName, MAX_SAFE_INTEGER};

pub const MAX_SESSION_BYTES: u64 = 256 * 1024;
pub const MAX_OBJECT_BYTES: u64 = 128 * 1024;
pub const MAX_CHUNK_BYTES: u64 = 16 * 1024;
pub const MAX_REQUESTS: u64 = 128;
pub const MAX_ENTRIES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Scope,
    Path,
    ExpiredOrRevoked,
    Offline,
    ReadOnly,
    Limit,
    Quota,
    Version,
    NotFound,
    Integrity,
    Collision,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Name(RelativeName);
impl Name {
    pub fn new(parts: &[&str]) -> Result<Self, Refusal> {
        // Strict fixture alphabet: no percent decoding, short names, hidden
        // segments or Unicode normalization ambiguity. Reuse shared NTFS lexical checks.
        if parts.iter().any(|part| {
            part.starts_with('.')
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        }) {
            return Err(Refusal::Path);
        }
        RelativeName::new(parts)
            .map(Self)
            .map_err(|_| Refusal::Path)
    }

    pub fn segments(&self) -> &[String] {
        self.0.segments()
    }

    pub fn includes(&self, candidate: &Name) -> bool {
        candidate.segments().starts_with(self.segments())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    List,
    Read,
    Write,
    Delete,
    Move,
}

#[derive(Clone)]
pub struct Observation {
    pub subject: Identifier,
    pub scope: Identifier,
    pub revision: u64,
    pub path: Name,
    pub method: Method,
}

// No actual auth secret; identifiers refer only to synthetic values.
pub struct FixtureGrant {
    subject: Identifier,
    scope: Identifier,
    revision: u64,
    expires: u64,
    root: Name,
    quota: u64,
    revoked: bool,
}

impl FixtureGrant {
    pub fn new(
        subject: Identifier,
        scope: Identifier,
        revision: u64,
        expires: u64,
        root: Name,
        quota: u64,
    ) -> Result<Self, Refusal> {
        if revision == 0
            || revision > MAX_SAFE_INTEGER
            || expires == 0
            || expires > MAX_SAFE_INTEGER
            || quota > MAX_SESSION_BYTES
        {
            return Err(Refusal::Limit);
        }
        Ok(Self {
            subject,
            scope,
            revision,
            expires,
            root,
            quota,
            revoked: false,
        })
    }

    pub fn root(&self) -> &Name {
        &self.root
    }

    pub fn quota(&self) -> u64 {
        self.quota
    }

    pub fn revoke(&mut self) {
        self.revoked = true;
    }

    // Eligibility for fixture inspection only. Does not authorize real IO.
    pub fn inspect(&self, obs: &Observation, tick: u64, online: bool) -> Result<(), Refusal> {
        if self.revoked || tick >= self.expires {
            return Err(Refusal::ExpiredOrRevoked);
        }
        if !online {
            return Err(Refusal::Offline);
        }
        if self.subject != obs.subject
            || self.scope != obs.scope
            || self.revision != obs.revision
            || !self.root.includes(&obs.path)
        {
            return Err(Refusal::Scope);
        }
        match obs.method {
            Method::Read if obs.path == self.root => Err(Refusal::Path),
            Method::Read | Method::List => Ok(()),
            _ => Err(Refusal::ReadOnly),
        }
    }

    pub fn can_activate(&self) -> bool {
        false
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn id(name: &str) -> Identifier {
        Identifier::new(name).unwrap()
    }
    pub fn name(parts: &[&str]) -> Name {
        Name::new(parts).unwrap()
    }
    pub fn grant(quota: u64) -> FixtureGrant {
        FixtureGrant::new(
            id("fixture-subject"),
            id("fixture-scope"),
            1,
            10,
            name(&["shared", "backups"]),
            quota,
        )
        .unwrap()
    }
    pub fn request(method: Method) -> Observation {
        Observation {
            subject: id("fixture-subject"),
            scope: id("fixture-scope"),
            revision: 1,
            path: name(&["shared", "backups", "data.txt"]),
            method,
        }
    }
    #[test]
    fn only_list_and_read_are_eligible_and_never_activated() {
        let g = grant(32);
        for method in [Method::List, Method::Read] {
            assert!(g.inspect(&request(method), 1, true).is_ok());
        }
        for method in [Method::Write, Method::Delete, Method::Move] {
            assert_eq!(g.inspect(&request(method), 1, true), Err(Refusal::ReadOnly));
        }
        assert!(!g.can_activate());
    }

    #[test]
    fn malformed_names_refused_before_any_scope_check() {
        for segment in [
            "..",
            ".",
            "",
            "nested/path",
            "a\\b",
            "C:root",
            "%2e%2e",
            "%252f",
            "alias~1",
            "CON",
            "aux.txt",
            "a.",
            "a ",
            "\u{202e}txt",
            "leading space",
            "é",
        ] {
            assert_eq!(Name::new(&["shared", segment]), Err(Refusal::Path));
        }
        assert!(Name::new(&["shared", "file-1.txt"]).is_ok());
    }

    #[test]
    fn prefix_is_exact_and_segment_bound() {
        let g = grant(16);
        let mut r = request(Method::Read);
        for path in [
            &["shared"][..],
            &["shared", "backups-evil", "data.txt"][..],
            &["Shared", "backups", "data.txt"][..],
        ] {
            r.path = name(path);
            assert_eq!(g.inspect(&r, 1, true), Err(Refusal::Scope));
        }
        r.path = name(&["shared", "backups"]);
        assert_eq!(g.inspect(&r, 1, true), Err(Refusal::Path));
        r.method = Method::List;
        assert!(g.inspect(&r, 1, true).is_ok());
    }

    #[test]
    fn identity_revision_revocation_expiration_and_offline_fail_closed() {
        let mut g = grant(16);
        let r = request(Method::Read);
        let mut wrong = r.clone();
        wrong.revision += 1;
        assert_eq!(g.inspect(&wrong, 1, true), Err(Refusal::Scope));
        wrong = r.clone();
        wrong.subject = id("foreign-subject");
        assert_eq!(g.inspect(&wrong, 1, true), Err(Refusal::Scope));
        wrong = r.clone();
        wrong.scope = id("foreign-scope");
        assert_eq!(g.inspect(&wrong, 1, true), Err(Refusal::Scope));
        assert_eq!(g.inspect(&r, 1, false), Err(Refusal::Offline));
        assert_eq!(g.inspect(&r, 10, true), Err(Refusal::ExpiredOrRevoked));
        g.revoke();
        assert_eq!(g.inspect(&r, 1, true), Err(Refusal::ExpiredOrRevoked));
    }

    #[test]
    fn unbounded_quota_or_revision_are_not_admitted() {
        assert!(matches!(
            FixtureGrant::new(id("a"), id("b"), 0, 10, name(&["safe"]), 1),
            Err(Refusal::Limit)
        ));
        assert!(matches!(
            FixtureGrant::new(
                id("a"),
                id("b"),
                1,
                10,
                name(&["safe"]),
                MAX_SESSION_BYTES + 1
            ),
            Err(Refusal::Limit)
        ));
    }
}
