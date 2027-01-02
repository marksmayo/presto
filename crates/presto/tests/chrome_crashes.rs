//! A Chrome that crashes as it starts (on GitHub's Macs it now and then dies of SIGABRT before it
//! listens): started once more, and no more than that. (A script stands in for Chrome; one test,
//! so no other test's fork holds the script open while it is started.)

#![cfg(unix)]

use presto::chrome::Browser;
use std::os::unix::fs::PermissionsExt;

/// The launch's error and how many times the stand-in was started: `script` runs with `$n` the
/// number of this start.
fn launched(script: &str) -> (String, usize) {
    let dir = tempfile::tempdir().unwrap();
    let starts = dir.path().join("starts");
    let chrome = dir.path().join("chrome-that-crashes");
    std::fs::write(&chrome, format!("#!/bin/sh\necho start >> '{0}'\nn=$(grep -c start '{0}')\n{script}\n", starts.display())).unwrap();
    std::fs::set_permissions(&chrome, std::fs::Permissions::from_mode(0o755)).unwrap();
    let e = match Browser::launch(&chrome, true) {
        Ok(_) => panic!("a Chrome that never listened was launched"),
        Err(e) => e.to_string(),
    };
    (e, std::fs::read_to_string(&starts).unwrap().lines().count())
}

#[test]
fn a_chrome_that_crashes_as_it_starts_is_started_once_more() {
    // Crashed once: the second start is the launch (this one exits by itself, and says so).
    let (e, starts) = launched("[ $n = 1 ] && kill -ABRT $$\nexit 3");
    assert!(starts == 2 && e.contains("exit status: 3"), "{starts} starts: {e}");
    // Crashed again: the launch fails with the crash.
    let (e, starts) = launched("kill -ABRT $$");
    assert!(starts == 2 && e.contains("signal: 6"), "{starts} starts: {e}");
    // An exit of its own (a switch it will not take, no display) would only come again.
    let (e, starts) = launched("exit 3");
    assert!(starts == 1 && e.contains("exit status: 3"), "{starts} starts: {e}");
}
