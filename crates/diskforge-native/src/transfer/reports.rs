//! Reports expose a deliberately minimal, path-free view of the local journal.
//! Recovery creates a verified new copy only; it never replaces the original.
use super::{journal::Journal, TransferOrigin, TransferRecord};
use serde::Serialize;
use std::path::Path;

pub const MAX_RESTORE_BYTES: u64 = 1024 * 1024 * 1024;
const INVALID: &str = "Rapport absent, ancien ou invalide.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportStatus {
    Planned,
    Copying,
    Verified,
    Published,
    Interrupted,
    Failed,
    VerifiedUnpublished,
}

impl ReportStatus {
    fn from_record(status: &str) -> Result<Self, String> {
        Ok(match status {
            "planned" => Self::Planned,
            "copying" => Self::Copying,
            "verified" => Self::Verified,
            "published" => Self::Published,
            "interrupted" => Self::Interrupted,
            "failed" => Self::Failed,
            "verified_unpublished" => Self::VerifiedUnpublished,
            _ => return Err(INVALID.into()),
        })
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Copying => "copying",
            Self::Verified => "verified",
            Self::Published => "published",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
            Self::VerifiedUnpublished => "verified_unpublished",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReportRow {
    pub id: u64,
    pub total_bytes: u64,
    pub copied_bytes: u64,
    pub status: ReportStatus,
    pub updated_at: i64,
    /// Historical eligibility only. The backup has not yet been read.
    pub restore_candidate: bool,
}

fn journal_digest(record: &TransferRecord) -> Option<[u8; 32]> {
    let digest = record.sha256.as_ref()?;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&digest[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

impl TryFrom<&TransferRecord> for ReportRow {
    type Error = String;

    fn try_from(record: &TransferRecord) -> Result<Self, Self::Error> {
        if record.id == 0
            || record.id > crate::JS_MAX
            || record.total_bytes > crate::JS_MAX
            || record.copied_bytes > record.total_bytes
            || record.updated_at < 0
            || record.updated_at as u64 > crate::JS_MAX
        {
            return Err(INVALID.into());
        }
        let status = ReportStatus::from_record(&record.status)?;
        let restore_candidate = status == ReportStatus::Published
            && record.copied_bytes == record.total_bytes
            && record.total_bytes <= MAX_RESTORE_BYTES
            && record.partial_name.is_none()
            && record.error.is_none()
            && journal_digest(record).is_some();
        Ok(Self {
            id: record.id,
            total_bytes: record.total_bytes,
            copied_bytes: record.copied_bytes,
            status,
            updated_at: record.updated_at,
            restore_candidate,
        })
    }
}

/// Always reads the fixed app-owned journal selected by native code.
/// Paths, filenames, hashes and raw error strings never reach this report.
pub fn recent_reports(journal_path: &Path) -> Result<Vec<ReportRow>, String> {
    Journal::open(journal_path)?
        .recent()?
        .iter()
        .map(ReportRow::try_from)
        .collect()
}

/// Only explicitly tagged native distinct-copy operations, never inferred
/// from filenames or old records. This is operation evidence, not sync proof.
pub fn recent_sync_reports(journal_path: &Path) -> Result<Vec<ReportRow>, String> {
    Journal::open(journal_path)?
        .recent_sync()?
        .iter()
        .map(|record| {
            if record.origin != TransferOrigin::SyncForgeDistinct {
                return Err(INVALID.into());
            }
            ReportRow::try_from(record)
        })
        .collect()
}

/// Only an actual, recent, explicitly tagged native copy is eligible.
#[cfg(any(windows, test))]
fn sync_restore_record(journal_path: &Path, id: u64) -> Result<TransferRecord, String> {
    let record = Journal::open(journal_path)?
        .recent_sync()?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or(INVALID)?;
    if record.origin != TransferOrigin::SyncForgeDistinct
        || !ReportRow::try_from(&record)?.restore_candidate
    {
        return Err("Copie SyncForge publiée et vérifiée requise.".into());
    }
    Ok(record)
}
#[cfg(windows)]
pub fn validate_sync_restore_id(journal_path: &Path, id: u64) -> Result<(), String> {
    sync_restore_record(journal_path, id).map(|_| ())
}
/// Export up to 100 newest tagged operations; no paths, hashes, raw errors
/// or user strings. Numeric fields and validated status only.
pub fn encode_sync_journal(rows: &[ReportRow], format: ReportFormat) -> Result<Vec<u8>, String> {
    if rows.is_empty() || rows.len() > 100 || rows.windows(2).any(|w| w[0].id <= w[1].id) {
        return Err(INVALID.into());
    }
    let mut output = match format {
        ReportFormat::Json => String::from("{\"schema\":1,\"scope\":\"syncforge_distinct\",\"rows\":["),
        ReportFormat::Csv => String::from("schema,origin,id,total_bytes,copied_bytes,status,updated_at_unix,restore_candidate\r\n"),
    };
    for (i, row) in rows.iter().enumerate() {
        match format {
            ReportFormat::Json => {
                if i > 0 {
                    output.push(',');
                }
                output.push_str(&format!("{{\"id\":{},\"total_bytes\":{},\"copied_bytes\":{},\"status\":\"{}\",\"updated_at_unix\":{},\"restore_candidate\":{}}}",row.id,row.total_bytes,row.copied_bytes,row.status.as_str(),row.updated_at,row.restore_candidate));
            }
            ReportFormat::Csv => output.push_str(&format!(
                "1,syncforge_distinct,{},{},{},{},{},{}\r\n",
                row.id,
                row.total_bytes,
                row.copied_bytes,
                row.status.as_str(),
                row.updated_at,
                row.restore_candidate
            )),
        }
    }
    if format == ReportFormat::Json {
        output.push_str("]}\n");
    }
    Ok(output.into_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Csv,
}
impl TryFrom<&str> for ReportFormat {
    type Error = String;
    fn try_from(format: &str) -> Result<Self, Self::Error> {
        match format {
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            _ => Err("Format de rapport refusé.".into()),
        }
    }
}
#[cfg(windows)]
impl ReportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

/// Fixed schema, numeric fields and a strict enum only. No user-derived string
/// can become a JSON escape or spreadsheet formula. SHA-256 values are not
/// exported: even a digest may disclose the identity of sensitive content.
pub fn encode_report(row: &ReportRow, format: ReportFormat) -> Vec<u8> {
    match format {
        ReportFormat::Json => format!(
            "{{\"schema\":1,\"id\":{},\"operation\":\"copy\",\"total_bytes\":{},\"copied_bytes\":{},\"status\":\"{}\",\"updated_at_unix\":{},\"restore_candidate\":{}}}\n",
            row.id,
            row.total_bytes,
            row.copied_bytes,
            row.status.as_str(),
            row.updated_at,
            row.restore_candidate
        ),
        ReportFormat::Csv => format!(
            "schema,id,operation,total_bytes,copied_bytes,status,updated_at_unix,restore_candidate\r\n1,{},copy,{},{},{},{},{}\r\n",
            row.id,
            row.total_bytes,
            row.copied_bytes,
            row.status.as_str(),
            row.updated_at,
            row.restore_candidate
        ),
    }
    .into_bytes()
}

#[cfg(windows)]
mod native {
    use super::*;
    use crate::transfer::{
        self, journal, windows, CancellationToken, Dir, File, OpenOptions, PartialCopy, Seek,
        SeekFrom, Sha256, Write,
    };
    use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
    use cap_std::fs::OpenOptionsExt;
    use sha2::Digest;
    use std::{io, path::PathBuf};
    use windows_sys::Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE},
        Storage::FileSystem::{DELETE, FILE_SHARE_READ},
    };

    // Only the most recent 100 records are eligible; a stale selection is
    // refused rather than silently exporting a different row.
    fn get_record(journal_path: &Path, id: u64) -> Result<TransferRecord, String> {
        Journal::open(journal_path)?
            .recent()?
            .into_iter()
            .find(|row| row.id == id)
            .ok_or_else(|| INVALID.into())
    }

    pub struct PreparedExport {
        dir: Dir,
        destination: PathBuf,
        filename: String,
        partial: String,
        content: Vec<u8>,
        rows: usize,
    }
    impl PreparedExport {
        pub fn preview(&self) -> String {
            format!(
                "Exporter {} enregistrement(s) sans chemin, nom de fichier, empreinte ou erreur brute :\n{}\n\nAucun fichier existant ne sera remplacé. Après confirmation, pas d’annulation ni délai maximal garanti. Confirmer l’export ?",
                self.rows, self.destination.join(&self.filename).display()
            )
        }

        /// Called only following a native confirmation. Exclusive part +
        /// verified bytes + same-directory rename without replacement.
        pub fn publish(self) -> Result<String, String> {
            journal::require_absent(&self.dir, &self.filename)
                .map_err(|_| "Rapport cible déjà présent ou inaccessible.".to_owned())?;
            let free = windows::available(&self.dir, &self.destination)?;
            if free < self.content.len() as u64 + transfer::SPACE_MARGIN {
                return Err("Espace disponible insuffisant.".into());
            }
            let mut opts = OpenOptions::new();
            opts.read(true)
                .write(true)
                .create_new(true)
                .follow(FollowSymlinks::No)
                .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
                .share_mode(FILE_SHARE_READ);
            let mut file = self.dir.open_with(&self.partial, &opts).map_err(|_| {
                "Partiel de rapport déjà présent ou inaccessible ; aucun remplacement.".to_owned()
            })?;
            let result = (|| -> io::Result<()> {
                file.write_all(&self.content)?;
                file.sync_all()?;
                file.seek(SeekFrom::Start(0))?;
                let expected = Sha256::digest(&self.content);
                let actual = transfer::hash_exact(
                    &mut file,
                    self.content.len() as u64,
                    &CancellationToken::default(),
                )?;
                if expected[..] != actual[..] {
                    return Err(io::Error::other("Intégrité de l’export non confirmée"));
                }
                let mut part = PartialCopy {
                    name: self.partial,
                    bytes: self.content.len() as u64,
                    file,
                };
                publish_export_checked(&mut part, &self.dir, &self.destination, &self.filename)
            })();
            result.map_err(|_| {
                "Export non confirmé. Un partiel peut subsister ; vérifiez manuellement, sans écrasement.".to_owned()
            })?;
            Ok(self.filename)
        }
    }

    fn publish_export_checked(
        part: &mut PartialCopy,
        dir: &Dir,
        chosen: &Path,
        name: &str,
    ) -> io::Result<()> {
        windows::available(dir, chosen).map_err(io::Error::other)?;
        windows::revalidate_partial(dir, part)?;
        windows::publish(part, dir, name)
    }

    fn publish_restore_checked(
        part: &mut PartialCopy,
        dir: &Dir,
        chosen: &Path,
        name: &str,
    ) -> io::Result<()> {
        windows::available(dir, chosen).map_err(io::Error::other)?;
        let mut entries = dir.entries()?;
        let first = entries
            .next()
            .transpose()?
            .ok_or_else(|| io::Error::other("Partiel absent"))?;
        if first.file_name().as_os_str() != std::ffi::OsStr::new(&part.name)
            || entries.next().is_some()
        {
            return Err(io::Error::other("Dossier de restauration modifié"));
        }
        windows::revalidate_partial(dir, part)?;
        // Emptiness is a snapshot, not an atomic exclusion of third parties.
        // The exact handle is published without replacing any existing target.
        windows::publish(part, dir, name)
    }

    pub fn prepare_export(
        journal_path: &Path,
        id: u64,
        format: ReportFormat,
        destination: PathBuf,
    ) -> Result<PreparedExport, String> {
        if !journal::safe_display_path(&destination) {
            return Err(INVALID.into());
        }
        let row = ReportRow::try_from(&get_record(journal_path, id)?)?;
        let dir = windows::open_destination(&destination)?;
        let filename = format!("diskforge-rapport-{}.{}", id, format.extension());
        journal::require_absent(&dir, &filename)
            .map_err(|_| "Rapport cible déjà présent ou inaccessible.".to_owned())?;
        let content = encode_report(&row, format);
        Ok(PreparedExport {
            dir,
            destination,
            filename,
            partial: format!(".diskforge-report-{id:016x}-{}.part", format.extension()),
            content,
            rows: 1,
        })
    }

    pub fn prepare_sync_journal_export(
        journal_path: &Path,
        format: ReportFormat,
        destination: PathBuf,
    ) -> Result<PreparedExport, String> {
        if !journal::safe_display_path(&destination) {
            return Err(INVALID.into());
        }
        let rows = recent_sync_reports(journal_path)?;
        let content = encode_sync_journal(&rows, format)?;
        let id = rows.first().ok_or(INVALID)?.id;
        let dir = windows::open_destination(&destination)?;
        let filename = format!("syncforge-journal-{id}.{}", format.extension());
        journal::require_absent(&dir, &filename)
            .map_err(|_| "Rapport cible déjà présent ou inaccessible.".to_owned())?;
        Ok(PreparedExport {
            dir,
            destination,
            filename,
            partial: format!(
                ".diskforge-sync-journal-{id:016x}-{}.part",
                format.extension()
            ),
            content,
            rows: rows.len(),
        })
    }

    pub struct PreparedRestore {
        source: File,
        backup: PathBuf,
        dir: Dir,
        destination: PathBuf,
        name: String,
        size: u64,
        expected: [u8; 32],
    }

    fn empty_folder(dir: &Dir) -> Result<(), String> {
        if dir.entries().map_err(|_| INVALID)?.next().is_some() {
            return Err("Choisissez un dossier de restauration vide.".into());
        }
        Ok(())
    }

    fn check_backup(source: &mut File, size: u64, expected: &[u8; 32]) -> Result<(), String> {
        if source.metadata().map_err(|_| INVALID)?.len() != size {
            return Err("La taille de la sauvegarde ne correspond pas au rapport.".into());
        }
        source.seek(SeekFrom::Start(0)).map_err(|_| INVALID)?;
        let actual = transfer::hash_exact(source, size, &CancellationToken::default())
            .map_err(|_| "La sauvegarde n’a pas pu être vérifiée.")?;
        if &actual != expected {
            return Err("L’empreinte de la sauvegarde ne correspond pas au rapport.".into());
        }
        source.seek(SeekFrom::Start(0)).map_err(|_| INVALID)?;
        Ok(())
    }

    impl PreparedRestore {
        pub fn preview(&self) -> String {
            format!(
                "Créer une copie de restauration vérifiée :\n{}\n\nVers un dossier vide :\n{}\n\n{} octets. La sauvegarde correspond au SHA-256 du rapport. Aucun écrasement ni suppression ; ACL et flux secondaires non repris. Limite : 1 Gio. Après confirmation, pas d’annulation ni délai maximal garanti. Ne modifiez pas le dossier cible pendant l’opération. Confirmer ?",
                self.backup.display(),
                self.destination.join(&self.name).display(),
                self.size,
            )
        }

        /// The confirmation holds the same read-only backup handle. The
        /// journal and final publisher perform their own checks. No imported
        /// report, renderer-supplied path, or automatic original path restore.
        pub fn publish(mut self, journal_path: &Path) -> Result<ReportRow, String> {
            windows::revalidate_source(&self.source, &self.backup, self.size)?;
            empty_folder(&self.dir)?;
            journal::require_absent(&self.dir, &self.name)
                .map_err(|_| "Le fichier cible existe déjà.".to_owned())?;
            let available = windows::available(&self.dir, &self.destination)?;
            if available < self.size + transfer::SPACE_MARGIN {
                return Err("Espace disponible insuffisant.".into());
            }
            let journal = Journal::open(journal_path)?;
            let target = self.destination.join(&self.name);
            let record = journal.plan(
                self.backup.to_str().ok_or(INVALID)?,
                target.to_str().ok_or(INVALID)?,
                self.size,
            )?;
            let expected = self.expected;
            let size = self.size;
            let destination = &self.destination;
            let cancel = CancellationToken::default();
            let record = journal::execute_with_publisher(
                &journal,
                record,
                &mut self.source,
                &self.dir,
                &self.name,
                available,
                &cancel,
                |_| {},
                |partial, dir, name| {
                    partial.file.seek(SeekFrom::Start(0))?;
                    let actual = transfer::hash_exact(&mut partial.file, size, &cancel)?;
                    if actual != expected {
                        return Err(io::Error::other("Le SHA-256 diffère du rapport historique"));
                    }
                    publish_restore_checked(partial, dir, destination, name)
                },
            )?;
            ReportRow::try_from(&record)
        }
    }

    pub fn prepare_restore(
        journal_path: &Path,
        id: u64,
        backup: PathBuf,
        destination: PathBuf,
    ) -> Result<PreparedRestore, String> {
        let record = get_record(journal_path, id)?;
        prepare_restore_record(record, backup, destination)
    }

    pub fn prepare_sync_restore(
        journal_path: &Path,
        id: u64,
        backup: PathBuf,
        destination: PathBuf,
    ) -> Result<PreparedRestore, String> {
        let record = sync_restore_record(journal_path, id)?;
        prepare_restore_record(record, backup, destination)
    }

    fn prepare_restore_record(
        record: TransferRecord,
        backup: PathBuf,
        destination: PathBuf,
    ) -> Result<PreparedRestore, String> {
        if !journal::safe_display_path(&backup) || !journal::safe_display_path(&destination) {
            return Err(INVALID.into());
        }
        if !ReportRow::try_from(&record)?.restore_candidate {
            return Err("Ce rapport n’autorise pas une restauration vérifiée.".into());
        }
        let expected = journal_digest(&record).ok_or(INVALID)?;
        // The name comes only from the newly selected file. The historical
        // basename is a conservative matching check, never an opened path.
        let name = backup
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(INVALID)?
            .to_owned();
        if !journal::safe_name(&name)
            || Path::new(&record.destination)
                .file_name()
                .and_then(|n| n.to_str())
                != Some(name.as_str())
        {
            return Err("Choisissez le fichier de sauvegarde identifié par ce rapport.".into());
        }
        let mut source = windows::open_source(&backup)?;
        let dir = windows::open_destination(&destination)?;
        empty_folder(&dir)?;
        journal::require_absent(&dir, &name).map_err(|_| "Le fichier cible existe déjà.")?;
        if windows::available(&dir, &destination)? < record.total_bytes + transfer::SPACE_MARGIN {
            return Err("Espace disponible insuffisant.".into());
        }
        check_backup(&mut source, record.total_bytes, &expected)?;
        Ok(PreparedRestore {
            source,
            backup,
            dir,
            destination,
            name,
            size: record.total_bytes,
            expected,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::{
            fs,
            sync::atomic::{AtomicU64, Ordering},
        };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        const DATA: &[u8] = b"fixture rapport uniquement";
        mod history_boundaries;

        #[test]
        fn sync_journal_native_export_is_filtered_and_refuses_collision() {
            let fixture = Fixture::new();
            let path = fixture.0.join("journal.sqlite3");
            let journal = Journal::open(&path).unwrap();
            journal.plan("private regular", "private dest", 4).unwrap();
            let tagged = journal
                .plan_with_origin(
                    "private sync",
                    "private target",
                    8,
                    TransferOrigin::SyncForgeDistinct,
                )
                .unwrap();
            drop(journal);
            let dir = fixture.0.join("export");
            let plan = prepare_sync_journal_export(&path, ReportFormat::Csv, dir.clone()).unwrap();
            let name = plan.publish().unwrap();
            let content = fs::read_to_string(dir.join(&name)).unwrap();
            assert!(content.contains(&format!("1,syncforge_distinct,{},8,0,planned", tagged.id)));
            assert!(!content.contains("private"));
            assert!(prepare_sync_journal_export(&path, ReportFormat::Csv, dir.clone()).is_err());
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), content);
        }

        #[test]
        fn sync_backup_roundtrip_uses_real_native_worker_and_restore_guard() {
            use std::time::{Duration, Instant};
            let f = Fixture::new();
            let journal_path = f.0.join("journal.sqlite3");
            let source = f.0.join("source/demo.txt");
            let folder = f.0.join("backup");
            fs::write(folder.join("demo - copie distincte 001.txt"), b"keep").unwrap();
            let plan =
                super::super::super::prepare_sync_backup(source.clone(), folder.clone()).unwrap();
            assert!(plan.preview().contains("demo - copie distincte 002.txt"));
            let state = super::super::super::NativeTransferState::default();
            let started = state
                .begin_selection()
                .unwrap()
                .start(plan, &journal_path)
                .unwrap();
            let now = Instant::now();
            let published = loop {
                let record = state.snapshot().unwrap().unwrap();
                if record.status != "copying" {
                    break record;
                }
                assert!(now.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(10));
            };
            assert_eq!(published.id, started.id);
            assert_eq!(published.status, "published");
            assert_eq!(published.origin, TransferOrigin::SyncForgeDistinct);
            let name = "demo - copie distincte 002.txt";
            let file = folder.join(name);
            assert_eq!(fs::read(&file).unwrap(), DATA);
            assert_eq!(
                fs::read(folder.join("demo - copie distincte 001.txt")).unwrap(),
                b"keep"
            );
            let bad = f.0.join("wrong").join(name);
            fs::write(&bad, vec![b'x'; DATA.len()]).unwrap();
            assert!(
                prepare_sync_restore(&journal_path, published.id, bad, f.0.join("restore"))
                    .is_err()
            );
            assert!(prepare_sync_restore(
                &journal_path,
                published.id,
                file.clone(),
                f.0.join("nonempty")
            )
            .is_err());
            let late = f.0.join("late");
            fs::create_dir(&late).unwrap();
            let plan =
                prepare_sync_restore(&journal_path, published.id, file.clone(), late.clone())
                    .unwrap();
            fs::write(late.join(name), b"late collision").unwrap();
            assert!(plan.publish(&journal_path).is_err());
            assert_eq!(fs::read(late.join(name)).unwrap(), b"late collision");
            let result = prepare_sync_restore(
                &journal_path,
                published.id,
                file.clone(),
                f.0.join("restore"),
            )
            .unwrap()
            .publish(&journal_path)
            .unwrap();
            assert!(
                result.id > published.id
                    && result.restore_candidate
                    && result.status == ReportStatus::Published
            );
            assert_eq!(fs::read(f.0.join("restore").join(name)).unwrap(), DATA);
            assert_eq!(fs::read(&file).unwrap(), DATA);
            assert_eq!(fs::read(&source).unwrap(), DATA);
            assert!(
                prepare_sync_restore(
                    &journal_path,
                    result.id,
                    f.0.join("restore").join(name),
                    f.0.join("export")
                )
                .is_err(),
                "recovery record is not reclassified as a backup"
            );
        }

        struct Fixture(PathBuf);
        impl Fixture {
            fn new() -> Self {
                let root = std::env::temp_dir().join(format!(
                    "diskforge-report-{}-{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                fs::create_dir(&root).unwrap();
                for name in ["source", "backup", "restore", "export", "wrong", "nonempty"] {
                    fs::create_dir(root.join(name)).unwrap();
                }
                fs::write(root.join("source/demo.txt"), DATA).unwrap();
                fs::write(root.join("wrong/demo.txt"), vec![b'x'; DATA.len()]).unwrap();
                fs::write(root.join("nonempty/keep.txt"), b"keep").unwrap();
                Self(root)
            }

            fn published(&self) -> u64 {
                let source = self.0.join("source/demo.txt");
                let target = self.0.join("backup/demo.txt");
                let mut file = windows::open_source(&source).unwrap();
                let dir = windows::open_destination(&self.0.join("backup")).unwrap();
                let journal = Journal::open(&self.0.join("journal.sqlite3")).unwrap();
                let plan = journal
                    .plan(
                        source.to_str().unwrap(),
                        target.to_str().unwrap(),
                        DATA.len() as u64,
                    )
                    .unwrap();
                let published = journal::execute_with_publisher(
                    &journal,
                    plan,
                    &mut file,
                    &dir,
                    "demo.txt",
                    128 * 1024 * 1024,
                    &CancellationToken::default(),
                    |_| {},
                    windows::publish,
                )
                .unwrap();
                assert_eq!(published.status, "published");
                published.id
            }
        }
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn export_redacted_json_csv_refuses_collision() {
            let f = Fixture::new();
            let id = f.published();
            let journal_path = f.0.join("journal.sqlite3");
            for (format, extension) in [(ReportFormat::Json, "json"), (ReportFormat::Csv, "csv")] {
                let plan = prepare_export(&journal_path, id, format, f.0.join("export")).unwrap();
                let filename = plan.publish().unwrap();
                assert_eq!(filename, format!("diskforge-rapport-{id}.{extension}"));
                let encoded = fs::read_to_string(f.0.join("export").join(filename)).unwrap();
                assert!(encoded.contains("published"));
                assert!(!encoded.contains("demo.txt"));
                assert!(!encoded.contains("diskforge-report-"));
                assert!(prepare_export(&journal_path, id, format, f.0.join("export")).is_err());
            }
            assert_eq!(fs::read(f.0.join("source/demo.txt")).unwrap(), DATA);
        }

        #[test]
        fn late_export_collision_keeps_existing_target() {
            let f = Fixture::new();
            let id = f.published();
            let export = f.0.join("export");
            let plan = prepare_export(
                &f.0.join("journal.sqlite3"),
                id,
                ReportFormat::Json,
                export.clone(),
            )
            .unwrap();
            let target = export.join(&plan.filename);
            fs::write(&target, b"keep").unwrap();
            assert!(plan.publish().is_err());
            assert_eq!(fs::read(target).unwrap(), b"keep");
        }

        #[test]
        fn late_export_collision_after_verified_part_refused() {
            let f = Fixture::new();
            let export = f.0.join("export");
            let dir = windows::open_destination(&export).unwrap();
            let mut source = windows::open_source(&f.0.join("source/demo.txt")).unwrap();
            let mut part = transfer::copy_to_partial(
                &mut source,
                &dir,
                999,
                DATA.len() as u64,
                128 * 1024 * 1024,
                &CancellationToken::default(),
                |_| {},
            )
            .unwrap();
            fs::write(export.join("report.json"), b"keep").unwrap();
            assert!(publish_export_checked(&mut part, &dir, &export, "report.json").is_err());
            assert_eq!(fs::read(export.join("report.json")).unwrap(), b"keep");
        }

        #[test]
        fn windows_partial_and_final_links_refused_if_fixture_supported() {
            let f = Fixture::new();
            let id = f.published();
            let export = f.0.join("export");
            let plan = prepare_export(
                &f.0.join("journal.sqlite3"),
                id,
                ReportFormat::Json,
                export.clone(),
            )
            .unwrap();
            let sentinel = f.0.join("wrong/demo.txt");
            let expected = fs::read(&sentinel).unwrap();
            if let Err(e) =
                std::os::windows::fs::symlink_file(&sentinel, export.join(&plan.partial))
            {
                if e.raw_os_error() == Some(1314) || e.kind() == io::ErrorKind::PermissionDenied {
                    eprintln!("Windows symlink fixture NOT EXECUTED: runner lacks permission");
                    return;
                }
                panic!("unexpected fixture failure: {e}");
            }
            assert!(plan.publish().is_err());
            let plan = prepare_export(
                &f.0.join("journal.sqlite3"),
                id,
                ReportFormat::Csv,
                export.clone(),
            )
            .unwrap();
            std::os::windows::fs::symlink_file(&sentinel, export.join(&plan.filename)).unwrap();
            assert!(plan.publish().is_err());
            assert_eq!(fs::read(&sentinel).unwrap(), expected);
            eprintln!("Windows symlink fixtures executed: part and final refused");
        }

        #[test]
        fn late_restore_entries_and_final_collision_refused() {
            for name in ["keep.txt", "demo.txt"] {
                let f = Fixture::new();
                let id = f.published();
                let restore = f.0.join("restore");
                let mut plan = prepare_restore(
                    &f.0.join("journal.sqlite3"),
                    id,
                    f.0.join("backup/demo.txt"),
                    restore.clone(),
                )
                .unwrap();
                let mut part = transfer::copy_to_partial(
                    &mut plan.source,
                    &plan.dir,
                    999,
                    DATA.len() as u64,
                    128 * 1024 * 1024,
                    &CancellationToken::default(),
                    |_| {},
                )
                .unwrap();
                part.file.seek(SeekFrom::Start(0)).unwrap();
                assert_eq!(
                    transfer::hash_exact(
                        &mut part.file,
                        DATA.len() as u64,
                        &CancellationToken::default()
                    )
                    .unwrap(),
                    plan.expected
                );
                fs::write(restore.join(name), b"keep").unwrap();
                assert!(
                    publish_restore_checked(&mut part, &plan.dir, &restore, "demo.txt").is_err()
                );
                assert_eq!(fs::read(restore.join(name)).unwrap(), b"keep");
                assert_eq!(fs::read(f.0.join("backup/demo.txt")).unwrap(), DATA);
                assert_eq!(fs::read(f.0.join("source/demo.txt")).unwrap(), DATA);
            }
        }

        #[test]
        fn recovery_requires_matching_backup_and_empty_target() {
            let f = Fixture::new();
            let id = f.published();
            let journal_path = f.0.join("journal.sqlite3");
            let backup = f.0.join("backup/demo.txt");
            let restore = f.0.join("restore");
            assert!(prepare_restore(
                &journal_path,
                id,
                f.0.join("wrong/demo.txt"),
                restore.clone()
            )
            .is_err());
            assert!(fs::read_dir(&restore).unwrap().next().is_none());
            assert!(
                prepare_restore(&journal_path, id, backup.clone(), f.0.join("nonempty")).is_err()
            );
            assert_eq!(fs::read(f.0.join("nonempty/keep.txt")).unwrap(), b"keep");
            let plan = prepare_restore(&journal_path, id, backup.clone(), restore.clone()).unwrap();
            let result = plan.publish(&journal_path).unwrap();
            assert_eq!(result.status, ReportStatus::Published);
            assert_ne!(result.id, id);
            assert_eq!(fs::read(&backup).unwrap(), DATA);
            assert_eq!(fs::read(f.0.join("source/demo.txt")).unwrap(), DATA);
            assert_eq!(fs::read(restore.join("demo.txt")).unwrap(), DATA);
            assert!(prepare_restore(&journal_path, id, backup, restore).is_err());
        }
    }
}

#[cfg(windows)]
pub use native::{
    prepare_export, prepare_restore, prepare_sync_journal_export, prepare_sync_restore,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> TransferRecord {
        TransferRecord {
            id: 8,
            source: "C:\\Users\\alice\\private-token.txt".into(),
            destination: "D:\\secret\\private-token.txt".into(),
            total_bytes: 65,
            copied_bytes: 65,
            status: "published".into(),
            partial_name: None,
            sha256: Some("af".repeat(32)),
            error: None,
            updated_at: 1700000000,
            origin: TransferOrigin::Unknown,
            phase: None,
        }
    }

    #[test]
    fn sync_restore_gate_requires_actual_tagged_published_proof_and_recent_id() {
        use crate::transfer::{journal, CancellationToken, Dir, OpenOptions};
        use cap_std::ambient_authority;
        let root = std::env::temp_dir().join(format!(
            "df-sync-restore-gate-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(root.join("dest")).unwrap();
        std::fs::write(root.join("source.bin"), b"abc").unwrap();
        let base = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        let mut source = base.open("source.bin").unwrap();
        let destination = base.open_dir("dest").unwrap();
        let path = root.join("journal.sqlite3");
        let journal = Journal::open(&path).unwrap();
        let planned = journal
            .plan_with_origin(
                "source.bin",
                "dest/backup.bin",
                3,
                TransferOrigin::SyncForgeDistinct,
            )
            .unwrap();
        assert!(sync_restore_record(&path, planned.id).is_err());
        let published = journal::execute_with_publisher(
            &journal,
            planned,
            &mut source,
            &destination,
            "backup.bin",
            128 * 1024 * 1024,
            &CancellationToken::default(),
            |_| {},
            |part, dir, name| {
                // Linux fixture publisher only; the true handle publisher is tested on Windows.
                use std::io::Write;
                let mut out =
                    dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
                out.write_all(&dir.read(&part.name)?)
            },
        )
        .unwrap();
        let trusted = sync_restore_record(&path, published.id).unwrap();
        assert_eq!(
            serde_json::to_value(&trusted).unwrap()["origin"],
            "sync_forge_distinct",
            "keep existing IPC enum serialization; SQLite origin spelling is independent"
        );
        assert_eq!(
            trusted.sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(destination.read("backup.bin").unwrap(), b"abc");
        let generic = journal.plan("source.bin", "dest/other.bin", 3).unwrap();
        source = base.open("source.bin").unwrap();
        let generic = journal::execute_with_publisher(
            &journal,
            generic,
            &mut source,
            &destination,
            "other.bin",
            128 * 1024 * 1024,
            &CancellationToken::default(),
            |_| {},
            |part, dir, name| {
                use std::io::Write;
                let mut out =
                    dir.open_with(name, OpenOptions::new().write(true).create_new(true))?;
                out.write_all(&dir.read(&part.name)?)
            },
        )
        .unwrap();
        assert_eq!(generic.status, "published");
        assert!(sync_restore_record(&path, generic.id).is_err());
        assert!(sync_restore_record(&path, 999).is_err());
        for _ in 0..100 {
            journal
                .plan_with_origin("s", "d", 0, TransferOrigin::SyncForgeDistinct)
                .unwrap();
        }
        assert!(
            sync_restore_record(&path, published.id).is_err(),
            "stale filtered record refused"
        );
        assert_eq!(std::fs::read(root.join("source.bin")).unwrap(), b"abc");
        drop(journal);
        drop(destination);
        drop(base);
        drop(source);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn report_payloads_allowlist_no_paths_hashes_or_injection() {
        let original = record();
        let row = ReportRow::try_from(&original).unwrap();
        assert!(row.restore_candidate);
        for format in [ReportFormat::Json, ReportFormat::Csv] {
            let encoded = String::from_utf8(encode_report(&row, format)).unwrap();
            assert!(encoded.contains("65"));
            assert!(encoded.contains("published"));
            assert!(!encoded.contains("alice"));
            assert!(!encoded.contains("private-token"));
            assert!(!encoded.contains("secret"));
            assert!(!encoded.contains(&"af".repeat(32)));
        }
        assert!(ReportFormat::try_from("../../x").is_err());
        let mut invalid = record();
        invalid.status = "=HYPERLINK(\"file://secret\")".into();
        assert!(ReportRow::try_from(&invalid).is_err());
    }

    #[test]
    fn read_actual_journal_returns_minimal_rows() {
        let root = std::env::temp_dir().join(format!(
            "diskforge-report-read-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("journal.sqlite3");
        let journal = Journal::open(&path).unwrap();
        let plan = journal
            .plan("synthetic-private-src.txt", "synthetic-private-dst.txt", 42)
            .unwrap();
        drop(journal);
        let rows = recent_reports(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, plan.id);
        assert_eq!(rows[0].status, ReportStatus::Planned);
        assert!(!rows[0].restore_candidate);
        let json = String::from_utf8(encode_report(&rows[0], ReportFormat::Json)).unwrap();
        assert!(!json.contains("synthetic-private"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn migrates_v1_without_relabeling_and_exports_only_tagged_rows() {
        let root = std::env::temp_dir().join(format!(
            "diskforge-sync-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("journal.sqlite3");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch("CREATE TABLE transfers (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, destination TEXT NOT NULL,
            total_bytes INTEGER NOT NULL CHECK(total_bytes>=0), copied_bytes INTEGER NOT NULL CHECK(copied_bytes>=0 AND copied_bytes<=total_bytes),
            status TEXT NOT NULL CHECK(status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
            partial_name TEXT, sha256 TEXT, error TEXT, updated_at INTEGER NOT NULL);
            PRAGMA user_version=1;
            INSERT INTO transfers(id,source,destination,total_bytes,copied_bytes,status,updated_at) VALUES(7,'legacy secret','copie distincte 001.txt',42,12,'interrupted',100);
            UPDATE sqlite_sequence SET seq=40 WHERE name='transfers';").unwrap();
        drop(old);
        let journal = Journal::open(&path).unwrap();
        let prev = journal.get(7).unwrap();
        assert_eq!(prev.origin, TransferOrigin::Unknown);
        assert_eq!(
            (prev.copied_bytes, prev.updated_at, prev.status.as_str()),
            (12, 100, "interrupted")
        );
        assert!(journal.recent_sync().unwrap().is_empty());
        let ordinary = journal.plan("ordinary secret", "普通.txt", 9).unwrap();
        let tagged = journal
            .plan_with_origin(
                "private secret",
                "=FORMULA()",
                8,
                TransferOrigin::SyncForgeDistinct,
            )
            .unwrap();
        assert_eq!(ordinary.id, 41);
        assert_eq!(tagged.id, 42);
        drop(journal);
        let rows = recent_sync_reports(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, 42);
        for format in [ReportFormat::Json, ReportFormat::Csv] {
            let output = String::from_utf8(encode_sync_journal(&rows, format).unwrap()).unwrap();
            assert!(output.contains("syncforge_distinct"));
            assert!(output.contains("42"));
            for forbidden in ["secret", "FORMULA", "普通", "copie distincte"] {
                assert!(!output.contains(forbidden));
            }
        }
        assert!(encode_sync_journal(&[], ReportFormat::Json).is_err());
        assert!(
            encode_sync_journal(&[rows[0].clone(), rows[0].clone()], ReportFormat::Csv).is_err()
        );
        assert_eq!(
            Journal::open(&path).unwrap().get(7).unwrap().source,
            "legacy secret"
        );
        let conn = rusqlite::Connection::open(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 2);
        assert!(conn
            .execute("UPDATE transfers SET origin='bogus'", [])
            .is_err());
        drop(conn);
        let invalid = root.join("invalid.sqlite3");
        let bad = rusqlite::Connection::open(&invalid).unwrap();
        bad.execute_batch("CREATE TABLE transfers(id INTEGER PRIMARY KEY); PRAGMA user_version=1; INSERT INTO transfers VALUES(99);").unwrap();
        drop(bad);
        assert!(Journal::open(&invalid).is_err());
        let bad = rusqlite::Connection::open(&invalid).unwrap();
        assert_eq!(
            bad.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            bad.query_row("SELECT id FROM transfers", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            99
        );
        drop(bad);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn restoration_is_only_historical_candidate_for_published_integral_rows() {
        for status in [
            "planned",
            "copying",
            "verified",
            "interrupted",
            "failed",
            "verified_unpublished",
        ] {
            let mut source = record();
            source.status = status.into();
            assert!(!ReportRow::try_from(&source).unwrap().restore_candidate);
        }
        let mut source = record();
        source.sha256 = Some("not a hash".into());
        assert!(!ReportRow::try_from(&source).unwrap().restore_candidate);
        source.sha256 = Some("af".repeat(32));
        source.total_bytes = MAX_RESTORE_BYTES + 1;
        source.copied_bytes = source.total_bytes;
        assert!(!ReportRow::try_from(&source).unwrap().restore_candidate);
        source.copied_bytes += 1;
        assert!(ReportRow::try_from(&source).is_err());
        let mut source = record();
        source.error = Some("=secret".into());
        assert!(!ReportRow::try_from(&source).unwrap().restore_candidate);
    }
}
