//! The iOS device's host side with PRESTO_IOS_TRACE on, against the same stand-ins as ios_host
//! (an agent on a local port, a simctl that does nothing). The switch is read once per process,
//! so the traced run is a child process of this test binary, and what it prints is read here.
//! Unix only: the stand-ins are shell scripts.
#![cfg(unix)]

use presto::device::{Device, LaunchOptions};
use presto::ios::IosDevice;
use serde_json::Value;
use std::io::{Read, Write};
use std::process::Command;

const CHILD: &str = "PRESTO_TRACED_CHILD";

/// A simctl and a sqlite3 that succeed and do nothing (DEVELOPER_DIR names the folder simctl is in;
/// the other is first on PATH).
fn do_nothing_tools() {
    use std::os::unix::fs::PermissionsExt;
    let dev = std::env::temp_dir().join(format!("presto-fake-xcode-traced-{}", std::process::id()));
    let bin = dev.join("usr/bin");
    std::fs::create_dir_all(&bin).unwrap();
    for tool in ["simctl", "sqlite3"] {
        std::fs::write(bin.join(tool), b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(bin.join(tool), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::set_var("DEVELOPER_DIR", &dev);
    let mut paths = vec![bin];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
}

const SHOT: &[u8] = b"PNGDATA";
const APP: &str = "com.apple.Preferences";

fn reply(req: &Value) -> String {
    match req["op"].as_str() {
        Some("info") => r#"{"ok":true,"width":390,"height":844}"#.to_string(),
        Some("screen") => r#"{"ok":true,"seq":1,"windows":[{"pkg":"com.apple.Preferences","type":1}],"nodes":[{"d":0,"k":"Application","b":[0,0,390,844]}]}"#.to_string(),
        Some("settle") => r#"{"ok":true,"changed":false,"timedOut":false}"#.to_string(),
        Some("screenshot") => format!(r#"{{"ok":true,"blob":{}}}"#, SHOT.len()),
        Some("recognize") => r#"{"ok":true,"lines":[],"shot_ms":1,"vision_ms":2}"#.to_string(),
        _ => r#"{"ok":true}"#.to_string(),
    }
}

/// A device on a stand-in agent.
fn device(name: &str) -> IosDevice {
    let udid = format!("test-traced-{name}-{}", std::process::id());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut c, _) = listener.accept().unwrap();
        c.set_nodelay(true).unwrap();
        fn frame(c: &mut std::net::TcpStream) -> Option<Value> {
            let mut len = [0u8; 4];
            c.read_exact(&mut len).ok()?;
            let mut body = vec![0u8; u32::from_be_bytes(len) as usize];
            c.read_exact(&mut body).ok()?;
            serde_json::from_slice(&body).ok()
        }
        frame(&mut c); // the token: not answered
        while let Some(req) = frame(&mut c) {
            let r = reply(&req);
            let mut f = (r.len() as u32).to_be_bytes().to_vec();
            f.extend_from_slice(r.as_bytes());
            if req["op"] == "screenshot" {
                f.extend_from_slice(&(SHOT.len() as u32).to_be_bytes());
                f.extend_from_slice(SHOT);
            }
            if c.write_all(&f).is_err() {
                return;
            }
        }
    });
    let build = format!("{}/traced-{}.xctestrun", std::env::temp_dir().display(), std::process::id());
    std::env::set_var("PRESTO_IOS_AGENT", &build);
    let state = std::env::temp_dir().join(format!("presto-ios-agent-{udid}.json"));
    std::fs::write(&state, serde_json::json!({"port": port, "token": "t", "build": build}).to_string()).unwrap();
    let d = IosDevice::connect(&udid);
    std::fs::remove_file(&state).unwrap();
    d.expect("connected to the stand-in agent")
}

/// What the traced run does: launch an Apple app with the default grant (twice), look at it to
/// act on (its rows are held still for), act on it, take its screenshot and the text drawn on it,
/// stop it and end; then another run on the same simulator, which finds the grant standing and
/// brings the app back with a permission of its own. Only when run as the child.
#[test]
fn traced_run() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    do_nothing_tools();
    let mut d = device("run");
    let o = LaunchOptions { stop_app: true, ..Default::default() };
    d.launch_app(APP, &o).unwrap();
    assert_eq!(d.screen_to_act_on().unwrap().elements.len(), 1);
    d.erase_text(1).unwrap();
    d.launch_app(APP, &o).unwrap();
    assert_eq!(d.screenshot().unwrap(), SHOT);
    assert_eq!(d.recognize_text().unwrap(), Some(vec![]));
    d.stop_app(APP).unwrap();
    drop(d);
    let mut again = device("run");
    again.launch_app(APP, &o).unwrap();
    let named = LaunchOptions { stop_app: false, clear_state: false, permissions: vec![("location".into(), "allow".into())], ..Default::default() };
    again.launch_app(APP, &named).unwrap();
}

#[test]
fn a_traced_run_says_where_its_time_and_its_grants_went() {
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(exe)
        .args(["traced_run", "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env("PRESTO_IOS_TRACE", "1")
        .output()
        .unwrap();
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{stdout}{stderr}");
    for want in [
        "    [ios] launched + read ",
        "    [ios]   settle: idle waits ",
        "    [ios]   rows: 1 settles; ",
        "    [ios] erase ",
        "com.apple.Preferences granted (note ",
        "com.apple.Preferences granted by this run",
        "com.apple.Preferences skipped (note matches; note ",
        "    [ios]   recognize: screenshot 1 ms, vision 2 ms, 0 lines",
        "; at exit com.apple.Preferences note still matches",
        "    [ios] exit: ",
        " simctl runs; default grants: ",
    ] {
        assert!(stdout.contains(want), "no {want:?} in:\n{stdout}");
    }
}

#[test]
fn an_untraced_run_prints_none_of_it() {
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(exe)
        .args(["traced_run", "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env_remove("PRESTO_IOS_TRACE")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(!stdout.contains("[ios]"), "{stdout}");
}
