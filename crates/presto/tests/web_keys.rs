//! What the web back end says of a key and of a permission, with no browser: the key a page
//! hears for each of presto's keys, and the browser's name for each permission a flow names.

use presto::device::Key;
use presto::web::{key_event, permission_name};

#[test]
fn each_key_a_page_can_hear_has_its_key_code_virtual_code_and_text() {
    let heard = [
        (Key::Enter, ("Enter", "Enter", 13, "\r")),
        (Key::DpadCenter, ("Enter", "Enter", 13, "\r")),
        (Key::Backspace, ("Backspace", "Backspace", 8, "")),
        (Key::Tab, ("Tab", "Tab", 9, "")),
        (Key::Escape, ("Escape", "Escape", 27, "")),
        (Key::Space, (" ", "Space", 32, " ")),
        (Key::DpadUp, ("ArrowUp", "ArrowUp", 38, "")),
        (Key::DpadDown, ("ArrowDown", "ArrowDown", 40, "")),
        (Key::DpadLeft, ("ArrowLeft", "ArrowLeft", 37, "")),
        (Key::DpadRight, ("ArrowRight", "ArrowRight", 39, "")),
    ];
    for (key, event) in heard {
        assert_eq!(key_event(key), Some(event), "{key:?}");
    }
}

#[test]
fn a_key_a_page_has_no_such_thing_as_is_not_heard() {
    for key in [Key::Home, Key::Power, Key::VolumeUp, Key::Menu, Key::Back] {
        assert_eq!(key_event(key), None, "{key:?}");
    }
}

#[test]
fn a_flows_permission_names_are_the_browsers_in_any_case() {
    for (flow, browser) in [
        ("location", "geolocation"),
        ("Geolocation", "geolocation"),
        ("camera", "camera"),
        ("microphone", "microphone"),
        ("AUDIO", "microphone"),
        ("notifications", "notifications"),
        ("clipboard", "clipboard-read"),
        ("midi", "midi"),
    ] {
        assert_eq!(permission_name(flow), Some(browser), "{flow}");
    }
    assert_eq!(permission_name("bluetooth"), None);
}
