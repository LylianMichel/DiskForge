use diskforge_domain::syncforge::sync_contract::*;
fn id(s: &str) -> Identifier {
    Identifier::new(s).unwrap()
}
fn digest() -> Digest {
    Digest::new(&"a".repeat(64)).unwrap()
}
fn file(parts: &[&str], v: &str) -> FileVersion {
    FileVersion::new(
        RelativeName::new(parts).unwrap(),
        id(v),
        None,
        EntryKind::File,
        Some(7),
        Some(digest()),
    )
    .unwrap()
}
fn manifest(dev: &str, entries: Vec<FileVersion>, complete: bool) -> Manifest {
    Manifest::new(id("fixture-share"), id(dev), 1, complete, entries).unwrap()
}
#[test]
fn fixture_pair_direction_and_dry_run_never_effect() {
    let a = manifest("fixture-a", vec![file(&["épreuve.txt"], "v-a")], true);
    let b = manifest("fixture-b", vec![file(&["épreuve.txt"], "v-b")], true);
    for dir in [Direction::AToB, Direction::BToA, Direction::Bidirectional] {
        let pair = FixturePair::new(a.clone(), b.clone(), FixturePolicy::new(dir)).unwrap();
        assert_eq!(pair.a().share_id(), pair.b().share_id());
        assert_ne!(pair.a().device_id(), pair.b().device_id());
        assert_eq!(pair.a().generation(), 1);
        assert!(pair.a().complete());
        assert_eq!(pair.a().entries()[0].hash(), pair.b().entries()[0].hash());
        assert_eq!(pair.a().entries()[0].size_bytes(), Some(7));
        let p = pair.policy();
        assert_eq!(p.direction(), dir);
        assert!(p.dry_run());
        assert!(!p.can_apply());
        assert!(!p.allows_remote_delete());
        assert!(!p.auto());
    }
}
#[test]
fn id_digest_and_path_hostile_rejected() {
    for x in ["", "a\n", "../p", "C:\\bad", "id\u{202e}"] {
        assert_eq!(Identifier::new(x), Err(Error::Id));
    }
    for x in ["", "A", "not-a-hash"] {
        assert_eq!(Digest::new(x), Err(Error::Digest));
    }
    for p in [
        vec![],
        vec![".."],
        vec!["."],
        vec!["C:"],
        vec!["a/b"],
        vec!["a\\b"],
        vec!["CON.txt"],
        vec!["COM¹.txt"],
        vec!["file."],
        vec!["bad "],
        vec!["a\u{202e}"],
        vec!["a:stream"],
        vec!["\\\\host"],
    ] {
        assert_eq!(RelativeName::new(&p), Err(Error::RelativeName));
    }
    assert_eq!(
        RelativeName::new(&["données", "épreuve.txt"])
            .unwrap()
            .segments(),
        &["données", "épreuve.txt"]
    );
}
#[test]
fn unknown_measure_complete_rejected() {
    let e = FileVersion::new(
        RelativeName::new(&["unknown"]).unwrap(),
        id("v"),
        None,
        EntryKind::File,
        None,
        None,
    )
    .unwrap();
    assert!(matches!(
        Manifest::new(id("s"), id("a"), 1, true, vec![e.clone()]),
        Err(Error::MissingEvidence)
    ));
    let m = Manifest::new(id("s"), id("a"), 1, false, vec![e]).unwrap();
    assert!(!m.complete());
    assert_eq!(m.entries()[0].size_bytes(), None);
    assert!(matches!(
        FileVersion::new(
            RelativeName::new(&["d"]).unwrap(),
            id("v"),
            None,
            EntryKind::Directory,
            Some(0),
            None
        ),
        Err(Error::Kind)
    ));
    assert!(matches!(
        FileVersion::new(
            RelativeName::new(&["f"]).unwrap(),
            id("v"),
            None,
            EntryKind::File,
            Some(MAX_SAFE_INTEGER + 1),
            None
        ),
        Err(Error::Measure)
    ));
}
#[test]
fn collisions_and_file_ancestor_rejected() {
    assert!(matches!(
        Manifest::new(
            id("s"),
            id("a"),
            1,
            true,
            vec![file(&["A.txt"], "v1"), file(&["a.txt"], "v2")]
        ),
        Err(Error::Duplicate)
    ));
    assert!(matches!(
        Manifest::new(
            id("s"),
            id("a"),
            1,
            true,
            vec![file(&["a"], "v1"), file(&["a", "b"], "v2")]
        ),
        Err(Error::Hierarchy)
    ));
    assert!(matches!(
        Manifest::new(
            id("s"),
            id("a"),
            1,
            true,
            vec![file(&["a"], "v1"), file(&["b"], "v1")]
        ),
        Err(Error::Duplicate)
    ));
}
#[test]
fn fixture_limit_generation_and_share_refusal() {
    assert!(matches!(
        Manifest::new(id("s"), id("a"), 0, true, vec![]),
        Err(Error::Revision)
    ));
    let many = (0..=MAX_FIXTURE_ENTRIES)
        .map(|i| file(&[&format!("file-{i}")], &format!("v-{i}")))
        .collect();
    assert!(matches!(
        Manifest::new(id("s"), id("a"), 1, true, many),
        Err(Error::Limit)
    ));
    let a = manifest("a", vec![], true);
    let b = manifest("a", vec![], true);
    assert!(matches!(
        FixturePair::new(a.clone(), b, FixturePolicy::new(Direction::AToB)),
        Err(Error::Scope)
    ));
    let other = Manifest::new(id("other"), id("b"), 1, true, vec![]).unwrap();
    assert!(matches!(
        FixturePair::new(a, other, FixturePolicy::new(Direction::AToB)),
        Err(Error::Scope)
    ));
}
#[test]
fn base_revision_not_self_and_unknown_not_zero() {
    let name = RelativeName::new(&["f"]).unwrap();
    assert!(matches!(
        FileVersion::new(
            name.clone(),
            id("v"),
            Some(id("v")),
            EntryKind::File,
            Some(0),
            Some(digest())
        ),
        Err(Error::Revision)
    ));
    let f = FileVersion::new(
        name,
        id("v2"),
        Some(id("v1")),
        EntryKind::File,
        Some(0),
        Some(digest()),
    )
    .unwrap();
    assert_eq!(f.base_revision().unwrap().as_str(), "v1");
    assert_eq!(f.version_id().as_str(), "v2");
    assert_eq!(f.hash().unwrap().as_str(), &"a".repeat(64));
    assert_eq!(f.kind(), EntryKind::File);
}
