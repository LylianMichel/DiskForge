//! Copie native par blocs. Le partiel n'est jamais publié par ce module.
use cap_std::fs::{Dir, File, OpenOptions};
use diskforge_scanner::CancellationToken;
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
        if attributes & (0x4 | 0x400 | 0x1000 | 0x4000 | 0x40000 | 0x400000) != 0 {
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
    cancelled(cancel).map_err(before_write)?;
    // Nom généré, un seul composant. create_new est exclusif, même si un
    // autre processus crée un fichier ou un lien sous le même nom.
    let name = format!(".diskforge-{job_id:016x}.part");
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    let mut partial = destination
        .open_with(&name, &options)
        .map_err(before_write)?;
    let mut copied = 0;
    let result = (|| {
        copy_stream(
            source,
            &mut partial,
            expected_bytes,
            cancel,
            &mut copied,
            &mut progress,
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
fn copy_stream(
    source: &mut impl Read,
    destination: &mut impl Write,
    expected: u64,
    cancel: &CancellationToken,
    copied: &mut u64,
    progress: &mut impl FnMut(CopyProgress),
) -> io::Result<()> {
    let mut buffer = vec![0; BLOCK_BYTES];
    progress(CopyProgress {
        copied_bytes: *copied,
        total_bytes: expected,
    });
    while *copied < expected {
        let length = (expected - *copied).min(BLOCK_BYTES as u64) as usize;
        let count = read_block(source, &mut buffer[..length], cancel)?;
        if count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Source raccourcie",
            ));
        }
        let mut written = 0;
        while written < count {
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
    // Ne jamais écrire au-delà de la taille autorisée si la source grandit.
    if read_block(source, &mut buffer[..1], cancel)? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Source agrandie",
        ));
    }
    destination.flush()
}

#[cfg(test)]
mod tests;
