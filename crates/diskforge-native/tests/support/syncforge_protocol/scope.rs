//! Second, destination-side *lexical* scope review; no path resolution.
//! Runtime handles/ACLs/reparse/volume identity still require native review.
use super::{folded, safe_wire_name, ProtocolError, ValidatedIndex};
use diskforge_domain::syncforge::sync_contract::EntryKind;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn validate_shared_paths(
    a: &ValidatedIndex,
    b: &ValidatedIndex,
) -> Result<(), ProtocolError> {
    // Check every prefix, not merely whole path equality. Distinct literal
    // "Dossiers/a" and "dossiers/b" must not imply a common native directory.
    let mut prefixes: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    let mut files = BTreeSet::new();
    for index in [a, b] {
        for entry in index.manifest().entries() {
            let name = safe_wire_name(entry.name().segments())?;
            if &name != entry.name() {
                return Err(ProtocolError::Path);
            }
            let key = folded(&name);
            for len in 1..=key.len() {
                let literal = name.segments()[..len].to_vec();
                let prefix = key[..len].to_vec();
                if let Some(previous) = prefixes.get(&prefix) {
                    if previous != &literal {
                        return Err(ProtocolError::Path);
                    }
                } else {
                    prefixes.insert(prefix, literal);
                }
            }
            if entry.kind() == EntryKind::File {
                files.insert(key);
            }
        }
    }
    // A file named as an ancestor of *any* candidate/observed path is unsafe
    // even if the invalid descendant only appears on the other side.
    for path in prefixes.keys() {
        if (1..path.len()).any(|i| files.contains(&path[..i])) {
            return Err(ProtocolError::Path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{
        decode, encode_fixture, exchange::tests::setup, wire::tests::fixture, WireBody,
    };
    use super::*;
    use diskforge_domain::syncforge::sync_contract::Direction;

    #[test]
    fn adversarial_segments_are_rejected_at_byte_boundary() {
        for bad in [
            "..",
            ".",
            "/abs",
            "a/b",
            "a\\b",
            "C:relative",
            "C:\\abs",
            "\\\\server\\share",
            "file:ads",
            "CON",
            "AUX.txt",
            "LPT¹",
            "name~1",
            "x%2fy",
            "x%2e%2e",
            "trailing.",
            "trailing ",
            " leading",
            "e\u{0301}",
            "foo\u{202e}txt",
            "\u{0000}",
            "",
        ] {
            let mut wire = fixture("a", "b");
            if let WireBody::Manifest(m) = &mut wire.body {
                m.entries[0].segments = vec![bad.into()];
            }
            let raw = serde_json::to_vec(&wire).unwrap();
            assert_eq!(decode(&raw), Err(ProtocolError::Path), "accepted: {bad:?}");
        }
        let mut wire = fixture("a", "b");
        if let WireBody::Manifest(m) = &mut wire.body {
            m.entries[0].segments = vec!["Dossiers".into(), "épreuve.txt".into()];
        }
        assert!(encode_fixture(&wire).is_ok());
    }
    #[test]
    fn cross_side_alias_of_parent_prefix_rejected() {
        let mut a = fixture("a", "b");
        let mut b = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut a.body {
            m.entries[0].segments = vec!["Dossiers".into(), "a.txt".into()];
        }
        if let WireBody::Manifest(m) = &mut b.body {
            m.entries[0].segments = vec!["dossiers".into(), "b.txt".into()];
        }
        let mut x = setup(Direction::Bidirectional);
        x.accept_fixture(&encode_fixture(&a).unwrap()).unwrap();
        x.accept_fixture(&encode_fixture(&b).unwrap()).unwrap();
        assert!(matches!(x.finish(), Err(ProtocolError::Path)));
    }
    #[test]
    fn file_ancestor_from_other_side_refused() {
        let mut a = fixture("a", "b");
        let mut b = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut a.body {
            m.entries[0].segments = vec!["Dossiers".into()];
        }
        if let WireBody::Manifest(m) = &mut b.body {
            m.entries[0].segments = vec!["Dossiers".into(), "a.txt".into()];
        }
        let mut x = setup(Direction::Bidirectional);
        x.accept_fixture(&encode_fixture(&a).unwrap()).unwrap();
        x.accept_fixture(&encode_fixture(&b).unwrap()).unwrap();
        assert!(matches!(x.finish(), Err(ProtocolError::Path)));
    }
    #[test]
    fn foreign_root_and_hostile_rejected_without_invalidating_valid_observation() {
        let mut x = setup(Direction::AToB);
        let a = encode_fixture(&fixture("a", "b")).unwrap();
        x.accept_fixture(&a).unwrap();
        let mut wrong = fixture("b", "a");
        wrong.folder_id = "foreign-folder".into();
        assert_eq!(
            x.accept_fixture(&encode_fixture(&wrong).unwrap()),
            Err(ProtocolError::Scope)
        );
        let mut wrong = fixture("b", "a");
        if let WireBody::Manifest(m) = &mut wrong.body {
            m.entries[0].segments = vec!["..".into(), "private".into()];
        }
        let raw = serde_json::to_vec(&wrong).unwrap();
        assert_eq!(x.accept_fixture(&raw), Err(ProtocolError::Path));
        x.accept_fixture(&encode_fixture(&fixture("b", "a")).unwrap())
            .unwrap();
        let result = x.finish().unwrap();
        assert_eq!(result.a().manifest().device_id().as_str(), "a");
        assert_eq!(a, encode_fixture(&fixture("a", "b")).unwrap());
        assert!(!result.can_apply());
    }
}
