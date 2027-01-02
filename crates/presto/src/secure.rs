//! Files and folders in the shared temp folder: private to the user, and never one that someone
//! else planted (a link, or a folder made first).

use std::io;
use std::path::Path;

/// `contents` written to `path` for its owner only (0600). An older file or link there is removed
/// first and the new one is created exclusively, so nothing is written through a planted link.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    io::Write::write_all(&mut create_private(path)?, contents)
}

/// A new, empty file at `path` for its owner only (0600), with the same rules as `write_private`.
pub fn create_private(path: &Path) -> io::Result<std::fs::File> {
    let _ = std::fs::remove_file(path);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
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

/// Whether the folder at `path` holds only what this user put there: a folder (not a link to
/// one), this user's, that no one else may write in. (Windows: the temp folder is the user's own.)
pub fn users_own(path: &Path) -> bool {
    let Ok(m) = std::fs::symlink_metadata(path) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: asks for this process's own user number.
        let me = unsafe { libc::geteuid() };
        m.is_dir() && m.uid() == me && m.mode() & 0o022 == 0
    }
    #[cfg(not(unix))]
    m.is_dir()
}

/// A token for an agent's port or the session server: 128 bits from the operating system's
/// random source, as 32 hex digits. (The system call is `getrandom`-like: /dev/urandom on
/// Unix, BCryptGenRandom on Windows.) Only when that source fails is it mixed from the hasher's
/// own random keys, the clock and the pid.
pub fn token() -> String {
    token_with(fill_random)
}

fn token_with(fill: fn(&mut [u8]) -> bool) -> String {
    let mut b = [0u8; 16];
    if !fill(&mut b) {
        mix(&mut b);
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn mix(b: &mut [u8]) {
    use std::hash::{BuildHasher, Hasher};
    for half in b.chunks_mut(8) {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.write_u32(std::process::id());
        half.copy_from_slice(&h.finish().to_le_bytes());
    }
}

#[cfg(unix)]
fn fill_random(b: &mut [u8]) -> bool {
    use io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).is_ok()
}

#[cfg(windows)]
fn fill_random(b: &mut [u8]) -> bool {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    // SAFETY: `b` is a valid buffer of the length given; no algorithm handle is used (the flag
    // asks for the system's preferred RNG).
    unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) == 0 }
}

/// Whether two tokens are equal, comparing every byte whatever the first difference is. An empty
/// token is never equal to anything (an agent started without one refuses every caller).
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0 && !a.is_empty()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_failed_random_source_still_gives_a_token() {
        let t = super::token_with(|_| false);
        assert_eq!(t.len(), 32);
        assert!(t.bytes().all(|b| b.is_ascii_hexdigit()), "{t}");
        assert_ne!(t, super::token_with(|_| false));
        // A source that works is what the token is made of: nothing is mixed in.
        assert_eq!(super::token_with(|b| {
            b.fill(0xab);
            true
        }), "ab".repeat(16));
    }

    #[test]
    fn the_fallback_fills_every_byte_differently_each_time() {
        let (mut a, mut b) = ([0u8; 16], [0u8; 16]);
        super::mix(&mut a);
        super::mix(&mut b);
        assert_ne!(a, b);
        assert_ne!(a[..8], a[8..], "the two halves are mixed separately");
        assert!(a.iter().any(|&x| x != 0));
    }
}
