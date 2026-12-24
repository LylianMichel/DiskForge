//! Direct-call, process-local session store. No HTTP, cookie, persistence or network.
use crate::accounts::{AccountStore, AuthError, AuthenticatedAccount};
use diskforge_domain::homecloud::contract::AccountId;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const TOKEN_BYTES: usize = 32;
const MAX_SESSIONS: usize = 128;
const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

// Token is returned once to a trusted caller; never Debug, Clone, serde or log.
pub struct SessionToken(Zeroizing<[u8; TOKEN_BYTES]>);

impl SessionToken {
    /// Explicit boundary for the future transport. Caller must protect raw
    /// bearer bytes; this crate does not put them into URLs, logs or disk.
    pub fn bearer(&self) -> &[u8] {
        &*self.0
    }
}

struct SessionRecord {
    account: AccountId,
    expires_at: Instant,
}

fn digest(bearer: &[u8]) -> Result<[u8; TOKEN_BYTES], AuthError> {
    if bearer.len() != TOKEN_BYTES {
        return Err(AuthError::Refused);
    }
    Ok(Sha256::digest(bearer).into())
}

/// Tokens are generated with OS entropy and only their hash is stored.
/// Server authority remains process-local; restart invalidates every token.
pub struct SessionService {
    accounts: AccountStore,
    sessions: BTreeMap<[u8; TOKEN_BYTES], SessionRecord>,
    last_tick: Option<Instant>,
}

impl SessionService {
    pub fn new(accounts: AccountStore) -> Self {
        Self {
            accounts,
            sessions: BTreeMap::new(),
            last_tick: None,
        }
    }

    fn expire(&mut self, now: Instant) -> Result<(), AuthError> {
        if self.last_tick.is_some_and(|last| now < last) {
            return Err(AuthError::Unavailable);
        }
        self.last_tick = Some(now);
        self.sessions.retain(|_, record| now < record.expires_at);
        Ok(())
    }

    fn login_at(
        &mut self,
        account: &AccountId,
        password: &[u8],
        now: Instant,
    ) -> Result<SessionToken, AuthError> {
        self.expire(now)?;
        // A raw AccountId is insufficient; every login verifies the password.
        let authenticated = self.accounts.authenticate(account, password)?;
        self.issue_authenticated(authenticated, now)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn login_persisted(
        &mut self,
        account: &AccountId,
        password: &[u8],
        stored: Option<&str>,
    ) -> Result<SessionToken, AuthError> {
        let now = Instant::now();
        self.expire(now)?;
        let authenticated = self
            .accounts
            .authenticate_persisted(account, password, stored)?;
        self.issue_authenticated(authenticated, now)
    }

    fn issue_authenticated(
        &mut self,
        authenticated: AuthenticatedAccount,
        now: Instant,
    ) -> Result<SessionToken, AuthError> {
        if self.sessions.len() >= MAX_SESSIONS {
            return Err(AuthError::Unavailable);
        }
        let expires_at = now.checked_add(SESSION_TTL).ok_or(AuthError::Unavailable)?;
        let mut token = Zeroizing::new([0u8; TOKEN_BYTES]);
        OsRng
            .try_fill_bytes(&mut *token)
            .map_err(|_| AuthError::Unavailable)?;
        let hash = digest(&*token)?;
        if self.sessions.contains_key(&hash) {
            return Err(AuthError::Unavailable);
        }
        self.sessions.insert(
            hash,
            SessionRecord {
                account: authenticated.id().clone(),
                expires_at,
            },
        );
        Ok(SessionToken(token))
    }

    pub fn login(
        &mut self,
        account: &AccountId,
        password: &[u8],
    ) -> Result<SessionToken, AuthError> {
        self.login_at(account, password, Instant::now())
    }

    fn resolve_at(&mut self, bearer: &[u8], now: Instant) -> Result<AccountId, AuthError> {
        self.expire(now)?;
        let hash = digest(bearer)?;
        self.sessions
            .get(&hash)
            .map(|record| record.account.clone())
            .ok_or(AuthError::Refused)
    }

    /// Revalidate the bearer on each local service action; returned identity
    /// is not a storage grant or permission and must never be treated as one.
    pub fn resolve(&mut self, bearer: &[u8]) -> Result<AccountId, AuthError> {
        self.resolve_at(bearer, Instant::now())
    }

    pub fn logout(&mut self, bearer: &[u8]) -> Result<(), AuthError> {
        self.expire(Instant::now())?;
        let hash = digest(bearer)?;
        self.sessions
            .remove(&hash)
            .map(|_| ())
            .ok_or(AuthError::Refused)
    }

    /// Trusted service administration: revoke all session records of one account.
    /// No public RPC and no account selection taken from untrusted client input.
    pub fn revoke_account(&mut self, account: &AccountId) -> Result<(), AuthError> {
        self.expire(Instant::now())?;
        self.sessions.retain(|_, record| &record.account != account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (SessionService, AccountId, AccountId) {
        let a = AccountId::new("fixture-a").unwrap();
        let b = AccountId::new("fixture-b").unwrap();
        let mut accounts = AccountStore::new().unwrap();
        accounts
            .provision(a.clone(), b"fixture-password-a")
            .unwrap();
        accounts
            .provision(b.clone(), b"fixture-password-b")
            .unwrap();
        (SessionService::new(accounts), a, b)
    }

    #[test]
    fn tokens_are_distinct_hashed_and_bound_to_authenticated_account() {
        let (mut service, a, b) = fixture();
        assert!(matches!(
            service.login(&a, b"fixture-password-b"),
            Err(AuthError::Refused)
        ));
        let token_a = service.login(&a, b"fixture-password-a").unwrap();
        let token_b = service.login(&b, b"fixture-password-b").unwrap();
        assert_ne!(token_a.bearer(), token_b.bearer());
        assert_eq!(service.resolve(token_a.bearer()), Ok(a));
        assert_eq!(service.resolve(token_b.bearer()), Ok(b));
        assert!(service
            .sessions
            .contains_key(&digest(token_a.bearer()).unwrap()));
        assert!(!service
            .sessions
            .contains_key(&<[u8; 32]>::try_from(token_a.bearer()).unwrap()));
        assert_eq!(service.resolve(&[0u8; 32]), Err(AuthError::Refused));
        assert_eq!(service.resolve(b"too-short"), Err(AuthError::Refused));
    }

    #[test]
    fn expiration_is_absolute_and_rejects_backwards_clock() {
        let (mut service, a, _) = fixture();
        let now = Instant::now();
        let token = service.login_at(&a, b"fixture-password-a", now).unwrap();
        assert_eq!(
            service.resolve_at(token.bearer(), now + SESSION_TTL - Duration::from_secs(1)),
            Ok(a)
        );
        assert_eq!(
            service.resolve_at(token.bearer(), now + SESSION_TTL),
            Err(AuthError::Refused)
        );
        assert_eq!(
            service.resolve_at(token.bearer(), now),
            Err(AuthError::Unavailable)
        );
    }

    #[test]
    fn logout_revocation_and_restart_are_fail_closed() {
        let (mut service, a, b) = fixture();
        let a1 = service.login(&a, b"fixture-password-a").unwrap();
        let a2 = service.login(&a, b"fixture-password-a").unwrap();
        let b1 = service.login(&b, b"fixture-password-b").unwrap();
        service.logout(a1.bearer()).unwrap();
        assert_eq!(service.resolve(a1.bearer()), Err(AuthError::Refused));
        service.revoke_account(&a).unwrap();
        assert_eq!(service.resolve(a2.bearer()), Err(AuthError::Refused));
        assert_eq!(service.resolve(b1.bearer()), Ok(b));
        let (mut restarted, _, _) = fixture();
        assert_eq!(restarted.resolve(b1.bearer()), Err(AuthError::Refused));
    }
}
