//! #171: arithmetic preview only; no allocation, disk query, quota reservation,
//! actual space measurement, file open, purge, or data transfer.
pub const MAX_SAFE: u64 = 9_007_199_254_740_991;
pub const BLOCK_BYTES: u64 = 64 * 1024;
const HEADROOM_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuotaObservation {
    pub file_bytes: Option<u64>,
    pub retained_bytes: Option<u64>,
    pub other_pending_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub quota_bytes: Option<u64>,
    pub memory_budget_bytes: Option<u64>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    RecheckNativeOwner {
        required_space_bytes: u64,
        block_bytes: u64,
        next_quota_usage_bytes: u64,
    },
    UnknownMeasure,
    InvalidMeasureOrOverflow,
    QuotaExceeded,
    InsufficientFreeSpace,
    InsufficientMemory,
}
pub fn preview(o: QuotaObservation) -> Verdict {
    let (Some(file), Some(retained), Some(pending), Some(free), Some(quota), Some(memory)) = (
        o.file_bytes,
        o.retained_bytes,
        o.other_pending_bytes,
        o.free_bytes,
        o.quota_bytes,
        o.memory_budget_bytes,
    ) else {
        return Verdict::UnknownMeasure;
    };
    if [file, retained, pending, free, quota, memory]
        .iter()
        .any(|n| *n > MAX_SAFE)
    {
        return Verdict::InvalidMeasureOrOverflow;
    }
    let Some(usage) = retained
        .checked_add(pending)
        .and_then(|n| n.checked_add(file))
        .filter(|n| *n <= MAX_SAFE)
    else {
        return Verdict::InvalidMeasureOrOverflow;
    };
    let Some(space) = pending
        .checked_add(file)
        .and_then(|n| n.checked_add(HEADROOM_BYTES))
        .filter(|n| *n <= MAX_SAFE)
    else {
        return Verdict::InvalidMeasureOrOverflow;
    };
    if usage > quota {
        return Verdict::QuotaExceeded;
    }
    if space > free {
        return Verdict::InsufficientFreeSpace;
    }
    // Existing 64 KiB transfer buffer. Do not promise a smaller worker buffer
    // without evidence; memory budget is only a minimum proposal.
    if memory < BLOCK_BYTES {
        return Verdict::InsufficientMemory;
    }
    Verdict::RecheckNativeOwner {
        required_space_bytes: space,
        block_bytes: BLOCK_BYTES,
        next_quota_usage_bytes: usage,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn o() -> QuotaObservation {
        QuotaObservation {
            file_bytes: Some(8_000_000_000),
            retained_bytes: Some(2),
            other_pending_bytes: Some(3),
            free_bytes: Some(9_000_000_000),
            quota_bytes: Some(9_000_000_000),
            memory_budget_bytes: Some(128 * 1024),
        }
    }
    #[test]
    fn huge_file_preview_does_not_allocate() {
        assert_eq!(
            preview(o()),
            Verdict::RecheckNativeOwner {
                required_space_bytes: 8_000_000_000 + 3 + HEADROOM_BYTES,
                block_bytes: BLOCK_BYTES,
                next_quota_usage_bytes: 8_000_000_005
            }
        );
        let mut small = o();
        small.memory_budget_bytes = Some(512);
        assert_eq!(preview(small), Verdict::InsufficientMemory);
    }
    #[test]
    fn unknown_overflow_and_quota_fail_closed() {
        let mut x = o();
        x.file_bytes = None;
        assert_eq!(preview(x), Verdict::UnknownMeasure);
        let mut x = o();
        x.file_bytes = Some(MAX_SAFE);
        assert_eq!(preview(x), Verdict::InvalidMeasureOrOverflow);
        let mut x = o();
        x.quota_bytes = Some(8_000_000_004);
        assert_eq!(preview(x), Verdict::QuotaExceeded);
        let mut x = o();
        x.free_bytes = Some(8_000_000_003);
        assert_eq!(preview(x), Verdict::InsufficientFreeSpace);
        let mut x = o();
        x.memory_budget_bytes = Some(0);
        assert_eq!(preview(x), Verdict::InsufficientMemory);
    }
    #[test]
    fn empty_file_is_not_unknown_and_needs_headroom() {
        let mut x = o();
        x.file_bytes = Some(0);
        x.free_bytes = Some(3 + HEADROOM_BYTES);
        assert!(
            matches!(preview(x),Verdict::RecheckNativeOwner{required_space_bytes,..} if required_space_bytes==3+HEADROOM_BYTES)
        );
        x.free_bytes = Some(0);
        assert_eq!(preview(x), Verdict::InsufficientFreeSpace);
    }
}
