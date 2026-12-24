//! Bounded in-memory transport. No Socket, URL, credentials, actual provider,
//! persistence or filesystem API. Only a fixture read path exists.
use super::contract::{
    FixtureGrant, Method, Name, Observation, Refusal, MAX_CHUNK_BYTES, MAX_ENTRIES,
    MAX_OBJECT_BYTES, MAX_REQUESTS, MAX_SESSION_BYTES,
};
use diskforge_domain::syncforge::sync_contract::Identifier;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metadata {
    pub name: Name,
    pub version: Identifier,
    pub bytes: u64,
}
pub struct MockObject {
    pub name: Name,
    pub version: Identifier,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Meter {
    pub requests: u64,
    pub bytes: u64,
}

pub struct MockTransport {
    grant: FixtureGrant,
    objects: BTreeMap<Name, MockObject>,
    online: bool,
    tick: u64,
    meter: Meter,
}
impl MockTransport {
    pub fn new(grant: FixtureGrant, objects: Vec<MockObject>) -> Result<Self, Refusal> {
        if objects.len() > MAX_ENTRIES {
            return Err(Refusal::Limit);
        }
        let mut catalog = BTreeMap::new();
        let mut prefixes: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
        let mut files = BTreeSet::new();
        let mut total = 0u64;
        for object in objects {
            if !grant.root().includes(&object.name) || grant.root() == &object.name {
                return Err(Refusal::Scope);
            }
            let size = object.bytes.len() as u64;
            total = total.checked_add(size).ok_or(Refusal::Limit)?;
            if size > MAX_OBJECT_BYTES || total > MAX_SESSION_BYTES {
                return Err(Refusal::Limit);
            }
            let literal = object.name.segments();
            let key: Vec<String> = literal.iter().map(|s| s.to_ascii_lowercase()).collect();
            for len in 1..=key.len() {
                let prefix = key[..len].to_vec();
                let actual = literal[..len].to_vec();
                if let Some(other) = prefixes.get(&prefix) {
                    if other != &actual {
                        return Err(Refusal::Path);
                    }
                } else {
                    prefixes.insert(prefix, actual);
                }
            }
            files.insert(key);
            if catalog.insert(object.name.clone(), object).is_some() {
                return Err(Refusal::Path);
            }
        }
        if prefixes
            .keys()
            .any(|name| (1..name.len()).any(|n| files.contains(&name[..n])))
        {
            return Err(Refusal::Path);
        }
        Ok(Self {
            grant,
            objects: catalog,
            online: true,
            tick: 0,
            meter: Meter {
                requests: 0,
                bytes: 0,
            },
        })
    }

    pub fn set_online(&mut self, online: bool) {
        self.online = online;
    }

    pub fn advance(&mut self, tick: u64) -> Result<(), Refusal> {
        if tick < self.tick {
            return Err(Refusal::Version);
        }
        self.tick = tick;
        Ok(())
    }

    pub fn revoke(&mut self) {
        self.grant.revoke();
    }

    pub fn meter(&self) -> Meter {
        self.meter
    }

    fn check(&mut self, request: &Observation, method: Method) -> Result<(), Refusal> {
        if self.meter.requests == MAX_REQUESTS {
            return Err(Refusal::Limit);
        }
        self.meter.requests += 1;
        if request.method != method {
            return Err(Refusal::ReadOnly);
        }
        self.grant.inspect(request, self.tick, self.online)
    }

    // Only the immediate child files of a fixture collection; no claim that
    // this lists actual WebDAV folders or provides a complete remote inventory.
    pub fn list_files(&mut self, request: &Observation) -> Result<Vec<Metadata>, Refusal> {
        self.check(request, Method::List)?;
        if self.objects.contains_key(&request.path) {
            return Err(Refusal::Path);
        }
        let depth = request.path.segments().len();
        let entries = self
            .objects
            .values()
            .filter(|o| request.path.includes(&o.name) && o.name.segments().len() == depth + 1);
        Ok(entries
            .map(|o| Metadata {
                name: o.name.clone(),
                version: o.version.clone(),
                bytes: o.bytes.len() as u64,
            })
            .collect())
    }

    // Revalidate scope/grant/version and quota on each explicit tranche. No retry.
    pub fn read(
        &mut self,
        request: &Observation,
        version: &Identifier,
        offset: u64,
        len: u64,
    ) -> Result<Vec<u8>, Refusal> {
        self.check(request, Method::Read)?;
        let object = self.objects.get(&request.path).ok_or(Refusal::NotFound)?;
        if &object.version != version {
            return Err(Refusal::Version);
        }
        let size = object.bytes.len() as u64;
        let end = offset.checked_add(len).ok_or(Refusal::Limit)?;
        if len > MAX_CHUNK_BYTES || end > size || (len == 0 && size != 0) {
            return Err(Refusal::Limit);
        }
        let next = self.meter.bytes.checked_add(len).ok_or(Refusal::Limit)?;
        if next > self.grant.quota() {
            return Err(Refusal::Quota);
        }
        let bytes = object.bytes[offset as usize..end as usize].to_vec();
        // Repeated reads are charged too; refuse quota overflow before copying.
        self.meter.bytes = next;
        Ok(bytes)
    }
}
#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::contract::tests::{grant, id, name, request};
    pub fn object(path: &[&str], version: &str, body: &[u8]) -> MockObject {
        MockObject {
            name: name(path),
            version: id(version),
            bytes: body.to_vec(),
        }
    }
    pub fn demo(quota: u64) -> MockTransport {
        MockTransport::new(
            grant(quota),
            vec![
                object(
                    &["shared", "backups", "data.txt"],
                    "version-1",
                    b"fixture-data",
                ),
                object(
                    &["shared", "backups", "nested", "other.txt"],
                    "version-2",
                    b"other",
                ),
            ],
        )
        .unwrap()
    }
    #[test]
    fn list_is_scope_exact_and_depth_one() {
        let mut t = demo(20);
        let mut q = request(Method::List);
        q.path = name(&["shared", "backups"]);
        let items = t.list_files(&q).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].bytes, 12);
        assert_eq!(items[0].version, id("version-1"));
        q.path = name(&["shared", "backups", "nested"]);
        assert_eq!(t.list_files(&q).unwrap()[0].version, id("version-2"));
        q.path = name(&["shared", "backups-foreign"]);
        assert_eq!(t.list_files(&q), Err(Refusal::Scope));
        assert_eq!(t.meter().bytes, 0);
    }
    #[test]
    fn resumes_only_at_explicit_range_with_same_version() {
        let mut t = demo(12);
        let q = request(Method::Read);
        assert_eq!(t.read(&q, &id("version-1"), 0, 7).unwrap(), b"fixture");
        t.set_online(false);
        assert_eq!(t.read(&q, &id("version-1"), 7, 5), Err(Refusal::Offline));
        t.set_online(true);
        assert_eq!(t.read(&q, &id("version-2"), 7, 5), Err(Refusal::Version));
        assert_eq!(t.read(&q, &id("version-1"), 7, 5).unwrap(), b"-data");
        assert_eq!(t.meter().bytes, 12);
        assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::Quota));
        assert_eq!(t.meter().bytes, 12);
    }
    #[test]
    fn quota_counts_replayed_bytes_and_bounds_requests() {
        let mut t = demo(4);
        let q = request(Method::Read);
        assert!(t.read(&q, &id("version-1"), 0, 2).is_ok());
        assert!(t.read(&q, &id("version-1"), 0, 2).is_ok());
        assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::Quota));
        for _ in 3..MAX_REQUESTS {
            assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::Quota));
        }
        assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::Limit));
        assert_eq!(
            t.meter(),
            Meter {
                requests: MAX_REQUESTS,
                bytes: 4
            }
        );
    }
    #[test]
    fn revoked_or_expired_session_cannot_resume() {
        let mut t = demo(24);
        let q = request(Method::Read);
        assert!(t.read(&q, &id("version-1"), 0, 1).is_ok());
        t.advance(10).unwrap();
        assert_eq!(t.advance(1), Err(Refusal::Version));
        assert_eq!(
            t.read(&q, &id("version-1"), 1, 1),
            Err(Refusal::ExpiredOrRevoked)
        );
        let mut t = demo(24);
        t.revoke();
        t.set_online(false);
        t.set_online(true);
        assert_eq!(
            t.read(&q, &id("version-1"), 0, 1),
            Err(Refusal::ExpiredOrRevoked)
        );
    }
    #[test]
    fn range_overflow_wrong_method_and_missing_object_refused() {
        let mut t = demo(24);
        let mut q = request(Method::Read);
        assert_eq!(
            t.read(&q, &id("version-1"), u64::MAX, 1),
            Err(Refusal::Limit)
        );
        assert_eq!(t.read(&q, &id("version-1"), 11, 2), Err(Refusal::Limit));
        assert_eq!(t.read(&q, &id("version-1"), 0, 0), Err(Refusal::Limit));
        q.method = Method::Delete;
        assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::ReadOnly));
        q.method = Method::Read;
        q.path = name(&["shared", "backups", "absent"]);
        assert_eq!(t.read(&q, &id("version-1"), 0, 1), Err(Refusal::NotFound));
        assert_eq!(t.meter().bytes, 0);
    }
    #[test]
    fn hostile_catalog_duplicates_case_aliases_ancestor_and_foreign_paths_refused() {
        let base = ["shared", "backups", "folder"];
        for second in [
            &["shared", "backups", "folder"][..],
            &["shared", "backups", "folder", "nested.txt"][..],
            &["shared", "backups", "Folder"][..],
            &["shared", "foreign", "folder"][..],
        ] {
            assert!(MockTransport::new(
                grant(20),
                vec![object(&base, "v1", b"1"), object(second, "v2", b"2"),]
            )
            .is_err());
        }
        assert!(matches!(
            MockTransport::new(
                grant(0),
                vec![
                    object(&["shared", "backups", "A", "x"], "v1", b"1"),
                    object(&["shared", "backups", "a", "y"], "v2", b"2"),
                ]
            ),
            Err(Refusal::Path)
        ));
    }
    #[test]
    fn large_collection_and_object_bounds_are_refused() {
        let oversized = vec![0u8; (MAX_OBJECT_BYTES + 1) as usize];
        assert!(matches!(
            MockTransport::new(
                grant(0),
                vec![object(&["shared", "backups", "large"], "v1", &oversized),]
            ),
            Err(Refusal::Limit)
        ));
        let items = (0..=MAX_ENTRIES)
            .map(|i| object(&["shared", "backups", &format!("file-{i}")], "v1", b""))
            .collect();
        assert!(matches!(
            MockTransport::new(grant(0), items),
            Err(Refusal::Limit)
        ));
    }
    #[test]
    fn empty_payload_and_no_charge_for_refusal() {
        let mut t = MockTransport::new(
            grant(0),
            vec![object(&["shared", "backups", "data.txt"], "v1", b"")],
        )
        .unwrap();
        let q = request(Method::Read);
        assert!(t.read(&q, &id("v1"), 0, 0).unwrap().is_empty());
        assert_eq!(t.read(&q, &id("v1"), 0, 1), Err(Refusal::Limit));
        assert_eq!(
            t.meter(),
            Meter {
                requests: 2,
                bytes: 0
            }
        );
    }
}
