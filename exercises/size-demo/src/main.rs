use std::{fs, io, path::Path};

fn total_size(paths: &[&Path]) -> io::Result<u64> {
    let mut total = 0u64;
    for path in paths {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Fichier ordinaire requis",
            ));
        }
        total = total.checked_add(metadata.len()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Taille cumulée trop grande")
        })?;
    }
    Ok(total)
}

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let paths = [root.join("a.txt"), root.join("b.txt"), root.join("c.txt")];
    let refs: Vec<_> = paths.iter().map(|path| path.as_path()).collect();
    println!("Taille cumulée : {} octets", total_size(&refs)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        assert_eq!(
            total_size(&[
                &root.join("a.txt"),
                &root.join("b.txt"),
                &root.join("c.txt")
            ])
            .unwrap(),
            15
        );
    }
    #[test]
    fn missing_file() {
        let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/absent.txt");
        assert_eq!(
            total_size(&[&missing]).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }
}
