use diskforge_domain::application_inventory::*;

const GUID: &str = "{ABCDEF01-1234-5678-90AB-CDEF01234567}";
const MACHINE64: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::Native64);
const MACHINE32: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::Machine, RegistryView::X86);
const USER64: InventorySource =
    InventorySource::UninstallRegistry(RegistryScope::CurrentUser, RegistryView::Native64);

fn reg(key: &str, msi: bool, size: Option<u32>) -> AppObservation {
    AppObservation::Registry {
        subkey: key.into(),
        windows_installer: msi,
        display_name: "Éditeur fictif".into(),
        publisher: Some("Test".into()),
        version: Some("1.0".into()),
        estimated_kib: size,
    }
}
fn pack(full_name: &str) -> AppObservation {
    AppObservation::Package {
        full_name: full_name.into(),
        display_name: "Éditeur fictif".into(),
        publisher: Some("Test".into()),
        version: Some("1.0".into()),
    }
}
fn batch(source: InventorySource, observations: Vec<AppObservation>) -> SourceBatch {
    SourceBatch {
        source,
        status: SourceStatus::Observed,
        observations,
    }
}

#[test]
fn estimate_has_unit_and_is_not_a_measure() {
    let report =
        normalize_inventory(vec![batch(MACHINE64, vec![reg(GUID, true, Some(2))])]).unwrap();
    assert_eq!(report.apps[0].size, AppSize::EstimatedBytes(2048));
    assert_eq!(report.apps[0].size.display_bytes(), Some(2048));
    assert_eq!(report.total_bytes(), None);
    assert!(report.partial());
}
#[test]
fn zero_or_missing_estimates_are_unknown() {
    let report = normalize_inventory(vec![batch(
        MACHINE64,
        vec![reg("a", false, Some(0)), reg("b", false, None)],
    )])
    .unwrap();
    assert!(report.apps.iter().all(|a| a.size == AppSize::Unknown));
    assert_eq!(report.total_bytes(), None);
}
#[test]
fn maximum_dword_is_exact_without_overflow() {
    let report = normalize_inventory(vec![batch(
        MACHINE64,
        vec![reg(GUID, true, Some(u32::MAX))],
    )])
    .unwrap();
    assert_eq!(
        report.apps[0].size.display_bytes(),
        Some(u64::from(u32::MAX) * 1024)
    );
    assert_eq!(
        AppSize::MeasuredLogicalBytes(u64::MAX).display_bytes(),
        None
    );
}
#[test]
fn msi_identity_deduplicates_views_with_explicit_provenance() {
    let report = normalize_inventory(vec![
        batch(MACHINE64, vec![reg(GUID, true, Some(2))]),
        batch(
            MACHINE32,
            vec![reg(&GUID.to_ascii_lowercase(), true, Some(2))],
        ),
    ])
    .unwrap();
    assert_eq!(report.apps.len(), 1);
    assert_eq!(report.apps[0].observation_count, 2);
    assert_eq!(report.apps[0].sources.len(), 2);
    assert_eq!(report.grouped_duplicates, 1);
    assert_eq!(report.apps[0].size, AppSize::EstimatedBytes(2048));
}
#[test]
fn conflicting_identity_stays_unknown_independent_of_order() {
    let a = batch(
        MACHINE64,
        vec![reg(GUID, true, Some(2)), reg(GUID, true, Some(2))],
    );
    let b = batch(MACHINE32, vec![reg(GUID, true, Some(3))]);
    let lhs = normalize_inventory(vec![a.clone(), b.clone()]).unwrap();
    let rhs = normalize_inventory(vec![b, a]).unwrap();
    assert_eq!(lhs, rhs);
    assert_eq!(lhs.apps[0].size, AppSize::Unknown);
    assert_eq!(lhs.apps[0].observation_count, 3);
    assert_eq!(lhs.conflicting_identities, 1);
    assert!(lhs.partial());
}
#[test]
fn user_machine_scope_and_unproven_view_never_merge() {
    let report = normalize_inventory(vec![
        batch(
            MACHINE64,
            vec![reg(GUID, true, Some(2)), reg("example", false, Some(1))],
        ),
        batch(MACHINE32, vec![reg("example", false, Some(1))]),
        batch(USER64, vec![reg(GUID, true, Some(2))]),
    ])
    .unwrap();
    assert_eq!(report.apps.len(), 4);
    assert_eq!(report.grouped_duplicates, 0);
    assert_eq!(report.total_bytes(), None);
}
#[test]
fn same_name_cross_source_stays_separate_no_total() {
    let report = normalize_inventory(vec![
        batch(MACHINE64, vec![reg("example", false, Some(1))]),
        batch(
            InventorySource::PackagesCurrentUser,
            vec![
                pack("Example_1.2.3.4_arm64__pubid"),
                pack("Example_1.2.3.4_x64__pubid"),
            ],
        ),
    ])
    .unwrap();
    assert_eq!(report.apps.len(), 3);
    assert_eq!(
        report
            .apps
            .iter()
            .filter(|a| a.size == AppSize::Unknown)
            .count(),
        2
    );
    assert_eq!(report.total_bytes(), None);
}
#[test]
fn package_identity_duplicate_is_visible() {
    let report = normalize_inventory(vec![batch(
        InventorySource::PackagesCurrentUser,
        vec![
            pack("Example_1.2.3.4_arm64__pubid"),
            pack("example_1.2.3.4_arm64__pubid"),
        ],
    )])
    .unwrap();
    assert_eq!(report.apps.len(), 1);
    assert_eq!(report.grouped_duplicates, 1);
}
#[test]
fn malformed_or_wrong_source_records_refused() {
    let report = normalize_inventory(vec![
        batch(
            MACHINE64,
            vec![
                reg("..", false, Some(1)),
                reg("a/b", false, Some(1)),
                reg("a\u{202e}b", false, Some(1)),
                pack("Example_1.0.0.0_x64__pubid"),
            ],
        ),
        batch(
            InventorySource::PackagesCurrentUser,
            vec![pack("not-a-package"), reg(GUID, true, Some(2))],
        ),
    ])
    .unwrap();
    assert!(report.apps.is_empty());
    assert_eq!(report.rejected_observations, 6);
    assert!(report.partial());
}
#[test]
fn duplicate_batches_unavailable_records_and_limit_refused() {
    assert_eq!(
        normalize_inventory(vec![batch(MACHINE64, vec![]), batch(MACHINE64, vec![])]),
        Err(InventoryError::DuplicateSource)
    );
    assert_eq!(
        normalize_inventory(vec![SourceBatch {
            source: MACHINE64,
            status: SourceStatus::AccessDenied,
            observations: vec![reg(GUID, true, Some(2))]
        }]),
        Err(InventoryError::UnexpectedRecords)
    );
    assert_eq!(
        normalize_inventory(vec![batch(
            MACHINE64,
            vec![reg(GUID, true, None); MAX_OBSERVATIONS + 1]
        )]),
        Err(InventoryError::ObservationLimit)
    );
}
#[test]
fn coverage_is_explicit_and_never_grants_exclusive_size() {
    let complete = normalize_inventory(
        SOURCES
            .into_iter()
            .map(|source| batch(source, vec![]))
            .collect(),
    )
    .unwrap();
    assert!(!complete.partial());
    assert_eq!(complete.total_bytes(), None);
    let partial = normalize_inventory(vec![
        SourceBatch {
            source: MACHINE32,
            status: SourceStatus::Unsupported,
            observations: vec![],
        },
        SourceBatch {
            source: USER64,
            status: SourceStatus::Partial,
            observations: vec![reg("a", false, None)],
        },
    ])
    .unwrap();
    assert_eq!(partial.sources[&MACHINE64], SourceStatus::NotRequested);
    assert_eq!(partial.sources[&MACHINE32], SourceStatus::Unsupported);
    assert_eq!(partial.sources[&USER64], SourceStatus::Partial);
    assert!(partial.partial());
}

#[test]
fn shared_alias_and_absence_are_explicit_and_never_grant_bytes() {
    let report = normalize_inventory(vec![
        SourceBatch {
            source: MACHINE64,
            status: SourceStatus::NotPresent,
            observations: vec![],
        },
        SourceBatch {
            source: USER64,
            status: SourceStatus::Observed,
            observations: vec![],
        },
        SourceBatch {
            source: InventorySource::UninstallRegistry(
                RegistryScope::CurrentUser,
                RegistryView::X86,
            ),
            status: SourceStatus::SharedWithNative,
            observations: vec![],
        },
    ])
    .unwrap();
    assert_eq!(report.sources[&MACHINE64], SourceStatus::NotPresent);
    assert!(report.partial()); // other sources not requested
    assert_eq!(report.total_bytes(), None);
    assert_eq!(
        normalize_inventory(vec![SourceBatch {
            source: MACHINE64,
            status: SourceStatus::SharedWithNative,
            observations: vec![]
        }]),
        Err(InventoryError::UnexpectedRecords)
    );
}
