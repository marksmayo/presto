//! `presto update`: finds the latest release, checks the download against its checksum, and
//! replaces the running binary.

use presto::update::{asset_for, is_newer, parse_release, sha256_hex, windows_tar};

const RELEASE: &str = r#"{
  "tag_name": "v0.2.0",
  "assets": [
    {"name": "presto-x86_64-unknown-linux-musl.tar.gz", "browser_download_url": "https://example.test/linux.tar.gz"},
    {"name": "presto-x86_64-unknown-linux-musl.tar.gz.sha256", "browser_download_url": "https://example.test/linux.sha256"},
    {"name": "presto-aarch64-apple-darwin.tar.gz", "browser_download_url": "https://example.test/mac.tar.gz"},
    {"name": "presto-aarch64-apple-darwin.tar.gz.sha256", "browser_download_url": "https://example.test/mac.sha256"}
  ]
}"#;

#[test]
fn a_release_names_its_version_and_its_assets() {
    let r = parse_release(RELEASE).unwrap();
    assert_eq!(r.tag, "v0.2.0");
    assert_eq!(r.assets.len(), 4);
}

#[test]
fn a_release_that_is_not_json_or_has_no_tag_is_an_error() {
    assert!(parse_release("not json").is_err());
    assert!(parse_release("{\"assets\": []}").is_err());
}

#[test]
fn the_asset_for_a_target_comes_with_its_checksum() {
    let r = parse_release(RELEASE).unwrap();
    let (archive, sum) = asset_for(&r, "aarch64-apple-darwin").unwrap();
    assert_eq!((archive.as_str(), sum.as_str()), ("https://example.test/mac.tar.gz", "https://example.test/mac.sha256"));
}

#[test]
fn a_target_with_no_asset_has_none() {
    let r = parse_release(RELEASE).unwrap();
    assert!(asset_for(&r, "x86_64-pc-windows-msvc").is_none());
}

#[test]
fn a_later_version_is_newer_and_the_same_or_an_earlier_one_is_not() {
    assert!(is_newer("0.1.0", "v0.2.0"));
    assert!(is_newer("0.1.9", "v0.1.10"));
    assert!(is_newer("0.9.0", "1.0.0"));
    assert!(!is_newer("0.2.0", "v0.2.0"));
    assert!(!is_newer("0.3.0", "v0.2.9"));
    assert!(!is_newer("0.1.0", "garbage"));
}

#[test]
fn sha256_is_the_standard_digest() {
    assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    // Past one 64-byte block, and either side of where the padding no longer fits (55, 56).
    assert_eq!(sha256_hex(&[b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    assert_eq!(sha256_hex(&[b'a'; 55]), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318");
    assert_eq!(sha256_hex(&[b'a'; 56]), "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a");
    assert_eq!(sha256_hex(&[b'a'; 64]), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
}

#[cfg(unix)]
mod replacing {
    use std::path::Path;
    use std::process::{Command, Output};

    /// A release folder served as files: its `latest.json`, and the archive and checksum for
    /// this machine's target, the archive holding a `presto` that prints `version`.
    fn serve(dir: &Path, version: &str, corrupt: bool) {
        let target = presto::update::target().expect("a release target for this machine");
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("presto"), format!("#!/bin/sh\necho 'presto {version}'\n")).unwrap();
        let name = format!("presto-{target}.tar.gz");
        let archive = dir.join(&name);
        let tarred = {
            let _fork = forking();
            Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(work.path()).arg("presto").spawn().unwrap()
        };
        assert!(tarred.wait_with_output().unwrap().status.success());
        let sum = if corrupt { "0".repeat(64) } else { presto::update::sha256_hex(&std::fs::read(&archive).unwrap()) };
        std::fs::write(dir.join(format!("{name}.sha256")), format!("{sum}  {name}\n")).unwrap();
        let url = |n: &str| format!("file://{}/{n}", dir.display());
        let json = format!(
            "{{\"tag_name\": \"v{version}\", \"assets\": [{{\"name\": \"{name}\", \"browser_download_url\": \"{}\"}}, {{\"name\": \"{name}.sha256\", \"browser_download_url\": \"{}\"}}]}}",
            url(&name),
            url(&format!("{name}.sha256"))
        );
        std::fs::write(dir.join("latest.json"), json).unwrap();
    }

    /// Held while a binary is being written and while any test starts a process. A fork copies
    /// the parent's open files until its child execs: a fork on another test's thread while this
    /// one's copy of the binary was open kept it "busy" (ETXTBSY) to the spawn after it. With no
    /// fork between the copy's open and its close, none holds it.
    static FORKING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn forking() -> std::sync::MutexGuard<'static, ()> {
        FORKING.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `c`'s output. A binary just written can still be "busy" (ETXTBSY) for a moment: the spawn
    /// is tried again, the lock held only while the process starts.
    fn output(c: &mut Command) -> Output {
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        for _ in 0..200 {
            let started = {
                let _fork = forking();
                c.spawn()
            };
            match started {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::sleep(std::time::Duration::from_millis(50)),
                other => return other.unwrap().wait_with_output().unwrap(),
            }
        }
        c.output().unwrap()
    }

    /// A copy of the built presto in its own folder, run with `args` against the release folder.
    fn update(release: &Path, args: &[&str]) -> (Output, std::path::PathBuf, tempfile::TempDir) {
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("presto");
        {
            let _fork = forking();
            std::fs::copy(env!("CARGO_BIN_EXE_presto"), &exe).unwrap();
        }
        let o = output(Command::new(&exe).arg("update").args(args).env("PRESTO_RELEASE_API", format!("file://{}/latest.json", release.display())));
        (o, exe, home)
    }

    fn says(exe: &Path) -> String {
        String::from_utf8_lossy(&output(Command::new(exe).arg("--version")).stdout).trim().to_string()
    }

    #[test]
    fn a_newer_release_replaces_the_running_binary() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(String::from_utf8_lossy(&o.stdout).contains("updated to 9.9.9"));
        assert_eq!(says(&exe), "presto 9.9.9");
    }

    #[test]
    fn a_work_folder_someone_made_first_stops_the_update() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("presto");
        {
            let _fork = forking();
            std::fs::copy(env!("CARGO_BIN_EXE_presto"), &exe).unwrap();
        }
        let tmp = tempfile::tempdir().unwrap();
        // `exec` keeps the shell's pid, which names the work folder: made before presto starts.
        let script = r#"mkdir "$TMPDIR/presto-update-$$" && exec "$0" update"#;
        let o = output(Command::new("sh").arg("-c").arg(script).arg(&exe).env("TMPDIR", tmp.path()).env("PRESTO_RELEASE_API", format!("file://{}/latest.json", release.path().display())));
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("private folder"), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(says(&exe).starts_with("presto 0."), "{}", says(&exe));
    }

    #[test]
    fn check_says_what_is_there_and_installs_nothing() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let (o, exe, _home) = update(release.path(), &["--check"]);
        assert!(o.status.success());
        assert!(String::from_utf8_lossy(&o.stdout).contains("9.9.9 is available"), "{}", String::from_utf8_lossy(&o.stdout));
        assert!(says(&exe).starts_with("presto 0."), "{}", says(&exe));
    }

    #[test]
    fn a_release_that_is_not_newer_leaves_it_alone() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "0.0.1", false);
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(o.status.success());
        assert!(String::from_utf8_lossy(&o.stdout).contains("up to date"));
        assert!(says(&exe).starts_with(concat!("presto ", env!("CARGO_PKG_VERSION"), " ")), "{}", says(&exe));
    }

    #[test]
    fn a_download_that_does_not_match_its_checksum_is_not_installed() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", true);
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("checksum"), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(says(&exe).starts_with("presto 0."), "{}", says(&exe));
    }

    #[test]
    fn a_release_that_cannot_be_fetched_is_an_error_and_changes_nothing() {
        let release = tempfile::tempdir().unwrap();
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("could not download"), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(says(&exe).starts_with("presto 0."));
    }

    /// `presto update` with a stand-in `tool` on PATH that hangs, limited to a second.
    fn update_with_hung(release: &Path, tool: &str) -> (Output, std::time::Duration) {
        let bin = tempfile::tempdir().unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            let _fork = forking();
            let script = bin.path().join(tool);
            std::fs::write(&script, "#!/bin/sh\nexec sleep 60\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("presto");
        {
            let _fork = forking();
            std::fs::copy(env!("CARGO_BIN_EXE_presto"), &exe).unwrap();
        }
        let path = format!("{}:{}", bin.path().display(), std::env::var("PATH").unwrap_or_default());
        let start = std::time::Instant::now();
        let o = output(Command::new(&exe).arg("update").env("PATH", path).env("PRESTO_TOOL_TIMEOUT_MS", "1000").env("PRESTO_RELEASE_API", format!("file://{}/latest.json", release.display())));
        (o, start.elapsed())
    }

    #[test]
    fn a_curl_that_hangs_is_stopped() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let (o, took) = update_with_hung(release.path(), "curl");
        assert!(!o.status.success());
        assert!(took.as_secs() < 40, "{took:?}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("did not finish in time"), "{}", String::from_utf8_lossy(&o.stderr));
    }

    #[test]
    fn a_tar_that_hangs_is_stopped() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let (o, took) = update_with_hung(release.path(), "tar");
        assert!(!o.status.success());
        assert!(took.as_secs() < 40, "{took:?}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("did not finish in time"), "{}", String::from_utf8_lossy(&o.stderr));
    }

    #[test]
    fn an_archive_that_cannot_be_unpacked_is_an_error() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        // Not a tar file, with a checksum that matches what it is.
        let target = presto::update::target().unwrap();
        let name = format!("presto-{target}.tar.gz");
        std::fs::write(release.path().join(&name), "not an archive").unwrap();
        let sum = presto::update::sha256_hex(b"not an archive");
        std::fs::write(release.path().join(format!("{name}.sha256")), format!("{sum}  {name}\n")).unwrap();
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("unpack"), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(says(&exe).starts_with("presto 0."));
    }

    #[test]
    fn an_archive_with_no_presto_in_it_is_an_error() {
        let release = tempfile::tempdir().unwrap();
        serve(release.path(), "9.9.9", false);
        let target = presto::update::target().unwrap();
        let name = format!("presto-{target}.tar.gz");
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("readme"), "x").unwrap();
        let archive = release.path().join(&name);
        assert!(Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(work.path()).arg("readme").status().unwrap().success());
        let sum = presto::update::sha256_hex(&std::fs::read(&archive).unwrap());
        std::fs::write(release.path().join(format!("{name}.sha256")), format!("{sum}  {name}\n")).unwrap();
        let (o, exe, _home) = update(release.path(), &[]);
        assert!(!o.status.success());
        // Only the `presto` member is asked of tar, so a missing one is tar's own error.
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("could not unpack") && err.contains("presto"), "{err}");
        assert!(says(&exe).starts_with("presto 0."));
    }
}

#[test]
fn a_release_target_is_named_for_each_platform_that_has_one() {
    use presto::update::target_for;
    assert_eq!(target_for("linux", "x86_64"), Some("x86_64-unknown-linux-musl"));
    assert_eq!(target_for("macos", "aarch64"), Some("aarch64-apple-darwin"));
    assert_eq!(target_for("windows", "x86_64"), Some("x86_64-pc-windows-msvc"));
    assert_eq!(target_for("linux", "aarch64"), Some("aarch64-unknown-linux-musl"));
    assert_eq!(target_for("macos", "x86_64"), Some("x86_64-apple-darwin"));
    assert_eq!(target_for("windows", "aarch64"), Some("aarch64-pc-windows-msvc"));
    assert_eq!(target_for("linux", "riscv64"), None);
    assert_eq!(target_for("windows", "x86"), None);
    assert_eq!(target_for("freebsd", "x86_64"), None);
}

#[test]
fn this_builds_own_target_is_the_one_the_table_names_for_its_platform() {
    // `target()` is chosen by cfg, so a binary carries only its own target's name.
    assert_eq!(presto::update::target(), presto::update::target_for(std::env::consts::OS, std::env::consts::ARCH));
}

#[test]
fn a_binary_is_replaced_by_one_written_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let (exe, new) = (dir.path().join("presto"), dir.path().join("new"));
    std::fs::write(&exe, "old").unwrap();
    std::fs::write(&new, "new").unwrap();
    presto::update::replace(&exe, &new, false).unwrap();
    assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
    assert!(!dir.path().join("presto.new").exists());
    assert!(!dir.path().join("presto.old").exists());
}

#[test]
fn where_a_running_binary_cannot_be_overwritten_it_is_renamed_away_first() {
    let dir = tempfile::tempdir().unwrap();
    let (exe, new) = (dir.path().join("presto"), dir.path().join("new"));
    std::fs::write(&exe, "old").unwrap();
    std::fs::write(&new, "new").unwrap();
    // A stale one from an earlier update does not stop the next.
    std::fs::write(dir.path().join("presto.old"), "older").unwrap();
    presto::update::replace(&exe, &new, true).unwrap();
    assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(dir.path().join("presto.old")).unwrap(), "old");
}

#[test]
fn a_binary_that_is_not_there_to_replace_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let new = dir.path().join("new");
    std::fs::write(&new, "new").unwrap();
    assert!(presto::update::replace(&dir.path().join("missing"), &new, true).is_err());
    assert!(presto::update::replace(&dir.path().join("missing"), &dir.path().join("also-missing"), false).is_err());
}

#[test]
fn windows_runs_the_systems_own_tar_not_one_found_on_the_path() {
    let tar = |root: Option<&str>| windows_tar(root.map(std::ffi::OsStr::new)).to_string_lossy().replace('\\', "/");
    assert_eq!(tar(Some("D:/Windows")), "D:/Windows/System32/tar.exe");
    assert_eq!(tar(None), "C:/Windows/System32/tar.exe");
}
