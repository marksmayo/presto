//! The `presto` command line's wiring (main.rs), run as a user runs it: what each command
//! prints and exits with when there is no device, no session, a stand-in session or a missing
//! file. The device paths themselves are the device tests'.

use std::io::{BufRead, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;

fn run(args: &[&str], envs: &[(&str, &Path)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_presto"));
    c.args(args);
    for (k, v) in envs {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A session server that answers each request line with `reply` (a JSON line) and hands back
/// the requests it got when `n` have been answered.
fn fake_session(reply: &'static str, n: usize) -> (u16, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let h = thread::spawn(move || {
        let mut got = Vec::new();
        for _ in 0..n {
            let (mut s, _) = listener.accept().unwrap();
            let mut line = String::new();
            std::io::BufReader::new(&s).read_line(&mut line).unwrap();
            got.push(line.trim().to_string());
            writeln!(s, "{reply}").unwrap();
        }
        got
    });
    (port, h)
}

fn state_file(dir: &Path, port: u16) -> std::path::PathBuf {
    let f = dir.join("session.json");
    std::fs::write(&f, format!("{{\"port\":{port},\"token\":\"tok\"}}")).unwrap();
    f
}

// ---- session commands against a stand-in session ----

#[test]
fn every_session_command_says_so_when_no_session_is_running() {
    let d = tempfile::tempdir().unwrap();
    let state = d.path().join("none.json");
    let out = d.path().join("out.yaml");
    for args in [vec!["look"], vec!["do", "back"], vec!["session", "stop"], vec!["session", "log"], vec!["session", "clear"], vec!["session", "save", out.to_str().unwrap()]] {
        let o = run(&args, &[("PRESTO_SESSION_FILE", &state)]);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o));
        assert!(text(&o).contains("no session is running"), "{args:?}: {}", text(&o));
    }
    assert!(!out.exists(), "nothing is saved without a session");
}

#[test]
fn a_session_file_that_is_not_json_is_no_session() {
    let d = tempfile::tempdir().unwrap();
    let state = d.path().join("session.json");
    std::fs::write(&state, "not json").unwrap();
    let o = run(&["look"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("no session is running"), "{}", text(&o));
}

#[test]
fn a_session_that_ended_is_said_so_and_its_file_removed() {
    // The port is one nobody listens on any more.
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["look"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("it ended"), "{}", text(&o));
    assert!(!state.exists(), "the stale session file is removed");
}

#[test]
fn look_prints_the_sessions_text_and_exits_with_its_code() {
    let (port, server) = fake_session(r#"{"code":0,"text":"Settings\nWi-Fi"}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["look", "--all"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "Settings\nWi-Fi");
    let req: serde_json::Value = serde_json::from_str(&server.join().unwrap()[0]).unwrap();
    assert_eq!((req["op"].as_str(), req["all"].as_bool(), req["token"].as_str()), (Some("look"), Some(true), Some("tok")));
}

#[test]
fn do_sends_its_commands_and_a_failed_one_exits_one() {
    let (port, server) = fake_session(r#"{"code":1,"text":"✗ tapOn: Nope"}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["do", "launchApp", "tapOn: Nope"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("✗ tapOn: Nope"), "{}", text(&o));
    let req: serde_json::Value = serde_json::from_str(&server.join().unwrap()[0]).unwrap();
    assert_eq!(req["op"], "do");
    assert_eq!(req["commands"], serde_json::json!(["launchApp", "tapOn: Nope"]));
}

#[test]
fn a_reply_with_no_text_prints_nothing() {
    let (port, _server) = fake_session(r#"{"code":0,"text":""}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["session", "clear"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty(), "{}", text(&o));
}

#[test]
fn a_session_that_closes_without_an_answer_is_said_so() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        // The request is read, then the connection closes with no reply.
        let (s, _) = listener.accept().unwrap();
        let mut line = String::new();
        std::io::BufReader::new(&s).read_line(&mut line).unwrap();
        drop(s);
    });
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["session", "log"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("ended without an answer"), "{}", text(&o));
}

#[test]
fn session_save_writes_the_flow_the_session_recorded_into_a_new_folder() {
    let (port, _server) = fake_session(r#"{"code":0,"text":"appId: a\n---\n- back\n"}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let path = d.path().join("deep").join("er").join("flow.yaml");
    let o = run(&["session", "save", path.to_str().unwrap()], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("saved"), "{}", text(&o));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "appId: a\n---\n- back\n");
}

#[test]
fn session_save_of_a_refused_flow_is_an_error_naming_why() {
    let (port, _server) = fake_session(r#"{"code":1,"text":"nothing recorded yet"}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let path = d.path().join("flow.yaml");
    let o = run(&["session", "save", path.to_str().unwrap()], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("nothing recorded yet"), "{}", text(&o));
    assert!(!path.exists());
}

#[test]
fn a_session_cannot_start_over_one_that_answers() {
    let (port, _server) = fake_session(r#"{"code":0,"text":""}"#, 1);
    let d = tempfile::tempdir().unwrap();
    let state = state_file(d.path(), port);
    let o = run(&["session", "start", "--app", "com.example"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("a session is already running"), "{}", text(&o));
    assert!(state.exists(), "the running session's file is left alone");
}

#[test]
fn a_session_that_cannot_find_its_device_fails_to_start_and_says_why() {
    // On the web the device is a browser path that is not there: the serving process ends at
    // once and its message is what `session start` reports (the log holds it).
    let d = tempfile::tempdir().unwrap();
    let state = d.path().join("session.json");
    let o = run(&["--platform", "web", "--device", "/no/such/browser", "--headed", "session", "start", "--app", "http://127.0.0.1:9/"], &[("PRESTO_SESSION_FILE", &state)]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("the session did not start") && t.contains("no browser at /no/such/browser"), "{t}");
    assert!(!state.exists());
}

// a5350936: the process that serves a session was started without --headed, and showed no window.
#[cfg(unix)]
#[test]
fn a_session_shows_its_browser_when_asked_to_and_hides_it_when_not() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    // A stand-in browser that notes how it was started, and ends.
    let (chrome, asked) = (d.path().join("chrome"), d.path().join("asked"));
    std::fs::write(&chrome, format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 1\n", asked.display())).unwrap();
    std::fs::set_permissions(&chrome, std::fs::Permissions::from_mode(0o755)).unwrap();
    let state = d.path().join("session.json");
    let start = |more: &[&str]| {
        let _ = std::fs::remove_file(&asked);
        let mut args = vec!["--platform", "web", "--device", chrome.to_str().unwrap()];
        args.extend(more);
        args.extend(["session", "start", "--app", "http://127.0.0.1:9/"]);
        let o = run(&args, &[("PRESTO_SESSION_FILE", &state)]);
        std::fs::read_to_string(&asked).unwrap_or_else(|e| panic!("the browser was not started ({e}): {}", text(&o)))
    };
    assert!(start(&[]).contains("--headless"));
    assert!(!start(&["--headed"]).contains("--headless"));
}

#[cfg(unix)]
#[test]
fn a_session_log_is_private_and_never_written_through_a_planted_link() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let state = d.path().join("session.json");
    let victim = d.path().join("victim");
    std::fs::write(&victim, "precious").unwrap();
    let log = state.with_extension("log");
    std::os::unix::fs::symlink(&victim, &log).unwrap();
    let o = run(&["--platform", "web", "--device", "/no/such/browser", "--headed", "session", "start", "--app", "http://127.0.0.1:9/"], &[("PRESTO_SESSION_FILE", &state)]);
    assert!(text(&o).contains("no browser at /no/such/browser"), "{}", text(&o));
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious", "the link was not followed");
    assert!(!std::fs::symlink_metadata(&log).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::metadata(&log).unwrap().permissions().mode() & 0o777, 0o600);
}

// ---- commands that stop before they need a device ----

#[test]
fn skills_without_a_home_folder_asks_for_a_dir() {
    let o = Command::new(env!("CARGO_BIN_EXE_presto")).arg("skills").env_remove("HOME").env_remove("USERPROFILE").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("no home folder: give --dir"), "{}", text(&o));
}

#[test]
fn latency_is_for_android_only() {
    for platform in ["web", "ios"] {
        let o = run(&["--platform", platform, "latency"], &[]);
        assert_eq!(o.status.code(), Some(2), "{platform}");
        assert!(text(&o).contains(&format!("does not run on {platform} yet")), "{}", text(&o));
    }
}

#[test]
fn a_web_browser_that_is_not_there_is_refused_with_the_choices() {
    let d = tempfile::tempdir().unwrap();
    let flow = d.path().join("f.yaml");
    std::fs::write(&flow, "url: http://127.0.0.1:9/\n---\n- launchApp\n").unwrap();
    let o = run(&["--platform", "web", "--device", "/no/such/browser", "test", flow.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("no browser at /no/such/browser") && text(&o).contains("firefox, safari"), "{}", text(&o));
}

#[test]
fn more_browsers_asked_for_than_named_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.yaml");
    let b = d.path().join("b.yaml");
    std::fs::write(&a, "url: http://127.0.0.1:9/\n---\n- launchApp\n").unwrap();
    std::fs::write(&b, "url: http://127.0.0.1:9/\n---\n- launchApp\n").unwrap();
    let o = run(&["--platform", "web", "--device", "chrome", "test", a.to_str().unwrap(), b.to_str().unwrap(), "--shard-split", "2"], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("2 browsers were asked for, 1 are named"), "{}", text(&o));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn ios_needs_macos_and_says_so_for_the_commands_that_connect() {
    for args in [vec!["screenshot", "x.png"], vec!["hierarchy"]] {
        let mut a = vec!["--platform", "ios"];
        a.extend(args);
        let o = run(&a, &[]);
        assert_eq!(o.status.code(), Some(2), "{a:?}");
        assert!(text(&o).contains("iOS simulators need macOS"), "{a:?}: {}", text(&o));
    }
}

/// `--platform ios devices` asks for simulators, not adb: with no adb in reach it must still
/// say what iOS needs, not fall through to the Android listing.
#[cfg(not(target_os = "macos"))]
#[test]
fn ios_devices_lists_simulators_not_android_devices() {
    let empty = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_presto"))
        .args(["--platform", "ios", "devices"])
        .env_remove("ANDROID_HOME")
        .env_remove("ANDROID_SDK_ROOT")
        .env("PATH", empty.path())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("iOS simulators need macOS"), "{}", text(&o));
}

#[test]
fn test_without_paths_or_with_unsupported_options_says_which() {
    let o = run(&["test"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("give flow files or folders to run"), "{}", text(&o));
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let o = run(&["test", f.to_str().unwrap(), "--analyze"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("--analyze"), "{}", text(&o));
    let o = run(&["test", f.to_str().unwrap(), "--app-file", d.path().join("no.apk").to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("--app-file") && text(&o).contains("no such file"), "{}", text(&o));
    let o = run(&["test", f.to_str().unwrap(), "-e", "NOEQUALS"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("-e takes KEY=VALUE, not NOEQUALS"), "{}", text(&o));
}

#[test]
fn tags_that_leave_no_flow_are_an_error() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.yaml"), "appId: a\ntags: [smoke]\n---\n- back\n").unwrap();
    let o = run(&["test", d.path().to_str().unwrap(), "--include-tags", "nightly"], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("no flows to run"), "{}", text(&o));
}

// ---- lint ----

#[test]
fn lint_without_paths_or_with_a_missing_path_is_an_error() {
    let o = run(&["lint"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("give flow files or folders to check"), "{}", text(&o));
    let d = tempfile::tempdir().unwrap();
    let o = run(&["lint", d.path().join("gone.yaml").to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("does not exist"), "{}", text(&o));
}

#[test]
fn lint_finds_a_flow_that_runs_itself_and_files_that_are_not_there() {
    let d = tempfile::tempdir().unwrap();
    let looped = d.path().join("looped.yaml");
    std::fs::write(&looped, "appId: a\n---\n- runFlow: looped.yaml\n").unwrap();
    let o = run(&["lint", looped.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("runFlow calls itself in a loop"), "{}", text(&o));
    assert!(text(&o).contains("1 problem in 1 flows"), "{}", text(&o));

    let missing = d.path().join("missing.yaml");
    std::fs::write(
        &missing,
        "appId: a\n---\n- runScript: gone.js\n- repeat:\n    times: 2\n    commands:\n      - runFlow: nested-gone.yaml\n- retry:\n    maxRetries: 2\n    file: retry-gone.yaml\n- runFlow:\n    when:\n      visible: x\n    commands:\n      - runScript: inner-gone.js\n",
    )
    .unwrap();
    let o = run(&["lint", missing.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let t = text(&o);
    for gone in ["runScript gone.js", "runFlow nested-gone.yaml", "runFlow retry-gone.yaml", "runScript inner-gone.js"] {
        assert!(t.contains(gone), "{gone} in {t}");
    }
    assert!(t.contains("4 problems in 1 flows"), "{t}");
}

#[test]
fn lint_does_not_look_for_files_named_by_a_variable() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- runFlow: ${SUB}.yaml\n").unwrap();
    let o = run(&["lint", f.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("1 flows OK"), "{}", text(&o));
}

#[test]
fn lint_names_a_sub_flow_that_does_not_parse() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("sub.yaml"), "appId: a\n---\n- notACommand: 1\n").unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- runFlow: sub.yaml\n").unwrap();
    let o = run(&["lint", f.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("notACommand"), "{}", text(&o));
}

// ---- an adb stand-in: the Android paths that only ask `adb version` and `adb devices` ----

/// A folder shaped like an Android SDK whose adb answers `version` and `devices` as scripted.
#[cfg(unix)]
fn fake_sdk(devices: &[&str]) -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let tools = d.path().join("platform-tools");
    std::fs::create_dir_all(&tools).unwrap();
    let list: String = devices.iter().map(|s| format!("{s}\tdevice\n")).collect();
    let script = format!("#!/bin/sh\ncase \"$1\" in\n  version) echo 'Android Debug Bridge version 1.0.41';;\n  devices) printf 'List of devices attached\\n{}\\n';;\n  *) exit 1;;\nesac\n", list.replace('\n', "\\n").trim_end_matches("\\n"));
    let adb = tools.join("adb");
    std::fs::write(&adb, script).unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    d
}

#[cfg(unix)]
fn with_sdk(sdk: &tempfile::TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presto"))
        .args(args)
        .env("ANDROID_HOME", sdk.path())
        .env_remove("ANDROID_SDK_ROOT")
        // A port nothing answers on: the adb server is not asked, the script is.
        .env("ANDROID_ADB_SERVER_PORT", "1")
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn devices_lists_what_adb_lists() {
    let sdk = fake_sdk(&["emu-1", "emu-2"]);
    let o = with_sdk(&sdk, &["devices"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout).lines().collect::<Vec<_>>(), ["emu-1", "emu-2"]);
}

#[cfg(unix)]
#[test]
fn doctor_reports_adb_and_the_devices_it_finds() {
    let sdk = fake_sdk(&["emu-1"]);
    let o = with_sdk(&sdk, &["doctor"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(t.contains("✓ adb 1.0.41") && t.contains("✓ devices: emu-1"), "{t}");
}

#[cfg(unix)]
#[test]
fn doctor_says_when_no_device_is_connected_but_adb_is_fine() {
    let sdk = fake_sdk(&[]);
    let o = with_sdk(&sdk, &["doctor"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(t.contains("✗ devices: none connected"), "{t}");
}

#[cfg(unix)]
#[test]
fn doctor_fails_when_adb_and_curl_are_not_found() {
    let empty = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_presto"))
        .arg("doctor")
        .env("PATH", empty.path())
        .env_remove("ANDROID_HOME")
        .env_remove("ANDROID_SDK_ROOT")
        .env("ANDROID_ADB_SERVER_PORT", "1")
        .output()
        .unwrap();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("✗ adb: not found") && t.contains("✗ curl: not found"), "{t}");
}

#[cfg(unix)]
#[test]
fn a_device_that_is_not_connected_is_named_with_the_ones_that_are() {
    let sdk = fake_sdk(&["emu-1"]);
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let o = with_sdk(&sdk, &["--device", "emu-9", "test", f.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("device emu-9 is not connected (adb devices: emu-1)"), "{}", text(&o));
}

#[cfg(unix)]
#[test]
fn no_device_at_all_is_said_so() {
    let sdk = fake_sdk(&[]);
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let o = with_sdk(&sdk, &["test", f.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("no Android device is connected"), "{}", text(&o));
}

#[cfg(unix)]
#[test]
fn more_shards_than_devices_is_refused_with_the_counts() {
    let sdk = fake_sdk(&["emu-1"]);
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let o = with_sdk(&sdk, &["test", f.to_str().unwrap(), "--shard-all", "2"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("2 devices were asked for, 1 are connected"), "{}", text(&o));
}

// ---- more of the wiring that needs no device ----

#[test]
fn skills_with_no_dir_installs_under_the_home_folders_claude_skills() {
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_presto")).arg("skills").env("HOME", home.path()).env("USERPROFILE", home.path()).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let file = home.path().join(".claude").join("skills").join("presto").join("SKILL.md");
    assert!(text(&o).contains("installed") && text(&o).contains("SKILL.md"), "{}", text(&o));
    let printed = run(&["skills", "--print"], &[]);
    assert!(!printed.stdout.is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), printed.stdout, "the installed skill is the one --print shows");
}

#[test]
fn web_devices_names_chrome_and_where_it_is() {
    let chrome = Path::new("/some/where/chrome");
    let o = run(&["--platform", "web", "devices"], &[("PRESTO_CHROME", chrome)]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), format!("chrome ({})", chrome.display()));
}

#[test]
fn web_doctor_reports_the_chrome_it_finds() {
    let chrome = Path::new("/some/where/chrome");
    let o = run(&["--platform", "web", "doctor"], &[("PRESTO_CHROME", chrome)]);
    // curl's line varies by machine and does not decide the status; Chrome's does.
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains(&format!("✓ Chrome: {}", chrome.display())), "{}", text(&o));
}

#[test]
fn an_env_file_line_that_is_not_key_value_is_named() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let env = d.path().join("bad.env");
    std::fs::write(&env, "FINE=1\nNOEQUALS\n").unwrap();
    let o = run(&["test", f.to_str().unwrap(), "--env-file", env.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("--env-file") && text(&o).contains("line 2: expected KEY=VALUE, found 'NOEQUALS'"), "{}", text(&o));
}

#[test]
fn an_app_file_on_the_web_is_refused_because_a_flows_url_is_its_app() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let apk = d.path().join("app.apk");
    std::fs::write(&apk, "x").unwrap();
    let o = run(&["--platform", "web", "test", f.to_str().unwrap(), "--app-file", apk.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("--app-file installs an app on a phone; on the web a flow's url: is its app"), "{}", text(&o));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn ios_simulators_named_are_asked_for_and_without_macos_that_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let o = run(&["--platform", "ios", "--device", "SIM-1,SIM-2", "test", f.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("iOS simulators need macOS"), "{}", text(&o));
}

/// `presto mcp` given `lines` on stdin: the replies it wrote, one JSON value each.
fn mcp_replies(args: &[&str], envs: &[(&str, &Path)], lines: &[&str]) -> Vec<serde_json::Value> {
    mcp_replies_with(args, &[], envs, lines)
}

/// The same, with `mcp_args` (like `--allow-control`) after `mcp`.
fn mcp_replies_with(args: &[&str], mcp_args: &[&str], envs: &[(&str, &Path)], lines: &[&str]) -> Vec<serde_json::Value> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_presto"));
    c.args(args).arg("mcp").args(mcp_args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
    for (k, v) in envs {
        c.env(k, v);
    }
    let mut child = c.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for l in lines {
        writeln!(stdin, "{l}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

const LOOK: &str = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"look","arguments":{}}}"#;

#[test]
fn mcp_lists_no_run_tool_unless_allow_control_is_given() {
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let names = |args: &[&str]| -> Vec<String> {
        let r = mcp_replies_with(&[], args, &[], &[list]);
        r[0]["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(names(&[]), ["look", "screenshot", "console", "network"]);
    assert_eq!(names(&["--allow-control"]), ["look", "screenshot", "console", "network", "open", "tap", "type", "run", "save"]);
}

#[test]
fn mcp_skips_blank_lines_between_requests() {
    let r = mcp_replies(&[], &[], &["", "   ", r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, ""]);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0]["id"], 1);
}

#[test]
fn mcps_look_on_a_browser_that_is_not_there_is_a_tool_error_naming_it() {
    let r = mcp_replies(&["--platform", "web", "--device", "/no/such/browser"], &[], &[LOOK]);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0]["result"]["isError"], true, "{r:?}");
    assert!(r[0]["result"]["content"][0]["text"].as_str().unwrap().contains("/no/such/browser"), "{r:?}");
}

#[cfg(unix)]
#[test]
fn mcps_look_with_no_android_device_connected_says_so() {
    let sdk = fake_sdk(&[]);
    let r = mcp_replies(&[], &[("ANDROID_HOME", sdk.path()), ("ANDROID_ADB_SERVER_PORT", Path::new("1"))], &[LOOK]);
    assert_eq!(r[0]["result"]["isError"], true, "{r:?}");
    assert!(r[0]["result"]["content"][0]["text"].as_str().unwrap().contains("no Android device is connected"), "{r:?}");
}

#[cfg(unix)]
#[test]
fn a_failing_app_file_install_is_named_and_stops_before_any_flow_runs() {
    use std::os::unix::fs::PermissionsExt;
    let sdk = tempfile::tempdir().unwrap();
    let tools = sdk.path().join("platform-tools");
    std::fs::create_dir_all(&tools).unwrap();
    let log = sdk.path().join("calls.log");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$*\" in\n  devices) printf 'List of devices attached\\nemu-1\\tdevice\\n';;\n  *\" install \"*) echo 'Failure [INSTALL_FAILED_OLDER_SDK]' >&2; exit 1;;\n  *) exit 1;;\nesac\n",
        log.display()
    );
    let adb = tools.join("adb");
    std::fs::write(&adb, script).unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.yaml");
    std::fs::write(&f, "appId: a\n---\n- back\n").unwrap();
    let apk = d.path().join("app.apk");
    std::fs::write(&apk, "x").unwrap();
    let o = with_sdk(&sdk, &["test", f.to_str().unwrap(), "--app-file", apk.to_str().unwrap()]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(t.contains("--app-file") && t.contains("INSTALL_FAILED_OLDER_SDK"), "{t}");
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(calls.contains(&format!("-s emu-1 install -r -t {}", apk.display())), "{calls}");
}

/// adb's `devices` starts its server, a daemon that keeps the pipes it inherited open: doctor
/// must not wait for it (on Windows a release smoke test hung for hours on exactly this).
#[cfg(unix)]
#[test]
fn doctor_does_not_wait_for_an_adb_daemon_that_keeps_the_pipes_open() {
    use std::os::unix::fs::PermissionsExt;
    let sdk = tempfile::tempdir().unwrap();
    let tools = sdk.path().join("platform-tools");
    std::fs::create_dir_all(&tools).unwrap();
    let adb = tools.join("adb");
    std::fs::write(&adb, "#!/bin/sh\ncase \"$1\" in\n  version) echo 'Android Debug Bridge version 1.0.41';;\n  devices) sleep 30 & printf 'List of devices attached\\nemu-1\\tdevice\\n';;\n  *) exit 1;;\nesac\n").unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let t = std::time::Instant::now();
    let o = with_sdk(&sdk, &["doctor"]);
    assert!(t.elapsed() < std::time::Duration::from_secs(15), "doctor took {:?}", t.elapsed());
    assert!(text(&o).contains("✓ devices: emu-1"), "{}", text(&o));
}

/// 19bf192c, a tool of the ones doctor runs itself: what it leaves running keeps the pipe open too.
#[cfg(unix)]
#[test]
fn doctor_does_not_wait_for_what_a_tool_it_asks_leaves_running() {
    use std::os::unix::fs::PermissionsExt;
    let sdk = tempfile::tempdir().unwrap();
    let tools = sdk.path().join("platform-tools");
    std::fs::create_dir_all(&tools).unwrap();
    let adb = tools.join("adb");
    std::fs::write(&adb, "#!/bin/sh\nsleep 30 &\ncase \"$1\" in\n  version) echo 'Android Debug Bridge version 1.0.41';;\n  devices) printf 'List of devices attached\\nemu-1\\tdevice\\n';;\nesac\n").unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let t = std::time::Instant::now();
    let o = with_sdk(&sdk, &["doctor"]);
    assert!(t.elapsed() < std::time::Duration::from_secs(15), "doctor took {:?}", t.elapsed());
    assert!(text(&o).contains("adb 1.0.41"), "{}", text(&o));
}
