//! Starting an iOS agent through `xcodebuild`, against stand-ins: an `xcodebuild` on PATH that
//! only records the port it was given, and an agent that answers on that port. What it saves
//! for the next run is private to the user.

#![cfg(unix)]

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use presto::ios::IosDevice;

fn frame(c: &mut std::net::TcpStream) -> Option<serde_json::Value> {
    let mut len = [0u8; 4];
    c.read_exact(&mut len).ok()?;
    let mut body = vec![0u8; u32::from_be_bytes(len) as usize];
    c.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

#[test]
fn a_launched_agent_is_saved_for_the_next_run_readable_by_its_owner_only() {
    let dir = std::env::temp_dir().join(format!("presto-fake-xcodebuild-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let portfile = dir.join("port");
    let script = dir.join("xcodebuild");
    std::fs::write(&script, "#!/bin/sh\necho \"$TEST_RUNNER_PRESTO_PORT $TEST_RUNNER_PRESTO_TOKEN\" > \"$FAKE_PORTFILE\".tmp\nmv \"$FAKE_PORTFILE\".tmp \"$FAKE_PORTFILE\"\nexec sleep 5\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("FAKE_PORTFILE", &portfile);
    std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default()));
    let build = dir.join("agent.xctestrun");
    std::env::set_var("PRESTO_IOS_AGENT", &build);

    // The agent: listens on the port xcodebuild was given once the script has written it.
    let pf = portfile.clone();
    let agent = std::thread::spawn(move || {
        let (port, token) = loop {
            if let Ok(t) = std::fs::read_to_string(&pf) {
                let mut it = t.split_whitespace();
                break (it.next().unwrap().parse::<u16>().unwrap(), it.next().unwrap().to_string());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let listener = loop {
            if let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", port)) {
                break l;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let (mut c, _) = listener.accept().unwrap();
        assert_eq!(frame(&mut c).unwrap()["token"], token.as_str());
        while let Some(req) = frame(&mut c) {
            let r = if req["op"] == "info" { r#"{"ok":true,"width":390,"height":844}"# } else { r#"{"ok":true}"# };
            let mut out = (r.len() as u32).to_be_bytes().to_vec();
            out.extend_from_slice(r.as_bytes());
            if c.write_all(&out).is_err() {
                return token;
            }
        }
        token
    });

    let udid = format!("test-launch-{}", std::process::id());
    let state = std::env::temp_dir().join(format!("presto-ios-agent-{udid}.json"));
    let _ = std::fs::remove_file(&state);
    let d = IosDevice::connect(&udid).expect("an agent started through the stand-in xcodebuild");
    drop(d);
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&state).expect("the state file")).unwrap();
    assert_eq!(saved["token"].as_str().unwrap().len(), 32);
    assert_eq!(saved["build"], build.to_str().unwrap());
    let mode = std::fs::metadata(&state).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the saved token is the owner's alone");
    std::fs::remove_file(&state).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    drop(agent);
}
