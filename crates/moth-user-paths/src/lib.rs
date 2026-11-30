use std::{fs, os::unix::fs::MetadataExt, path::PathBuf};

#[derive(Debug)]
pub enum UnsafePath {
    Missing,
    Unverified,
}

impl From<std::io::Error> for UnsafePath {
    fn from(error: std::io::Error) -> Self {
        if error.kind() == std::io::ErrorKind::NotFound {
            Self::Missing
        } else {
            Self::Unverified
        }
    }
}
pub fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments and only reads the process credential.
    unsafe { libc::geteuid() }
}
/// Validate the existing ancestors. The caller verifies the final entry for its use.
pub fn private_path(directory: PathBuf) -> Result<PathBuf, UnsafePath> {
    if !directory.is_absolute() {
        return Err(UnsafePath::Unverified);
    }
    let parent = directory
        .parent()
        .ok_or(UnsafePath::Unverified)?
        .canonicalize()?;
    for ancestor in parent.ancestors() {
        let meta = fs::metadata(ancestor)?;
        let trusted_owner = meta.uid() == uid() || meta.uid() == 0;
        let protected = meta.mode() & 0o022 == 0 || (meta.uid() == 0 && meta.mode() & 0o1000 != 0);
        if !trusted_owner || !protected {
            return Err(UnsafePath::Unverified);
        }
    }
    let directory = parent.join(directory.file_name().ok_or(UnsafePath::Unverified)?);
    Ok(directory)
}
