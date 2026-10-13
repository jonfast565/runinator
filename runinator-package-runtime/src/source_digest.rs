use runinator_hash::Sha256Hasher;
use std::{fs, io, path::Path};

/// Fingerprint source bytes and paths using bounded streaming reads.
pub fn source_digest(directory: &Path) -> io::Result<String> {
    let mut hasher = Sha256Hasher::new();
    let mut budget = (10_000usize, 512 * 1024 * 1024u64);
    visit(directory, directory, &mut hasher, &mut budget)?;
    Ok(hasher.finalize_hex())
}

fn visit(
    root: &Path,
    directory: &Path,
    hasher: &mut Sha256Hasher,
    budget: &mut (usize, u64),
) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(directory)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if directory == root && entry.file_name() == ".runinator-staged" {
            continue;
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(io::Error::other("package source must not contain symlinks"));
        }
        if metadata.is_dir() {
            visit(root, &path, hasher, budget)?;
            continue;
        }
        if !metadata.is_file() {
            return Err(io::Error::other(
                "package source must contain ordinary files",
            ));
        }
        budget.0 = budget
            .0
            .checked_sub(1)
            .ok_or_else(|| io::Error::other("package has too many source files"))?;
        budget.1 = budget
            .1
            .checked_sub(metadata.len())
            .ok_or_else(|| io::Error::other("package source exceeded 512 MiB"))?;
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .ok_or_else(|| io::Error::other("package path is not UTF-8"))?
            .replace('\\', "/");
        hasher.update((relative.len() as u64).to_be_bytes());
        hasher.update(relative.as_bytes());
        hasher.update(metadata.len().to_be_bytes());
        let file_hash =
            runinator_hash::sha256_reader_bounded(&mut fs::File::open(&path)?, metadata.len())?
                .ok_or_else(|| io::Error::other("package source changed while being read"))?;
        hasher.update(file_hash);
    }
    Ok(())
}
