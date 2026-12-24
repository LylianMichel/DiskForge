//! Direct-call local authentication, no server or persistence.
//! Account provisioning is a trusted caller operation, never an exposed RPC.
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use diskforge_domain::homecloud::contract::AccountId;
use rand_core::{OsRng, RngCore};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const MAX_ACCOUNTS: usize = 64;
const MIN_PASSWORD_BYTES: usize = 12;
const MAX_PASSWORD_BYTES: usize = 128;
const MEMORY_KIB: u32 = 19_456;
const ITERATIONS: u32 = 2;
const PARALLELISM: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthError {
    Refused,
    Unavailable,
}

// Never implement Debug, Display, serialization or public PHC export.
struct StoredHash(String);

fn hasher() -> Result<Argon2<'static>, AuthError> {
    let params = Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, Some(32))
        .map_err(|_| AuthError::Unavailable)?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn hash_password(password: &[u8]) -> Result<StoredHash, AuthError> {
    let mut salt_bytes = [0u8; 16];
    OsRng
        .try_fill_bytes(&mut salt_bytes)
        .map_err(|_| AuthError::Unavailable)?;
    let salt = SaltString::encode_b64(&salt_bytes).map_err(|_| AuthError::Unavailable)?;
    let result = hasher()?
        .hash_password(password, &salt)
        .map_err(|_| AuthError::Unavailable)?;
    Ok(StoredHash(result.to_string()))
}

// Production credential material may only cross the private persistence boundary.
#[cfg(target_os = "linux")]
pub(crate) fn prepare_persisted_hash(password: &[u8]) -> Result<Zeroizing<String>, AuthError> {
    if !valid_password(password) {
        return Err(AuthError::Refused);
    }
    Ok(Zeroizing::new(hash_password(password)?.0))
}

#[cfg(target_os = "linux")]
pub(crate) fn validate_persisted_hash(raw: &str) -> Result<(), AuthError> {
    if raw.len() > 256 {
        return Err(AuthError::Unavailable);
    }
    let parsed = PasswordHash::new(raw).map_err(|_| AuthError::Unavailable)?;
    if parsed.algorithm.as_str() != "argon2id"
        || parsed.version != Some(19)
        || parsed.params.iter().count() != 3
        || parsed.params.get_decimal("m") != Some(MEMORY_KIB)
        || parsed.params.get_decimal("t") != Some(ITERATIONS)
        || parsed.params.get_decimal("p") != Some(PARALLELISM)
        || parsed.salt.is_none()
        || parsed.hash.is_none_or(|hash| hash.len() != 32)
    {
        return Err(AuthError::Unavailable);
    }
    Ok(())
}

fn valid_password(password: &[u8]) -> bool {
    (MIN_PASSWORD_BYTES..=MAX_PASSWORD_BYTES).contains(&password.len())
}

/// A successful local verification only; cannot be forged from an opaque ID.
pub struct AuthenticatedAccount(AccountId);
impl AuthenticatedAccount {
    pub fn id(&self) -> &AccountId {
        &self.0
    }
}

/// Isolated store for trusted local service tests. No account data written to disk.
pub struct AccountStore {
    accounts: BTreeMap<AccountId, StoredHash>,
    dummy: StoredHash,
}

impl AccountStore {
    pub fn new() -> Result<Self, AuthError> {
        // Dummy verifier for unknown accounts. OS-random bytes are never logged.
        let mut dummy_secret = Zeroizing::new([0u8; 32]);
        OsRng
            .try_fill_bytes(&mut *dummy_secret)
            .map_err(|_| AuthError::Unavailable)?;
        let dummy = hash_password(&*dummy_secret)?;
        Ok(Self {
            accounts: BTreeMap::new(),
            dummy,
        })
    }

    /// Trusted enrollment in a bounded local store. No implicit registration.
    pub fn provision(&mut self, id: AccountId, password: &[u8]) -> Result<(), AuthError> {
        if !valid_password(password)
            || self.accounts.len() >= MAX_ACCOUNTS
            || self.accounts.contains_key(&id)
        {
            return Err(AuthError::Refused);
        }
        let hash = hash_password(password)?;
        self.accounts.insert(id, hash);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn account_ids(&self) -> Vec<AccountId> {
        self.accounts.keys().cloned().collect()
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn authenticate_persisted(
        &self,
        id: &AccountId,
        password: &[u8],
        stored: Option<&str>,
    ) -> Result<AuthenticatedAccount, AuthError> {
        if !valid_password(password) {
            return Err(AuthError::Refused);
        }
        let raw = stored.unwrap_or(&self.dummy.0);
        validate_persisted_hash(raw)?;
        let parsed = PasswordHash::new(raw).map_err(|_| AuthError::Unavailable)?;
        if hasher()?.verify_password(password, &parsed).is_ok() && stored.is_some() {
            Ok(AuthenticatedAccount(id.clone()))
        } else {
            Err(AuthError::Refused)
        }
    }

    /// Unknown ID and invalid password share the same outward refusal. Do not
    /// return the PHC or database fields, and don't log incoming credential bytes.
    pub fn authenticate(
        &self,
        id: &AccountId,
        password: &[u8],
    ) -> Result<AuthenticatedAccount, AuthError> {
        // Bound memory/input before Argon2. This is not a network rate limiter.
        if !valid_password(password) {
            return Err(AuthError::Refused);
        }
        let stored = self.accounts.get(id);
        let verifier = stored.unwrap_or(&self.dummy);
        let parsed = PasswordHash::new(&verifier.0).map_err(|_| AuthError::Unavailable)?;
        let matched = hasher()?.verify_password(password, &parsed).is_ok();
        if matched && stored.is_some() {
            Ok(AuthenticatedAccount(id.clone()))
        } else {
            Err(AuthError::Refused)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> AccountId {
        AccountId::new(s).unwrap()
    }
    const FIXTURE_PASSWORD: &[u8] = b"fixture-only-password-a";

    #[test]
    fn passwords_use_argon2id_and_distinct_random_salts() {
        let a = hash_password(FIXTURE_PASSWORD).unwrap();
        let b = hash_password(FIXTURE_PASSWORD).unwrap();
        assert!(a.0.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        let a_parsed = PasswordHash::new(&a.0).unwrap();
        let b_parsed = PasswordHash::new(&b.0).unwrap();
        assert_ne!(a_parsed.salt, b_parsed.salt);
        assert!(hasher()
            .unwrap()
            .verify_password(FIXTURE_PASSWORD, &a_parsed)
            .is_ok());
    }
    #[test]
    fn two_accounts_authenticate_only_with_own_password() {
        let mut store = AccountStore::new().unwrap();
        let a = id("fixture-a");
        let b = id("fixture-b");
        store.provision(a.clone(), FIXTURE_PASSWORD).unwrap();
        store
            .provision(b.clone(), b"fixture-only-password-b")
            .unwrap();
        assert_eq!(store.authenticate(&a, FIXTURE_PASSWORD).unwrap().id(), &a);
        assert_eq!(
            store
                .authenticate(&b, b"fixture-only-password-b")
                .unwrap()
                .id(),
            &b
        );
        assert!(matches!(
            store.authenticate(&b, FIXTURE_PASSWORD),
            Err(AuthError::Refused)
        ));
        assert!(matches!(
            store.authenticate(&id("unknown"), FIXTURE_PASSWORD),
            Err(AuthError::Refused)
        ));
        assert!(matches!(
            store.authenticate(&a, b"short"),
            Err(AuthError::Refused)
        ));
    }
    #[test]
    fn duplicate_or_invalid_provision_does_not_replace_account() {
        let mut store = AccountStore::new().unwrap();
        let a = id("fixture-a");
        store.provision(a.clone(), FIXTURE_PASSWORD).unwrap();
        assert_eq!(
            store.provision(a.clone(), b"fixture-other-password"),
            Err(AuthError::Refused)
        );
        assert_eq!(
            store.provision(id("fixture-b"), b"short"),
            Err(AuthError::Refused)
        );
        assert!(store.authenticate(&a, FIXTURE_PASSWORD).is_ok());
        assert_eq!(store.accounts.len(), 1);
    }
}
