//! Test-only S18 models, no effects. Reuse shared S15 contracts.
use diskforge_domain::syncforge::{fixture_scope, sync_contract};
#[cfg(test)]
mod block_payload_fixture;
mod block_receipts_mock;
mod grant_mock;
#[cfg(test)]
mod integrated_mock_tests;
mod pairing_mock;
mod publication_mock;
