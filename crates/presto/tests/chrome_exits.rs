//! A Chrome that starts and ends before it listens: the launch fails saying so, and leaves its
//! profile no trace. (A script stands in for Chrome; one test, so no other test's fork holds
//! the script open while it is started.)

#![cfg(unix)]

use presto::chrome::Browser;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_chrome_that_exits_before_it_listens_fails_the_launch_with_its_status() {
    let dir = tempfile::tempdir().unwrap();
    let chrome = dir.path().join("chrome-that-exits");
    std::fs::write(&chrome, "#!/bin/sh\nexit 3\n").unwrap();
    std::fs::set_permissions(&chrome, std::fs::Permissions::from_mode(0o755)).unwrap();
    let e = match Browser::launch(&chrome, true) {
        Ok(_) => panic!("a Chrome that exited was launched"),
        Err(e) => e.to_string(),
    };
    assert!(e.contains("Chrome exited before it listened") && e.contains("3"), "{e}");
}
