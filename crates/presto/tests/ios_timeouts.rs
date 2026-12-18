//! The tools the iOS driver runs (simctl, sqlite3, plutil, xcodebuild) are stopped when they
//! hang, and their output and exit codes pass through when they do not. Stand-ins on PATH.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

fn script(dir: &Path, name: &str, body: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let f = dir.join(name);
    std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// What `f` returns, and that it came back well inside the tools' sleep.
fn quickly<T>(f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let r = f();
    assert!(start.elapsed() < Duration::from_secs(25), "took {:?}", start.elapsed());
    r
}

#[test]
fn a_hung_tool_is_stopped_and_a_working_one_passes_through() {
    let root = std::env::temp_dir().join(format!("presto-tool-timeouts-{}", std::process::id()));
    let (dev, bin, home) = (root.join("dev"), root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&home).unwrap();
    let modes = r#"case "$FAKE_MODE" in hang) exec sleep 60;; fail) echo boom >&2; exit 1;; esac"#;
    script(&dev.join("usr/bin"), "simctl", &format!("{modes}\necho '{{\"devices\":{{}}}}'"));
    script(&bin, "sqlite3", &format!("{modes}\necho 'x|1'"));
    script(&bin, "plutil", &format!("{modes}\necho '{{}}'"));
    script(&bin, "xcodebuild", &format!("{modes}\necho built"));
    std::env::set_var("DEVELOPER_DIR", &dev);
    std::env::set_var("HOME", &home);
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    std::env::set_var("PRESTO_TOOL_TIMEOUT_MS", "1000");
    std::env::remove_var("PRESTO_IOS_AGENT");
    let udid = format!("test-timeouts-{}", std::process::id());
    let app = root.join("App.app");

    // Hung: each is stopped at the limit, not waited for.
    std::env::set_var("FAKE_MODE", "hang");
    let e = quickly(presto::ios::devices).unwrap_err();
    assert!(format!("{e:#}").contains("did not finish in time"), "{e:#}");
    let e = quickly(|| presto::ios::run_simctl(&["list"])).unwrap_err();
    assert!(format!("{e:#}").contains("did not finish in time"), "{e:#}");
    let e = quickly(|| presto::ios::install(&udid, &app)).unwrap_err();
    assert!(format!("{e:#}").contains("did not finish in time"), "{e:#}");
    assert_eq!(quickly(|| presto::ios::permission_content_of(&udid, "com.app")), None);
    let e = quickly(|| presto::ios::IosDevice::connect(&udid).map(|_| ())).unwrap_err();
    assert!(format!("{e:#}").contains("did not finish in time"), "{e:#}");
    assert!(!std::fs::read_to_string(find_log(&home)).unwrap().is_empty(), "the log says why");

    // Failing: the exit code and stderr are what the caller sees.
    std::env::set_var("FAKE_MODE", "fail");
    let e = presto::ios::run_simctl(&["list"]).unwrap_err();
    assert!(format!("{e:#}").contains("boom"), "{e:#}");
    let e = presto::ios::install(&udid, &app).unwrap_err();
    assert!(format!("{e:#}").contains("boom"), "{e:#}");
    let e = presto::ios::devices().unwrap_err();
    assert!(format!("{e:#}").contains("boom"), "{e:#}");
    let e = presto::ios::IosDevice::connect(&udid).map(|_| ()).unwrap_err();
    assert!(format!("{e:#}").contains("building the iOS agent failed"), "{e:#}");
    assert!(std::fs::read_to_string(find_log(&home)).unwrap().contains("boom"));

    // Working: output passes through unchanged.
    std::env::set_var("FAKE_MODE", "ok");
    assert!(presto::ios::devices().unwrap().is_empty());
    assert_eq!(presto::ios::run_simctl(&["list"]).unwrap().trim(), r#"{"devices":{}}"#);
    presto::ios::install(&udid, &app).unwrap();
    assert_eq!(presto::ios::permission_content_of(&udid, "com.app").as_deref(), Some("x|1;loc=-"));
    // xcodebuild succeeds but leaves no agent: that is the error, and its output is the log.
    let e = presto::ios::IosDevice::connect(&udid).map(|_| ()).unwrap_err();
    assert!(format!("{e:#}").contains(".xctestrun"), "{e:#}");
    assert!(std::fs::read_to_string(find_log(&home)).unwrap().contains("built"));
    // A program run with arguments (sqlite3's way): its output, or the limit.
    let o = presto::bounded::run("sh", &["-c", "echo hi"], 5).unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "hi");
    let e = quickly(|| presto::bounded::run("sleep", &["60"], 5)).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
    let _ = std::fs::remove_dir_all(&root);
}

/// The agent build's log under `home`.
fn find_log(home: &Path) -> std::path::PathBuf {
    let caches = home.join("Library/Caches/presto");
    let dir = std::fs::read_dir(&caches).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("ios-agent-")).unwrap();
    dir.path().join("build.log")
}
