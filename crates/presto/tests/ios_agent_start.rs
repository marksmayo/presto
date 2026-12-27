//! Starting the iOS agent when xcodebuild (a stand-in on PATH) does not bring one up: how it is
//! said, when the start is made once more, and what happens to an agent an earlier run left.
//! Unix only: the stand-in is a shell script.
#![cfg(unix)]

use presto::ios::IosDevice;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Once;

/// A folder with an `xcodebuild` that notes each run's arguments in `runs.log`, says the simulator
/// did not know the agent yet when the simulator is named `raced...`, and exits 3. First on PATH.
fn fake_xcodebuild() -> PathBuf {
    static ONCE: Once = Once::new();
    let dir = std::env::temp_dir().join(format!("presto-fake-xcodebuild-{}", std::process::id()));
    ONCE.call_once(|| {
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("xcodebuild");
        std::fs::write(&script, "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/runs.log\"\ncase \"$*\" in\n  *raced*) echo 'the app is unknown to FrontBoard'; exit 1;;\nesac\nexit 3\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![dir.clone()];
        paths.extend(std::env::split_paths(&path));
        std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
        std::env::set_var("PRESTO_IOS_AGENT", dir.join("agent.xctestrun"));
    });
    dir
}

/// How many times the stand-in xcodebuild was run for the simulator `udid`.
fn runs(dir: &std::path::Path, udid: &str) -> usize {
    std::fs::read_to_string(dir.join("runs.log")).unwrap_or_default().lines().filter(|l| l.contains(udid)).count()
}

fn connect_error(udid: &str) -> String {
    match IosDevice::connect(udid) {
        Ok(_) => panic!("connected with no agent"),
        Err(e) => format!("{e:#}"),
    }
}

#[test]
fn an_agent_that_exits_before_it_answers_is_an_error_naming_how_it_exited_and_is_started_once() {
    let dir = fake_xcodebuild();
    let udid = format!("start-exits-{}", std::process::id());
    let e = connect_error(&udid);
    assert!(e.contains("the iOS agent exited (exit status: 3) before it answered: see "), "{e}");
    assert!(!e.contains("did not know the agent"), "{e}");
    assert_eq!(runs(&dir, &udid), 1, "not raced: not started again");
}

#[test]
fn a_start_that_raced_the_simulator_is_made_once_more_and_the_second_failure_is_the_error() {
    let dir = fake_xcodebuild();
    let udid = format!("start-raced-{}", std::process::id());
    let e = connect_error(&udid);
    assert!(e.contains("the simulator did not know the agent yet"), "{e}");
    assert!(e.contains("the iOS agent exited (exit status: 1) before it answered"), "{e}");
    assert_eq!(runs(&dir, &udid), 2, "started, then once more");
}

#[test]
fn an_agent_an_earlier_run_left_that_is_another_build_is_told_to_quit_before_a_new_one_is_started() {
    let dir = fake_xcodebuild();
    let udid = format!("start-stale-{}", std::process::id());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // The old agent: takes one connection, closes its port, and notes what it was sent.
    let old = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        drop(listener);
        let mut got = Vec::new();
        s.read_to_end(&mut got).unwrap();
        String::from_utf8_lossy(&got).into_owned()
    });
    let state = std::env::temp_dir().join(format!("presto-ios-agent-{udid}.json"));
    std::fs::write(&state, serde_json::json!({"port": port, "token": "t", "build": "another.xctestrun"}).to_string()).unwrap();
    let e = connect_error(&udid);
    std::fs::remove_file(&state).unwrap();
    let sent = old.join().unwrap();
    assert!(sent.contains(r#""op":"quit""#), "the old agent was told to go: {sent:?}");
    assert!(e.contains("the iOS agent exited"), "a new one was tried for: {e}");
    assert_eq!(runs(&dir, &udid), 1);
}

#[test]
fn an_agent_an_earlier_run_left_that_is_this_build_but_no_longer_answers_is_let_go_and_a_new_one_started() {
    let dir = fake_xcodebuild();
    let udid = format!("start-silent-{}", std::process::id());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // The old agent: takes one connection and hangs up on it, and its port closes.
    let old = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        drop(listener);
        drop(s);
    });
    let build = dir.join("agent.xctestrun").to_string_lossy().into_owned();
    let state = std::env::temp_dir().join(format!("presto-ios-agent-{udid}.json"));
    std::fs::write(&state, serde_json::json!({"port": port, "token": "t", "build": build}).to_string()).unwrap();
    let e = connect_error(&udid);
    std::fs::remove_file(&state).unwrap();
    old.join().unwrap();
    assert!(e.contains("the iOS agent exited"), "a new one was tried for: {e}");
    assert_eq!(runs(&dir, &udid), 1);
}
