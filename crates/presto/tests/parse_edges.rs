//! The odd shapes of a flow file and the names a flow gives keys and orientations.

use presto::device::{Key, Orientation};
use presto::flow::{parse_flow, Cmd, RandomKind};

fn cmds(yaml: &str) -> Vec<Cmd> {
    parse_flow(&format!("appId: a\n---\n{yaml}\n"), None).unwrap().commands.into_iter().map(|c| c.cmd).collect()
}

fn why(text: &str) -> String {
    parse_flow(text, None).unwrap_err().to_string()
}

#[test]
fn a_flow_with_only_a_header_has_no_commands_and_a_file_with_nothing_in_it_has_no_header() {
    let flow = parse_flow("appId: com.example\n", None).unwrap();
    assert_eq!(flow.config.app_id.as_deref(), Some("com.example"));
    assert!(flow.commands.is_empty());
    assert!(parse_flow("appId: a\n---\n", None).unwrap().commands.is_empty());
    assert!(why("").contains("the flow header must be a map"), "{}", why(""));
}

#[test]
fn a_flow_of_three_documents_says_how_many_it_has() {
    let e = why("appId: a\n---\n- launchApp\n---\n- back\n");
    assert!(e.contains("this file has 3 documents"), "{e}");
}

#[test]
fn commands_that_are_not_a_list_and_items_with_two_commands_are_refused() {
    let e = why("appId: a\n---\nlaunchApp\n");
    assert!(e.contains("the commands must be a list"), "{e}");
    let e = why("appId: a\n---\n- tapOn: Sign in\n  scroll: down\n");
    assert!(e.contains("one command per list item; found tapOn, scroll"), "{e}");
}

#[test]
fn the_random_input_commands_name_what_they_make() {
    let kinds = [
        ("inputRandomCityName", RandomKind::CityName),
        ("inputRandomCountryName", RandomKind::CountryName),
        ("inputRandomColorName", RandomKind::ColorName),
    ];
    for (name, kind) in kinds {
        assert_eq!(cmds(&format!("- {name}")), [Cmd::InputRandom { kind, length: None }], "{name}");
    }
}

#[test]
fn set_permissions_lists_each_permission_and_its_value() {
    let c = cmds("- setPermissions:\n    appId: com.app\n    permissions:\n      camera: allow\n      location: deny\n");
    assert_eq!(c, [Cmd::SetPermissions { app_id: Some("com.app".into()), permissions: vec![("camera".into(), "allow".into()), ("location".into(), "deny".into())] }]);
    let e = why("appId: a\n---\n- setPermissions:\n    permissions: all\n");
    assert!(e.contains("`permissions` must be a map"), "{e}");
}

#[test]
fn add_media_takes_a_file_a_list_of_files_or_a_map_with_files() {
    assert_eq!(cmds("- addMedia: one.png"), [Cmd::AddMedia { files: vec!["one.png".into()] }]);
    assert_eq!(cmds("- addMedia:\n    - a.png\n    - b.mp4"), [Cmd::AddMedia { files: vec!["a.png".into(), "b.mp4".into()] }]);
    assert_eq!(cmds("- addMedia:\n    files:\n      - c.png"), [Cmd::AddMedia { files: vec!["c.png".into()] }]);
}

#[test]
fn a_run_flow_that_is_not_met_runs_its_else_as_a_list_a_file_or_not_at_all() {
    let Cmd::RunFlow(r) = &cmds("- runFlow:\n    when:\n      visible: Hi\n    commands:\n      - back\n    else:\n      - launchApp")[0] else { panic!() };
    assert_eq!(r.else_commands.len(), 1);
    assert_eq!(r.else_file, None);
    let Cmd::RunFlow(r) = &cmds("- runFlow:\n    when:\n      visible: Hi\n    commands:\n      - back\n    elseCommands:\n      - launchApp\n      - back")[0] else { panic!() };
    assert_eq!(r.else_commands.len(), 2);
    let Cmd::RunFlow(r) = &cmds("- runFlow:\n    when:\n      visible: Hi\n    commands:\n      - back\n    else: other.yaml")[0] else { panic!() };
    assert_eq!((r.else_file.as_deref(), r.else_commands.len()), (Some("other.yaml"), 0));
    let e = why("appId: a\n---\n- runFlow:\n    commands:\n      - back\n    else:\n      key: value\n");
    assert!(e.contains("`else` must be a flow file or a list of commands"), "{e}");
}

#[test]
fn every_key_a_flow_can_press_has_its_names_in_any_case_and_spacing() {
    let names = [
        ("Enter", Key::Enter),
        ("Delete", Key::Backspace),
        ("backspace", Key::Backspace),
        ("Back", Key::Back),
        ("HOME", Key::Home),
        ("lock", Key::Lock),
        ("tab", Key::Tab),
        ("Escape", Key::Escape),
        ("Space", Key::Space),
        ("Menu", Key::Menu),
        ("Search", Key::Search),
        ("Power", Key::Power),
        ("Volume Up", Key::VolumeUp),
        ("volume down", Key::VolumeDown),
        ("Camera", Key::Camera),
        ("Remote Dpad Up", Key::DpadUp),
        ("Remote Dpad Down", Key::DpadDown),
        ("Remote Dpad Left", Key::DpadLeft),
        ("Remote Dpad Right", Key::DpadRight),
        ("Remote Dpad Center", Key::DpadCenter),
        ("Remote Media Play Pause", Key::MediaPlayPause),
        ("Remote Media Stop", Key::MediaStop),
        ("Remote Media Next", Key::MediaNext),
        ("Remote Media Previous", Key::MediaPrevious),
        ("Remote Media Rewind", Key::MediaRewind),
        ("Remote Media Fast Forward", Key::MediaFastForward),
    ];
    for (name, key) in names {
        assert_eq!(Key::parse(name), Some(key), "{name}");
    }
    assert_eq!(Key::parse("Hyperspace"), None);
}

#[test]
fn an_orientation_is_named_with_spaces_dashes_or_underscores() {
    let names = [
        ("portrait", Orientation::Portrait),
        ("Landscape Left", Orientation::LandscapeLeft),
        ("LANDSCAPE", Orientation::LandscapeLeft),
        ("landscape-right", Orientation::LandscapeRight),
        ("UPSIDE_DOWN", Orientation::UpsideDown),
        ("portrait upside down", Orientation::UpsideDown),
    ];
    for (name, o) in names {
        assert_eq!(Orientation::parse(name), Some(o), "{name}");
    }
    assert_eq!(Orientation::parse("sideways"), None);
}

#[test]
fn a_command_that_looks_for_an_element_is_refused_when_it_names_none() {
    // With no selector it matched any element: an assertion that could not fail.
    for cmd in ["assertVisible", "assertVisible:", "assertVisible: {optional: true}", "assertNotVisible:", "copyTextFrom:", "assertVisible: {below: {}}"] {
        let e = why(&format!("appId: a\n---\n- {cmd}\n"));
        assert!(e.contains("needs a selector"), "{cmd}: {e}");
    }
    for cmd in ["extendedWaitUntil: {timeout: 100}", "extendedWaitUntil: {visible: }"] {
        let e = why(&format!("appId: a\n---\n- {cmd}\n"));
        assert!(e.contains("needs `visible:` or `notVisible:`"), "{cmd}: {e}");
    }
}

#[test]
fn a_list_given_to_a_command_that_takes_none_is_refused_not_ignored() {
    for cmd in ["assertVisible: [Home]", "launchApp: [com.a]", "runFlow: [a.yaml]", "back: [x]"] {
        let e = why(&format!("appId: a\n---\n- {cmd}\n"));
        assert!(e.contains("takes no list"), "{cmd}: {e}");
    }
    assert!(matches!(&cmds("- addMedia: [a.png, b.png]")[0], Cmd::AddMedia { files } if files.len() == 2));
}
