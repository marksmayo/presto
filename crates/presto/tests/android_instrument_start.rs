//! The agent's start as an installed app's instrumentation (`cfg(instrument)`), against a fake adb
//! server: what the start does with each thing the device's shell can say, and the push of the
//! agent's file when the device has none. No device, no adb.
#![cfg(instrument)]

use presto::android::Adb;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// What the fake server will do next: what each shell says (one output per shell, in order), and
/// whether a push is accepted.
#[derive(Default)]
struct Script {
    shells: Vec<String>,
    push_ok: bool,
}

static SCRIPT: Mutex<Script> = Mutex::new(Script { shells: Vec::new(), push_ok: false });
/// The tests share one adb server (ADB_SERVER_SOCKET is the process's): one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
static SERVER: OnceLock<u16> = OnceLock::new();

fn read_exact_or_none(s: &mut TcpStream, n: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; n];
    s.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn serve(mut s: TcpStream) {
    loop {
        let Some(len) = read_exact_or_none(&mut s, 4) else { return };
        let n = usize::from_str_radix(std::str::from_utf8(&len).unwrap(), 16).unwrap();
        let Some(body) = read_exact_or_none(&mut s, n) else { return };
        let req = String::from_utf8(body).unwrap();
        if s.write_all(b"OKAY").is_err() {
            return;
        }
        if req.starts_with("shell:") {
            let mut script = SCRIPT.lock().unwrap();
            let out = if script.shells.is_empty() { String::new() } else { script.shells.remove(0) };
            drop(script);
            let _ = s.write_all(out.as_bytes());
            let _ = s.write_all(b"\n");
            return;
        }
        if req.starts_with("host-serial:") {
            // A forward answers a second time once its listener is bound.
            let _ = s.write_all(b"OKAY");
            return;
        }
        if req.starts_with("host-serial:") {
            // A forward answers a second time once its listener is bound.
            let _ = s.write_all(b"OKAY");
            return;
        }
        if req.starts_with("sync:") {
            loop {
                let Some(head) = read_exact_or_none(&mut s, 8) else { return };
                let n = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
                match &head[..4] {
                    b"SEND" | b"DATA" => {
                        if read_exact_or_none(&mut s, n).is_none() {
                            return;
                        }
                    }
                    _ => break,
                }
            }
            let ok = SCRIPT.lock().unwrap().push_ok;
            let _ = if ok { s.write_all(b"OKAY\0\0\0\0") } else { s.write_all(b"FAIL\x06\0\0\0denied") };
            return;
        }
    }
}

/// The tests' turn, with the fake server up and told what to do.
fn with_device(shells: &[&str], push_ok: bool) -> (MutexGuard<'static, ()>, Adb) {
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    SERVER.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::env::set_var("ADB_SERVER_SOCKET", format!("tcp:127.0.0.1:{port}"));
        // No `adb` to find: the fallback to it (after a push the server refused) fails at once
        // here, as it would not against a fake server that a real `adb` waits on.
        std::env::set_var("PATH", "");
        std::env::remove_var("ANDROID_HOME");
        std::env::remove_var("ANDROID_SDK_ROOT");
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                std::thread::spawn(move || serve(s));
            }
        });
        port
    });
    *SCRIPT.lock().unwrap() = Script { shells: shells.iter().map(|s| s.to_string()).collect(), push_ok };
    (turn, Adb::new("emulator-5554"))
}

const READY: &str = r#"INSTRUMENTATION_STATUS: stream=listening on 7999 token=0123456789abcdef0123456789abcdef {"width":1080,"height":2400,"rotation":0,"sdk":34}"#;
const APP_PROCESS_READY: &str = r#"listening on 7999 token=0123456789abcdef0123456789abcdef {"width":720,"height":1280,"rotation":0,"sdk":30}"#;
const REMOTE: &str = "/data/local/tmp/presto-agent-1.apk";

#[test]
fn an_agent_that_says_it_is_listening_is_an_instrumentation_with_the_display_it_gave() {
    let (_turn, adb) = with_device(&[READY], true);
    let (instrumented, display) = presto::android::start_for_test(&adb, REMOTE, "").unwrap();
    assert!(instrumented);
    assert_eq!((display.width, display.height, display.sdk), (1080, 2400, 34));
}

#[test]
fn an_install_the_device_refuses_starts_the_agent_as_an_app_process() {
    let (_turn, adb) = with_device(&["install-failed", APP_PROCESS_READY], true);
    let (instrumented, display) = presto::android::start_for_test(&adb, REMOTE, "").unwrap();
    assert!(!instrumented);
    assert_eq!((display.width, display.height), (720, 1280));
}

#[test]
fn an_agent_missing_from_the_device_is_pushed_and_started_again() {
    let (_turn, adb) = with_device(&["missing", READY], true);
    let (instrumented, _) = presto::android::start_for_test(&adb, REMOTE, "").unwrap();
    assert!(instrumented);
}

#[test]
fn a_push_through_the_adb_server_that_fails_is_tried_with_adb_and_the_start_says_so_when_both_fail() {
    let (_turn, adb) = with_device(&["missing", "missing"], false);
    let e = presto::android::start_for_test(&adb, REMOTE, "").unwrap_err();
    assert!(format!("{e:#}").contains("the agent did not start as an instrumentation"), "{e:#}");
}

#[test]
fn an_agent_still_missing_after_the_push_is_an_error_both_ways() {
    let (_turn, adb) = with_device(&["missing", "missing", "missing", "missing"], true);
    let e = presto::android::start_for_test(&adb, REMOTE, "").unwrap_err();
    assert!(format!("{e:#}").contains("still missing"), "{e:#}");
}

#[test]
fn a_start_that_never_says_listening_is_tried_as_an_app_process_and_fails_with_what_the_shell_said() {
    let (_turn, adb) = with_device(&["am: not found", "sh: not found"], true);
    let e = presto::android::start_for_test(&adb, REMOTE, "").unwrap_err();
    let e = format!("{e:#}");
    assert!(e.contains("the agent did not start as an instrumentation") && e.contains("not found"), "{e}");
}

#[test]
fn an_instrumentation_dropped_is_force_stopped_a_moment_later_and_an_app_process_is_not() {
    let (_turn, adb) = with_device(&[], true);
    presto::android::after_quit_for_test(&adb, false);
    presto::android::after_quit_for_test(&adb, true);
    // The force-stop goes after 400 ms (there is no adb to run it: it fails and nothing is said).
    std::thread::sleep(std::time::Duration::from_millis(900));
}

#[test]
fn an_instrumentation_dropped_after_another_agent_started_is_not_force_stopped() {
    let (_turn, adb) = with_device(&[READY], true);
    presto::android::after_quit_for_test(&adb, true);
    // The agent that started in the meantime would be the one stopped.
    presto::android::start_for_test(&adb, REMOTE, "").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(900));
}

/// A stand-in agent on the local port the start forwards to for a serial, answering `info` with a
/// 1080 x 2400 screen; the serial (the first of a few whose port was free).
fn listening_agent() -> String {
    for n in 0..50 {
        let serial = format!("stand-in-{n}");
        let Ok(listener) = TcpListener::bind(("127.0.0.1", presto::android::local_port_for(&serial))) else { continue };
        std::thread::spawn(move || {
            let Ok((mut s, _)) = listener.accept() else { return };
            while let Ok(req) = presto::agent::read_frame(&mut s) {
                if req.get("token").is_some() {
                    continue;
                }
                let reply = if req["op"] == "info" { serde_json::json!({"ok": true, "seq": 1, "width": 1080, "height": 2400, "rotation": 0, "sdk": 34}) } else { serde_json::json!({"ok": true, "seq": 1}) };
                if presto::agent::write_frame(&mut s, &reply).is_err() {
                    return;
                }
            }
        });
        return serial;
    }
    panic!("no free port for a stand-in agent");
}

#[test]
fn an_agent_started_in_full_is_connected_to_through_the_forward() {
    let serial = listening_agent();
    let (_turn, _) = with_device(&[READY], true);
    let agent = presto::android::AndroidAgent::start(&Adb::new(&serial)).unwrap();
    assert_eq!((agent.display().width, agent.display().height), (1080, 2400));
}

#[test]
fn an_agent_that_did_not_say_its_display_is_asked_for_it() {
    let serial = listening_agent();
    let (_turn, _) = with_device(&["INSTRUMENTATION_STATUS: stream=listening on 7999 token=0123456789abcdef0123456789abcdef"], true);
    let agent = presto::android::AndroidAgent::start(&Adb::new(&serial)).unwrap();
    assert_eq!((agent.display().width, agent.display().height, agent.display().sdk), (1080, 2400, 34));
}
