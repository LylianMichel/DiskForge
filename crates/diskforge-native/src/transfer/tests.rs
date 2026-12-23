use super::*;
use cap_std::ambient_authority;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
const SPACE: u64 = 128 * 1024 * 1024;
struct Fixture {
    root: PathBuf,
    source: File,
    dest: Dir,
}
impl Fixture {
    fn new(data: &[u8]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "diskforge-copy-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("dest")).unwrap();
        fs::write(root.join("source.bin"), data).unwrap();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        let source = dir.open("source.bin").unwrap();
        let dest = dir.open_dir("dest").unwrap();
        Self { root, source, dest }
    }
    fn source_bytes(&self) -> Vec<u8> {
        fs::read(self.root.join("source.bin")).unwrap()
    }
    fn dest_names(&self) -> Vec<String> {
        self.dest
            .entries()
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Never clean up outside our synthetic, exclusively created test directory.
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn copies_multiple_blocks_and_reports_monotone_progress() {
    let data: Vec<u8> = (0..BLOCK_BYTES * 2 + 37).map(|i| (i % 251) as u8).collect();
    let mut f = Fixture::new(&data);
    let mut progress = Vec::new();
    let result = copy_to_partial(
        &mut f.source,
        &f.dest,
        42,
        data.len() as u64,
        SPACE,
        &CancellationToken::default(),
        |p| progress.push(p),
    )
    .unwrap();
    assert_eq!(result.bytes, data.len() as u64);
    assert_eq!(result.name, ".diskforge-000000000000002a.part");
    assert_eq!(f.dest_names(), vec![result.name.clone()]);
    assert_eq!(f.dest.read(&result.name).unwrap(), data);
    assert_eq!(f.source_bytes(), data);
    assert_eq!(progress.first().unwrap().copied_bytes, 0);
    assert_eq!(progress.last().unwrap().copied_bytes, data.len() as u64);
    assert!(progress
        .windows(2)
        .all(|p| p[0].copied_bytes <= p[1].copied_bytes));
    assert!(progress
        .iter()
        .all(|p| p.total_bytes == data.len() as u64 && p.copied_bytes <= p.total_bytes));
}

#[test]
fn exclusive_creation_preserves_existing_partial() {
    let mut f = Fixture::new(b"source");
    let name = ".diskforge-0000000000000001.part";
    f.dest.write(name, b"already here").unwrap();
    let failure = copy_to_partial(
        &mut f.source,
        &f.dest,
        1,
        6,
        SPACE,
        &CancellationToken::default(),
        |_| {},
    )
    .unwrap_err();
    assert_eq!(failure.error.kind(), io::ErrorKind::AlreadyExists);
    assert!(failure.partial_name.is_none());
    assert_eq!(f.dest.read(name).unwrap(), b"already here");
    assert_eq!(f.source_bytes(), b"source");
}

#[test]
fn cancellation_retains_identifiable_partial_and_source() {
    let data = vec![3; BLOCK_BYTES * 3];
    let mut f = Fixture::new(&data);
    let cancel = CancellationToken::default();
    let failure = copy_to_partial(
        &mut f.source,
        &f.dest,
        5,
        data.len() as u64,
        SPACE,
        &cancel,
        |p| {
            if p.copied_bytes >= BLOCK_BYTES as u64 {
                cancel.cancel();
            }
        },
    )
    .unwrap_err();
    assert_eq!(failure.error.kind(), io::ErrorKind::Interrupted);
    assert_eq!(failure.copied_bytes, BLOCK_BYTES as u64);
    let name = failure.partial_name.unwrap();
    assert_eq!(f.dest.read(name).unwrap(), &data[..BLOCK_BYTES]);
    assert_eq!(f.source_bytes(), data);
}

#[test]
fn insufficient_space_incorrect_size_and_precancel_refuse_before_write() {
    let mut f = Fixture::new(b"small");
    let token = CancellationToken::default();
    let a = copy_to_partial(&mut f.source, &f.dest, 2, 5, 4, &token, |_| {}).unwrap_err();
    assert!(a.partial_name.is_none());
    let b = copy_to_partial(&mut f.source, &f.dest, 3, 4, SPACE, &token, |_| {}).unwrap_err();
    assert!(b.partial_name.is_none());
    token.cancel();
    let c = copy_to_partial(&mut f.source, &f.dest, 4, 5, SPACE, &token, |_| {}).unwrap_err();
    assert_eq!(c.error.kind(), io::ErrorKind::Interrupted);
    assert!(c.partial_name.is_none());
    assert!(f.dest_names().is_empty());
    assert_eq!(f.source_bytes(), b"small");
}

#[test]
fn empty_source_creates_empty_partial_and_rewinds() {
    let mut f = Fixture::new(b"");
    f.source.seek(SeekFrom::Start(4)).unwrap();
    let mut r = copy_to_partial(
        &mut f.source,
        &f.dest,
        6,
        0,
        SPACE,
        &CancellationToken::default(),
        |_| {},
    )
    .unwrap();
    let mut data = vec![];
    r.file.read_to_end(&mut data).unwrap();
    assert!(data.is_empty());
    assert_eq!(r.bytes, 0);
}

#[test]
fn injected_quota_failure_reports_only_accepted_bytes() {
    struct LimitedWriter {
        data: Vec<u8>,
        limit: usize,
    }
    impl Write for LimitedWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            let remaining = self.limit - self.data.len();
            if remaining == 0 {
                return Err(io::Error::from(io::ErrorKind::StorageFull));
            }
            let n = remaining.min(data.len()).min(13);
            self.data.extend_from_slice(&data[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let source = vec![8; BLOCK_BYTES + 50];
    let mut reader = &source[..];
    let mut writer = LimitedWriter {
        data: Vec::new(),
        limit: 113,
    };
    let mut copied = 0;
    let mut observed = vec![];
    let err = copy_stream(
        &mut reader,
        &mut writer,
        source.len() as u64,
        &CancellationToken::default(),
        &mut copied,
        &mut |p| observed.push(p.copied_bytes),
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::StorageFull);
    assert_eq!(copied, 113);
    assert_eq!(observed.last(), Some(&113));
    assert_eq!(writer.data, source[..113]);
}

#[test]
fn stream_refuses_short_and_grown_source_without_writing_extra_bytes() {
    let token = CancellationToken::default();
    for (source, expected, error) in [
        (&b"abc"[..], 5, io::ErrorKind::UnexpectedEof),
        (&b"abcde"[..], 3, io::ErrorKind::InvalidData),
    ] {
        let mut reader = source;
        let mut writer = Vec::new();
        let mut copied = 0;
        let failure = copy_stream(
            &mut reader,
            &mut writer,
            expected,
            &token,
            &mut copied,
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(failure.kind(), error);
        assert_eq!(copied, 3);
        assert_eq!(writer, b"abc");
    }
}
