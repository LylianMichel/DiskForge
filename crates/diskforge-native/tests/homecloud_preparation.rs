//! S25 HomeCloud, test-only policy. No real network, credentials or runtime access.
#![allow(dead_code)]
#[path = "support/homecloud/contract.rs"]
mod contract;
#[path = "support/homecloud/restore.rs"]
mod restore;
#[path = "support/homecloud/transport.rs"]
mod transport;
