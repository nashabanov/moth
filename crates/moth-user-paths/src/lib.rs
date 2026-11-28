use std::{fs, os::unix::fs::MetadataExt, path::PathBuf};

#[derive(Debug)]
pub struct UnsafePath;
pub fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments and only reads the process credential.
    unsafe { libc::geteuid() }
}
/// Validate the existing ancestors. The caller verifies the final entry for its use.
pub fn private_path(directory: PathBuf) -> Result<PathBuf, UnsafePath> {
    if !directory.is_absolute() {
        return Err(UnsafePath);
    }
    let parent = directory
        .parent()
        .ok_or(UnsafePath)?
        .canonicalize()
        .map_err(|_| UnsafePath)?;
    for ancestor in parent.ancestors() {
        let meta = fs::metadata(ancestor).map_err(|_| UnsafePath)?;
        let trusted_owner = meta.uid() == uid() || meta.uid() == 0;
        let protected = meta.mode() & 0o022 == 0 || (meta.uid() == 0 && meta.mode() & 0o1000 != 0);
        if !trusted_owner || !protected {
            return Err(UnsafePath);
        }
    }
    let directory = parent.join(directory.file_name().ok_or(UnsafePath)?);
    Ok(directory)
}
