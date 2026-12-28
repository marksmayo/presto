//! Android helpers that need no device.

use presto::android::{android_permissions, parse_devices, runtime_permissions};

#[test]
fn maestro_permission_names_map_to_android_permissions() {
    assert_eq!(android_permissions("camera"), vec!["android.permission.CAMERA"]);
    assert!(android_permissions("location").contains(&"android.permission.ACCESS_FINE_LOCATION".to_string()));
    assert_eq!(android_permissions("android.permission.READ_SMS"), vec!["android.permission.READ_SMS"]);
    assert!(android_permissions("teleport").is_empty());
}

#[test]
fn runtime_permissions_are_read_from_dumpsys() {
    let dump = "Packages:\n  Package [com.app]\n    install permissions:\n      android.permission.INTERNET: granted=true\n    User 0: ceDataInode=1\n      runtime permissions:\n        android.permission.CAMERA: granted=false, flags=[ USER_SENSITIVE ]\n        android.permission.POST_NOTIFICATIONS: granted=true\n      enabledComponents:\n";
    assert_eq!(runtime_permissions(dump), vec!["android.permission.CAMERA", "android.permission.POST_NOTIFICATIONS"]);
}

#[test]
fn adb_devices_lists_only_ready_devices() {
    let out = "* daemon started\nList of devices attached\nemulator-5554\tdevice\nR58M\tunauthorized\n10.0.0.2:5555\tdevice\n\n";
    assert_eq!(parse_devices(out), vec!["emulator-5554", "10.0.0.2:5555"]);
}

use presto::android_device::error_dialog_button;
use presto::screen::{Element, Rect, ScreenTree, ENABLED, VISIBLE};
use std::time::{Duration, Instant};

fn el(depth: u16, text: &str, pkg: &str, b: [i32; 4]) -> Element {
    Element {
        depth,
        text: text.into(),
        package: pkg.into(),
        bounds: Rect { left: b[0], top: b[1], right: b[2], bottom: b[3] },
        flags: VISIBLE | ENABLED,
        ..Default::default()
    }
}

#[test]
fn an_isnt_responding_dialog_is_answered_with_wait() {
    let s = ScreenTree::new(
        vec![
            el(0, "", "android", [28, 979, 1052, 1493]),
            el(1, "System UI isn't responding", "android", [60, 1000, 1000, 1100]),
            el(1, "Close app", "android", [60, 1200, 1000, 1300]),
            el(1, "Wait", "android", [60, 1350, 1000, 1450]),
        ],
        1080,
        2400,
    );
    assert_eq!(error_dialog_button(&s), Some((530, 1400)));
}

#[test]
fn a_keeps_stopping_dialog_is_closed() {
    let s = ScreenTree::new(
        vec![el(0, "", "android", [0, 0, 1080, 800]), el(1, "Phone keeps stopping", "android", [0, 0, 1080, 100]), el(1, "Close app", "android", [0, 200, 1080, 300])],
        1080,
        2400,
    );
    assert_eq!(error_dialog_button(&s), Some((540, 250)));
}

#[test]
fn an_app_screen_mentioning_wait_is_left_alone() {
    let s = ScreenTree::new(vec![el(0, "Wait", "com.app", [0, 0, 100, 100]), el(0, "isn't responding", "com.app", [0, 100, 100, 200])], 1080, 2400);
    assert_eq!(error_dialog_button(&s), None);
}

#[test]
fn only_permissions_not_yet_granted_need_granting() {
    use presto::android::ungranted_runtime_permissions;
    let dump = "      runtime permissions:\n        android.permission.CAMERA: granted=false, flags=[ USER_SENSITIVE ]\n        android.permission.POST_NOTIFICATIONS: granted=true\n        android.permission.READ_CONTACTS: granted=false\n      enabledComponents:\n";
    assert_eq!(ungranted_runtime_permissions(dump), vec!["android.permission.CAMERA", "android.permission.READ_CONTACTS"]);
}

#[test]
fn the_emulator_to_start_is_the_one_asked_for_or_the_first_listed() {
    use presto::android::pick_avd;
    let listed = "INFO    | Storing crashdata in: /tmp\nPixel_7_API_34\npresto_api36\n";
    assert_eq!(pick_avd(listed, None).as_deref(), Some("Pixel_7_API_34"));
    assert_eq!(pick_avd(listed, Some("presto_api36")).as_deref(), Some("presto_api36"));
    assert_eq!(pick_avd(listed, Some("nope")), None);
    assert_eq!(pick_avd("", None), None);
}

#[test]
fn each_device_gets_its_own_stable_local_port() {
    use presto::android::local_port_for;
    let a = local_port_for("emulator-5554");
    assert_eq!(a, local_port_for("emulator-5554"), "the same every run");
    assert_ne!(a, local_port_for("emulator-5556"));
    assert!((20000..30000).contains(&a), "{a}");
}

/// When Back was pressed, if it was.
type BackedAt = std::rc::Rc<std::cell::Cell<Option<Instant>>>;

/// A keyboard read that takes `read` and shows the keyboard until `closes` after Back.
fn slow_keyboard(read: Duration, closes: Duration, backed: &BackedAt) -> impl FnMut(Option<u64>, Instant) -> anyhow::Result<(bool, Option<u64>)> {
    let backed = backed.clone();
    move |_, _| {
        std::thread::sleep(read);
        Ok((backed.get().is_none_or(|at| at.elapsed() < closes), Some(1)))
    }
}

/// Back, noting when it was pressed.
fn back(backed: &BackedAt) -> impl FnMut() -> anyhow::Result<()> {
    let backed = backed.clone();
    move || {
        backed.set(Some(Instant::now()));
        Ok(())
    }
}

#[test]
fn hide_keyboard_gives_a_slow_keyboard_its_whole_limit_from_the_back_press() {
    // A software-rendered emulator: the first read takes most of the limit, and the keyboard
    // goes well after Back.
    let backed = BackedAt::default();
    let shown = slow_keyboard(Duration::from_millis(150), Duration::from_millis(250), &backed);
    presto::android_device::close_keyboard(shown, back(&backed), Duration::from_millis(300)).unwrap();
    assert!(backed.get().is_some());
}

#[test]
fn hide_keyboard_fails_on_a_keyboard_that_stays() {
    let backed = BackedAt::default();
    let shown = slow_keyboard(Duration::from_millis(10), Duration::from_secs(60), &backed);
    let e = presto::android_device::close_keyboard(shown, back(&backed), Duration::from_millis(100)).unwrap_err();
    assert!(e.to_string().contains("still shown"), "{e}");
}

#[test]
fn hide_keyboard_presses_back_again_when_the_first_did_nothing() {
    // Android 12: Gboard at times takes the first Back itself, and stayed up for the whole limit.
    let presses = std::cell::Cell::new(0);
    let shown = |_: Option<u64>, _: Instant| {
        std::thread::sleep(Duration::from_millis(5));
        Ok((presses.get() < 2, Some(1)))
    };
    let back = || {
        presses.set(presses.get() + 1);
        Ok(())
    };
    let began = Instant::now();
    presto::android_device::close_keyboard(shown, back, Duration::from_millis(100)).unwrap();
    assert_eq!(presses.get(), 2);
    assert!(began.elapsed() >= Duration::from_millis(100), "not before the first had its whole limit");
}

#[test]
fn hide_keyboard_without_a_keyboard_presses_nothing() {
    let pressed = std::cell::Cell::new(false);
    let none = |_: Option<u64>, _: Instant| Ok((false, Some(1)));
    let back = || {
        pressed.set(true);
        Ok(())
    };
    presto::android_device::close_keyboard(none, back, Duration::from_millis(100)).unwrap();
    assert!(!pressed.get());
}

fn launch(clear_state: bool) -> String {
    let o = presto::device::LaunchOptions { clear_state, stop_app: true, ..Default::default() };
    presto::android_device::launch_script("com.app", Some("com.app/.Main"), &o)
}

/// Runs a launch script with a `cmd` whose `activity start` is `start`, and a `timeout` that is up
/// after 0.2 s: its exit code and output.
#[cfg(unix)]
fn run_launch(start: &str) -> (Option<i32>, String) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("cmd", format!("case \"$2\" in start) echo 'Starting: Intent'; {start};; esac")),
        ("timeout", "shift; \"$@\" & p=$!; { sleep 0.2; kill $p 2>/dev/null && echo up > \"${0%/*}/up\"; } & wait $p; c=$?; wait; [ -e \"${0%/*}/up\" ] && exit 124; exit $c".to_string()),
        ("dumpsys", String::new()),
        ("pidof", "exit 1".to_string()),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap());
    let out = std::process::Command::new("sh").arg("-c").arg(launch(false)).env("PATH", path).output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
#[cfg(unix)]
fn a_start_android_never_reports_the_end_of_is_taken_as_started() {
    // Android 14: `start -W` at times never returned (600 s and more) though the app was up, and
    // the launch waited for it with no end. The app's window is waited for next all the same.
    let began = Instant::now();
    let (code, out) = run_launch("exec sleep 5");
    assert!(began.elapsed() < Duration::from_secs(4), "waited {:?}", began.elapsed());
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("Starting: Intent"), "{out}");
    // Nor when the system holds on to the start's output and input past its end, as it does then
    // (they are passed to it): read to their end, they would be waited for as long.
    let began = Instant::now();
    let (code, out) = run_launch("sleep 5 & exec sleep 5");
    assert!(began.elapsed() < Duration::from_secs(4), "waited {:?} for the output", began.elapsed());
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("Starting: Intent"), "{out}");
    // A start that fails still says so, and one that ends is as before.
    let (code, out) = run_launch("echo 'Error: no such activity' >&2; exit 1");
    assert_eq!(code, Some(1));
    assert!(out.contains("Error: no such activity"), "{out}");
    assert_eq!(run_launch("exit 0").0, Some(0));
}

#[test]
fn a_launch_that_stops_the_app_leaves_nothing_of_its_task_on_top() {
    // Another app's screen the app had opened in its own task (Settings' Default apps) outlives
    // the stop, and the start only brought that task back to the front, that screen on top.
    let flags = |o: presto::device::LaunchOptions| {
        let script = presto::android_device::launch_script("com.app", Some("com.app/.Main"), &o);
        let at = script.find(" -f ").unwrap_or_else(|| panic!("{script}")) + 4;
        let flags = script[at..].split([' ', ';']).next().unwrap().trim_matches('\'').trim_start_matches("0x").to_string();
        u32::from_str_radix(&flags, 16).unwrap()
    };
    let (new_task, clear_task) = (0x1000_0000, 0x8000);
    let stopped = flags(presto::device::LaunchOptions { stop_app: true, ..Default::default() });
    let cleared = flags(presto::device::LaunchOptions { stop_app: false, clear_state: true, ..Default::default() });
    let kept = flags(presto::device::LaunchOptions { stop_app: false, ..Default::default() });
    assert_eq!(stopped & (new_task | clear_task), new_task | clear_task);
    assert_eq!(cleared & (new_task | clear_task), new_task | clear_task);
    assert_eq!(kept & (new_task | clear_task), new_task, "an app not stopped is left where it was");
}

#[test]
fn a_launch_grants_the_permissions_side_by_side_and_starts_once_all_are_done() {
    // One after another, nine grants took ~270 ms on the emulator; side by side ~110 ms.
    for script in [launch(false), launch(true)] {
        let grant = script.find(" grant com.app $p 2>/dev/null & done; wait; ").unwrap_or_else(|| panic!("{script}"));
        let start = script.find(" start -W ").unwrap();
        assert!(grant < start, "{script}");
    }
}

#[test]
fn a_clear_state_launch_lists_the_permissions_while_the_data_is_cleared() {
    // pm clear (it stops the app and wipes its data) and dumpsys took ~440 ms one after the
    // other on the emulator, ~290 ms side by side. The clear's failure still stops the launch.
    let script = launch(true);
    let clear = script.find("cmd package clear com.app >/dev/null & c=$!; ").unwrap_or_else(|| panic!("{script}"));
    let dump = script.find("dumpsys package com.app").unwrap();
    let joined = script.find("wait $c || { echo 'clearing com.app failed'; exit 1; }; ").unwrap_or_else(|| panic!("{script}"));
    let grant = script.find(" grant com.app ").unwrap();
    assert!(clear < dump && dump < joined && joined < grant, "{script}");
    // Every permission listed is granted: the clear revoked them all, whatever the list said.
    assert!(!script.contains("granted=false"), "{script}");
}

#[test]
fn a_stop_launch_lists_the_ungranted_permissions_while_the_app_is_stopped() {
    // The force-stop and dumpsys ran one after the other, as the clear and dumpsys once did; the
    // grants still wait for the stop. A stop that finds no app running is no failure, as before.
    let script = launch(false);
    let stop = script.find("{ pidof com.app >/dev/null && cmd activity force-stop com.app; } & s=$!; ").unwrap_or_else(|| panic!("{script}"));
    let list = script.find("ps=$(dumpsys package com.app").unwrap_or_else(|| panic!("{script}"));
    let joined = script.find("wait $s; ").unwrap_or_else(|| panic!("{script}"));
    let grant = script.find("for p in $ps; do cmd package grant com.app $p").unwrap_or_else(|| panic!("{script}"));
    assert!(stop < list && list < joined && joined < grant, "{script}");
    assert!(script.contains("granted=false"), "only those not granted yet: {script}");
    // Without a stop, the list is taken where it is used, as before.
    let o = presto::device::LaunchOptions { stop_app: false, ..Default::default() };
    let plain = presto::android_device::launch_script("com.app", Some("com.app/.Main"), &o);
    assert!(!plain.contains("force-stop") && plain.contains("for p in $(dumpsys package com.app"), "{plain}");
}

#[test]
fn a_launch_calls_the_services_without_the_am_and_pm_scripts() {
    // /system/bin/am and pm are shell scripts that run `cmd activity` / `cmd package`: a shell
    // started for each clear, stop, grant and start.
    let stop = presto::device::LaunchOptions { stop_app: true, permissions: vec![("camera".into(), "allow".into())], ..Default::default() };
    let given = presto::device::LaunchOptions { clear_state: true, permissions: vec![("camera".into(), "allow".into())], ..Default::default() };
    let scripts = [launch(false), launch(true), presto::android_device::launch_script("com.app", Some("com.app/.Main"), &stop), presto::android_device::launch_script("com.app", Some("com.app/.Main"), &given)];
    for script in scripts {
        let words: Vec<&str> = script.split(|c: char| c.is_whitespace() || ";&|(){}$".contains(c)).collect();
        assert!(!words.contains(&"am") && !words.contains(&"pm"), "{script}");
        assert!(script.contains("cmd activity start -W -n com.app/.Main"), "{script}");
    }
}

#[test]
fn a_launch_lists_the_permissions_with_one_sed() {
    // dumpsys | grep | sed | grep | sed: four processes only to narrow text one sed narrows.
    for script in [launch(false), launch(true)] {
        let list = &script[script.find("dumpsys package com.app").unwrap()..];
        let list = &list[..list.find(')').unwrap()];
        assert_eq!(list.matches('|').count(), 1, "{list}");
        assert!(list.contains("| sed -n "), "{list}");
    }
}

#[test]
fn a_first_launch_finds_the_apps_launcher_activity_in_the_same_script() {
    // Each run is a new process with nothing cached: the lookup was an exec of its own.
    let o = presto::device::LaunchOptions { clear_state: true, ..Default::default() };
    let script = presto::android_device::launch_script("com.app", None, &o);
    let resolve = script.find("set -- $(cmd package resolve-activity --brief -c android.intent.category.LAUNCHER com.app); eval a=\\${$#}; ").unwrap_or_else(|| panic!("{script}"));
    let missing = script.find("case $a in */*) ;; *) echo 'com.app is not installed, or has no launcher activity'; exit 3;; esac; echo \"launcher $a\"; ").unwrap_or_else(|| panic!("{script}"));
    let clear = script.find("cmd package clear").unwrap();
    let start = script.find("cmd activity start -W -n $a ").unwrap_or_else(|| panic!("{script}"));
    assert!(resolve < missing && missing < clear && clear < start, "{script}");
    // Known already: no lookup.
    let known = presto::android_device::launch_script("com.app", Some("com.app/.Main"), &o);
    assert!(!known.contains("resolve-activity") && known.contains("-n com.app/.Main "), "{known}");
}

#[test]
fn the_agent_starts_without_waiting_on_the_old_jars_cleanup() {
    // touch and find (~20 ms on the emulator) only keep other builds' jars from piling up.
    let script = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.jar", "", true);
    let missing = script.find("[ -f /data/local/tmp/presto-agent-1.jar ] || { echo missing; exit 0; }; ").unwrap_or_else(|| panic!("{script}"));
    // This build's jar is touched before find can take it for an old one.
    // With the instrumentation's APK and install marker beside it, every file of an old agent.
    let ext = if cfg!(instrument) { "" } else { ".jar" };
    let housekeeping = script.find(&format!("(touch /data/local/tmp/presto-agent-1.jar; find /data/local/tmp -maxdepth 1 -name 'presto-agent-*{ext}' -mtime +7 -delete) & ")).unwrap_or_else(|| panic!("{script}"));
    let start = script.find("exec app_process").unwrap();
    assert!(missing < housekeeping && housekeeping < start, "{script}");
    assert_eq!(script.matches("find ").count(), 1, "{script}");
}

/// Runs the agent's start script in `sh` (None when there is no `sh`) with a jar that is not
/// there (so it stops at saying `missing`), and `pidof`, `kill` and `sleep` faked: an old agent
/// that exits `term_polls` polls after a SIGTERM (never, with None), and at once on a SIGKILL.
/// What the script printed, and the calls it made, one a line.
fn run_stop(term_polls: Option<u32>) -> Option<String> {
    let script = presto::android::agent_start_script("/nonexistent/presto-agent-1.jar", "", true);
    let after_term = term_polls.map_or("1000000".to_string(), |n| n.to_string());
    let fakes = format!(
        "alive=1; termed=; polls=0; \
         pidof() {{ [ $alive = 1 ] && {{ echo 4242; [ -n \"$termed\" ] && polls=$((polls+1)) && [ $polls -ge {after_term} ] && alive=0; return 0; }}; return 1; }}; \
         kill() {{ echo \"kill $*\"; case $1 in -9|-KILL) alive=0;; *) termed=1;; esac; }}; \
         sleep() {{ echo \"sleep $1\"; }}; "
    );
    let out = std::process::Command::new("sh").arg("-c").arg(fakes + &script).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn the_agent_starts_only_once_the_old_one_has_exited() {
    // The old agent's UiAutomation is only let go when its process is gone: a new agent started
    // beside it is refused one. The stop gave it 2 s and started the new agent anyway.
    let Some(out) = run_stop(None) else { return };
    let kills: Vec<&str> = out.lines().filter(|l| l.starts_with("kill")).collect();
    assert_eq!(kills, ["kill 4242", "kill -9 4242"], "{out}");
    // A SIGTERM first, and time to act on it (2 s of 0.1 s polls), before the SIGKILL.
    let term = out.find("kill 4242").unwrap();
    let hard = out.find("kill -9 4242").unwrap();
    assert_eq!(out[term..hard].matches("sleep 0.1").count(), 20, "{out}");
    assert!(out.trim_end().ends_with("missing"), "{out}");
}

#[test]
fn an_old_agent_that_exits_on_sigterm_is_not_killed_hard_or_waited_for_longer() {
    let Some(out) = run_stop(Some(3)) else { return };
    assert!(!out.contains("kill -9"), "{out}");
    assert!(out.matches("sleep 0.1").count() <= 3, "{out}");
    assert!(out.trim_end().ends_with("missing"), "{out}");
}

#[test]
fn with_no_old_agent_the_stop_costs_one_pidof() {
    let script = presto::android::agent_start_script("/nonexistent/presto-agent-1.jar", "", true);
    let fakes = "pidof() { echo pidof >&2; return 1; }; kill() { echo kill; }; sleep() { echo sleep; }; ";
    let Ok(out) = std::process::Command::new("sh").arg("-c").arg(format!("{fakes}{script}")).output() else { return };
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "missing");
    assert_eq!(String::from_utf8_lossy(&out.stderr).matches("pidof").count(), 1);
}

#[test]
fn the_host_waits_for_the_agent_longer_than_the_agent_waits_for_its_uiautomation() {
    // On the Windows runner's emulator the system took up to ~20 s to grant the UiAutomation
    // after a boot (P02: ready 5.4-16.1 s after a launch script), and missed the agent's 20 s
    // four times out of 36. The agent waits longer now, and the host must outwait it, or it
    // gives up on an agent that was about to start.
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/android/src/dev/presto/agent/Pace.java")).unwrap();
    let ms = |name: &str| -> u64 {
        let pattern = format!("static final long {name} = ");
        let at = src.find(&pattern).unwrap_or_else(|| panic!("no {name} in Pace.java"));
        let rest = &src[at + pattern.len()..];
        rest[..rest.find(';').unwrap()].replace('_', "").trim().parse().unwrap()
    };
    let connect = ms("CONNECT_TIMEOUT_MS");
    assert!(connect >= 60_000, "the agent waits {connect} ms for its UiAutomation");
    let host = presto::android::AGENT_START_TIMEOUT.as_millis() as u64;
    // Its JVM's start and the retries while an old UiAutomation is let go come on top.
    assert!(host >= connect + ms("HELD_WAIT_MS") + 5_000, "the host waits {host} ms, the agent {connect} ms");
}

#[test]
fn after_pushing_the_agent_it_starts_without_stopping_one_again() {
    // The first script stopped any agent (a pidof, ~30-50 ms on the emulator) before it said
    // the jar was missing: nothing can have started one since.
    let first = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.jar", "", true);
    assert!(first.contains("pidof presto-agent"), "{first}");
    let second = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.jar", "", false);
    assert!(!second.contains("pidof") && !second.contains("kill"), "{second}");
    // The first exited before its housekeeping: this one does it.
    assert!(second.contains("find /data/local/tmp") && second.contains("exec app_process"), "{second}");
}

/// The agent started as the instrumentation of an installed app (Windows builds, and any build with
/// the `instrument` feature).
#[cfg(instrument)]
mod instrumentation {
    /// Runs the instrumentation start script in `sh` (None when there is no `sh`) with `pm`, `am` and
    /// the rest faked: `marker` is what the install marker beside the agent file holds (None: no
    /// marker), `sdk` the device's. What the script said, then the calls it made, one a line, then
    /// `marker=` and what the marker held when it ended (when there was one).
    fn run_instrument(marker: Option<&str>, sdk: &str, stop: bool) -> Option<String> {
        let script = presto::android::instrument_start_script("/data/local/tmp/presto-agent-1.apk", "123", "anim;", stop);
        // Calls are logged to a file: the script sends `pm`'s own output elsewhere.
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir();
        let log = dir.join(format!("presto-instrument-{}-{n}.log", std::process::id()));
        let log_path = log.to_string_lossy().replace('\\', "/");
        let fakes = format!(
            "pm() {{ echo \"pm $*\" >> {log_path}; }}; am() {{ echo \"am $*\" >> {log_path}; }}; getprop() {{ echo \"getprop $*\" >> {log_path}; echo {sdk}; }}; \
             pidof() {{ echo \"pidof $*\" >> {log_path}; return 1; }}; sleep() {{ :; }}; touch() {{ :; }}; find() {{ :; }}; rm() {{ :; }}; "
        );
        // The agent file is "there" for the script (a file in the temp folder), and `exec` (a special
        // builtin, which a function cannot stand in for) is left out so the faked `am` is what runs.
        let agent = dir.join(format!("presto-agent-{}-{n}.apk", std::process::id()));
        std::fs::write(&agent, "").ok()?;
        let marker_file = dir.join(format!("presto-agent-{}-{n}.apk.installed", std::process::id()));
        match marker {
            Some(m) => std::fs::write(&marker_file, format!("{m}\n")).ok()?,
            None => {
                let _ = std::fs::remove_file(&marker_file);
            }
        }
        let there = agent.to_string_lossy().replace('\\', "/");
        let script = script.replace("/data/local/tmp/presto-agent-1.apk", &there).replace("exec am", "am");
        let out = std::process::Command::new("sh").arg("-c").arg(fakes + &script).output().ok()?;
        let calls = std::fs::read_to_string(&log).unwrap_or_default();
        let held = std::fs::read_to_string(&marker_file).map(|m| format!("marker={}\n", m.trim())).unwrap_or_default();
        for f in [&log, &agent, &marker_file] {
            let _ = std::fs::remove_file(f);
        }
        Some(String::from_utf8_lossy(&out.stdout).into_owned() + &calls + &held)
    }

    #[test]
    fn the_agent_is_started_as_an_instrumentation_of_the_installed_app() {
        let Some(out) = run_instrument(Some("123"), "36", true) else { return };
        let start = out.lines().find(|l| l.starts_with("am instrument")).unwrap_or_else(|| panic!("{out}"));
        assert_eq!(start, "am instrument -w -e port 7999 --no-hidden-api-checks dev.presto.agent/.Instr", "{out}");
    }

    #[test]
    fn an_app_installed_by_this_build_is_started_with_one_pidof_and_one_getprop_and_no_pm() {
        // Each process the script starts is a fork the device is slow to make (30-100 ms on an
        // emulator): the marker the install left is read by the shell itself, one pidof asks about
        // both agents, and the old agents are only dealt with when it found one.
        let Some(out) = run_instrument(Some("123"), "36", true) else { return };
        assert!(!out.contains("pm "), "{out}");
        assert_eq!(out.matches("pidof").count(), 1, "{out}");
        assert!(out.contains("pidof presto-agent dev.presto.agent"), "{out}");
        assert_eq!(out.matches("getprop").count(), 1, "{out}");
    }

    #[test]
    fn another_version_or_none_is_installed_over_a_fresh_uninstall_and_then_marked() {
        // The marker of a different build (an older or newer one: a downgrade is refused) or none.
        for marker in [Some("77"), None] {
            let Some(out) = run_instrument(marker, "36", true) else { return };
            let (un, install, start) = (out.find("pm uninstall dev.presto.agent"), out.find("pm install -t -g "), out.find("am instrument"));
            assert!(un < install && install < start && un.is_some(), "{marker:?}: {out}");
            assert!(out.contains("marker=123"), "{marker:?}: {out}");
        }
    }

    #[test]
    fn hidden_api_checks_are_switched_off_only_where_the_flag_exists() {
        // Android 9 (28) brought both the checks and the flag; before it `am` would refuse the flag.
        let Some(old) = run_instrument(Some("123"), "27", true) else { return };
        assert!(old.contains("am instrument -w -e port 7999 dev.presto.agent/.Instr"), "{old}");
        let Some(new) = run_instrument(Some("123"), "28", true) else { return };
        assert!(new.contains("--no-hidden-api-checks"), "{new}");
    }

    #[test]
    fn an_agent_missing_from_the_device_is_said_before_anything_is_installed() {
        let script = presto::android::instrument_start_script("/nonexistent/presto-agent-1.apk", "123", "", true);
        let Ok(out) = std::process::Command::new("sh").arg("-c").arg(format!("pm() {{ echo pm; }}; am() {{ echo am; }}; pidof() {{ return 1; }}; {script}")).output() else { return };
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "missing");
    }

    #[test]
    fn a_refused_install_is_said_so_the_host_can_fall_back() {
        let script = presto::android::instrument_start_script("/nonexistent/x.apk", "123", "", false).replace("[ -f /nonexistent/x.apk ] || { echo missing; exit 0; }; ", "");
        let fakes = "pm() { case \"$1\" in install) echo 'Failure [INSTALL_FAILED_USER_RESTRICTED]' >&2; return 1;; esac; }; am() { echo AM-RAN; }; getprop() { echo 36; }; pidof() { return 1; }; rm() { :; }; ";
        let Ok(out) = std::process::Command::new("sh").arg("-c").arg(format!("{fakes}{script}")).output() else { return };
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("install-failed") && !said.contains("AM-RAN"), "{said}");
    }

    #[test]
    fn stopping_the_instrumentation_force_stops_its_app_and_waits_for_its_process() {
        let script = presto::android::instrument_start_script("/nonexistent/presto-agent-1.apk", "123", "", true);
        // Both agents are stopped: the app_process one by pid, the instrumentation's app by name.
        assert!(script.contains("pidof presto-agent") && script.contains("am force-stop dev.presto.agent"), "{script}");
        let fakes = "alive=1; pidof() { case \"$*\" in *dev.presto.agent) [ $alive = 1 ] && { echo 9; return 0; }; return 1;; *) return 1;; esac; }; \
                     am() { echo \"am $*\"; alive=0; }; sleep() { :; }; ";
        let Ok(out) = std::process::Command::new("sh").arg("-c").arg(format!("{fakes}{script}")).output() else { return };
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("am force-stop dev.presto.agent") && said.trim_end().ends_with("missing"), "{said}");
    }

    #[test]
    fn the_ready_line_is_found_as_printed_or_as_instrumentation_status() {
        use presto::android::ready_line;
        let plain = "listening on 127.0.0.1:7999 {\"width\":1080}";
        assert_eq!(ready_line(plain), Some(plain));
        // `am instrument -r` and some Android versions print a status's stream with a prefix.
        assert_eq!(ready_line(&format!("INSTRUMENTATION_STATUS: stream={plain}")), Some(plain));
        assert_eq!(ready_line("INSTRUMENTATION_FAILED: dev.presto.agent/.Instr"), None);
        assert_eq!(ready_line("INSTRUMENTATION_STATUS_CODE: 0"), None);
        assert_eq!(ready_line("warning: input manager injection unavailable"), None);
    }

    #[test]
    fn an_instrumentation_the_quit_did_not_reach_is_force_stopped_by_the_host() {
        use presto::android::{force_stop_is_safe, needs_force_stop};
        // Killing the adb shell stops an app_process agent; an instrumentation lives on in its app's
        // process, and its own quit does not always end it (one dropped before it served a request).
        assert!(needs_force_stop(true));
        assert!(!needs_force_stop(false));
        // The force-stop comes a moment after the drop: not when another agent has started since,
        // which it would stop.
        assert!(force_stop_is_safe(3, 3));
        assert!(!force_stop_is_safe(3, 4));
    }

    #[test]
    fn the_app_process_agent_leaves_the_install_marker_stale_so_the_next_start_installs_again() {
        // It runs when the instrumentation did not start: the app may be gone or broken.
        let script = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.apk", "", false);
        assert!(script.contains("echo stale > /data/local/tmp/presto-agent-1.apk.installed"), "{script}");
    }

    #[test]
    fn an_agent_that_failed_to_start_as_an_instrumentation_is_started_as_app_process() {
        use presto::android::{launch_fallback, StartFailure};
        // Any refusal falls back: an install a device or its vendor refuses, an `am` that does not
        // know the flag, a start that never said listening. The app_process agent is what ran before.
        assert!(launch_fallback(&StartFailure::InstallRefused));
        assert!(launch_fallback(&StartFailure::NotListening("INSTRUMENTATION_FAILED".into())));
        // No fallback for what a second start would fail the same way: no agent in this build.
        assert!(!launch_fallback(&StartFailure::NoAgent));
    }
}

// ---- output_bounded: adb's server daemon inherits the pipes and keeps them open ----

fn daemonizing_command() -> std::process::Command {
    #[cfg(unix)]
    {
        let mut c = std::process::Command::new("sh");
        c.args(["-c", "sleep 20 & echo hi"]);
        c
    }
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("cmd");
        c.args(["/c", "start /b ping -n 20 127.0.0.1 & echo hi"]);
        c
    }
}

#[test]
fn output_bounded_does_not_wait_for_a_child_that_keeps_the_pipes_open() {
    let t = std::time::Instant::now();
    let o = presto::android::output_bounded(daemonizing_command(), std::time::Duration::from_secs(15)).unwrap();
    assert!(t.elapsed() < std::time::Duration::from_secs(10), "waited {:?}", t.elapsed());
    assert!(o.status.success());
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "hi");
}

// A symlink planted at the old predictable temp names must not be followed (it would truncate or
// overwrite the file it points to).
#[cfg(unix)]
#[test]
fn output_bounded_never_follows_a_planted_symlink_at_a_predictable_name() {
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim");
    std::fs::write(&victim, "precious").unwrap();
    let pid = std::process::id();
    let tmp = std::env::temp_dir();
    let mut planted = Vec::new();
    for n in 0..64 {
        for ext in ["out", "err"] {
            let link = tmp.join(format!("presto-out-{pid}-{n}.{ext}"));
            if std::os::unix::fs::symlink(&victim, &link).is_ok() {
                planted.push(link);
            }
        }
    }
    let mut c = std::process::Command::new("sh");
    c.args(["-c", "echo hi"]);
    let o = presto::android::output_bounded(c, std::time::Duration::from_secs(15));
    for l in &planted {
        let _ = std::fs::remove_file(l);
    }
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    assert_eq!(String::from_utf8_lossy(&o.unwrap().stdout).trim(), "hi");
}

#[test]
fn private_file_makes_distinct_new_files_readable_only_by_the_owner() {
    let (p1, _f1) = presto::android::private_file("presto-test", "jar").unwrap();
    let (p2, _f2) = presto::android::private_file("presto-test", "jar").unwrap();
    assert_ne!(p1, p2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&p1).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let _ = std::fs::remove_file(p1);
    let _ = std::fs::remove_file(p2);
}

#[cfg(unix)]
#[test]
fn output_bounded_kills_a_command_that_runs_too_long() {
    let mut c = std::process::Command::new("sleep");
    c.arg("20");
    let t = std::time::Instant::now();
    let e = presto::android::output_bounded(c, std::time::Duration::from_millis(300)).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
    assert!(t.elapsed() < std::time::Duration::from_secs(10));
}

#[cfg(unix)]
#[test]
fn adb_run_command_kills_a_hung_call_and_names_the_command_and_the_limit() {
    let mut c = std::process::Command::new("sleep");
    c.arg("20");
    let t = std::time::Instant::now();
    let e = presto::android::run_bounded(c, &["install", "-r", "app.apk"], std::time::Duration::from_millis(300)).unwrap_err().to_string();
    assert!(t.elapsed() < std::time::Duration::from_secs(10));
    assert!(e.contains("adb install -r app.apk"), "{e}");
    assert!(e.contains("did not finish in"), "{e}");
}

#[cfg(unix)]
#[test]
fn adb_run_command_returns_stdout_and_fails_with_adb_output() {
    let mut ok = std::process::Command::new("sh");
    ok.args(["-c", "echo hi"]);
    assert_eq!(presto::android::run_bounded(ok, &["x"], std::time::Duration::from_secs(10)).unwrap().trim(), "hi");
    let mut bad = std::process::Command::new("sh");
    bad.args(["-c", "echo oops >&2; exit 1"]);
    let e = presto::android::run_bounded(bad, &["y"], std::time::Duration::from_secs(10)).unwrap_err().to_string();
    assert!(e.contains("adb y failed") && e.contains("oops"), "{e}");
}

#[test]
fn adb_run_command_reports_a_command_that_cannot_start() {
    let c = std::process::Command::new("presto-no-such-program");
    assert!(presto::android::run_bounded(c, &["z"], std::time::Duration::from_secs(5)).is_err());
}

#[test]
fn output_bounded_reports_a_command_that_cannot_start() {
    let c = std::process::Command::new("presto-no-such-program");
    assert!(presto::android::output_bounded(c, std::time::Duration::from_secs(5)).is_err());
}

#[test]
fn the_agent_token_is_not_in_the_start_script() {
    // The script is the command line `app_process` runs with (`ps` shows it): the agent makes
    // the token and says it on its ready line, so the port is the last argument.
    for stop in [true, false] {
        let script = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.jar", "", stop);
        assert!(script.trim_end().ends_with("dev.presto.agent.Main 7999"), "{script}");
    }
}

#[test]
fn the_token_is_read_from_the_ready_line() {
    let t = "0123456789abcdef0123456789abcdef";
    let line = format!("listening on 127.0.0.1:38301 token={t} {{\"width\":1080,\"height\":2400}}");
    assert_eq!(presto::android::listening_token(&line), Some(t));
    // No token, or one too short to be the agent's: none.
    assert_eq!(presto::android::listening_token("listening on 127.0.0.1:38301 {\"width\":1}"), None);
    assert_eq!(presto::android::listening_token("listening on 127.0.0.1:38301 token=abc {}"), None);
    assert_eq!(presto::android::listening_token("listening on 127.0.0.1:38301 token="), None);
}

#[test]
fn the_agent_says_its_token_and_takes_none_in_its_arguments() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/android/src/dev/presto/agent/");
    let main = std::fs::read_to_string(format!("{dir}Main.java")).unwrap();
    let server = std::fs::read_to_string(format!("{dir}Server.java")).unwrap();
    assert!(main.contains("args.length > 1 ? args[1] : new java.math.BigInteger(128, new java.security.SecureRandom())"), "the agent makes a token when given none");
    assert!(server.contains("\" token=\" + new String(token"), "the ready line carries the token");
}

#[test]
fn the_instrumentation_makes_its_token_when_given_none_and_says_it_on_its_ready_line() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/android/instr/dev/presto/agent/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let (instr, main, server) = (read("Instr.java"), read("Main.java"), read("Server.java"));
    assert!(instr.contains("if (token.length() == 0) token = Main.newToken();"), "an Instr with no token makes one");
    assert!(main.contains("args.length > 1 ? args[1] : newToken()") && main.contains("new java.security.SecureRandom()"));
    assert!(server.contains("\" token=\" + new String(token"), "the ready line carries the token");
}

/// The `ps=$(...)` of a clear-state launch: the permission list, run here with the device's
/// commands stood in for by functions (`cmd package path`, `stat`, `dumpsys`) and its cache
/// kept in `dir`. Returns what it printed and how many times dumpsys ran.
#[cfg(unix)]
fn permission_list(dir: &std::path::Path, apk_stamp: &str) -> (String, usize) {
    let script = launch(true);
    let from = script.find("ps=$(").unwrap() + 5;
    let list = &script[from..from + script[from..].find("); wait $c").unwrap()];
    let list = list.replace("/data/local/tmp", dir.to_str().unwrap());
    let calls = dir.join("calls");
    let program = format!(
        "cmd() {{ echo package:/data/app/x/base.apk; }}; stat() {{ echo {apk_stamp}; }}; \
         dumpsys() {{ echo x >>{calls}; printf '  runtime permissions:\\n    android.permission.CAMERA: granted=false\\n    android.permission.RECORD_AUDIO: granted=true\\n  User 0: x\\n'; }}; \
         {list}",
        calls = calls.display()
    );
    let out = std::process::Command::new("sh").args(["-c", &program]).output().unwrap();
    let dumps = std::fs::read_to_string(&calls).map(|c| c.lines().count()).unwrap_or(0);
    (String::from_utf8_lossy(&out.stdout).trim().to_string(), dumps)
}

#[cfg(unix)]
#[test]
fn a_clear_state_launch_lists_the_permissions_once_per_install() {
    // dumpsys package is ~290 ms, most of a launch's wait before the app starts; the manifest's
    // permissions only change with an install, which changes the apk. Kept on the device, keyed
    // by the apk's path, time and size.
    let dir = tempfile::tempdir().unwrap();
    let want = "android.permission.CAMERA android.permission.RECORD_AUDIO";
    assert_eq!(permission_list(dir.path(), "1700000000123"), (want.to_string(), 1));
    // The same apk: read back, dumpsys not run again.
    assert_eq!(permission_list(dir.path(), "1700000000123"), (want.to_string(), 1));
    // Another install: listed again.
    assert_eq!(permission_list(dir.path(), "1700000009999"), (want.to_string(), 2));
}

#[test]
fn a_launch_that_cannot_tell_the_apk_apart_lists_the_permissions_every_time() {
    // No apk stamp (stat failed): nothing is read from the cache or kept in it.
    let script = launch(true);
    assert!(script.contains("[ \"$m\" -a \"$k\" = \"$m\" ]") && script.contains("[ \"$m\" ]&&echo"), "{script}");
    // A stop launch lists the ungranted ones, which change with each run: not cached.
    assert!(!launch(false).contains(".pp-"), "{}", launch(false));
}

#[test]
#[cfg(unix)]
fn a_recording_is_stopped_only_once_it_has_been_written_to() {
    // Stopped before its first frame, screenrecord leaves a file that is no video: on a slow
    // Android 14 emulator, 1.5 s after it was started.
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("clip.mp4");
    std::fs::write(&file, "").unwrap();
    let pkill = dir.path().join("pkill");
    std::fs::write(&pkill, format!("#!/bin/sh\n[ -s {} ] && echo \"written $*\" || echo \"empty $*\"\n", file.display())).unwrap();
    std::fs::set_permissions(&pkill, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap());
    let stop = std::process::Command::new("sh").arg("-c").arg(presto::android_device::stop_recording_script(&file.to_string_lossy())).env("PATH", path).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    std::fs::write(&file, "ftyp").unwrap();
    let out = String::from_utf8(stop.wait_with_output().unwrap().stdout).unwrap();
    assert_eq!(out, "written -INT screenrecord\n");
}
