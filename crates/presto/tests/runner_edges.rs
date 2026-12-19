//! Running flows against a scripted fake device: the commands' less usual forms and failures.

use presto::flow::parse_flow;
use presto::runner::{FlowResult, FlowStatus, RunOptions, Runner, StepStatus};
use presto::testing::{node, FakeDevice, FakeScreen};
use std::path::Path;
use std::time::Duration;

fn opts() -> RunOptions {
    RunOptions {
        lookup_timeout: Duration::from_millis(300),
        optional_lookup_timeout: Duration::from_millis(150),
        condition_timeout: Duration::from_millis(150),
        ..Default::default()
    }
}

fn app() -> FakeDevice {
    let mut d = FakeDevice::new();
    d.add_screen("home", FakeScreen::new(vec![node("Sign in", [100, 100, 300, 160]).goes_to("welcome")]));
    d.add_screen("welcome", FakeScreen::new(vec![node("Welcome", [100, 100, 300, 160])]));
    d.show("home");
    d
}

fn run(d: &mut FakeDevice, yaml: &str) -> FlowResult {
    Runner::new(d, opts()).run_flow(&parse_flow(yaml, None).unwrap())
}

fn run_in(d: &mut FakeDevice, flows: &Path, out: &Path, cmds: &str) -> FlowResult {
    let flow = parse_flow(&format!("appId: a\n---\n{cmds}"), Some(&flows.join("main.yaml"))).unwrap();
    Runner::new(d, RunOptions { output_dir: Some(out.to_path_buf()), ..opts() }).run_flow(&flow)
}

fn fails(d: &mut FakeDevice, cmds: &str) -> String {
    let r = run(d, &format!("appId: a\n---\n{cmds}"));
    assert_eq!(r.status, FlowStatus::Failed, "{:?}", r.steps);
    r.error.unwrap()
}

#[test]
fn a_repeat_with_neither_a_count_nor_a_condition_says_what_it_needs() {
    let e = fails(&mut app(), "- repeat:\n    commands:\n      - back\n");
    assert!(e.contains("repeat needs `times` or `while`"), "{e}");
}

#[test]
fn a_retry_whose_count_is_not_a_number_says_so() {
    let e = fails(&mut app(), "- retry:\n    maxRetries: lots\n    commands:\n      - back\n");
    assert!(e.contains("maxRetries must be a number"), "{e}");
}

#[test]
fn the_attempts_a_retry_gave_up_on_are_warnings_and_only_the_last_one_fails_the_flow() {
    let mut d = app();
    let r = run(&mut d, "appId: a\n---\n- retry:\n    maxRetries: 2\n    commands:\n      - tapOn: Never there\n");
    assert_eq!(r.status, FlowStatus::Failed);
    let failed = r.steps.iter().filter(|s| s.status == StepStatus::Failed).count();
    let warned = r.steps.iter().filter(|s| s.status == StepStatus::Warned).count();
    assert_eq!((warned, failed), (2, 2), "two earlier attempts warned; the last one and the retry itself failed: {:?}", r.steps);
}

#[test]
fn a_script_whose_condition_is_not_met_is_skipped_unread() {
    let mut d = app();
    let r = run(&mut d, "appId: a\n---\n- runScript:\n    file: missing.js\n    when:\n      true: \"false\"\n");
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    assert_eq!(r.steps[0].status, StepStatus::Skipped);
}

#[test]
fn a_flows_env_is_set_before_its_commands_and_expands_in_them() {
    let mut d = app();
    let r = run(&mut d, "appId: a\nenv:\n  GREETING: hi there\n---\n- inputText: ${GREETING}!\n");
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    assert_eq!(d.log, vec!["text hi there!"]);
}

#[test]
fn every_kind_of_random_input_types_something() {
    for name in ["inputRandomPersonName", "inputRandomCityName", "inputRandomCountryName", "inputRandomColorName", "inputRandomText"] {
        let mut d = app();
        let r = run(&mut d, &format!("appId: a\n---\n- {name}\n"));
        assert_eq!(r.status, FlowStatus::Passed, "{name}: {:?}", r.error);
        let typed = d.log.last().and_then(|l| l.strip_prefix("text ")).unwrap_or_else(|| panic!("{name}: {:?}", d.log));
        assert!(!typed.trim().is_empty(), "{name}");
    }
    let mut d = app();
    run(&mut d, "appId: a\n---\n- inputRandomText:\n    length: 5\n");
    assert!(d.log.last().unwrap().strip_prefix("text ").is_some_and(|t| !t.is_empty()), "{:?}", d.log);
}

#[test]
fn a_travel_point_that_is_not_a_latitude_and_longitude_is_refused() {
    let e = fails(&mut app(), "- travel:\n    points:\n      - nowhere\n");
    assert!(e.contains("`nowhere` is not latitude,longitude"), "{e}");
}

#[test]
fn a_reference_screenshot_named_without_an_extension_is_a_png_and_is_compared_on_the_next_run() {
    let flows = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut d = app();
    let r = run_in(&mut d, flows.path(), out.path(), "- assertScreenshot: home\n");
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    assert!(flows.path().join("home.png").exists(), "the first run records it");
    let r = run_in(&mut d, flows.path(), out.path(), "- assertScreenshot: home\n");
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    // A different screen is below the threshold and saved beside the others.
    d.shot = Some(presto::image_util::solid_png(4, 8, [0, 0, 0]));
    let r = run_in(&mut d, flows.path(), out.path(), "- assertScreenshot: home\n");
    assert_eq!(r.status, FlowStatus::Failed);
    assert!(r.error.unwrap().contains("like home.png"), "named");
    assert!(out.path().join("home_actual.png").exists());
}

#[test]
fn a_screenshot_can_be_cropped_to_an_element() {
    let flows = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut d = app();
    d.shot = Some(presto::image_util::solid_png(400, 800, [10, 200, 30]));
    let r = run_in(&mut d, flows.path(), out.path(), "- takeScreenshot:\n    path: part\n    cropOn:\n      text: Sign in\n");
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    let png = std::fs::read(out.path().join("part.png")).unwrap();
    let whole = presto::image_util::solid_png(400, 800, [10, 200, 30]);
    assert!(png.len() < whole.len(), "a crop of the 200x60 button is smaller than the screen: {} vs {}", png.len(), whole.len());
}
