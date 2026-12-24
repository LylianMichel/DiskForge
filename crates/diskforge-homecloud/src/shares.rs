//! Direct-call, process-local capability store. No URL, HTTP or persistent raw secrets.
use diskforge_domain::homecloud::contract::{AccountId, FileId};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const MAX_GRANTS: usize = 128;
pub const MAX_SHARE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShareError {
    Refused,
    Unavailable,
    Limit,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct GrantId([u8; 16]);
pub struct ShareToken(Zeroizing<[u8; 32]>);
impl ShareToken {
    pub fn bearer(&self) -> &[u8] {
        &*self.0
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharePermission {
    Read,
    Write,
}
pub struct CreatedShare {
    pub id: GrantId,
    pub token: ShareToken,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Grant {
    pub owner: AccountId,
    pub file: FileId,
    pub revision: u64,
    pub id: GrantId,
    expires: Instant,
}
#[derive(Default)]
pub(crate) struct ShareStore {
    grants: BTreeMap<[u8; 32], Grant>,
    last_tick: Option<Instant>,
}
fn hash(token: &[u8]) -> Result<[u8; 32], ShareError> {
    if token.len() != 32 {
        return Err(ShareError::Refused);
    }
    Ok(Sha256::digest(token).into())
}
impl ShareStore {
    fn expire(&mut self, now: Instant) -> Result<(), ShareError> {
        if self.last_tick.is_some_and(|last| now < last) {
            return Err(ShareError::Unavailable);
        }
        self.last_tick = Some(now);
        self.grants.retain(|_, g| now < g.expires);
        Ok(())
    }
    pub(crate) fn create(
        &mut self,
        owner: AccountId,
        file: FileId,
        revision: u64,
        ttl: Duration,
        now: Instant,
    ) -> Result<CreatedShare, ShareError> {
        self.expire(now)?;
        if ttl.is_zero() || ttl > MAX_SHARE_TTL {
            return Err(ShareError::Refused);
        }
        if self.grants.len() >= MAX_GRANTS {
            return Err(ShareError::Limit);
        }
        let expires = now.checked_add(ttl).ok_or(ShareError::Refused)?;
        let mut token = Zeroizing::new([0u8; 32]);
        let mut id = [0u8; 16];
        OsRng
            .try_fill_bytes(&mut *token)
            .map_err(|_| ShareError::Unavailable)?;
        OsRng
            .try_fill_bytes(&mut id)
            .map_err(|_| ShareError::Unavailable)?;
        let id = GrantId(id);
        let digest = hash(&*token)?;
        if self.grants.contains_key(&digest) || self.grants.values().any(|g| g.id == id) {
            return Err(ShareError::Unavailable);
        }
        self.grants.insert(
            digest,
            Grant {
                owner,
                file,
                revision,
                id,
                expires,
            },
        );
        Ok(CreatedShare {
            id,
            token: ShareToken(token),
        })
    }
    pub(crate) fn revoke(
        &mut self,
        owner: &AccountId,
        id: GrantId,
        now: Instant,
    ) -> Result<(), ShareError> {
        self.expire(now)?;
        let key = self
            .grants
            .iter()
            .find(|(_, g)| g.id == id && &g.owner == owner)
            .map(|(key, _)| *key)
            .ok_or(ShareError::Refused)?;
        self.grants.remove(&key).ok_or(ShareError::Refused)?;
        Ok(())
    }
    pub(crate) fn resolve(&mut self, token: &[u8], now: Instant) -> Result<Grant, ShareError> {
        self.expire(now)?;
        self.grants
            .get(&hash(token)?)
            .cloned()
            .ok_or(ShareError::Refused)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_secret_hash_expiry_and_restart() {
        let mut store = ShareStore::default();
        let now = Instant::now();
        let a = AccountId::new("fixture-a").unwrap();
        let f = FileId::new("fixture-file").unwrap();
        let one = store
            .create(a.clone(), f.clone(), 1, Duration::from_secs(5), now)
            .unwrap();
        let two = store
            .create(a.clone(), f.clone(), 1, Duration::from_secs(5), now)
            .unwrap();
        assert!(one.token.bearer() != two.token.bearer() && one.id != two.id);
        assert!(store
            .grants
            .contains_key(&hash(one.token.bearer()).unwrap()));
        assert!(!store
            .grants
            .contains_key(&<[u8; 32]>::try_from(one.token.bearer()).unwrap()));
        assert_eq!(store.resolve(one.token.bearer(), now).unwrap().file, f);
        assert_eq!(store.resolve(&[0; 32], now), Err(ShareError::Refused));
        assert!(matches!(
            store.create(a, f, 1, Duration::ZERO, now),
            Err(ShareError::Refused)
        ));
        assert_eq!(
            ShareStore::default().resolve(one.token.bearer(), now),
            Err(ShareError::Refused)
        );
        assert_eq!(
            store.resolve(one.token.bearer(), now + Duration::from_secs(5)),
            Err(ShareError::Refused)
        );
        assert_eq!(
            store.resolve(one.token.bearer(), now),
            Err(ShareError::Unavailable)
        );
    }
}
