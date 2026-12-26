//! Copie native par blocs. Le partiel n'est jamais publié par ce module.
pub mod directory_compare;
pub mod directory_verify;
pub mod fileforge_job_view;
mod journal;
mod pause;
pub use pause::TransferPhase;
pub mod operations;
pub mod queue;
#[cfg(any(windows, test))]
pub mod remote_restore;
pub mod reports;
pub mod scheduled_backup;
mod session;
// Dormant historical checkpoint evidence; no transfer/runtime caller.
#[allow(dead_code)]
mod sync_checkpoint;
pub mod sync_conflicts;
pub mod sync_preview;
pub mod sync_schedule;
pub mod sync_versions;
pub mod sync_watch;
pub use journal::{TransferOrigin, TransferRecord};
pub use session::{
    prepare_distinct_transfer, prepare_sync_backup, prepare_sync_backup_with_quota,
    prepare_transfer, recent_transfers, BackupQuota, NativeTransferState, PreparedTransfer,
    TransferSnapshot,
};
#[cfg(windows)]
pub(crate) mod windows;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, OpenOptions};
use diskforge_scanner::CancellationToken;
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom, Write};

pub const BLOCK_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyProgress {
    pub copied_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug)]
pub struct PartialCopy {
    pub name: String,
    pub bytes: u64,
    pub file: File,
}

#[derive(Debug)]
pub struct CopyFailure {
    pub copied_bytes: u64,
    pub partial_name: Option<String>,
    pub error: io::Error,
}

/// V0.4: marge conservatrice, non une réservation du système de fichiers.
const SPACE_MARGIN: u64 = 64 * 1024;

fn cancelled(cancel: &CancellationToken) -> io::Result<()> {
    if cancel.is_cancelled() {
        Err(io::Error::new(io::ErrorKind::Interrupted, "Copie annulée"))
    } else {
        Ok(())
    }
}

/// Seuls des handles natifs déjà autorisés (source ouverte en lecture seule,
/// dossier destination ouvert sans suivre les liens) doivent arriver ici.
/// L'appelant doit revalider espace disponible pour l'utilisateur, identité,
/// droits, limites du volume et limitations de métadonnées avant son appel.
/// Aucun chemin du renderer, aucune publication, suppression ou reprise.
/// Le fichier partiel est créé exclusivement et laissé identifiable en cas
/// d'échec. `PartialCopy` signifie « copié », PAS « vérifié » ni « transféré ».
pub fn copy_to_partial(
    source: &mut File,
    destination: &Dir,
    job_id: u64,
    expected_bytes: u64,
    available_bytes: u64,
    cancel: &CancellationToken,
    progress: impl FnMut(CopyProgress),
) -> Result<PartialCopy, CopyFailure> {
    copy_to_partial_controlled(
        source,
        destination,
        job_id,
        expected_bytes,
        available_bytes,
        cancel,
        None,
        |_, _, _| Ok(()),
        progress,
    )
}
fn copy_to_partial_controlled(
    source: &mut File,
    destination: &Dir,
    job_id: u64,
    expected_bytes: u64,
    available_bytes: u64,
    cancel: &CancellationToken,
    pause: Option<&pause::PauseControl>,
    mut revalidate: impl FnMut(&File, &Dir, Option<(&File, &str, u64)>) -> io::Result<()>,
    mut progress: impl FnMut(CopyProgress),
) -> Result<PartialCopy, CopyFailure> {
    let before_write = |error| CopyFailure {
        copied_bytes: 0,
        partial_name: None,
        error,
    };
    cancelled(cancel).map_err(before_write)?;
    let metadata = source.metadata().map_err(before_write)?;
    if !metadata.is_file() || metadata.len() != expected_bytes {
        return Err(before_write(io::Error::new(
            io::ErrorKind::InvalidData,
            "Source non ordinaire ou taille modifiée depuis le plan",
        )));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let attributes = source
            .try_clone()
            .and_then(|f| f.into_std().metadata())
            .map_err(before_write)?
            .file_attributes();
        // Système, reparse point, offline, chiffré, rappel cloud.
        if crate::path_policy::forbidden_content_attributes(attributes) {
            return Err(before_write(io::Error::new(
                io::ErrorKind::InvalidData,
                "Attribut source non pris en charge",
            )));
        }
    }
    let required = expected_bytes.checked_add(SPACE_MARGIN).ok_or_else(|| {
        before_write(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Taille hors limite",
        ))
    })?;
    if available_bytes < required {
        return Err(before_write(io::Error::new(
            io::ErrorKind::StorageFull,
            "Espace disponible insuffisant",
        )));
    }
    source.seek(SeekFrom::Start(0)).map_err(before_write)?;
    if let Some(pause) = pause {
        pause
            .checkpoint(cancel, false, || revalidate(source, destination, None))
            .map_err(before_write)?;
    }
    cancelled(cancel).map_err(before_write)?;
    // Nom généré, un seul composant. create_new est exclusif, même si un
    // autre processus crée un fichier ou un lien sous le même nom.
    let name = format!(".diskforge-{job_id:016x}.part");
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Storage::FileSystem::{DELETE, FILE_SHARE_READ},
        };
        // DELETE is requested ONLY on the exclusively created part, to rename
        // that very handle later; no DELETE access to the original source.
        options
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_READ);
    }
    let mut partial = destination
        .open_with(&name, &options)
        .map_err(before_write)?;
    let mut copied = 0;
    let result = (|| {
        copy_stream_controlled(
            source,
            &mut partial,
            expected_bytes,
            cancel,
            &mut copied,
            &mut progress,
            pause.and_then(|gate| gate.copy_rate()),
            |source, part, count, finishing| {
                if let Some(pause) = pause {
                    pause.checkpoint(cancel, finishing, || {
                        revalidate(source, destination, Some((part, &name, count)))
                    })?;
                }
                Ok(())
            },
        )?;
        // La copie ne prétend pas vérifier le contenu : P07-027 relira les
        // deux handles et comparera le hash. Une source modifiée est refusée.
        let current = source.metadata()?;
        if current.len() != expected_bytes || current.modified()? != metadata.modified()? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Source modifiée pendant la copie",
            ));
        }
        cancelled(cancel)?;
        partial.sync_all()?;
        cancelled(cancel)?;
        partial.seek(SeekFrom::Start(0))?;
        Ok::<(), io::Error>(())
    })();
    match result {
        Ok(()) => Ok(PartialCopy {
            name,
            bytes: copied,
            file: partial,
        }),
        Err(error) => Err(CopyFailure {
            copied_bytes: copied,
            partial_name: Some(name),
            error,
        }),
    }
}

fn read_block(
    source: &mut impl Read,
    buffer: &mut [u8],
    cancel: &CancellationToken,
) -> io::Result<usize> {
    loop {
        cancelled(cancel)?;
        match source.read(buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
}

/// Compte uniquement les octets effectivement acceptés par Write. Les lectures
/// et écritures partielles, interruptions et erreurs de quota restent explicites.
#[cfg(test)]
fn copy_stream(
    source: &mut impl Read,
    destination: &mut impl Write,
    expected: u64,
    cancel: &CancellationToken,
    copied: &mut u64,
    progress: &mut impl FnMut(CopyProgress),
) -> io::Result<()> {
    copy_stream_controlled(
        source,
        destination,
        expected,
        cancel,
        copied,
        progress,
        None,
        |_, _, _, _| Ok(()),
    )
}
fn copy_stream_controlled<R: Read, W: Write>(
    source: &mut R,
    destination: &mut W,
    expected: u64,
    cancel: &CancellationToken,
    copied: &mut u64,
    progress: &mut impl FnMut(CopyProgress),
    rate: Option<u64>,
    mut checkpoint: impl FnMut(&R, &W, u64, bool) -> io::Result<()>,
) -> io::Result<()> {
    let mut buffer = vec![0; BLOCK_BYTES];
    progress(CopyProgress {
        copied_bytes: *copied,
        total_bytes: expected,
    });
    while *copied < expected {
        checkpoint(source, destination, *copied, false)?;
        let length = (expected - *copied).min(BLOCK_BYTES as u64) as usize;
        if let Some(rate) = rate {
            // Reserve the next block before reading/writing; never accumulate
            // transferable credit while idle or paused. The checkpoint remains
            // responsive to cancel and revalidates the held handles on resume.
            let delay = scheduled_backup::block_delay(length, rate)?;
            let until = std::time::Instant::now() + delay;
            loop {
                checkpoint(source, destination, *copied, false)?;
                cancelled(cancel)?;
                let remaining = until.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    break;
                }
                std::thread::sleep(remaining.min(std::time::Duration::from_millis(25)));
            }
        }
        let count = read_block(source, &mut buffer[..length], cancel)?;
        if count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Source raccourcie",
            ));
        }
        let mut written = 0;
        while written < count {
            checkpoint(source, destination, *copied, false)?;
            cancelled(cancel)?;
            match destination.write(&buffer[written..count]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "Écriture incomplète",
                    ))
                }
                Ok(n) => {
                    written += n;
                    *copied += n as u64;
                    progress(CopyProgress {
                        copied_bytes: *copied,
                        total_bytes: expected,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }
    checkpoint(source, destination, *copied, true)?;
    // Ne jamais écrire au-delà de la taille autorisée si la source grandit.
    if read_block(source, &mut buffer[..1], cancel)? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Source agrandie",
        ));
    }
    destination.flush()
}

/// Résultat de vérification du contenu sur les deux handles ouverts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

/// Le fichier partiel est conservé en cas de refus. Aucun changement de nom.
/// La preuve ne vaut que pour les handles ouverts et l'instant de la relecture.
/// Elle ne donne pas le droit de publier, supprimer ou écraser un fichier.
pub fn verify_partial(
    source: &mut File,
    partial: &mut PartialCopy,
    cancel: &CancellationToken,
) -> io::Result<VerificationReport> {
    cancelled(cancel)?;
    let expected = partial.bytes;
    let source_before = source.metadata()?;
    let partial_before = partial.file.metadata()?;
    if !source_before.is_file()
        || !partial_before.is_file()
        || source_before.len() != expected
        || partial_before.len() != expected
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Taille ou type de fichier incohérent",
        ));
    }
    let source_modified = source_before.modified()?;
    let partial_modified = partial_before.modified()?;
    source.seek(SeekFrom::Start(0))?;
    partial.file.seek(SeekFrom::Start(0))?;
    let source_hash = hash_exact(source, expected, cancel)?;
    let partial_hash = hash_exact(&mut partial.file, expected, cancel)?;
    cancelled(cancel)?;
    let source_after = source.metadata()?;
    let partial_after = partial.file.metadata()?;
    if !source_after.is_file()
        || !partial_after.is_file()
        || source_after.len() != expected
        || partial_after.len() != expected
        || source_after.modified()? != source_modified
        || partial_after.modified()? != partial_modified
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Fichier modifié pendant la vérification",
        ));
    }
    if source_hash != partial_hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Empreintes SHA-256 différentes",
        ));
    }
    source.seek(SeekFrom::Start(0))?;
    partial.file.seek(SeekFrom::Start(0))?;
    cancelled(cancel)?;
    Ok(VerificationReport {
        bytes: expected,
        sha256: source_hash,
    })
}

/// Ne lit jamais plus que la taille attendue et un octet de contrôle.
/// Réutilise les frontières d'annulation et le traitement des interruptions.
fn hash_exact(
    source: &mut impl Read,
    expected: u64,
    cancel: &CancellationToken,
) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0; BLOCK_BYTES];
    let mut remaining = expected;
    while remaining > 0 {
        let count = remaining.min(BLOCK_BYTES as u64) as usize;
        let read = read_block(source, &mut buffer[..count], cancel)?;
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Fichier raccourci pendant la vérification",
            ));
        }
        digest.update(&buffer[..read]);
        remaining -= read as u64;
    }
    if read_block(source, &mut buffer[..1], cancel)? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Fichier agrandi pendant la vérification",
        ));
    }
    cancelled(cancel)?;
    let mut result = [0; 32];
    result.copy_from_slice(&digest.finalize());
    Ok(result)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod sync_fixture_scan;
