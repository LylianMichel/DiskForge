//! Native handoff contract only. There is deliberately no OS launcher,
//! executable, URL, installed-app ID or path; even confirmation launches nothing.
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReviewMode {
    Disabled,
    ContractOnly,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NativeDecision {
    Cancel,
    Confirm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HandoffOutcome {
    Disabled,
    Cancelled,
    ConfirmedNotExecuted,
}
/// A one-shot review for the only admissible future handoff: the general
/// Windows installed-apps Settings page. It is not a deserializable grant.
/// A trusted native host would need a separate, real consent gate and OS
/// validation before an implementation could ever launch that page.
pub struct SettingsReview {
    _private: (),
}
impl SettingsReview {
    pub fn prepare(mode: ReviewMode) -> Result<Self, HandoffOutcome> {
        match mode {
            ReviewMode::Disabled => Err(HandoffOutcome::Disabled),
            ReviewMode::ContractOnly => Ok(Self { _private: () }),
        }
    }

    pub fn complete(self, decision: NativeDecision) -> HandoffOutcome {
        match decision {
            NativeDecision::Cancel => HandoffOutcome::Cancelled,
            NativeDecision::Confirm => HandoffOutcome::ConfirmedNotExecuted,
        }
    }
}
