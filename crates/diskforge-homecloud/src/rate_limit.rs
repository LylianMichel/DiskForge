//! Bounded fixed-window admission control for the future direct transport.
//! Invoke before password verification/read/transfer. Peer MUST derive from
//! trusted socket or explicitly authenticated proxy, not HTTP forwarded headers.
use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv6Addr},
    time::{Duration, Instant},
};
const WINDOW: Duration = Duration::from_secs(60);
const MAX_BUCKETS: usize = 256;
const AUTH_GLOBAL_LIMIT: u32 = 30;
// Live peer windows can contain admissions from both the current and the
// preceding global window. Reserve one global quota for each.
const AUTH_BUCKET_RESERVE: usize = 2 * AUTH_GLOBAL_LIMIT as usize;
const MAX_CONTENT_BUCKETS: usize = MAX_BUCKETS - AUTH_BUCKET_RESERVE;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RequestClass {
    Authentication,
    Content,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RateRefusal {
    Limited,
    Unavailable,
}
#[derive(Clone, Copy)]
struct Window {
    started: Instant,
    used: u32,
}
fn policy(class: RequestClass) -> (u32, u32) {
    match class {
        RequestClass::Authentication => (6, AUTH_GLOBAL_LIMIT),
        RequestClass::Content => (120, 1024),
    }
}
fn normalized(peer: IpAddr) -> IpAddr {
    match peer {
        IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(ip) => IpAddr::V4(ip),
            None => {
                let mut octets = v.octets();
                octets[8..].fill(0);
                IpAddr::V6(Ipv6Addr::from(octets))
            }
        },
        other => other,
    }
}
#[derive(Default)]
pub struct RateLimiter {
    last: Option<Instant>,
    global: BTreeMap<RequestClass, Window>,
    peers: BTreeMap<(RequestClass, IpAddr), Window>,
}
impl RateLimiter {
    pub fn admit(&mut self, peer: IpAddr, class: RequestClass) -> Result<(), RateRefusal> {
        self.admit_at(peer, class, Instant::now())
    }
    fn admit_at(
        &mut self,
        peer: IpAddr,
        class: RequestClass,
        now: Instant,
    ) -> Result<(), RateRefusal> {
        if self.last.is_some_and(|last| now < last) {
            return Err(RateRefusal::Unavailable);
        }
        self.last = Some(now);
        self.peers
            .retain(|_, window| now.duration_since(window.started) < WINDOW);
        self.global
            .retain(|_, window| now.duration_since(window.started) < WINDOW);
        let (per_peer, global) = policy(class);
        let key = (class, normalized(peer));
        if self.global.get(&class).is_some_and(|w| w.used >= global)
            || self.peers.get(&key).is_some_and(|w| w.used >= per_peer)
        {
            return Err(RateRefusal::Limited);
        }
        // Keep space for authentication even if content fills its own budget.
        // Existing buckets keep their quotas; active entries are never evicted.
        if !self.peers.contains_key(&key) {
            if self.peers.len() >= MAX_BUCKETS
                || (class == RequestClass::Content
                    && self
                        .peers
                        .keys()
                        .filter(|(class, _)| *class == RequestClass::Content)
                        .count()
                        >= MAX_CONTENT_BUCKETS)
            {
                return Err(RateRefusal::Limited);
            }
        }
        self.peers
            .entry(key)
            .or_insert(Window {
                started: now,
                used: 0,
            })
            .used += 1;
        self.global
            .entry(class)
            .or_insert(Window {
                started: now,
                used: 0,
            })
            .used += 1;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }
    #[test]
    fn authentication_limit_and_ipv4_mapped_alias_reset_at_boundary() {
        let mut limiter = RateLimiter::default();
        let now = Instant::now();
        for _ in 0..6 {
            limiter
                .admit_at(ip("192.168.10.3"), RequestClass::Authentication, now)
                .unwrap();
        }
        assert_eq!(
            limiter.admit_at(ip("::ffff:192.168.10.3"), RequestClass::Authentication, now),
            Err(RateRefusal::Limited)
        );
        assert!(limiter
            .admit_at(ip("192.168.10.4"), RequestClass::Authentication, now)
            .is_ok());
        assert!(limiter
            .admit_at(ip("192.168.10.3"), RequestClass::Content, now)
            .is_ok());
        assert_eq!(
            limiter.admit_at(
                ip("192.168.10.3"),
                RequestClass::Authentication,
                now + WINDOW - Duration::from_secs(1)
            ),
            Err(RateRefusal::Limited)
        );
        assert!(limiter
            .admit_at(
                ip("192.168.10.3"),
                RequestClass::Authentication,
                now + WINDOW
            )
            .is_ok());
        assert_eq!(
            limiter.admit_at(ip("192.168.10.3"), RequestClass::Authentication, now),
            Err(RateRefusal::Unavailable)
        );
    }
    #[test]
    fn content_budget_global_and_peer_reset_without_charging_refused_requests() {
        let mut limiter = RateLimiter::default();
        let now = Instant::now();
        let peer = |n| IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, n));
        let content = RequestClass::Content;
        for n in 1..=8 {
            for _ in 0..120 {
                limiter.admit_at(peer(n), content, now).unwrap();
            }
            // Refusals must not consume global capacity or create new state.
            assert_eq!(
                limiter.admit_at(peer(n), content, now),
                Err(RateRefusal::Limited)
            );
        }
        for _ in 0..64 {
            limiter.admit_at(peer(9), content, now).unwrap();
        }
        // 8×120 + 64 = 1024, although this peer has unused capacity.
        assert_eq!(
            limiter.admit_at(peer(9), content, now),
            Err(RateRefusal::Limited)
        );
        assert_eq!(
            limiter.admit_at(peer(10), content, now),
            Err(RateRefusal::Limited)
        );
        assert!(limiter
            .admit_at(peer(10), RequestClass::Authentication, now)
            .is_ok());
        assert!(limiter.admit_at(peer(10), content, now + WINDOW).is_ok());
        assert_eq!(
            limiter.admit_at(peer(10), content, now),
            Err(RateRefusal::Unavailable)
        );
    }

    #[test]
    fn ipv6_prefix_and_global_limits_no_active_eviction() {
        let mut limiter = RateLimiter::default();
        let now = Instant::now();
        for _ in 0..6 {
            limiter
                .admit_at(ip("fd12:34:56:78::1"), RequestClass::Authentication, now)
                .unwrap();
        }
        assert_eq!(
            limiter.admit_at(ip("fd12:34:56:78::2"), RequestClass::Authentication, now),
            Err(RateRefusal::Limited)
        );
        for n in 1..=24 {
            limiter
                .admit_at(
                    IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 11, n)),
                    RequestClass::Authentication,
                    now,
                )
                .unwrap();
        }
        assert_eq!(
            limiter.admit_at(ip("192.168.12.1"), RequestClass::Authentication, now),
            Err(RateRefusal::Limited)
        );
        let mut many = RateLimiter::default();
        for n in 0..MAX_CONTENT_BUCKETS {
            many.admit_at(
                IpAddr::V4(std::net::Ipv4Addr::new(10, 0, (n / 256) as u8, n as u8)),
                RequestClass::Content,
                now,
            )
            .unwrap();
        }
        assert_eq!(
            many.admit_at(ip("10.0.1.1"), RequestClass::Content, now),
            Err(RateRefusal::Limited)
        );
        assert!(many
            .admit_at(ip("10.0.0.1"), RequestClass::Content, now)
            .is_ok());
        assert!(many
            .admit_at(ip("10.0.1.1"), RequestClass::Content, now + WINDOW)
            .is_ok());
    }
    #[test]
    fn content_bucket_pressure_keeps_authentication_capacity() {
        let mut limiter = RateLimiter::default();
        let now = Instant::now();
        let content_peer = |n| IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, n as u8));
        let auth_peer = |n| IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, n as u8));
        let mut admitted = 0;
        for n in 0..MAX_BUCKETS {
            if limiter.admit_at(content_peer(n), RequestClass::Content, now)
                == Err(RateRefusal::Limited)
            {
                break;
            }
            admitted += 1;
        }
        let auth_global = policy(RequestClass::Authentication).1 as usize;
        for n in 0..auth_global {
            assert_eq!(
                limiter.admit_at(auth_peer(n), RequestClass::Authentication, now),
                Ok(())
            );
        }
        assert_eq!(admitted, MAX_CONTENT_BUCKETS);
        assert_eq!(
            limiter.admit_at(auth_peer(auth_global), RequestClass::Authentication, now),
            Err(RateRefusal::Limited)
        );
        assert_eq!(
            limiter.admit_at(content_peer(admitted), RequestClass::Content, now),
            Err(RateRefusal::Limited)
        );
        assert_eq!(
            limiter.admit_at(content_peer(0), RequestClass::Content, now),
            Ok(())
        );
        assert_eq!(
            limiter.admit_at(content_peer(admitted), RequestClass::Content, now + WINDOW),
            Ok(())
        );
    }
    #[test]
    fn authentication_reserve_covers_overlapping_peer_windows() {
        let mut limiter = RateLimiter::default();
        let start = Instant::now();
        let late = start + WINDOW - Duration::from_secs(1);
        let renewed = start + WINDOW;
        let auth = RequestClass::Authentication;
        let content = RequestClass::Content;
        let auth_peer = |n| IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, n));
        let content_peer = |n| IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, n));
        limiter.admit_at(auth_peer(0), auth, start).unwrap();
        for n in 1..AUTH_GLOBAL_LIMIT as u8 {
            limiter.admit_at(auth_peer(n), auth, late).unwrap();
        }
        let content_capacity = (0..MAX_BUCKETS)
            .take_while(|&n| {
                limiter
                    .admit_at(content_peer(n as u8), content, late)
                    .is_ok()
            })
            .count();
        assert_eq!(
            limiter.admit_at(auth_peer(60), auth, late),
            Err(RateRefusal::Limited)
        );

        for n in 0..AUTH_GLOBAL_LIMIT as u8 {
            assert_eq!(
                limiter.admit_at(auth_peer(60 + n), auth, renewed),
                Ok(()),
                "new authentication window admission {} with {} content buckets",
                n + 1,
                content_capacity
            );
        }
        assert_eq!(content_capacity, MAX_CONTENT_BUCKETS);
        assert_eq!(
            limiter.peers.len(),
            content_capacity + (2 * AUTH_GLOBAL_LIMIT - 1) as usize
        );
        assert!(limiter.peers.len() <= MAX_BUCKETS);
        assert!(limiter.peers.contains_key(&(auth, auth_peer(1))));
        assert!(limiter.peers.contains_key(&(content, content_peer(0))));
        assert_eq!(
            limiter.admit_at(auth_peer(90), auth, renewed),
            Err(RateRefusal::Limited)
        );
        assert_eq!(
            limiter.admit_at(content_peer(content_capacity as u8), content, renewed),
            Err(RateRefusal::Limited)
        );
        assert_eq!(
            limiter.admit_at(auth_peer(90), auth, late),
            Err(RateRefusal::Unavailable)
        );
    }
}
