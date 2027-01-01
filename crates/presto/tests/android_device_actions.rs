//! The Android device's actions against a stand-in agent on a local socket: what each one asks
//! the agent for, and what it makes of the replies. No adb, no device.

use presto::agent::{read_frame, write_frame, AgentClient};
use presto::android::{AndroidAgent, Display};
use presto::android_device::{launch_script, AndroidDevice};
use presto::device::{Act, Device, Key, LaunchOptions, Lift, Orientation};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

type Seen = Arc<Mutex<Vec<Value>>>;

/// A screen of `n` rows, as the agent sends it.
fn screen(n: usize) -> Value {
    let nodes: Vec<Value> = (0..n).map(|i| json!({"d": 1, "w": 0, "b": [0, i * 10, 1080, i * 10 + 10], "f": 34, "k": "android.widget.TextView", "t": format!("Row {i}")})).collect();
    json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": 1}], "nodes": nodes})
}

/// A device on a stand-in agent that answers each request with `reply`; the requests it got.
fn device(reply: impl Fn(&Value) -> Value + Send + 'static) -> (AndroidDevice, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let _hello = read_frame(&mut s).unwrap();
        while let Ok(req) = read_frame(&mut s) {
            log.lock().unwrap().push(req.clone());
            if write_frame(&mut s, &reply(&req)).is_err() {
                return;
            }
        }
    });
    let client = AgentClient::connect(addr, "t").unwrap();
    let agent = AndroidAgent::stand_in(client, Display { width: 1080, height: 2400, rotation: 0, sdk: 34 });
    (AndroidDevice::stand_in(agent), seen)
}

/// An agent that runs every command with exit status 0 and prints nothing.
fn quiet(_: &Value) -> Value {
    json!({"ok": true, "seq": 1, "code": 0, "out": "", "status": 0, "changed": true})
}

/// An agent whose commands print what `says` gives for the command line.
fn says(out: fn(&str) -> &'static str) -> impl Fn(&Value) -> Value + Send + 'static {
    move |req| {
        if req["op"] == "exec" {
            let line = req["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap_or("")).collect::<Vec<_>>().join(" ");
            return json!({"ok": true, "code": 0, "out": out(&line)});
        }
        quiet(req)
    }
}

/// Each exec's command line, in order.
fn execs(seen: &Seen) -> Vec<String> {
    seen.lock().unwrap().iter().filter(|r| r["op"] == "exec").map(|r| r["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap_or("")).collect::<Vec<_>>().join(" ")).collect()
}

/// The request an action went out as: held back, it goes with the settle after it.
fn sent(d: &mut AndroidDevice, seen: &Seen) -> Value {
    d.settle(Duration::from_millis(50), Duration::from_secs(1)).unwrap();
    let r = seen.lock().unwrap().last().unwrap().clone();
    assert_eq!(r["then"]["op"], "settle", "the settle went with it: {r}");
    r
}

#[test]
fn a_tap_goes_to_the_agent_with_the_settle_after_it() {
    let (mut d, seen) = device(quiet);
    d.tap(10, 20).unwrap();
    let r = sent(&mut d, &seen);
    assert_eq!((r["op"].clone(), r["x"].clone(), r["y"].clone()), (json!("tap"), json!(10), json!(20)));
}

#[test]
fn repeated_taps_go_one_at_a_time_and_the_last_with_the_settle() {
    let (mut d, seen) = device(quiet);
    d.taps(5, 6, 3, Duration::from_millis(1)).unwrap();
    let r = sent(&mut d, &seen);
    let ops: Vec<String> = seen.lock().unwrap().iter().map(|r| r["op"].as_str().unwrap().to_string()).collect();
    assert_eq!(ops, ["tap", "tap", "tap"], "{ops:?}");
    assert_eq!(r["x"], 5);
}

#[test]
fn a_long_press_a_swipe_and_a_drag_say_where_and_how_long() {
    let (mut d, seen) = device(quiet);
    d.long_press(1, 2, 700).unwrap();
    let r = sent(&mut d, &seen);
    assert_eq!((r["op"].clone(), r["ms"].clone()), (json!("press"), json!(700)));
    for (lift, fling, cancel) in [(Lift::Fling, true, false), (Lift::Still, false, false), (Lift::Cancel, false, true)] {
        d.swipe((1, 2), (3, 4), 250, lift).unwrap();
        let r = sent(&mut d, &seen);
        assert_eq!((r["op"].clone(), r["x2"].clone(), r["y2"].clone(), r["ms"].clone()), (json!("swipe"), json!(3), json!(4), json!(250)));
        assert_eq!((r["fling"].clone(), r["cancel"].clone()), (json!(fling), json!(cancel)), "{lift:?}");
    }
    d.drag((1, 2), (3, 4), 400, 600).unwrap();
    let r = sent(&mut d, &seen);
    assert_eq!((r["op"].clone(), r["hold"].clone(), r["ms"].clone()), (json!("drag"), json!(400), json!(600)));
}

#[test]
fn a_sideways_drag_let_go_is_given_time_to_snap_to_a_page() {
    // android-bench-windows 53100701075, app/onboarding: scrollUntilVisible's second drag went
    // down 74 ms after the first lifted (80 ms without an event is settled), before React
    // Native had begun to snap its pager to a page (its check comes a few frames after the
    // lift). The pager never snapped, and stayed between two pages.
    let settled_after = |from: (i32, i32), to: (i32, i32), lift: Lift| {
        let (mut d, seen) = device(quiet);
        d.act_and_settle(Act::Swipe(from, to, 120, lift), Duration::from_millis(300), Duration::from_secs(1)).unwrap();
        let all = seen.lock().unwrap().clone();
        let settle = all.iter().find(|r| r["op"] == "settle").cloned().or_else(|| all.iter().find_map(|r| r.get("then").cloned())).unwrap_or_else(|| panic!("{all:?}"));
        settle["quiet"].as_u64().unwrap()
    };
    // The run's own drags, half way down the screen: from the left, from the right.
    assert_eq!(settled_after((216, 1171), (864, 1171), Lift::Still), 300);
    assert_eq!(settled_after((864, 1171), (216, 1171), Lift::Still), 300);
    // Nothing snaps after the others: a fling is not waited for longer, nor is a list
    // scrolled up or down (cancelled: no list moves on).
    assert_eq!(settled_after((864, 1171), (216, 1171), Lift::Fling), 80);
    assert_eq!(settled_after((500, 1800), (500, 500), Lift::Cancel), 80);
    assert_eq!(settled_after((500, 1800), (500, 500), Lift::Still), 80);
}

#[test]
fn each_key_is_pressed_by_its_android_key_code() {
    let (mut d, seen) = device(quiet);
    let keys = [
        (Key::Enter, 66),
        (Key::Backspace, 67),
        (Key::Back, 4),
        (Key::Home, 3),
        (Key::Lock, 26),
        (Key::Power, 26),
        (Key::Tab, 61),
        (Key::Escape, 111),
        (Key::Space, 62),
        (Key::Menu, 82),
        (Key::Search, 84),
        (Key::VolumeUp, 24),
        (Key::VolumeDown, 25),
        (Key::Camera, 27),
        (Key::DpadUp, 19),
        (Key::DpadDown, 20),
        (Key::DpadLeft, 21),
        (Key::DpadRight, 22),
        (Key::DpadCenter, 23),
        (Key::MediaPlayPause, 85),
        (Key::MediaStop, 86),
        (Key::MediaNext, 87),
        (Key::MediaPrevious, 88),
        (Key::MediaRewind, 89),
        (Key::MediaFastForward, 90),
    ];
    for (key, code) in keys {
        assert_eq!(presto::android_device::keycode(key), code, "{key:?}");
        d.press_key(key).unwrap();
        let r = sent(&mut d, &seen);
        assert_eq!((r["op"].clone(), r["code"].clone()), (json!("key"), json!(code)), "{key:?}");
    }
}

#[test]
fn typing_an_erase_and_a_mark_are_held_for_the_settle_too() {
    let (mut d, seen) = device(quiet);
    d.input_text("abc").unwrap();
    assert_eq!(sent(&mut d, &seen)["text"], "abc");
    d.erase_text(2).unwrap();
    let r = sent(&mut d, &seen);
    assert_eq!((r["op"].clone(), r["count"].clone()), (json!("erase"), json!(2)));
    d.mark().unwrap();
    assert_eq!(sent(&mut d, &seen)["op"], "mark");
}

#[test]
fn text_the_agent_could_not_type_fails_the_step_when_its_reply_comes() {
    let (mut d, _) = device(|_| json!({"ok": true, "skipped": 2, "changed": true, "status": 0}));
    d.input_text("hello").unwrap();
    let e = d.settle(Duration::from_millis(50), Duration::from_secs(1)).unwrap_err().to_string();
    assert!(e.contains("2 characters of 'hello' could not be typed"), "{e}");
}

#[test]
fn a_held_program_that_fails_says_what_it_printed() {
    let (mut d, _) = device(|req| if req["op"] == "exec" { json!({"ok": true, "code": 1, "out": "no such app\n"}) } else { quiet(req) });
    let e = d.stop_app("com.app").unwrap_err().to_string();
    assert!(e.contains("cmd activity force-stop com.app failed (1): no such app"), "{e}");
}

#[test]
fn stopping_an_app_is_one_exec_marking_the_settle_and_a_kill_is_a_stop() {
    let (mut d, seen) = device(quiet);
    d.stop_app("com.app").unwrap();
    d.kill_app("com.app").unwrap();
    let reqs = seen.lock().unwrap().clone();
    assert_eq!(reqs.len(), 2, "{reqs:#?}");
    for r in &reqs {
        assert_eq!((r["mark"].clone(), r["argv"].clone(), r["then"]["op"].clone()), (json!(true), json!(["cmd", "activity", "force-stop", "com.app"]), json!("settle")));
    }
}

#[test]
fn clearing_an_apps_state_runs_pm_clear_and_a_failure_says_so() {
    let (mut d, seen) = device(quiet);
    d.clear_state("com.app").unwrap();
    assert_eq!(execs(&seen), ["cmd package clear com.app"]);
    let (mut d, _) = device(|_| json!({"ok": true, "code": 1, "out": "Failed\n"}));
    let e = d.clear_state("com.app").unwrap_err().to_string();
    assert!(e.contains("cmd package clear com.app failed (1): Failed"), "{e}");
}

#[test]
fn the_clipboard_is_set_and_read_through_the_agent() {
    let (mut d, seen) = device(|req| if req.get("text").is_some() { quiet(req) } else { json!({"ok": true, "text": "copied"}) });
    d.set_clipboard("hello").unwrap();
    assert_eq!(d.clipboard().unwrap(), "copied");
    let reqs = seen.lock().unwrap().clone();
    assert_eq!((reqs[0]["op"].clone(), reqs[0]["text"].clone()), (json!("clipboard"), json!("hello")));
    assert!(reqs[1].get("text").is_none());
}

#[test]
fn a_location_and_a_ping_are_one_request_each() {
    let (mut d, seen) = device(quiet);
    d.set_location(-36.85, 174.76).unwrap();
    d.ping().unwrap();
    let reqs = seen.lock().unwrap().clone();
    assert_eq!((reqs[0]["op"].clone(), reqs[0]["lat"].clone(), reqs[0]["lon"].clone()), (json!("location"), json!(-36.85), json!(174.76)));
    assert_eq!(reqs[1]["op"], "ping");
    assert_eq!((d.platform(), d.id().as_str(), d.adb().serial.as_str()), ("android", "stand-in", "stand-in"));
    assert_eq!(d.requests(), 2);
}

#[test]
fn an_orientation_is_set_in_the_system_and_waited_for_on_the_display() {
    // The agent reports the rotation the system was last told to take.
    let rotation = Arc::new(Mutex::new(0));
    let r = rotation.clone();
    let (mut d, seen) = device(move |req| {
        if req["op"] == "exec" {
            let argv = req["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap_or("")).collect::<Vec<_>>();
            if argv.contains(&"user_rotation") {
                *r.lock().unwrap() = argv[argv.len() - 1].parse::<i64>().unwrap();
            }
            return json!({"ok": true, "code": 0, "out": ""});
        }
        json!({"ok": true, "width": 2400, "height": 1080, "rotation": *r.lock().unwrap()})
    });
    for (o, rot) in [(Orientation::LandscapeLeft, 1), (Orientation::UpsideDown, 2), (Orientation::LandscapeRight, 3), (Orientation::Portrait, 0)] {
        d.set_orientation(o).unwrap();
        assert_eq!(*rotation.lock().unwrap(), rot, "{o:?}");
    }
    let all = execs(&seen);
    assert!(all.iter().any(|e| e == "cmd settings put system accelerometer_rotation 0"), "{all:#?}");
    assert!(all.iter().any(|e| e == "cmd settings put system user_rotation 3"), "{all:#?}");
}

#[test]
fn a_screen_that_does_not_rotate_says_so() {
    let (mut d, _) = device(|req| if req["op"] == "exec" { json!({"ok": true, "code": 0, "out": ""}) } else { json!({"ok": true, "width": 1080, "height": 2400, "rotation": 0}) });
    let e = d.set_orientation(Orientation::LandscapeLeft).unwrap_err().to_string();
    assert!(e.contains("the screen did not rotate"), "{e}");
}

#[test]
fn a_rotation_the_system_undoes_is_asked_for_again() {
    // Android 12 to 14, as the auto-rotation goes off: the system puts the rotation the screen
    // has into user_rotation, at times over the one just asked for, and the screen never turned.
    let user_rotation = Arc::new(Mutex::new((0, 0)));
    let u = user_rotation.clone();
    let (mut d, _) = device(move |req| {
        let mut at = u.lock().unwrap();
        if req["op"] != "exec" {
            return json!({"ok": true, "width": 1080, "height": 2400, "rotation": at.1});
        }
        if req["argv"][4] == "user_rotation" {
            at.0 += 1;
            // The first is undone.
            at.1 = if at.0 > 1 { req["argv"][5].as_str().unwrap().parse().unwrap() } else { 0 };
        }
        json!({"ok": true, "code": 0, "out": ""})
    });
    d.set_orientation(Orientation::LandscapeLeft).unwrap();
}

#[test]
fn airplane_mode_is_set_or_toggled_from_the_setting() {
    let (mut d, seen) = device(says(|line| if line.contains("airplane_mode_on") { "0\n" } else { "" }));
    d.set_airplane_mode(Some(false)).unwrap();
    d.set_airplane_mode(None).unwrap();
    assert_eq!(execs(&seen), ["cmd connectivity airplane-mode disable", "cmd settings get global airplane_mode_on", "cmd connectivity airplane-mode enable"]);
    let (mut d, seen) = device(says(|line| if line.contains("airplane_mode_on") { "1\n" } else { "" }));
    d.set_airplane_mode(None).unwrap();
    assert_eq!(execs(&seen).last().unwrap(), "cmd connectivity airplane-mode disable");
}

#[test]
fn dark_mode_is_set_read_and_toggled() {
    let (mut d, seen) = device(says(|line| if line.ends_with("uimode night") { "Night mode: yes\n" } else { "" }));
    assert!(d.dark_mode().unwrap());
    d.set_dark_mode(Some(true)).unwrap();
    d.set_dark_mode(None).unwrap();
    assert_eq!(execs(&seen), ["cmd uimode night", "cmd uimode night yes", "cmd uimode night", "cmd uimode night no"]);
    let (mut d, _) = device(says(|_| "Night mode: no\n"));
    assert!(!d.dark_mode().unwrap());
}

#[test]
fn dark_mode_that_android_does_not_change_is_an_error_that_says_so() {
    // Android 10 does not let the shell change it: the command said "Night mode: no" and exited
    // 0, and the step passed with the device in light mode.
    let (mut d, _) = device(says(|_| "Night mode: no\n"));
    let e = d.set_dark_mode(Some(true)).unwrap_err().to_string();
    assert!(e.contains("dark mode") && e.contains("Android 11"), "{e}");
    d.set_dark_mode(Some(false)).unwrap();
    let (mut d, _) = device(says(|_| "Night mode: yes\n"));
    d.set_dark_mode(Some(true)).unwrap();
}

#[test]
fn the_shade_of_android_10_and_older_is_the_status_bars_own_window() {
    let (mut d, _) = device(says(|line| if line.contains("mCurrentFocus") { "  mCurrentFocus=Window{a60a8fc u0 StatusBar}\n" } else { "" }));
    d.open_notifications().unwrap();
}

#[test]
fn the_notification_shade_is_asked_for_until_it_has_the_focus() {
    let (mut d, seen) = device(says(|line| if line.contains("mCurrentFocus") { "  mCurrentFocus=Window{1 u0 NotificationShade}\n" } else { "" }));
    d.open_notifications().unwrap();
    assert_eq!(execs(&seen)[0], "cmd statusbar expand-notifications");
    let (mut d, _) = device(says(|line| if line.contains("mCurrentFocus") { "  mCurrentFocus=Window{1 u0 com.app/.Main}\n" } else { "" }));
    let e = d.open_notifications().unwrap_err().to_string();
    assert!(e.contains("the notification shade did not open") && e.contains("com.app/.Main"), "{e}");
}

#[test]
fn animations_are_written_off_only_when_one_of_them_is_on() {
    let (mut d, seen) = device(says(|line| if line.contains("settings get") { "1.0\n0\n0.0\n" } else { "" }));
    d.disable_animations().unwrap();
    let all = execs(&seen);
    assert_eq!(all.len(), 2, "{all:#?}");
    assert!(all[1].contains("cmd settings put global $k 0"), "{all:#?}");
    let (mut d, seen) = device(says(|line| if line.contains("settings get") { "0\n0.0\n0\n" } else { "" }));
    d.disable_animations().unwrap();
    assert_eq!(execs(&seen).len(), 1);
}

const DUMPSYS: &str = "    runtime permissions:\n      android.permission.CAMERA: granted=false, flags=[ USER_SET]\n      android.permission.RECORD_AUDIO: granted=true\n    User 10:\n";

#[test]
fn the_permissions_not_granted_yet_are_listed_from_dumpsys() {
    let (mut d, seen) = device(says(|line| if line.contains("dumpsys package") { DUMPSYS } else { "" }));
    assert_eq!(d.ungranted_permissions("com.app").unwrap(), ["android.permission.CAMERA"]);
    assert!(execs(&seen)[0].contains("dumpsys package com.app | grep -E"), "{:?}", execs(&seen));
    let e = d.ungranted_permissions("com.app; reboot").unwrap_err().to_string();
    assert!(e.contains("unexpected app id"), "{e}");
}

#[test]
fn one_permission_change_is_an_exec_and_several_are_one_device_script() {
    let (mut d, seen) = device(quiet);
    d.set_permissions("com.app", &[("camera".into(), "allow".into())]).unwrap();
    d.set_permissions("com.app", &[("location".into(), "deny".into())]).unwrap();
    d.set_permissions("com.app", &[("all".into(), "allow".into())]).unwrap();
    let all = execs(&seen);
    assert_eq!(all[0], "cmd package grant com.app android.permission.CAMERA");
    assert!(all[1].starts_with("sh -c ") && all[1].contains("cmd package revoke com.app android.permission.ACCESS_FINE_LOCATION") && all[1].contains("wait;"), "{all:#?}");
    assert!(all[2].contains("for p in $(dumpsys package com.app | sed -n") && all[2].contains("cmd package grant com.app $p"), "{all:#?}");
}

#[test]
fn a_permission_value_or_name_presto_does_not_know_is_an_error_after_the_earlier_ones_ran() {
    let (mut d, seen) = device(quiet);
    let e = d.set_permissions("com.app", &[("camera".into(), "allow".into()), ("microphone".into(), "maybe".into())]).unwrap_err().to_string();
    assert!(e.contains("permission value `maybe` is not allow, deny or unset"), "{e}");
    assert_eq!(execs(&seen), ["cmd package grant com.app android.permission.CAMERA"], "the first one still ran");
    let e = d.set_permissions("com.app", &[("telepathy".into(), "allow".into())]).unwrap_err().to_string();
    assert!(e.contains("`telepathy` is not a permission presto knows"), "{e}");
}

#[test]
fn an_app_name_a_shell_could_misread_has_its_permissions_changed_one_exec_each() {
    let (mut d, seen) = device(says(|line| if line.contains("dumpsys package") { DUMPSYS } else { "" }));
    d.set_permissions("com.app;x", &[("all".into(), "deny".into())]).unwrap();
    let all = execs(&seen);
    assert!(all[0].starts_with("sh -c dumpsys package 'com.app;x' | grep -E"), "{all:#?}");
    assert!(all.contains(&"cmd package revoke com.app;x android.permission.CAMERA".to_string()), "{all:#?}");
    assert!(all.contains(&"cmd package revoke com.app;x android.permission.RECORD_AUDIO".to_string()), "{all:#?}");
}

#[test]
fn a_launch_script_passes_each_argument_as_the_kind_of_extra_its_value_looks_like() {
    let o = LaunchOptions {
        arguments: vec![("flag".into(), "true".into()), ("count".into(), "12".into()), ("zip".into(), "007".into()), ("zero".into(), "0".into()), ("name".into(), "two words".into())],
        ..Default::default()
    };
    let script = launch_script("com.app", Some("com.app/.Main"), &o);
    for want in ["--ez flag true", "--ei count 12", "--es zip 007", "--ei zero 0", "--es name 'two words'"] {
        assert!(script.contains(want), "{want} in {script}");
    }
}

#[test]
fn an_app_that_cannot_be_launched_says_so_and_a_bad_app_id_is_refused() {
    let (mut d, seen) = device(|_| json!({"ok": true, "code": 3, "out": "com.app is not installed, or has no launcher activity\n"}));
    let e = d.launch_app("com.app", &LaunchOptions::default()).unwrap_err().to_string();
    assert_eq!(e, "com.app is not installed, or has no launcher activity");
    let before = seen.lock().unwrap().len();
    let e = d.launch_app("com.app; reboot", &LaunchOptions { clear_keychain: true, ..Default::default() }).unwrap_err().to_string();
    assert!(e.contains("unexpected app id"), "{e}");
    assert_eq!(seen.lock().unwrap().len(), before, "nothing was sent");
}

#[test]
fn a_settle_that_brings_the_screen_back_keeps_it_for_the_next_read() {
    let (mut d, seen) = device(|_| screen(2));
    d.next_step_reads(true);
    d.tap(1, 1).unwrap();
    let settled = d.settle(Duration::from_millis(50), Duration::from_secs(1)).unwrap();
    assert!(!settled.timed_out);
    let n = seen.lock().unwrap().len();
    let tree = d.screen().unwrap();
    assert_eq!(tree.elements.len(), 2);
    assert_eq!(seen.lock().unwrap().len(), n, "the settle's screen was read, not asked for again");
    assert_eq!(seen.lock().unwrap()[0]["then"]["read"], true);
}

#[test]
fn a_second_read_asks_whether_anything_changed_and_keeps_the_screen_when_not() {
    let (mut d, seen) = device(|req| if req.get("after").is_some() { json!({"ok": true, "seq": 1, "unchanged": true}) } else { screen(4) });
    assert_eq!(d.screen().unwrap().elements.len(), 4);
    assert_eq!(d.screen().unwrap().elements.len(), 4);
    let second = seen.lock().unwrap()[1].clone();
    assert_eq!((second["after"].clone(), second["waitMs"].clone()), (json!(1), json!(0)));
}

#[test]
fn a_screen_after_a_change_is_the_new_one_and_the_old_one_when_nothing_changed() {
    let (mut d, seen) = device(|req| match req.get("waitMs").and_then(Value::as_u64) {
        Some(30) => json!({"ok": true, "seq": 1, "unchanged": true}),
        Some(40) => screen(6),
        _ => screen(3),
    });
    let first = d.screen().unwrap();
    let same = d.screen_after_change(first.clone(), Duration::from_millis(30)).unwrap();
    assert_eq!(same.elements.len(), 3);
    let newer = d.screen_after_change(first, Duration::from_millis(40)).unwrap();
    assert_eq!(newer.elements.len(), 6);
    assert_eq!(seen.lock().unwrap()[1]["after"], 1);
    // With no event count in hand (something was sent since), the screen is read afresh.
    d.ping().unwrap();
    let again = d.screen_after_change(newer, Duration::from_millis(30)).unwrap();
    assert_eq!(again.elements.len(), 3);
}

#[test]
fn a_checked_tap_that_found_another_screen_gives_that_screen_back_untapped() {
    let (mut d, _) = device(|_| screen(5));
    let first = d.screen().unwrap();
    let r = d.tap_if_unchanged_and_settle(&first, 1, 1, Duration::from_millis(50), Duration::from_secs(1)).unwrap();
    assert_eq!(r.unwrap_err().elements.len(), 5);
}

#[test]
fn the_look_after_back_has_the_agent_wait_for_the_keyboard_to_go() {
    // It came back at the first event after Back, the keyboard often still there: a slow device
    // was asked three times and more.
    let up = Arc::new(Mutex::new(true));
    let u = up.clone();
    let (mut d, seen) = device(move |req| {
        let look = if req["op"] == "windows" { req } else { &req["then"] };
        if look["op"] != "windows" {
            return quiet(req);
        }
        // An agent that waits for it is answered once it has gone; one that does not, before.
        let mut up = u.lock().unwrap();
        *up &= look["gone"].as_u64().is_none_or(|ms| ms < 4000);
        json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": if *up { 2 } else { 1 }, "active": true}]})
    });
    d.hide_keyboard().unwrap();
    let reqs = seen.lock().unwrap().clone();
    let looks = reqs.iter().filter(|r| r["op"] == "windows" || r["then"]["op"] == "windows").count();
    assert_eq!(looks, 2, "one before Back and one after: {reqs:#?}");
    assert!(reqs[0]["gone"].is_null(), "nothing to wait for before Back: {reqs:#?}");
}

#[test]
fn keyboard_windows_say_whether_one_is_up_and_back_closes_it_once() {
    let calls = Arc::new(Mutex::new(0));
    let c = calls.clone();
    let (mut d, seen) = device(move |req| {
        if req.get("then").map(|t| t["op"] == "windows").unwrap_or(false) || req["op"] == "windows" {
            let mut n = c.lock().unwrap();
            *n += 1;
            let kind = if *n == 1 { 2 } else { 1 };
            return json!({"ok": true, "seq": *n, "windows": [{"pkg": "com.app", "type": kind, "active": true}]});
        }
        quiet(req)
    });
    d.await_keyboard(Duration::from_millis(100), Duration::from_millis(10)).unwrap();
    d.hide_keyboard().unwrap();
    let reqs = seen.lock().unwrap().clone();
    assert!(reqs.iter().any(|r| r["op"] == "key" && r["code"] == 4), "Back was pressed: {reqs:#?}");
    assert_eq!(reqs.iter().filter(|r| r["op"] == "key").count(), 1, "{reqs:#?}");
    assert!(reqs.iter().any(|r| r["then"].get("after").is_some() && r["then"]["waitMs"].as_u64().is_some()), "the second look waits for an event: {reqs:#?}");
}

#[test]
fn with_no_keyboard_in_the_windows_a_field_without_focus_has_nothing_to_wait_for() {
    let (mut d, seen) = device(|req| if req["op"] == "windows" { json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": 1}]}) } else { screen(1) });
    d.await_keyboard(Duration::from_millis(100), Duration::from_millis(10)).unwrap();
    let ops: Vec<String> = seen.lock().unwrap().iter().map(|r| r["op"].as_str().unwrap().to_string()).collect();
    assert!(ops[0] == "windows" && ops.contains(&"screen".to_string()), "{ops:?}");
}

#[test]
fn connecting_to_a_device_by_its_serial_starts_its_agent_in_the_background() {
    let mut d = AndroidDevice::connect("no-such-device-presto").unwrap();
    let e = d.screen().unwrap_err().to_string();
    assert!(e.contains("the agent did not start"), "{e}");
}

#[test]
fn a_system_error_dialog_over_the_app_is_answered_and_the_screen_read_again() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let reads = AtomicUsize::new(0);
    let (mut d, seen) = device(move |req| {
        if req["op"] != "screen" {
            return quiet(req);
        }
        if reads.fetch_add(1, Ordering::SeqCst) > 0 {
            return screen(3);
        }
        json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": 1}, {"pkg": "android", "type": 2}], "nodes": [
            {"d": 0, "w": 1, "b": [28, 979, 1052, 1493], "f": 34, "k": "android.widget.FrameLayout", "t": ""},
            {"d": 1, "w": 1, "b": [60, 1000, 1000, 1100], "f": 34, "k": "android.widget.TextView", "t": "System UI isn't responding"},
            {"d": 1, "w": 1, "b": [60, 1350, 1000, 1450], "f": 34, "k": "android.widget.Button", "t": "Wait"}
        ]})
    });
    let tree = d.screen().unwrap();
    assert_eq!(tree.elements.len(), 3);
    assert!(tree.elements.iter().all(|e| e.text.starts_with("Row")), "the app's screen, not the dialog's");
    let taps: Vec<(i64, i64)> = seen.lock().unwrap().iter().filter(|r| r["op"] == "tap").map(|r| (r["x"].as_i64().unwrap(), r["y"].as_i64().unwrap())).collect();
    assert_eq!(taps, [(530, 1400)], "Wait was tapped");
}

#[test]
fn a_launch_that_shows_a_system_window_first_reads_the_screen_then_waits_for_the_apps_window() {
    let (mut d, seen) = device(|req| match req["op"].as_str() {
        Some("exec") => json!({"ok": true, "code": 0, "out": "", "seq": 1, "windows": [{"pkg": "android", "type": 2}]}),
        Some("windows") => json!({"ok": true, "seq": 2, "windows": [{"pkg": "com.app", "type": 1, "active": true}]}),
        Some("screen") => screen(1),
        _ => quiet(req),
    });
    d.launch_app("com.app", &LaunchOptions::default()).unwrap();
    let ops: Vec<String> = seen.lock().unwrap().iter().map(|r| r["op"].as_str().unwrap().to_string()).collect();
    assert!(ops.windows(2).any(|w| w == ["screen", "windows"]), "a full read for the system window, then the windows again: {ops:?}");
}

#[test]
fn a_screenshot_the_agent_sends_nothing_for_is_an_error() {
    let (mut d, _) = device(quiet);
    let e = d.screenshot().unwrap_err().to_string();
    assert_eq!(e, "the agent sent no screenshot");
}
