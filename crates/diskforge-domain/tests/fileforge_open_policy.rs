use diskforge_domain::{
    fileforge::{open_policy::*, EntryRef},
    EntryKind,
};

fn synthetic() -> (OpenSelectionEvidence, OpenObservation) {
    let entry = EntryRef::new("root-fixture", "file-fixture").unwrap();
    let root_identity = ObservedIdentity {
        volume: 5,
        object: 10,
    };
    (
        OpenSelectionEvidence {
            entry: entry.clone(),
            selection_epoch: 7,
            root_identity,
        },
        OpenObservation {
            entry,
            selection_epoch: 7,
            root_identity,
            file_identity: ObservedIdentity {
                volume: 5,
                object: 12,
            },
            basename: "épreuve.txt".into(),
            kind: EntryKind::File,
            local_ntfs: true,
            containment_verified: true,
            ordinary_attributes: true,
            reparse: false,
            links: 1,
            length: 10,
            modification_marker: 42,
            format: ObservedFormat::Utf8Text,
        },
    )
}

#[test]
fn matching_synthetic_observation_still_cannot_open() {
    let (selection, initial) = synthetic();
    assert_eq!(
        review_open_preflight(&selection, &initial, &initial),
        Ok(OpenPreflight::BlockedUntilNativeAssociationProof)
    );
    for (name, format) in [
        ("picture.PNG", ObservedFormat::Png),
        ("picture.JpEg", ObservedFormat::Jpeg),
    ] {
        let mut item = initial.clone();
        item.basename = name.into();
        item.format = format;
        assert_eq!(
            review_open_preflight(&selection, &item, &item),
            Ok(OpenPreflight::BlockedUntilNativeAssociationProof)
        );
    }
}

#[test]
fn active_formats_url_shortcuts_spoofing_and_mismatches_refused() {
    let (selection, initial) = synthetic();
    for name in [
        "tool.exe",
        "script.cmd",
        "script.bat",
        "script.ps1",
        "script.vbs",
        "script.js",
        "shortcut.lnk",
        "shortcut.url",
        "page.html",
        "document.docm",
        "setup.msi",
        "file.scr",
        "file.hta",
        "foo.exe.txt",
        "foo.TXT.EXE",
        "file.txt:secret",
        "https://example.test/a.txt",
        "C:\\file.txt",
        "../file.txt",
        "foo.txt ",
        "foo.txt.",
        "CON.txt",
        "LPT1.txt",
        "COM¹.txt",
        "foo\u{202e}.txt",
        "foo\n.txt",
        ".txt",
        "foo",
        "a/.txt",
    ] {
        let mut item = initial.clone();
        item.basename = name.into();
        assert_eq!(
            review_open_preflight(&selection, &item, &item),
            Err(OpenRefusal::UnsafeNameOrFormat),
            "{name:?}"
        );
    }
    let mut item = initial.clone();
    item.format = ObservedFormat::Unknown;
    assert_eq!(
        review_open_preflight(&selection, &item, &item),
        Err(OpenRefusal::UnsafeNameOrFormat)
    );
}

#[test]
fn root_session_and_file_authority_must_be_revalidated() {
    let (selection, initial) = synthetic();
    for fresh in [
        OpenObservation {
            selection_epoch: 8,
            ..initial.clone()
        },
        OpenObservation {
            root_identity: ObservedIdentity {
                volume: 5,
                object: 99,
            },
            ..initial.clone()
        },
        OpenObservation {
            entry: EntryRef::new("foreign", "file-fixture").unwrap(),
            ..initial.clone()
        },
        OpenObservation {
            containment_verified: false,
            ..initial.clone()
        },
        OpenObservation {
            local_ntfs: false,
            ..initial.clone()
        },
        OpenObservation {
            file_identity: ObservedIdentity {
                volume: 6,
                object: 12,
            },
            ..initial.clone()
        },
    ] {
        assert_eq!(
            review_open_preflight(&selection, &initial, &fresh),
            Err(OpenRefusal::OutsideAuthorizedRoot)
        );
    }
    let invalid_selection = OpenSelectionEvidence {
        selection_epoch: 0,
        ..selection.clone()
    };
    assert_eq!(
        review_open_preflight(&invalid_selection, &initial, &initial),
        Err(OpenRefusal::InvalidSelection)
    );
}

#[test]
fn reparse_nonordinary_and_changes_between_observations_refused() {
    let (selection, initial) = synthetic();
    for fresh in [
        OpenObservation {
            reparse: true,
            ..initial.clone()
        },
        OpenObservation {
            ordinary_attributes: false,
            ..initial.clone()
        },
        OpenObservation {
            kind: EntryKind::Symlink,
            ..initial.clone()
        },
        OpenObservation {
            kind: EntryKind::Directory,
            ..initial.clone()
        },
        OpenObservation {
            links: 2,
            ..initial.clone()
        },
        OpenObservation {
            file_identity: initial.root_identity,
            ..initial.clone()
        },
    ] {
        assert_eq!(
            review_open_preflight(&selection, &initial, &fresh),
            Err(OpenRefusal::NonOrdinaryFile)
        );
    }
    for fresh in [
        OpenObservation {
            file_identity: ObservedIdentity {
                volume: 5,
                object: 90,
            },
            ..initial.clone()
        },
        OpenObservation {
            basename: "replacement.txt".into(),
            ..initial.clone()
        },
        OpenObservation {
            length: 11,
            ..initial.clone()
        },
        OpenObservation {
            modification_marker: 43,
            ..initial.clone()
        },
    ] {
        assert_eq!(
            review_open_preflight(&selection, &initial, &fresh),
            Err(OpenRefusal::ChangedSinceSelection)
        );
    }
}
