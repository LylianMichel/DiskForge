//! Bounded local diagnostic audit, no secret, path, filename, content or URL.
use crate::shares::GrantId;
use diskforge_domain::homecloud::contract::AccountId;
use std::collections::{BTreeMap, VecDeque};
const CAPACITY: usize = 64;
const MAX_OWNERS: usize = 64;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShareAction {
    Created,
    Downloaded,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShareAuditEvent {
    pub action: ShareAction,
    pub grant: GrantId,
}
#[derive(Default)]
pub(crate) struct ShareAudit {
    events: BTreeMap<AccountId, VecDeque<ShareAuditEvent>>,
    // Unknown or unauthorized requests must not be assigned to an account.
    // Diagnostic counter is deliberately not exposed to any untrusted user.
    refused: u64,
}
impl ShareAudit {
    pub(crate) fn record(&mut self, owner: AccountId, action: ShareAction, grant: GrantId) {
        if !self.events.contains_key(&owner) && self.events.len() >= MAX_OWNERS {
            return;
        }
        let own = self.events.entry(owner).or_default();
        if own.len() == CAPACITY {
            own.pop_front();
        }
        own.push_back(ShareAuditEvent { action, grant });
    }
    pub(crate) fn refused(&mut self) {
        self.refused = self.refused.saturating_add(1);
    }
    pub(crate) fn for_owner(&self, owner: &AccountId) -> Vec<ShareAuditEvent> {
        self.events
            .get(owner)
            .map(|events| events.iter().copied().collect())
            .unwrap_or_default()
    }
}
