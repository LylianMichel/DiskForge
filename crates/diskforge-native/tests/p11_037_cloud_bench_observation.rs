//! Opt-in native metadata catalogue benchmark, exclusively synthetic Linux fixtures.
//! Timing is observational: no threshold, no disk/NTFS/Windows or WebView claim.
#![cfg(target_os = "linux")]

use diskforge_domain::fileforge::{FileCatalog, FileError, ListRequest};
use diskforge_native::fileforge::NativeCatalog;
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const PAGE: usize = 200;
const REPETITIONS: usize = 5;

struct Fixture(PathBuf);
impl Fixture {
    fn new(n: usize) -> Self {
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "dfbench127-{}-{}-{}",
            std::process::id(),
            n,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        // Atomically create an owner-only directory; fail on a collision.
        // Never depend on the permissions of the shared temporary directory.
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let fixture = Self(path);
        assert_eq!(
            fs::symlink_metadata(&fixture.0)
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
        for i in 0..n {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(fixture.0.join(format!("fixture-{i:05}.txt")))
                .unwrap();
            file.write_all(b"x").unwrap();
        }
        fixture
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
fn stats(vals: &[f64]) -> (f64, f64) {
    let mut sorted = vals.to_vec();
    sorted.sort_by(f64::total_cmp);
    (
        sorted[sorted.len() / 2],
        sorted[((sorted.len() as f64) * 0.95).ceil() as usize - 1],
    )
}

#[test]
#[ignore = "opt-in cloud synthetic-filesystem benchmark; run on an isolated local volume, never on a user-selected folder"]
fn actual_filecatalog_time_and_over_cap_refusal() {
    for n in [10usize, 200, 4096] {
        let f = Fixture::new(n);
        let mut first = Vec::new();
        let mut total = Vec::new();
        let mut warm = Vec::new();
        let mut open = Vec::new();
        for _ in 0..REPETITIONS {
            let t = Instant::now();
            let catalog = NativeCatalog::from_selected_root(&f.0).unwrap();
            open.push(ms(t));
            let t = Instant::now();
            let mut count = 0usize;
            while count < n {
                let req = ListRequest::new(catalog.root_id().clone(), None, count, PAGE).unwrap();
                let page = catalog.list(&req).unwrap();
                if count == 0 {
                    first.push(ms(t));
                }
                assert_eq!(page.total, n);
                assert!(!page.items.is_empty());
                assert_eq!(page.offset, count);
                for item in page.items {
                    assert_eq!(
                        Path::new(item.display_path())
                            .file_name()
                            .unwrap()
                            .to_string_lossy(),
                        format!("fixture-{count:05}.txt")
                    );
                    assert_eq!(item.size_bytes(), Some(1));
                    count += 1;
                }
            }
            assert_eq!(count, n);
            total.push(ms(t));
            let req = ListRequest::new(catalog.root_id().clone(), None, 0, PAGE).unwrap();
            let t = Instant::now();
            assert_eq!(catalog.list(&req).unwrap().total, n);
            warm.push(ms(t));
        }
        println!(
            "N={n}, repetitions={REPETITIONS}, pagesize={PAGE} root_open_p50/p95={:?} first_list_p50/p95={:?} whole_with_checks_p50/p95={:?} same_catalog_relist_p50/p95={:?}",
            stats(&open), stats(&first), stats(&total), stats(&warm)
        );
    }
    let f = Fixture::new(4097);
    let catalog = NativeCatalog::from_selected_root(&f.0).unwrap();
    let req = ListRequest::new(catalog.root_id().clone(), None, 0, PAGE).unwrap();
    let t = Instant::now();
    assert!(matches!(catalog.list(&req), Err(FileError::Unavailable)));
    let refused_ms = ms(t);
    // A second attempt must not expose a silently partial cached page.
    assert!(matches!(catalog.list(&req), Err(FileError::Unavailable)));
    println!("N=4097 refused Unavailable without partial page; ms={refused_ms}");
}
