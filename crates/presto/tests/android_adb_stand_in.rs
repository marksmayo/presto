//! The Android agent's start and the adb calls around it, against a fake adb server on a local
//! socket (ADB_SERVER_SOCKET) and a stand-in agent behind the forwarded port. No device.
//! The process's environment is set once, for every test in this binary.

use presto::adb_wire::AdbWire;
use presto::agent::{read_frame, write_frame};
use presto::android::{local_port_for, Adb, AndroidAgent};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;
use std::thread;

static DEVICES_ASKED: AtomicUsize = AtomicUsize::new(0);

fn request(s: &mut TcpStream) -> Option<String> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len).ok()?;
    let mut body = vec![0u8; usize::from_str_radix(std::str::from_utf8(&len).ok()?, 16).ok()?];
    s.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

/// One adb server for the whole binary. A shell on `serial-ok` is an agent saying it listens (as the real one does: `listening on <port> {display}`), on
/// `serial-bad` one that says something else and exits; the animations' own shell says nothing.
/// `host:devices` lists nothing the first time it is asked and an emulator after.
fn adb_server() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let port = serve_adb(|| if DEVICES_ASKED.fetch_add(1, Ordering::SeqCst) == 0 { "" } else { "emulator-5554\tdevice\nR58M\toffline\n" });
        std::env::set_var("ADB_SERVER_SOCKET", format!("tcp:127.0.0.1:{port}"));
        #[cfg(unix)]
        sdk::make_sdk();
    });
}

/// An adb server as `adb_server`'s, `devices` what it lists each time it is asked; its port.
fn serve_adb(devices: fn() -> &'static str) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { return };
            thread::spawn(move || {
                let mut serial = String::new();
                while let Some(body) = request(&mut s) {
                    if body == "host:devices" {
                        let list = devices();
                        let _ = s.write_all(format!("OKAY{:04x}{list}", list.len()).as_bytes());
                    } else if let Some(t) = body.strip_prefix("host:transport:") {
                        serial = t.to_string();
                        let _ = s.write_all(b"OKAY");
                    } else if let Some(script) = body.strip_prefix("shell:") {
                        let _ = s.write_all(b"OKAY");
                        if script.starts_with("l=$(cmd settings list global)") {
                            return;
                        }
                        // The start's first script stops a running agent (either kind) first; the one run
                        // after a push does not.
                        let first_start = script.contains("pidof presto-agent");
                        let said: &[u8] = match serial.as_str() {
                            "serial-ok" | "serial-ok-cli" => b"listening on 7999 token=0123456789abcdef0123456789abcdef {\"width\":1080,\"height\":2400,\"rotation\":0,\"sdk\":34}\n",
                            "serial-missing" if first_start => b"missing\n",
                            "serial-missing" => b"listening on 7999 token=0123456789abcdef0123456789abcdef {}\n",
                            _ => b"boom\n",
                        };
                        let _ = s.write_all(said);
                        if serial.starts_with("serial-ok") || (serial == "serial-missing" && !first_start) {
                            // The agent's shell stays until this end is let go.
                            let _ = s.read(&mut [0u8; 1]);
                        }
                        return;
                    } else if body == "sync:" {
                        let _ = s.write_all(b"OKAY");
                        // A push: SEND, DATA... and DONE, each with its length; answered OKAY.
                        loop {
                            let mut head = [0u8; 8];
                            if s.read_exact(&mut head).is_err() {
                                return;
                            }
                            let n = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
                            if &head[..4] == b"DONE" {
                                let _ = s.write_all(b"OKAY\0\0\0\0");
                                return;
                            }
                            let mut body = vec![0u8; n];
                            if s.read_exact(&mut body).is_err() {
                                return;
                            }
                        }
                    } else if body.contains(":forward:") {
                        let _ = s.write_all(b"OKAYOKAY");
                    } else {
                        let _ = s.write_all(b"OKAY");
                    }
                }
            });
        }
    });
    port
}

/// An agent listening where `serial`'s forward leads, answering every request OKAY.
fn stand_in_agent(serial: &str) {
    let l = TcpListener::bind(("127.0.0.1", local_port_for(serial))).unwrap();
    thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { return };
            thread::spawn(move || {
                let _hello = read_frame(&mut s);
                while let Ok(req) = read_frame(&mut s) {
                    if write_frame(&mut s, &json!({"ok": true, "echo": req["op"]})).is_err() {
                        return;
                    }
                }
            });
        }
    });
}

#[test]
fn an_agent_is_started_through_the_adb_server_and_answers() {
    adb_server();
    stand_in_agent("serial-ok");
    let mut agent = AndroidAgent::start_with(&Adb::new("serial-ok"), true).unwrap();
    let d = agent.display();
    assert_eq!((d.width, d.height, d.rotation, d.sdk), (1080, 2400, 0, 34));
    assert_eq!(agent.client().call(json!({"op": "ping"})).unwrap()["echo"], "ping");
    // A lost agent is replaced by a started one, on the same terms.
    agent.restart().unwrap();
    assert_eq!(agent.display().width, 1080);
    agent.client().ping().unwrap();
}

#[test]
fn an_agent_that_says_something_else_and_exits_is_reported_with_what_it_said() {
    adb_server();
    let e = AndroidAgent::start(&Adb::new("serial-bad")).err().expect("no agent").to_string();
    assert!(e.contains("the agent did not start: boom"), "{e}");
}

/// A server that answers the requests in `says` in turn, then `last` as raw bytes; the port.
fn one_shot(says: &'static [&'static [u8]], last: &'static [u8]) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        for answer in says {
            if request(&mut s).is_none() {
                return;
            }
            let _ = s.write_all(answer);
        }
        let _ = s.write_all(last);
        let _ = s.read(&mut [0u8; 1]);
    });
    port
}

#[test]
fn a_push_the_device_refuses_says_why() {
    let port = one_shot(&[b"OKAY", b"OKAY"], b"FAIL\x08\0\0\0no space");
    let e = AdbWire::at(port).push("S", b"jar", "/data/local/tmp/a.jar", 0o644).unwrap_err().to_string();
    assert!(e.contains("adb push: no space"), "{e}");
}

#[test]
fn a_push_answered_with_something_else_is_reported() {
    let port = one_shot(&[b"OKAY", b"OKAY"], b"WHAT\0\0\0\0");
    let e = AdbWire::at(port).push("S", b"jar", "/data/local/tmp/a.jar", 0o644).unwrap_err().to_string();
    assert!(e.contains("adb sync answered 'WHAT'"), "{e}");
}

#[test]
fn a_request_the_server_refuses_gives_its_reason_and_garbage_is_named() {
    let port = one_shot(&[], b"FAIL0009no device");
    let e = AdbWire::at(port).forward("S", 1, 2).unwrap_err().to_string();
    assert!(e.contains("adb: no device"), "{e}");
    let port = one_shot(&[], b"WHAT");
    let e = AdbWire::at(port).forward("S", 1, 2).unwrap_err().to_string();
    assert!(e.contains("adb server answered 'WHAT'"), "{e}");
}

#[test]
fn a_command_too_long_for_one_request_is_refused_before_it_is_sent() {
    let port = one_shot(&[b"OKAY"], b"");
    let e = AdbWire::at(port).shell("S", &"x".repeat(70_000)).unwrap_err().to_string();
    assert!(e.contains("adb request too long"), "{e}");
}

#[test]
fn every_maestro_permission_name_maps_to_its_android_permissions() {
    use presto::android::android_permissions;
    let want = [
        ("Location", 2),
        ("camera", 1),
        ("contacts", 2),
        ("phone", 2),
        ("microphone", 1),
        ("bluetooth", 2),
        ("storage", 5),
        ("medialibrary", 5),
        ("photos", 5),
        ("notifications", 1),
        ("sms", 3),
        ("calendar", 2),
        ("android.permission.NFC", 1),
        ("nonsense", 0),
    ];
    for (name, n) in want {
        assert_eq!(android_permissions(name).len(), n, "{name}");
    }
    assert_eq!(android_permissions("notifications"), ["android.permission.POST_NOTIFICATIONS"]);
}

#[cfg(unix)]
mod sdk {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn script(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// An SDK with an adb that prints 1 (and fails a command that says `failing`) and an emulator
    /// that lists two AVDs among its log lines; ANDROID_HOME names it for the whole process.
    pub fn make_sdk() {
        let home = std::env::temp_dir().join(format!("presto-sdk-{}", std::process::id()));
        script(&home.join("platform-tools/adb"), "case \"$*\" in *failing*) echo oops; exit 1;; *) echo 1;; esac");
        script(&home.join("emulator/emulator"), "[ \"$1\" = -list-avds ] && { echo 'INFO | storage ready'; echo Pixel_7; echo Tablet; }; exit 0");
        std::env::set_var("ANDROID_HOME", &home);
    }

    fn sdk() {
        adb_server();
    }

    #[test]
    fn adb_and_the_emulator_are_found_in_the_sdk_and_adb_reports_its_failures() {
        sdk();
        let adb = presto::android::adb_path();
        assert!(adb.ends_with("platform-tools/adb"), "{adb:?}");
        assert!(presto::android::emulator_path().ends_with("emulator/emulator"));
        let a = Adb::new("emulator-5554");
        assert_eq!(a.shell("getprop sys.boot_completed").unwrap().trim(), "1");
        let e = a.shell("failing").unwrap_err().to_string();
        assert_eq!(e, "adb shell failing failed: oops\n");
        // Not a command the adb server speaks: adb itself runs it.
        assert_eq!(a.call(&["get-state"]).unwrap().trim(), "1");
    }

    #[test]
    fn an_avd_that_is_not_there_is_named_with_the_ones_that_are() {
        sdk();
        let e = presto::android::start_emulator(Some("Nope"), std::time::Duration::from_secs(1)).unwrap_err().to_string();
        assert!(e.contains("no AVD named Nope") && e.contains("Pixel_7") && e.contains("Tablet"), "{e}");
    }

    /// The two tests that start an emulator count the server's answers to `host:devices`: one at a time.
    static EMULATOR: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn an_emulator_is_started_and_waited_for_until_it_has_booted() {
        let _one = EMULATOR.lock().unwrap_or_else(|e| e.into_inner());
        sdk();
        adb_server();
        // The first look at the devices (before the start) lists none; the next lists the emulator.
        DEVICES_ASKED.store(0, Ordering::SeqCst);
        let serial = presto::android::start_emulator(Some("Tablet"), std::time::Duration::from_secs(20)).unwrap();
        assert_eq!(serial, "emulator-5554");
    }

    #[test]
    fn an_emulator_that_never_shows_up_as_a_new_device_is_an_error_naming_the_wait() {
        let _one = EMULATOR.lock().unwrap_or_else(|e| e.into_inner());
        sdk();
        adb_server();
        // The emulator is already listed before the start: no device is new, whatever the wait.
        DEVICES_ASKED.store(1, Ordering::SeqCst);
        let e = presto::android::start_emulator(Some("Tablet"), std::time::Duration::from_millis(1)).unwrap_err().to_string();
        assert_eq!(e, "emulator Tablet did not boot within 0 s");
    }
}

#[test]
fn an_agent_missing_from_the_device_is_pushed_and_started_and_asked_for_a_display_it_did_not_give() {
    adb_server();
    stand_in_agent("serial-missing");
    let mut agent = AndroidAgent::start(&Adb::new("serial-missing")).unwrap();
    // The agent's listening line carried no display: it is asked for one (this stand-in's reply
    // has none either, so the display is the empty one).
    assert_eq!(agent.display().width, 0);
    agent.client().ping().unwrap();
}

#[cfg(unix)]
mod recording {
    use super::*;
    use presto::agent::AgentClient;
    use presto::android::Display;
    use presto::android_device::AndroidDevice;
    use presto::device::Device;

    fn device() -> AndroidDevice {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _hello = read_frame(&mut s);
            while let Ok(_req) = read_frame(&mut s) {
                if write_frame(&mut s, &json!({"ok": true, "code": 0, "out": ""})).is_err() {
                    return;
                }
            }
        });
        let client = AgentClient::connect(addr, "t").unwrap();
        AndroidDevice::stand_in(AndroidAgent::stand_in(client, Display { width: 1080, height: 2400, rotation: 0, sdk: 34 }))
    }

    #[test]
    fn a_recording_is_started_stopped_and_pulled_and_only_one_runs_at_a_time() {
        adb_server();
        let mut d = device();
        let e = d.stop_recording().unwrap_err().to_string();
        assert!(e.contains("no recording is running"), "{e}");
        let out = std::env::temp_dir().join(format!("presto-rec-{}.mp4", std::process::id()));
        d.start_recording(&out).unwrap();
        let e = d.start_recording(&out).unwrap_err().to_string();
        assert!(e.contains("a recording is already running"), "{e}");
        d.stop_recording().unwrap();
        // Stopped: another may start.
        d.start_recording(&out).unwrap();
        d.stop_recording().unwrap();
    }
}

/// An agent for `serial` as the command line meets it: a screen of a heading, a button with an id
/// and a box that says nothing, and a screenshot's bytes, with their length, after its reply.
fn stand_in_screen(serial: &str) {
    let l = TcpListener::bind(("127.0.0.1", local_port_for(serial))).unwrap();
    thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { return };
            thread::spawn(move || {
                let _hello = read_frame(&mut s);
                while let Ok(req) = read_frame(&mut s) {
                    let sent = match req["op"].as_str() {
                        Some("screenshot") => write_frame(&mut s, &json!({"ok": true, "blob": 3})).is_ok() && s.write_all(b"\0\0\0\x03png").is_ok(),
                        Some("screen") => write_frame(
                            &mut s,
                            &json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": 1}], "nodes": [
                                {"d": 0, "w": 0, "b": [0, 0, 1080, 2400], "f": 34, "k": "android.widget.FrameLayout"},
                                {"d": 1, "w": 0, "b": [0, 100, 1080, 200], "f": 34, "k": "android.widget.TextView", "t": "Welcome"},
                                {"d": 1, "w": 0, "b": [40, 300, 440, 400], "f": 35, "k": "android.widget.Button", "t": "Sign in", "i": "com.app:id/sign_in"}
                            ]}),
                        )
                        .is_ok(),
                        _ => write_frame(&mut s, &json!({"ok": true})).is_ok(),
                    };
                    if !sent {
                        return;
                    }
                }
            });
        }
    });
}

/// The commands that look at a device, run as a user runs them.
#[test]
fn the_command_line_shows_a_devices_screen_saves_its_screenshot_and_times_its_agent() {
    let adb = serve_adb(|| "serial-ok-cli\tdevice\n");
    stand_in_screen("serial-ok-cli");
    let run = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_presto")).args(["--device", "serial-ok-cli"]).args(args).env("ADB_SERVER_SOCKET", format!("tcp:127.0.0.1:{adb}")).output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert_eq!(o.status.code(), Some(0), "{args:?}: {said}");
        said
    };

    let shown = run(&["hierarchy"]);
    assert!(shown.contains("TextView [0,100 1080x100] \"Welcome\""), "{shown}");
    assert!(shown.contains("Button [40,300 400x100] \"Sign in\" #sign_in"), "{shown}");
    assert!(run(&["hierarchy", "--all"]).contains("FrameLayout [0,0 1080x2400]"));

    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("screen.png");
    let said = run(&["screenshot", png.to_str().unwrap()]);
    assert_eq!(std::fs::read(&png).unwrap(), b"png");
    assert!(said.contains("screen.png"), "{said}");

    let timed = run(&["latency", "--count", "3"]);
    assert!(timed.contains("serial-ok-cli, 3 round trips each:"), "{timed}");
    for op in ["ping", "screen", "screenshot"] {
        assert!(timed.lines().any(|l| l.split_whitespace().next() == Some(op) && l.contains("p50") && l.contains("p95")), "{op}: {timed}");
    }
}
