//! Local preparation safety bounds; no claim about physical volume capacity.
pub const MAX_BLOB_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_ACCOUNT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_GLOBAL_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_UPLOAD_ROWS: i64 = 128;
