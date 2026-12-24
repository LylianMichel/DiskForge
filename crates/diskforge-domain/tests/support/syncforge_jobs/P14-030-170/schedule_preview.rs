//! #170: pure planning preview. No wall clock, background task, scheduler,
//! transport, automatic authorization, sleep, or cancellation implementation.
pub const MAX_SAFE: u64 = 9_007_199_254_740_991;
pub const MAX_BLOCK_BYTES: u64 = 64 * 1024;
const MAX_INTERVAL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const MAX_RATE_BYTES_PER_SEC: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScheduleError {
    InvalidConfig,
    InvalidTick,
    InvalidTransition,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScheduleConfig {
    interval_ms: u64,
    timeout_ms: u64,
    rate_bytes_per_sec: u64,
}
impl ScheduleConfig {
    pub fn new(
        interval_ms: u64,
        timeout_ms: u64,
        rate_bytes_per_sec: u64,
    ) -> Result<Self, ScheduleError> {
        if interval_ms == 0
            || interval_ms > MAX_INTERVAL_MS
            || timeout_ms == 0
            || timeout_ms > interval_ms
            || rate_bytes_per_sec == 0
            || rate_bytes_per_sec > MAX_RATE_BYTES_PER_SEC
        {
            return Err(ScheduleError::InvalidConfig);
        }
        Ok(Self {
            interval_ms,
            timeout_ms,
            rate_bytes_per_sec,
        })
    }
    /// Fixture rate-budget hint for a window <= 1 second. A zero-byte hint
    /// means wait, never unlimited. The real owner must enforce rate on I/O.
    pub fn block_budget(&self, window_ms: u64) -> Result<u64, ScheduleError> {
        if window_ms > 1000 {
            return Err(ScheduleError::InvalidTick);
        }
        Ok((self.rate_bytes_per_sec * window_ms / 1000).min(MAX_BLOCK_BYTES))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Disabled,
    Planned,
    Paused,
    NeedsRevalidation,
    Cancelled,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preview {
    Disabled,
    NotDue,
    DueForManualReview,
    Paused,
    RevalidationRequired,
    Cancelled,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Planner {
    config: ScheduleConfig,
    state: State,
    observed_tick: u64,
    next_due: Option<u64>,
}
impl Planner {
    pub fn new(config: ScheduleConfig, tick: u64) -> Result<Self, ScheduleError> {
        if tick > MAX_SAFE {
            return Err(ScheduleError::InvalidTick);
        }
        Ok(Self {
            config,
            state: State::Disabled,
            observed_tick: tick,
            next_due: None,
        })
    }
    pub fn state(&self) -> State {
        self.state
    }
    fn check_tick(&self, tick: u64) -> Result<(), ScheduleError> {
        if tick < self.observed_tick || tick > MAX_SAFE {
            return Err(ScheduleError::InvalidTick);
        }
        Ok(())
    }
    /// Only plans an occurrence: does not enable any automatic execution.
    pub fn propose(&mut self, tick: u64) -> Result<(), ScheduleError> {
        self.check_tick(tick)?;
        if self.state != State::Disabled {
            return Err(ScheduleError::InvalidTransition);
        }
        let due = tick
            .checked_add(self.config.interval_ms)
            .filter(|n| *n <= MAX_SAFE)
            .ok_or(ScheduleError::InvalidTick)?;
        self.next_due = Some(due);
        self.observed_tick = tick;
        self.state = State::Planned;
        Ok(())
    }
    pub fn observe(&mut self, tick: u64) -> Result<Preview, ScheduleError> {
        self.check_tick(tick)?;
        let result = match self.state {
            State::Disabled => Preview::Disabled,
            State::Paused => Preview::Paused,
            State::NeedsRevalidation => Preview::RevalidationRequired,
            State::Cancelled => Preview::Cancelled,
            State::Planned => {
                let due = self.next_due.ok_or(ScheduleError::InvalidTransition)?;
                if tick < due {
                    Preview::NotDue
                } else if tick - due >= self.config.timeout_ms {
                    self.state = State::NeedsRevalidation;
                    Preview::RevalidationRequired
                } else {
                    Preview::DueForManualReview
                }
            }
        };
        self.observed_tick = tick;
        Ok(result)
    }
    /// Explicit pause of proposal only, not a transfer task.
    pub fn pause(&mut self) -> Result<(), ScheduleError> {
        if self.state != State::Planned {
            return Err(ScheduleError::InvalidTransition);
        }
        self.state = State::Paused;
        Ok(())
    }
    pub fn interruption(&mut self) -> Result<(), ScheduleError> {
        if !matches!(self.state, State::Planned | State::Paused) {
            return Err(ScheduleError::InvalidTransition);
        }
        self.state = State::NeedsRevalidation;
        Ok(())
    }
    /// Resume is a request for fresh native/owner validation, never a resumed
    /// task. No public method clears NeedsRevalidation or reuses stale grants.
    pub fn request_resume(&mut self) -> Result<Preview, ScheduleError> {
        if !matches!(self.state, State::Paused | State::NeedsRevalidation) {
            return Err(ScheduleError::InvalidTransition);
        }
        self.state = State::NeedsRevalidation;
        Ok(Preview::RevalidationRequired)
    }
    pub fn cancel_preview(&mut self) {
        self.state = State::Cancelled;
    }
    pub fn automatic_enabled(&self) -> bool {
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> ScheduleConfig {
        ScheduleConfig::new(1000, 500, 65536).unwrap()
    }
    #[test]
    fn default_off_and_due_is_consultative_not_duplicate() {
        let mut p = Planner::new(config(), 0).unwrap();
        assert_eq!(p.observe(0), Ok(Preview::Disabled));
        p.propose(0).unwrap();
        assert_eq!(p.observe(999), Ok(Preview::NotDue));
        assert_eq!(p.observe(1000), Ok(Preview::DueForManualReview));
        assert_eq!(p.observe(1000), Ok(Preview::DueForManualReview));
        assert!(!p.automatic_enabled());
        assert_eq!(p.propose(1000), Err(ScheduleError::InvalidTransition));
    }
    #[test]
    fn pause_wake_timeout_cancel_and_stale_ticks_do_not_resume() {
        let mut p = Planner::new(config(), 5).unwrap();
        p.propose(5).unwrap();
        p.pause().unwrap();
        assert_eq!(p.observe(1200), Ok(Preview::Paused));
        assert_eq!(p.request_resume(), Ok(Preview::RevalidationRequired));
        assert_eq!(p.observe(1200), Ok(Preview::RevalidationRequired));
        assert_eq!(p.observe(1199), Err(ScheduleError::InvalidTick));
        p.cancel_preview();
        assert_eq!(p.request_resume(), Err(ScheduleError::InvalidTransition));
        let mut q = Planner::new(config(), 0).unwrap();
        q.propose(0).unwrap();
        assert_eq!(q.observe(1500), Ok(Preview::RevalidationRequired));
        let mut r = Planner::new(config(), 0).unwrap();
        r.propose(0).unwrap();
        r.interruption().unwrap();
        assert_eq!(r.observe(1000), Ok(Preview::RevalidationRequired));
    }
    #[test]
    fn config_bounds_and_rate_zero_is_wait() {
        assert_eq!(
            ScheduleConfig::new(0, 1, 1),
            Err(ScheduleError::InvalidConfig)
        );
        assert_eq!(
            ScheduleConfig::new(1, 2, 1),
            Err(ScheduleError::InvalidConfig)
        );
        assert_eq!(
            ScheduleConfig::new(1, 1, 0),
            Err(ScheduleError::InvalidConfig)
        );
        assert_eq!(
            ScheduleConfig::new(1000, 500, 1).unwrap().block_budget(10),
            Ok(0)
        );
        assert_eq!(config().block_budget(500), Ok(32768));
        assert_eq!(config().block_budget(1001), Err(ScheduleError::InvalidTick));
        assert_eq!(
            ScheduleConfig::new(1000, 500, MAX_RATE_BYTES_PER_SEC)
                .unwrap()
                .block_budget(1000),
            Ok(MAX_BLOCK_BYTES)
        );
        let mut p = Planner::new(config(), MAX_SAFE - 1).unwrap();
        assert_eq!(p.propose(MAX_SAFE - 1), Err(ScheduleError::InvalidTick));
    }
}
