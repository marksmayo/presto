//! `presto update`: finds the latest release, checks the download against its checksum, and
//! replaces the running binary.

use presto::update::{asset_for, is_newer, parse_release, sha256_hex};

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
        assert!(Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(work.path()).arg("presto").status().unwrap().success());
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

    /// A copy of the built presto in its own folder, run with `args` against the release folder.
    fn update(release: &Path, args: &[&str]) -> (Output, std::path::PathBuf, tempfile::TempDir) {
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("presto");
        std::fs::copy(env!("CARGO_BIN_EXE_presto"), &exe).unwrap();
        let o = Command::new(&exe).arg("update").args(args).env("PRESTO_RELEASE_API", format!("file://{}/latest.json", release.display())).output().unwrap();
        (o, exe, home)
    }

    fn says(exe: &Path) -> String {
        String::from_utf8_lossy(&Command::new(exe).arg("--version").output().unwrap().stdout).trim().to_string()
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
        assert!(says(&exe).starts_with("presto 0.1"), "{}", says(&exe));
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
}
