//! Files and folders in the shared temp folder: private to the user, and never one that someone
//! else planted (a link, or a folder made first).

use std::io;
use std::path::Path;

/// `contents` written to `path` for its owner only (0600). An older file or link there is removed
/// first and the new one is created exclusively, so nothing is written through a planted link.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    use io::Write;
    let _ = std::fs::remove_file(path);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)?.write_all(contents)
}

/// A new folder at `path` for its owner only (0700). It fails when anything is already there, a
/// link included.
pub fn private_dir(path: &Path) -> io::Result<()> {
    #[allow(unused_mut)]
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}
