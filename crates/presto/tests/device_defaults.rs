//! What a device that implements only the required methods does for the rest: the defaults of
//! `Device`, which most back ends override.

use anyhow::Result;
use presto::device::{await_keyboard_reading, Act, Device, Key, LaunchOptions, Lift, Orientation, Settled};
use presto::screen::{Element, ScreenTree, EDITABLE, FOCUSED, KEYBOARD};
use std::path::Path;
use std::time::Duration;

/// Records what it was asked, and shows the screen it was given.
struct Bare {
    screen: ScreenTree,
    calls: Vec<String>,
}

impl Bare {
    fn new(elements: Vec<Element>) -> Bare {
        Bare { screen: ScreenTree::new(elements, 1080, 2400), calls: Vec::new() }
    }
    fn log(&mut self, what: String) -> Result<()> {
        self.calls.push(what);
        Ok(())
    }
}

impl Device for Bare {
    fn platform(&self) -> &'static str {
        "bare"
    }
    fn screen(&mut self) -> Result<ScreenTree> {
        self.calls.push("screen".into());
        Ok(self.screen.clone())
    }
    fn tap(&mut self, x: i32, y: i32) -> Result<()> {
        self.log(format!("tap {x},{y}"))
    }
    fn long_press(&mut self, x: i32, y: i32, ms: u64) -> Result<()> {
        self.log(format!("long {x},{y},{ms}"))
    }
    fn swipe(&mut self, from: (i32, i32), to: (i32, i32), ms: u64, _end: Lift) -> Result<()> {
        self.log(format!("swipe {from:?}{to:?} {ms}"))
    }
    fn press_key(&mut self, key: Key) -> Result<()> {
        self.log(format!("key {key:?}"))
    }
    fn input_text(&mut self, text: &str) -> Result<()> {
        self.log(format!("type {text}"))
    }
    fn erase_text(&mut self, chars: usize) -> Result<()> {
        self.log(format!("erase {chars}"))
    }
    fn mark(&mut self) -> Result<()> {
        self.log("mark".into())
    }
    fn settle(&mut self, _no_change: Duration, _timeout: Duration) -> Result<Settled> {
        self.calls.push("settle".into());
        Ok(Settled { changed: true, timed_out: false })
    }
    fn launch_app(&mut self, app: &str, _opts: &LaunchOptions) -> Result<()> {
        self.log(format!("launch {app}"))
    }
    fn stop_app(&mut self, app: &str) -> Result<()> {
        self.log(format!("stop {app}"))
    }
    fn clear_state(&mut self, app: &str) -> Result<()> {
        self.log(format!("clear {app}"))
    }
}

const NO: Duration = Duration::from_millis(1);

fn element(flags: u32) -> Element {
    Element { flags, ..Default::default() }
}

fn refused<T>(r: Result<T>, what: &str) {
    let e = r.err().unwrap_or_else(|| panic!("{what} was accepted")).to_string();
    assert_eq!(e, format!("{what} is not supported on this device"));
}

#[test]
fn what_a_device_cannot_do_it_says_so_by_name() {
    let mut d = Bare::new(vec![]);
    refused(d.open_link("https://example.com", None, true), "openLink");
    refused(d.hide_keyboard(), "hideKeyboard");
    refused(d.screenshot(), "screenshots");
    refused(d.set_orientation(Orientation::Portrait), "setOrientation");
    refused(d.set_location(1.0, 2.0), "setLocation");
    refused(d.set_airplane_mode(None), "airplane mode");
    refused(d.set_permissions("app", &[]), "setPermissions");
    refused(d.add_media(&[Path::new("a.png")]), "addMedia");
    refused(d.set_dark_mode(Some(true)), "dark mode");
    refused(d.dark_mode(), "dark mode");
    refused(d.start_recording(Path::new("r.mp4")), "recording");
    refused(d.stop_recording(), "recording");
    refused(d.drag((0, 0), (1, 1), 10, 10), "dragAndDrop");
    refused(d.open_notifications(), "openNotifications");
    assert!(d.calls.is_empty(), "nothing reached the device: {:?}", d.calls);
}

#[test]
fn a_device_that_cannot_open_a_link_also_fails_the_open_and_settle() {
    let mut d = Bare::new(vec![]);
    refused(d.open_link_and_settle("https://example.com", None, false, NO, NO), "openLink");
    assert!(!d.calls.contains(&"settle".to_string()), "no settle after a failed link");
}

#[test]
fn the_defaults_that_do_nothing_say_nothing_happened() {
    let mut d = Bare::new(vec![]);
    assert!(d.set_clipboard("text").is_ok());
    assert!(d.clear_keychain().is_ok());
    assert_eq!(d.id(), "");
    assert!(d.close().is_none());
    assert!(!d.link_cannot_prompt());
    assert!(!d.touched_while_busy());
    assert!(!d.launch_sets_permissions());
    assert!(!d.scrolls_any_distance());
    assert_eq!(d.wheel_drag_reach((0, 0), true), None);
    assert!(!d.scroll_still().unwrap());
    assert_eq!(d.recognize_text().unwrap().map(|l| l.len()), None);
    assert!(d.render_glyph("star", &[12, 24]).unwrap().is_none());
    d.next_step_reads(true);
    d.next_step_types(true);
    d.next_step_expects(Some("text"));
    d.next_step_expects_id(Some("id"));
    assert!(d.calls.is_empty());
}

#[test]
fn the_timings_have_the_defaults_a_flow_relies_on() {
    let d = Bare::new(vec![]);
    assert_eq!(d.scroll_quiet(), Duration::from_millis(300));
    assert_eq!(d.repeat_tap_interval(), Duration::from_millis(100));
}

#[test]
fn a_kill_is_a_stop_unless_the_device_knows_better() {
    let mut d = Bare::new(vec![]);
    d.kill_app("com.example").unwrap();
    assert_eq!(d.calls, ["stop com.example"]);
}

#[test]
fn repeated_taps_go_one_after_another_and_a_count_of_none_is_one_tap() {
    let mut d = Bare::new(vec![]);
    d.taps(5, 6, 3, NO).unwrap();
    assert_eq!(d.calls, ["tap 5,6", "tap 5,6", "tap 5,6"]);
    d.calls.clear();
    d.taps(7, 8, 0, NO).unwrap();
    assert_eq!(d.calls, ["tap 7,8"]);
}

#[test]
fn every_action_is_followed_by_the_settle() {
    let mut d = Bare::new(vec![]);
    let acts = [
        (Act::Tap(1, 2), "tap 1,2"),
        (Act::Swipe((1, 2), (3, 4), 50, Lift::Fling), "swipe (1, 2)(3, 4) 50"),
        (Act::Key(Key::Enter), "key Enter"),
        (Act::Type("hi"), "type hi"),
        (Act::Erase(3), "erase 3"),
    ];
    for (act, call) in acts {
        d.calls.clear();
        let settled = d.act_and_settle(act, NO, NO).unwrap();
        assert_eq!(d.calls, [call, "settle"]);
        assert!(settled.changed && !settled.timed_out);
    }
}

#[test]
fn a_tap_on_an_unchanged_screen_is_left_to_the_caller_and_the_screen_is_read_afresh() {
    let mut d = Bare::new(vec![element(0)]);
    let before = d.screen.clone();
    let now = d.tap_if_unchanged(&before, 1, 2).unwrap().expect("untapped: the device cannot check");
    assert_eq!(now.elements.len(), 1);
    assert_eq!(d.calls, ["screen"], "no tap was made");
    d.calls.clear();
    let outcome = d.tap_if_unchanged_and_settle(&before, 1, 2, NO, NO).unwrap();
    assert!(outcome.is_err(), "the screen comes back untapped, no settle");
    assert_eq!(d.calls, ["screen"]);
}

#[test]
fn the_screen_is_read_for_its_size_a_fresh_read_and_a_look_after_a_change() {
    let mut d = Bare::new(vec![]);
    let rect = d.screen_rect().unwrap();
    assert_eq!((rect.left, rect.top, rect.right, rect.bottom), (0, 0, 1080, 2400));
    d.calls.clear();
    d.fresh_screen().unwrap();
    d.screen_to_act_on().unwrap();
    let current = d.screen.clone();
    let after = d.screen_after_change(current, Duration::from_secs(60)).unwrap();
    assert_eq!(after.width, 1080);
    assert_eq!(d.calls, ["screen", "screen", "screen"], "the pause is capped: this returned at once");
}

#[test]
fn hide_keyboard_and_settle_on_a_device_without_one_is_the_hide_keyboard_error() {
    let mut d = Bare::new(vec![]);
    refused(d.hide_keyboard_and_settle(NO, NO), "hideKeyboard");
}

#[test]
fn the_keyboard_is_waited_for_only_while_a_field_has_focus_and_none_shows() {
    // A keyboard is up: no wait.
    let mut up = Bare::new(vec![element(FOCUSED | EDITABLE), element(KEYBOARD)]);
    await_keyboard_reading(&mut up, Duration::from_secs(30), NO).unwrap();
    assert_eq!(up.calls, ["screen"]);
    // No field has focus: no wait.
    let mut none = Bare::new(vec![element(0)]);
    await_keyboard_reading(&mut none, Duration::from_secs(30), NO).unwrap();
    assert_eq!(none.calls, ["screen"]);
    // A field has focus and no keyboard comes: it reads until the wait is over.
    let mut late = Bare::new(vec![element(FOCUSED | EDITABLE)]);
    let started = std::time::Instant::now();
    late.await_keyboard(Duration::from_millis(60), Duration::from_millis(10)).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(60));
    assert!(late.calls.len() > 1, "read again while it waited: {}", late.calls.len());
}
