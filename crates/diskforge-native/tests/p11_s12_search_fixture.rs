//! Test-only S12 fixture harness, not a production index, scanner, UI, IPC or DB.
#![allow(dead_code)]
#[path = "support/p11_s12_fixture/src/exclusions.rs"]
mod exclusions;
#[path = "support/p11_s12_fixture/src/index.rs"]
mod index;
#[path = "support/p11_s12_fixture/src/query.rs"]
mod query;
#[path = "support/p11_s12_fixture/src/request.rs"]
mod request;
