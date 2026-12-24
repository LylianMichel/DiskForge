use diskforge_domain::homecloud::{
    contract::{AccountId, Availability, DisplayName, FileId, FolderId, Refusal, VolumeId},
    fixture::demo_fixture,
};

#[test]
fn two_accounts_have_only_their_explicit_fixture_folder() {
    let fixture = demo_fixture();
    let catalog = fixture.catalog().unwrap();
    let mut request = fixture.request_a();
    let result = catalog
        .list_fixture(&request, Availability::ReadyFixture, 1)
        .unwrap();
    assert!(result.complete_fixture);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].label.as_str(), "fixture-a.txt");
    assert_eq!(result.entries[0].size_bytes, Some(3));
    request.account = fixture.owner_b.clone();
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::Scope)
    );
    request.folder = fixture.folder_b.clone();
    let result = catalog
        .list_fixture(&request, Availability::ReadyFixture, 1)
        .unwrap();
    assert_eq!(result.entries[0].size_bytes, Some(5));
    assert!(!catalog.can_activate());
}

#[test]
fn volume_owner_or_id_cannot_be_used_as_authority() {
    let fixture = demo_fixture();
    let catalog = fixture.catalog().unwrap();
    let mut request = fixture.request_a();
    request.volume = VolumeId::new("foreign-volume").unwrap();
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::Scope)
    );
    request = fixture.request_a();
    request.account = AccountId::new("foreign-user").unwrap();
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::Scope)
    );
    let mut owner_without_grant = demo_fixture();
    owner_without_grant.grants.clear();
    assert_eq!(
        owner_without_grant.catalog().unwrap().list_fixture(
            &fixture.request_a(),
            Availability::ReadyFixture,
            1
        ),
        Err(Refusal::Scope)
    );
}

#[test]
fn invalid_labels_and_opaque_ids_refused() {
    for label in [
        "../secret",
        "a/b",
        "a\\b",
        "C:private",
        "CON",
        "a.",
        "%2e%2e",
        "~1",
        ".",
        "",
        "é",
    ] {
        assert_eq!(DisplayName::new(label), Err(Refusal::InvalidName));
    }
    assert_eq!(FileId::new("../secret"), Err(Refusal::InvalidId));
    assert!(FileId::new("fixture-opaque-id").is_ok());
}

#[test]
fn offline_revision_expiration_and_revocation_are_distinct_refusals() {
    let mut fixture = demo_fixture();
    let catalog = fixture.catalog().unwrap();
    let mut request = fixture.request_a();
    assert_eq!(
        catalog.list_fixture(&request, Availability::Offline, 1),
        Err(Refusal::Offline)
    );
    request.revision = 2;
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::StaleRevision)
    );
    request.revision = 1;
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 10),
        Err(Refusal::RevokedOrExpired)
    );
    fixture.grants[0].revoked = true;
    assert_eq!(
        fixture
            .catalog()
            .unwrap()
            .list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::RevokedOrExpired)
    );
}

#[test]
fn malformed_catalog_cross_owner_parent_cycles_collisions_and_unknown_size_are_handled() {
    let mut fixture = demo_fixture();
    fixture.folders[0].parent = Some(fixture.folder_b.clone());
    assert!(matches!(fixture.catalog(), Err(Refusal::InvalidCatalog)));
    let mut fixture = demo_fixture();
    fixture.folders[0].parent = Some(fixture.folder_a.clone());
    assert!(matches!(fixture.catalog(), Err(Refusal::InvalidCatalog)));
    let mut fixture = demo_fixture();
    fixture.files[1].folder = fixture.folder_a.clone();
    fixture.files[1].label = DisplayName::new("FIXTURE-A.txt").unwrap();
    assert!(matches!(fixture.catalog(), Err(Refusal::InvalidCatalog)));
    let mut fixture = demo_fixture();
    fixture.files[1].folder = FolderId::new("missing").unwrap();
    assert!(matches!(fixture.catalog(), Err(Refusal::InvalidCatalog)));
    let mut fixture = demo_fixture();
    fixture.files[0].size_bytes = None;
    let page = fixture
        .catalog()
        .unwrap()
        .list_fixture(&fixture.request_a(), Availability::ReadyFixture, 1)
        .unwrap();
    assert_eq!(page.entries[0].size_bytes, None);
}
