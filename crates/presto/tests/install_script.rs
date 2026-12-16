//! The install script (install.sh): it fetches a release's archive for the machine, checks it
//! against its checksum, and puts the binary in the install folder. A folder of files stands in
//! for the release server (curl reads `file://`).
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Output};

const TARGET: &str = "x86_64-unknown-linux-musl";

/// A release folder: `<dir>/<path>/presto-<target>.tar.gz` holding a `presto` that prints
/// `version`, and the archive's checksum beside it (`corrupt`: one that is not the archive's).
fn release(dir: &Path, path: &str, version: &str, corrupt: bool) {
    let at = dir.join(path);
    std::fs::create_dir_all(&at).unwrap();
    let work = tempfile::tempdir().unwrap();
    std::fs::write(work.path().join("presto"), format!("#!/bin/sh\necho 'presto {version}'\n")).unwrap();
    let archive = at.join(format!("presto-{TARGET}.tar.gz"));
    let ok = Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(work.path()).arg("presto").status().unwrap();
    assert!(ok.success());
    let sum = if corrupt {
        "0".repeat(64)
    } else {
        let out = Command::new("sha256sum").arg(&archive).output().or_else(|_| Command::new("shasum").args(["-a", "256"]).arg(&archive).output()).unwrap();
        String::from_utf8(out.stdout).unwrap().split_whitespace().next().unwrap().to_string()
    };
    std::fs::write(at.join(format!("presto-{TARGET}.tar.gz.sha256")), format!("{sum}  presto-{TARGET}.tar.gz\n")).unwrap();
}

fn install(base: &Path, into: &Path, extra: &[(&str, &str)]) -> Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let mut c = Command::new("sh");
    c.arg(script).env("PRESTO_RELEASE_BASE", format!("file://{}", base.display())).env("PRESTO_INSTALL_DIR", into).env("PRESTO_TARGET", TARGET);
    for (k, v) in extra {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn the_latest_release_is_installed_and_runs() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(base.path(), "latest/download", "9.9.9", false);
    let o = install(base.path(), into.path(), &[]);
    assert!(o.status.success(), "{}", text(&o));
    let run = Command::new(into.path().join("presto")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "presto 9.9.9");
}

#[test]
fn a_version_is_fetched_from_its_own_release() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(base.path(), "latest/download", "9.9.9", false);
    release(base.path(), "download/v1.2.3", "1.2.3", false);
    let o = install(base.path(), into.path(), &[("PRESTO_VERSION", "1.2.3")]);
    assert!(o.status.success(), "{}", text(&o));
    let run = Command::new(into.path().join("presto")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "presto 1.2.3");
}

#[test]
fn an_archive_that_does_not_match_its_checksum_is_not_installed() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    release(base.path(), "latest/download", "9.9.9", true);
    let o = install(base.path(), into.path(), &[]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("checksum"), "{}", text(&o));
    assert!(!into.path().join("presto").exists());
}

#[test]
fn a_release_that_is_not_there_fails_and_installs_nothing() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let o = install(base.path(), into.path(), &[]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(!into.path().join("presto").exists());
}

#[test]
fn a_machine_with_no_release_is_told_so() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // No target given and an unknown kernel: refused, naming what was found.
    let o2 = Command::new("sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh"))
        .env("PRESTO_RELEASE_BASE", format!("file://{}", base.path().display()))
        .env("PRESTO_INSTALL_DIR", into.path())
        .env("PRESTO_UNAME_S", "Plan9")
        .env("PRESTO_UNAME_M", "mips")
        .env_remove("PRESTO_TARGET")
        .output()
        .unwrap();
    assert!(!o2.status.success(), "{}", text(&o2));
    assert!(text(&o2).contains("Plan9"), "{}", text(&o2));
}

#[test]
fn an_existing_install_is_replaced() {
    let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(into.path().join("presto"), "old").unwrap();
    release(base.path(), "latest/download", "9.9.9", false);
    let o = install(base.path(), into.path(), &[]);
    assert!(o.status.success(), "{}", text(&o));
    let run = Command::new(into.path().join("presto")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "presto 9.9.9");
}

/// The install script with no release server named (so the real one), a `curl` first on the
/// PATH that logs its arguments and serves the release folder `base` instead.
fn install_from_the_default_server(base: &Path, into: &Path, log: &Path) -> Output {
    let bin = tempfile::tempdir().unwrap();
    let curl = bin.path().join("curl");
    std::fs::write(
        &curl,
        "#!/bin/sh\necho \"$@\" >> \"$CURL_LOG\"\nout=\nurl=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in -o) out=$2; shift ;; http*) url=$1 ;; esac\n  shift\ndone\ncp \"$RELEASE_DIR/$(basename \"$url\")\" \"$out\"\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let path = format!("{}:{}", bin.path().display(), std::env::var("PATH").unwrap());
    Command::new("sh")
        .arg(script)
        .env_remove("PRESTO_RELEASE_BASE")
        .env("PATH", path)
        .env("CURL_LOG", log)
        .env("RELEASE_DIR", base.join("latest/download"))
        .env("PRESTO_INSTALL_DIR", into)
        .env("PRESTO_TARGET", TARGET)
        .output()
        .unwrap()
}

#[test]
fn the_default_release_server_is_reached_over_https_with_tls_1_2_or_later_only() {
    // A release fetched over plain http, or a redirect to it, would be anyone's to swap.
    let base = tempfile::tempdir().unwrap();
    release(base.path(), "latest/download", "9.9.9", false);
    let into = tempfile::tempdir().unwrap();
    let log = base.path().join("curl.log");
    let out = install_from_the_default_server(base.path(), into.path(), &log);
    assert!(out.status.success(), "{}", text(&out));
    let calls = std::fs::read_to_string(&log).unwrap();
    assert_eq!(calls.lines().count(), 2, "{calls}");
    for call in calls.lines() {
        assert!(call.contains("--proto =https") && call.contains("--tlsv1.2"), "{call}");
        assert!(call.contains("https://github.com/marksmayo/presto/releases/latest/download/"), "{call}");
    }
}
