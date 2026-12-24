//! Test-only integration harness reuses exact S15 model. No real operation.
#![allow(dead_code)]
use diskforge_domain::syncforge::{fixture_scope, sync_contract};
#[path = "support/syncforge_conflicts/common.rs"]
mod common;
#[path = "support/syncforge_conflicts/conflict_review.rs"]
mod conflict_review;
#[path = "support/syncforge_conflicts/distinct_copies.rs"]
mod distinct_copies;
#[path = "support/syncforge_conflicts/tests_165.rs"]
mod tests_165;
