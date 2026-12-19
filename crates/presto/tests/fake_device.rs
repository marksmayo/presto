//! The stand-in device flows are tested against, as a test of its own: what it answers of
//! itself, so that a test that relies on it relies on what it says.

use presto::device::{Device, Key};
use presto::testing::FakeDevice;

#[test]
fn a_new_device_is_an_android_one_with_a_screen_of_1080_by_2400() {
    let mut d = FakeDevice::default();
    assert_eq!(d.platform(), "android");
    let r = d.screen_rect().unwrap();
    assert_eq!((r.left, r.top, r.right, r.bottom), (0, 0, 1080, 2400));
    assert_eq!(d.rect_reads, 1);
    d.platform = "ios";
    assert_eq!(d.platform(), "ios");
}

#[test]
fn its_dark_mode_is_the_one_set_and_toggles_when_none_is_asked_for() {
    let mut d = FakeDevice::new();
    assert!(!d.dark_mode().unwrap());
    d.set_dark_mode(Some(true)).unwrap();
    assert!(d.dark_mode().unwrap());
    d.set_dark_mode(None).unwrap();
    assert!(!d.dark_mode().unwrap());
    assert_eq!(d.log, ["dark true", "dark false"]);
}

#[test]
fn a_mark_forgets_what_changed_and_a_wheel_drag_reaches_as_far_as_the_device_says() {
    let mut d = FakeDevice::new();
    d.changed_since_mark = true;
    d.mark().unwrap();
    assert!(!d.changed_since_mark);
    assert_eq!(d.wheel_drag_reach((0, 0), true), None);
    d.drag_reach = Some(300);
    assert_eq!(d.wheel_drag_reach((0, 0), true), Some(300));
    assert_eq!(d.wheel_drag_reach((5, 5), false), Some(300));
}

#[test]
fn back_closes_the_keyboard_before_it_goes_back() {
    let mut d = FakeDevice::new();
    d.keyboard = true;
    d.press_key(Key::Back).unwrap();
    assert!(!d.keyboard);
    assert_eq!(d.log, ["key Back"]);
}

#[test]
fn a_session_knows_its_app() {
    use presto::runner::RunOptions;
    use presto::session::Session;
    assert_eq!(Session::new("com.app", RunOptions::default()).app_id(), "com.app");
}
