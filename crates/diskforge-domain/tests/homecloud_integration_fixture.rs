//! Test-only model of explicit sharing/revocation. Never authenticates or connects.
use diskforge_domain::homecloud::{
    contract::{Availability, FixtureGrant, Refusal, MAX_FIXTURE_ROWS},
    fixture::demo_fixture,
};

#[test]
fn explicit_grant_allows_only_the_granted_folder_until_revoked() {
    let mut fixture = demo_fixture();
    let mut request = fixture.request_a();
    request.account = fixture.owner_b.clone();
    assert_eq!(
        fixture
            .catalog()
            .unwrap()
            .list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::Scope)
    );
    fixture.grants.push(FixtureGrant {
        account: fixture.owner_b.clone(),
        folder: fixture.folder_a.clone(),
        revision: 1,
        expires_tick: 4,
        revoked: false,
    });
    let catalog = fixture.catalog().unwrap();
    assert_eq!(
        catalog
            .list_fixture(&request, Availability::ReadyFixture, 3)
            .unwrap()
            .entries
            .len(),
        1
    );
    assert_eq!(
        catalog.list_fixture(&request, Availability::ReadyFixture, 4),
        Err(Refusal::RevokedOrExpired)
    );
    fixture.grants.last_mut().unwrap().revoked = true;
    assert_eq!(
        fixture
            .catalog()
            .unwrap()
            .list_fixture(&request, Availability::ReadyFixture, 1),
        Err(Refusal::RevokedOrExpired)
    );
}

#[test]
fn excessive_rows_and_ambiguous_acl_are_rejected() {
    let mut fixture = demo_fixture();
    fixture.grants.push(fixture.grants[0].clone());
    assert!(matches!(fixture.catalog(), Err(Refusal::InvalidCatalog)));
    let mut fixture = demo_fixture();
    fixture.accounts = vec![fixture.owner_a.clone(); MAX_FIXTURE_ROWS + 1];
    assert!(matches!(fixture.catalog(), Err(Refusal::Limit)));
}
