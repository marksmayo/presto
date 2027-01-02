//! Interactive sessions: commands run one at a time, the passing ones saved as a flow.

use presto::runner::RunOptions;
use presto::session::Session;
use presto::testing::{node, FakeDevice, FakeScreen};
use std::time::Duration;

fn app() -> FakeDevice {
    let mut d = FakeDevice::new();
    d.add_screen("home", FakeScreen::new(vec![node("Sign in", [100, 100, 300, 160]).goes_to("welcome")]));
    d.add_screen("welcome", FakeScreen::new(vec![node("Welcome", [100, 100, 300, 160])]));
    d.show("home");
    d
}

fn session() -> Session {
    Session::new("com.app", RunOptions { lookup_timeout: Duration::from_millis(200), optional_lookup_timeout: Duration::from_millis(100), ..Default::default() })
}

#[test]
fn passing_commands_are_kept_and_saved_as_a_flow() {
    let mut d = app();
    let mut s = session();
    let out = s.run(&mut d, &["tapOn: Sign in".into(), "assertVisible: Welcome".into()]);
    assert!(out.iter().all(|r| r.passed), "{out:?}");
    assert_eq!(d.log, vec!["tap 200,130"]);
    assert_eq!(s.flow_yaml(), "appId: com.app\n---\n- tapOn: Sign in\n- assertVisible: Welcome\n");
    let flow = presto::flow::parse_flow(&s.flow_yaml(), None).unwrap();
    assert_eq!(flow.commands.len(), 2);
}

#[test]
fn a_failing_command_is_reported_not_kept_and_stops_the_rest() {
    let mut d = app();
    let mut s = session();
    let out = s.run(&mut d, &["tapOn: Register".into(), "tapOn: Sign in".into()]);
    assert_eq!(out.len(), 1, "the rest do not run");
    assert!(!out[0].passed && out[0].error.as_deref().unwrap_or("").contains("Register"), "{out:?}");
    assert_eq!(s.log(), &[] as &[String]);
}

#[test]
fn a_command_that_is_not_valid_yaml_or_maestro_is_an_error_not_a_crash() {
    let mut d = app();
    let mut s = session();
    let out = s.run(&mut d, &["tapOnTheMoon: true".into()]);
    assert!(!out[0].passed && out[0].error.as_deref().unwrap_or("").contains("tapOnTheMoon"), "{out:?}");
}

#[test]
fn clear_starts_the_recording_over() {
    let mut d = app();
    let mut s = session();
    s.run(&mut d, &["tapOn: Sign in".into()]);
    s.clear();
    assert_eq!(s.flow_yaml(), "appId: com.app\n---\n");
}

#[test]
fn a_multi_line_command_is_kept_whole() {
    let mut d = app();
    let mut s = session();
    let out = s.run(&mut d, &["tapOn:\n  text: Sign in".into()]);
    assert!(out[0].passed, "{out:?}");
    assert_eq!(s.flow_yaml(), "appId: com.app\n---\n- tapOn:\n    text: Sign in\n");
}

#[test]
fn a_session_on_ios_is_given_the_time_its_agents_first_start_takes() {
    // The agent is built on its first start, up to ten minutes on a new Mac: at 60 s the session
    // was killed, and the next start began the build again.
    use presto::session::start_limit;
    assert!(start_limit("ios") > presto::ios::AGENT_START, "{:?}", start_limit("ios"));
    for p in ["android", "web"] {
        assert_eq!(start_limit(p), Duration::from_secs(60), "{p}");
    }
}

#[test]
fn a_recording_started_in_a_session_goes_on_until_a_later_command_stops_it() {
    // Each command is a run of its own, and a flow's end stops a recording it left running: this
    // one's end is the session's `stopRecording`.
    let mut d = app();
    let mut s = session();
    for command in ["startRecording: take", "tapOn: Sign in", "stopRecording"] {
        let out = s.run(&mut d, &[command.into()]);
        assert!(out[0].passed, "{out:?}");
    }
    assert_eq!(d.log, vec!["record take.mp4", "tap 200,130", "stop recording"]);
}
