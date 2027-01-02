//! `presto update`: finds the latest release, checks its download against the checksum beside
//! it, and replaces the running binary. Downloads and unpacking are curl's and tar's (a release
//! is one archive); nothing here needs more than those two on the machine.

use anyhow::{anyhow, bail, Context, Result};
use std::path::Path;
use std::process::Command;

const API: &str = "https://api.github.com/repos/marksmayo/presto/releases/latest";

/// A release: its tag and each asset's name and download URL.
pub struct Release {
    pub tag: String,
    pub assets: Vec<(String, String)>,
}

pub fn parse_release(json: &str) -> Result<Release> {
    let v: serde_json::Value = serde_json::from_str(json).context("the release is not JSON")?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or_else(|| anyhow!("the release has no tag_name"))?.to_string();
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|x| Some((x.get("name")?.as_str()?.to_string(), x.get("browser_download_url")?.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    Ok(Release { tag, assets })
}

/// The archive's URL and its checksum's, for the target.
pub fn asset_for(r: &Release, target: &str) -> Option<(String, String)> {
    let url = |name: &str| r.assets.iter().find(|(n, _)| n == name).map(|(_, u)| u.clone());
    ["tar.gz", "zip"].iter().find_map(|ext| {
        let name = format!("presto-{target}.{ext}");
        Some((url(&name)?, url(&format!("{name}.sha256"))?))
    })
}

/// Whether the release `tag` (`v1.2.3`) is a later version than `current` (`1.2.3`): numeric
/// parts compared in turn. A tag that is not a version is not newer.
pub fn is_newer(current: &str, tag: &str) -> bool {
    let parts = |v: &str| -> Option<Vec<u64>> { v.trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect() };
    match (parts(current), parts(tag)) {
        (Some(a), Some(b)) => b > a,
        _ => false,
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 of `data`, in lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// The release target of this build, or none when releases are not made for it. Chosen by cfg
/// (the same pairs as `TARGETS`, which a test checks), so a binary holds only its own name.
pub fn target() -> Option<&'static str> {
    THIS_TARGET
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const THIS_TARGET: Option<&str> = Some("x86_64-unknown-linux-musl");
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const THIS_TARGET: Option<&str> = Some("aarch64-unknown-linux-musl");
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const THIS_TARGET: Option<&str> = Some("aarch64-apple-darwin");
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const THIS_TARGET: Option<&str> = Some("x86_64-apple-darwin");
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
const THIS_TARGET: Option<&str> = Some("x86_64-pc-windows-msvc");
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
const THIS_TARGET: Option<&str> = Some("aarch64-pc-windows-msvc");
#[cfg(not(any(
    all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")),
    all(target_os = "macos", any(target_arch = "x86_64", target_arch = "aarch64")),
    all(target_os = "windows", any(target_arch = "x86_64", target_arch = "aarch64"))
)))]
const THIS_TARGET: Option<&str> = None;

/// Each release target with the operating system and architecture (Rust's names for them, as in
/// `std::env::consts`) that runs it. The release workflow's matrix builds exactly these.
pub const TARGETS: &[(&str, &str, &str)] = &[
    ("linux", "x86_64", "x86_64-unknown-linux-musl"),
    ("linux", "aarch64", "aarch64-unknown-linux-musl"),
    ("macos", "aarch64", "aarch64-apple-darwin"),
    ("macos", "x86_64", "x86_64-apple-darwin"),
    ("windows", "x86_64", "x86_64-pc-windows-msvc"),
    ("windows", "aarch64", "aarch64-pc-windows-msvc"),
];

/// The release target of an operating system and architecture (Rust's names for them).
pub fn target_for(os: &str, arch: &str) -> Option<&'static str> {
    TARGETS.iter().find(|(o, a, _)| *o == os && *a == arch).map(|(_, _, t)| *t)
}

fn fetch(url: &str, to: Option<&Path>) -> Result<Vec<u8>> {
    let mut c = Command::new("curl");
    // https only (a redirect cannot leave it either); files only when a test or a mirror names the release by PRESTO_RELEASE_API.
    let proto = if std::env::var_os("PRESTO_RELEASE_API").is_some() { "=https,file" } else { "=https" };
    c.args(["-fsSL", "--connect-timeout", "30", "--proto", proto, "-H", "Accept: application/vnd.github+json"]);
    if let Some(to) = to {
        c.arg("-o").arg(to);
    }
    c.arg(url);
    let o = crate::bounded::output(c, 600).context("could not run curl (presto update needs it)")?;
    if !o.status.success() {
        bail!("could not download {url}: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(o.stdout)
}

/// `presto update [--check]`: 0 when it is up to date or has updated (or, with `check`, said
/// what is there).
pub fn run(check: bool) -> Result<u8> {
    let current = env!("CARGO_PKG_VERSION");
    let api = std::env::var("PRESTO_RELEASE_API").unwrap_or_else(|_| API.to_string());
    let release = parse_release(&String::from_utf8_lossy(&fetch(&api, None)?))?;
    if !is_newer(current, &release.tag) {
        crate::say!("presto {current} is up to date (latest: {})", release.tag);
        return Ok(0);
    }
    let latest = release.tag.trim_start_matches('v');
    if check {
        crate::say!("presto {latest} is available (this is {current}): run `presto update`");
        return Ok(0);
    }
    let target = target().ok_or_else(|| anyhow!("no release is made for {} on {}", std::env::consts::OS, std::env::consts::ARCH))?;
    let (archive_url, sum_url) = asset_for(&release, target).ok_or_else(|| anyhow!("release {} has no download for {target}", release.tag))?;
    let dir = std::env::temp_dir().join(format!("presto-update-{}", std::process::id()));
    crate::secure::private_dir(&dir).with_context(|| format!("could not make a private folder {} (is it left over from an earlier update? remove it)", dir.display()))?;
    let result = install(&dir, &archive_url, &sum_url);
    let _ = std::fs::remove_dir_all(&dir);
    result?;
    crate::say!("presto updated to {latest} (was {current})");
    Ok(0)
}

/// The tar Windows runs: the one that ships in the system folder, never whatever `tar` comes
/// first on the PATH (a folder the user or a program can add to). `system_root` is `%SystemRoot%`.
pub fn windows_tar(system_root: Option<&std::ffi::OsStr>) -> std::path::PathBuf {
    Path::new(system_root.unwrap_or(std::ffi::OsStr::new("C:\\Windows"))).join("System32").join("tar.exe")
}

fn install(dir: &Path, archive_url: &str, sum_url: &str) -> Result<()> {
    let archive = dir.join(archive_url.rsplit('/').next().unwrap_or("presto-archive"));
    fetch(archive_url, Some(&archive))?;
    let want = String::from_utf8_lossy(&fetch(sum_url, None)?).split_whitespace().next().unwrap_or("").to_lowercase();
    let have = sha256_hex(&std::fs::read(&archive)?);
    if want != have {
        bail!("the download does not match its checksum (wanted {want}, got {have}): not installed");
    }
    #[cfg(windows)]
    let mut tar = Command::new(windows_tar(std::env::var_os("SystemRoot").as_deref()));
    #[cfg(not(windows))]
    let mut tar = Command::new("tar");
    tar.arg("-xf").arg(&archive).arg("-C").arg(dir).arg(if cfg!(windows) { "presto.exe" } else { "presto" });
    let o = crate::bounded::output(tar, 120).context("could not run tar to unpack the download")?;
    if !o.status.success() {
        bail!("could not unpack the download: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    let exe = std::env::current_exe()?;
    let new = dir.join(if cfg!(windows) { "presto.exe" } else { "presto" });
    if !new.exists() {
        bail!("the download has no presto in it");
    }
    replace(&exe, &new, cfg!(windows))
}

/// `exe` (the running binary) replaced by `new`: written beside it first, so the swap is a
/// rename. Windows cannot overwrite a running binary, only rename it away (`rename_away`,
/// kept as `.old`).
pub fn replace(exe: &Path, new: &Path, rename_away: bool) -> Result<()> {
    let beside = exe.with_extension("new");
    std::fs::copy(new, &beside).with_context(|| format!("could not write beside {}", exe.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o755))?;
    }
    swap(exe, &beside, rename_away, |from, to| std::fs::rename(from, to))
}

/// `beside` renamed to `exe` by `rename`; `exe` kept as `.old` first when `rename_away`, and put
/// back when the new one cannot take its place (a virus scanner holding it): no presto was left.
fn swap(exe: &Path, beside: &Path, rename_away: bool, mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>) -> Result<()> {
    let old = exe.with_extension("old");
    if rename_away {
        let _ = std::fs::remove_file(&old);
        rename(exe, &old)?;
    }
    let swapped = rename(beside, exe);
    if swapped.is_err() && rename_away {
        let _ = rename(&old, exe);
    }
    swapped.with_context(|| format!("could not replace {}", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_binary_that_cannot_take_its_place_leaves_the_old_one_there() {
        let dir = tempfile::tempdir().unwrap();
        let (exe, beside) = (dir.path().join("presto.exe"), dir.path().join("presto.new"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&beside, "new").unwrap();
        let held = |from: &Path, to: &Path| if from.ends_with("presto.new") { Err(std::io::ErrorKind::PermissionDenied.into()) } else { std::fs::rename(from, to) };
        let e = swap(&exe, &beside, true, held).unwrap_err();
        assert!(e.to_string().contains("could not replace"), "{e}");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
    }
}
