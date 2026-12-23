//! P07-036: separate preparation and measurement processes; synthetic fixture only.
//! Run with --release. No personal data, privilege elevation or cache flushing.
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::OpenOptions as CapOpenOptions;
use diskforge_domain::{EntryKind, ScanStatus};
use diskforge_scanner::{
    open_selected_root, scan_selected_directory, CancellationToken, ScanIssueKind, ScanLimits,
};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const FILE_BYTES: usize = 256;
const FILES_PER_DIR: usize = 100;
const MAX_FILES: usize = 90_000;
const PREFIX: &str = "diskforge-bench-v1-";
const MARKER: &str = "fixture-v1.marker";

fn valid_count(value: &str) -> Result<usize, String> {
    let count: usize = value.parse().map_err(|_| "invalid file count")?;
    if !(1..=MAX_FILES).contains(&count) {
        return Err("file count must be between 1 and 90000".into());
    }
    Ok(count)
}

fn prepare(count: usize) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = env::temp_dir().join(format!("{PREFIX}{stamp}-{}", std::process::id()));
    fs::create_dir(&root)?;
    let tree = root.join("tree");
    fs::create_dir(&tree)?;
    let payload = [0x42u8; FILE_BYTES];
    for index in 0..count {
        let directory = tree.join(format!("dir-{:05}", index / FILES_PER_DIR));
        if index % FILES_PER_DIR == 0 {
            fs::create_dir(&directory)?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join(format!("file-{index:06}.bin")))?;
        file.write_all(&payload)?;
    }
    // Marker is outside the actual scan tree and is only written after all
    // fixture contents have been produced. No cleanup of other paths.
    let mut marker = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(MARKER))?;
    writeln!(marker, "diskforge-bench-v1 {count}")?;
    Ok(root.canonicalize()?)
}

fn fixture_count(root: &Path) -> Result<usize, Box<dyn std::error::Error>> {
    if !root.is_absolute()
        || !root
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(PREFIX))
    {
        return Err("only a prepared synthetic fixture is accepted".into());
    }
    // Confinement and no-follow marker access use the same capability mechanism
    // as the real scanner. Marker reads are limited, not a read of arbitrary data.
    let dir = open_selected_root(root).map_err(|kind| format!("fixture refused: {kind:?}"))?;
    let mut options = CapOpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let meta = dir.symlink_metadata(MARKER)?;
    if !meta.is_file() || meta.len() > 64 {
        return Err("invalid synthetic fixture marker".into());
    }
    let marker = dir.open_with(MARKER, &options)?;
    let mut content = String::new();
    marker.take(65).read_to_string(&mut content)?;
    let count = content
        .strip_prefix("diskforge-bench-v1 ")
        .and_then(|value| value.strip_suffix('\n'))
        .ok_or("invalid synthetic fixture marker")?;
    Ok(valid_count(count)?)
}

fn measure(root: &Path, limit: Option<usize>) -> Result<(), Box<dyn std::error::Error>> {
    let count = fixture_count(root)?;
    let directory_count = count.div_ceil(FILES_PER_DIR);
    let expected_entries = count + directory_count;
    let limits = ScanLimits {
        max_entries: match limit {
            Some(limit) if (1..expected_entries).contains(&limit) => limit,
            Some(_) => return Err("partial case must limit entries below fixture count".into()),
            None => ScanLimits::default().max_entries,
        },
        ..ScanLimits::default()
    };
    let tree = root.join("tree");
    let start = Instant::now();
    let report = scan_selected_directory(&tree, limits, &CancellationToken::default());
    let scan_ms = start.elapsed().as_secs_f64() * 1000.0;

    let aggregate_start = Instant::now();
    let aggregates = report.aggregates().map_err(|error| format!("{error:?}"))?;
    let aggregate_ms = aggregate_start.elapsed().as_secs_f64() * 1000.0;
    let files = report
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::File)
        .count();
    let directories = report.entries.len() - files;
    let total = report.sizes().total_logical_bytes;
    match limit {
        None => {
            let expected_bytes = (count * FILE_BYTES) as u64;
            let root_totals = aggregates
                .folders
                .iter()
                .find(|folder| folder.path == tree)
                .ok_or("root aggregate missing")?;
            if !report.complete
                || report.status != ScanStatus::Completed
                || !report.issues.is_empty()
                || files != count
                || directories != directory_count
                || total != Some(expected_bytes)
                || root_totals.totals.logical_bytes() != Some(expected_bytes)
            {
                return Err("complete inventory or aggregate differs from fixture".into());
            }
        }
        Some(limit) => {
            if report.complete
                || report.entries.len() > limit
                || total.is_some()
                || !report
                    .issues
                    .iter()
                    .any(|issue| issue.kind == ScanIssueKind::EntryLimit)
            {
                return Err("partial inventory must not claim a complete total".into());
            }
        }
    }

    let memory = peak_resident_bytes();
    println!(
        "{{\"platform\":\"{}\",\"arch\":\"{}\",\"fixture_files\":{},\"files\":{},\"directories\":{},\"entries\":{},\"complete\":{},\"issues\":{},\"observed_logical_bytes\":{},\"total_logical_bytes\":{},\"scan_ms\":{:.3},\"aggregate_ms\":{:.3},\"peak_resident_bytes\":{}}}",
        env::consts::OS,
        env::consts::ARCH,
        count,
        files,
        directories,
        report.entries.len(),
        report.complete,
        report.issues.len(),
        number(report.sizes().observed_logical_bytes),
        number(total),
        scan_ms,
        aggregate_ms,
        number(memory),
    );
    Ok(())
}

fn number(value: Option<u64>) -> String {
    value.map_or_else(|| "null".into(), |value| value.to_string())
}

#[cfg(target_os = "linux")]
fn peak_resident_bytes() -> Option<u64> {
    // VmHWM is the high-water mark of this process's resident set in KiB.
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    let mut fields = line.split_whitespace();
    fields.next()?;
    let kib = fields.next()?.parse::<u64>().ok()?;
    if fields.next()? != "kB" {
        return None;
    }
    kib.checked_mul(1024)
}

#[cfg(windows)]
fn peak_resident_bytes() -> Option<u64> {
    use std::{ffi::c_void, mem::size_of};
    // Layout of PROCESS_MEMORY_COUNTERS (Windows SDK psapi.h).
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut Counters, cb: u32) -> i32;
    }
    let cb = u32::try_from(size_of::<Counters>()).ok()?;
    let mut counters = Counters {
        cb,
        ..Counters::default()
    };
    // SAFETY: pseudo-handle for our own process; pointer points to the exact
    // writable C layout for cb bytes, lives for the full synchronous call.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, cb) };
    (ok != 0)
        .then(|| u64::try_from(counters.peak_working_set_size).ok())
        .flatten()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn peak_resident_bytes() -> Option<u64> {
    None // Never invent a RAM value on an unsupported platform.
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [mode, count] if mode == "prepare" => {
            let count = valid_count(count.to_str().ok_or("invalid count")?)?;
            println!("{}", prepare(count)?.display());
            Ok(())
        }
        [mode, root] if mode == "scan" => measure(Path::new(root), None),
        [mode, root, option, limit] if mode == "scan" && option == "--limit" => {
            let limit = limit.to_str().ok_or("invalid limit")?.parse::<usize>()?;
            measure(Path::new(root), Some(limit))
        }
        _ => Err("usage: s6_scan_benchmark prepare COUNT | scan FIXTURE [--limit N]".into()),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("benchmark failed: {error}");
        std::process::exit(1);
    }
}
