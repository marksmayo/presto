//! `--platform web --device android` with Chrome, end to end on this machine, as a user runs it: adb
//! is a stand-in that records what it is asked, and forwards the browser's DevTools socket to a
//! desktop Chrome started here. Runs with PRESTO_WEB=1 and Chrome, on Unix; otherwise it passes
//! without running.

#![cfg(unix)]

use presto::chrome::{find_chrome, Browser};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;

/// `from`'s bytes to `to` until either end closes.
fn pass(mut from: impl Read, mut to: TcpStream) {
    let _ = std::io::copy(&mut from, &mut to);
    let _ = to.shutdown(std::net::Shutdown::Both);
}

/// The DevTools socket of a browser on a device, over the one at `ws_url`: a device's takes
/// `/devtools/browser`, a desktop's only with its own id after it. Its port.
fn device_socket(ws_url: &str) -> u16 {
    let (to, id) = ws_url.strip_prefix("ws://").unwrap().split_once('/').unwrap();
    let (to, id) = (to.to_string(), format!("/{id}"));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in l.incoming() {
            let Ok(s) = s else { return };
            let mut up = TcpStream::connect(&to).unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            up.write_all(first.replacen("/devtools/browser", &id, 1).as_bytes()).unwrap();
            let back = up.try_clone().unwrap();
            thread::spawn(move || pass(back, s));
            thread::spawn(move || pass(r, up));
        }
    });
    port
}

/// A page of a field, a button that says what was typed, and a list longer than the screen; its port.
fn page() -> u16 {
    const PAGE: &str = "<!doctype html><meta name=viewport content='width=device-width'><title>On a device</title>\
        <input id=name placeholder=Name><button onclick=\"document.getElementById('said').textContent = 'Hello ' + document.getElementById('name').value\">Greet</button>\
        <p id=said>Nobody yet</p><script>for (let i = 1; i <= 120; i++) document.write(`<div style='height:40px'>Row ${i}</div>`)</script>";
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            thread::spawn(move || {
                let _ = s.read(&mut [0u8; 4096]);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}", PAGE.len());
            });
        }
    });
    port
}

fn presto(sdk: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presto"))
        .args(["--platform", "web", "--device", "android:stand-in"])
        .args(args)
        .env("ANDROID_HOME", sdk)
        .env_remove("ANDROID_SDK_ROOT")
        .env_remove("PRESTO_ANDROID_BROWSER")
        // A port nothing answers on: the adb server is not asked, the script is.
        .env("ANDROID_ADB_SERVER_PORT", "1")
        .output()
        .unwrap()
}

#[test]
fn a_flow_runs_in_chrome_on_a_device_and_leaves_the_device_as_it_was() {
    if std::env::var_os("PRESTO_WEB").is_none() {
        return;
    }
    let chrome = Browser::launch(&find_chrome().expect("Chrome, for PRESTO_WEB"), true).unwrap();
    let forwarded = device_socket(&chrome.ws_url);
    let web = page();
    let d = tempfile::tempdir().unwrap();
    let (tools, log) = (d.path().join("platform-tools"), d.path().join("adb.log"));
    std::fs::create_dir(&tools).unwrap();
    let adb = tools.join("adb");
    std::fs::write(&adb, format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in\n  *'forward --remove'*) ;;\n  *' forward '*) echo {forwarded} ;;\n  *chrome-command-line*'am start'*) date +%s.%N ;;\nesac\n", log.display())).unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let flow = d.path().join("flow.yaml");
    std::fs::write(
        &flow,
        format!("url: http://127.0.0.1:{web}/\n---\n- launchApp\n- tapOn: Name\n- inputText: Ada\n- tapOn: Greet\n- assertVisible: Hello Ada\n- scrollUntilVisible:\n    element: Row 60\n- assertVisible: Row 60\n- swipe:\n    start: 50%, 40%\n    end: 50%, 80%\n- longPressOn: Row 5.*\n"),
    )
    .unwrap();

    let o = presto(d.path(), &["test", "--no-ansi", flow.to_str().unwrap()]);
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let calls = std::fs::read_to_string(&log).unwrap();
    assert_eq!(o.status.code(), Some(0), "{said}\nadb: {calls}");
    let asked = |what: &str| calls.lines().position(|l| l.contains(what)).unwrap_or_else(|| panic!("`{what}` not asked of adb: {calls}"));
    // Chrome started with presto's switches, its socket forwarded, and the page's port reversed.
    assert!(asked("am start -n com.android.chrome/") < asked("forward tcp:0 localabstract:chrome_devtools_remote"), "{calls}");
    assert!(calls.lines().all(|l| l.starts_with("-s stand-in ")), "{calls}");
    asked(&format!("reverse tcp:{web} tcp:{web}"));
    // Gone, the device is as it was found: no switches, no debug app, no reverse, no forward.
    asked("rm -f /data/local/tmp/chrome-command-line; am clear-debug-app");
    asked(&format!("reverse --remove tcp:{web}"));
    asked(&format!("forward --remove tcp:{forwarded}"));
}
