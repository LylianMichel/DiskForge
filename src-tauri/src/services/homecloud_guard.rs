//! Pure origin/lifecycle policy for the optional native HomeCloud host.
//! No Tauri dependency, credentials, I/O or renderer-controlled authority.

pub(crate) fn trusted_origin(
    label: &str,
    scheme: &str,
    host: Option<&str>,
    port: Option<u16>,
    username: &str,
    password_present: bool,
    dev: bool,
) -> bool {
    if label != "main" || !username.is_empty() || password_present {
        return false;
    }
    matches!(
        (scheme, host, port),
        ("http", Some("tauri.localhost"), None) | ("tauri", Some("localhost"), None)
    ) || (dev
        && matches!(
            (scheme, host, port),
            ("http", Some("localhost"), Some(1420))
        ))
}

#[derive(Default)]
pub(crate) struct OwnerLifecycle {
    ready: bool,
}

impl OwnerLifecycle {
    // All real page loads invalidate the native session; only a successfully
    // finished trusted main document can become ready. This callback is
    // invoked under the lifecycle lock by the Tauri host.
    pub(crate) fn page_load(
        &mut self,
        label: &str,
        finished: bool,
        origin_allowed: bool,
        invalidate: impl FnOnce() -> bool,
    ) {
        if label != "main" {
            return;
        }
        self.ready = false;
        let cleared = invalidate();
        self.ready = finished && origin_allowed && cleared;
    }

    pub(crate) fn close(&mut self, label: &str, invalidate: impl FnOnce()) {
        if label == "main" {
            self.ready = false;
            invalidate();
        }
    }

    pub(crate) fn permits(&self, label: &str, origin_allowed: bool) -> bool {
        self.ready && label == "main" && origin_allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn exact_local_origin_only_and_debug_dev_endpoint() {
        let trusted = |scheme, host, port, user, password, dev| {
            trusted_origin("main", scheme, host, port, user, password, dev)
        };
        assert!(trusted(
            "http",
            Some("tauri.localhost"),
            None,
            "",
            false,
            false
        ));
        assert!(trusted("tauri", Some("localhost"), None, "", false, false));
        assert!(trusted(
            "http",
            Some("localhost"),
            Some(1420),
            "",
            false,
            true
        ));
        for (scheme, host, port, user, password, dev) in [
            ("http", Some("localhost"), Some(1420), "", false, false),
            ("http", Some("localhost"), Some(1421), "", false, true),
            ("http", Some("127.0.0.1"), Some(1420), "", false, true),
            ("https", Some("tauri.localhost"), None, "", false, false),
            (
                "http",
                Some("tauri.localhost.evil.example"),
                None,
                "",
                false,
                true,
            ),
            ("http", Some("tauri.localhost"), Some(8080), "", false, true),
            (
                "http",
                Some("tauri.localhost"),
                None,
                "foreign",
                false,
                true,
            ),
            ("http", Some("tauri.localhost"), None, "", true, true),
            ("file", None, None, "", false, true),
            ("data", None, None, "", false, true),
        ] {
            assert!(!trusted(scheme, host, port, user, password, dev));
        }
        assert!(!trusted_origin(
            "secondary",
            "http",
            Some("tauri.localhost"),
            None,
            "",
            false,
            false
        ));
    }

    #[test]
    fn reload_and_destroy_remove_readiness_and_invalidate_even_if_untrusted() {
        let mut lifecycle = OwnerLifecycle::default();
        let cleared = Cell::new(0);
        let reset = || {
            cleared.set(cleared.get() + 1);
            true
        };
        assert!(!lifecycle.permits("main", true));
        lifecycle.page_load("main", true, true, reset);
        assert!(lifecycle.permits("main", true));
        lifecycle.page_load("secondary", false, false, reset);
        assert!(lifecycle.permits("main", true));
        assert_eq!(cleared.get(), 1);
        lifecycle.page_load("main", false, true, reset);
        assert!(!lifecycle.permits("main", true));
        lifecycle.page_load("main", true, false, reset);
        assert!(!lifecycle.permits("main", true));
        lifecycle.page_load("main", true, true, || false);
        assert!(!lifecycle.permits("main", true));
        lifecycle.page_load("main", true, true, reset);
        assert!(lifecycle.permits("main", true));
        assert!(!lifecycle.permits("main", false));
        lifecycle.close("main", || cleared.set(cleared.get() + 1));
        assert!(!lifecycle.permits("main", true));
        assert_eq!(cleared.get(), 5);
    }
}
