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

/// A run of `main` in a folder that also holds the files given (name, text).
fn run_with_files(d: &mut FakeDevice, files: &[(&str, &str)], main: &str) -> FlowResult {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    run_in(d, dir.path(), &dir.path().join("out"), main)
}

#[test]
fn the_values_in_a_subflows_a_scripts_and_a_shells_env_are_masked_in_errors() {
    // A subflow's own `env:` header.
    let sub = ("login.yaml", "appId: a\nenv:\n  PASSWORD: hunter2-sub\n---\n- assertVisible: ${PASSWORD}\n");
    let e = run_with_files(&mut app(), &[sub], "- runFlow: login.yaml\n").error.unwrap();
    assert!(e.contains("${PASSWORD}") && !e.contains("hunter2-sub"), "{e}");
    // A script's.
    let script = ("s.js", "throw new Error('cannot log in with ' + PASSWORD)");
    let e = run_with_files(&mut app(), &[script], "- runScript:\n    file: s.js\n    env:\n      PASSWORD: hunter2-js\n").error.unwrap();
    assert!(e.contains("${PASSWORD}") && !e.contains("hunter2-js"), "{e}");
    // A shell command's.
    let e = fails(&mut app(), "- runShell:\n    command: echo \"no $PASSWORD\"; exit 3\n    env:\n      PASSWORD: hunter2-sh\n");
    assert!(e.contains("no ${PASSWORD}") && !e.contains("hunter2-sh"), "{e}");
}

#[test]
fn a_subflows_on_flow_complete_runs_when_its_on_flow_start_failed() {
    let sub = ("sub.yaml", "appId: a\nonFlowStart:\n  - assertVisible: Never there\nonFlowComplete:\n  - back\n---\n- inputText: unreached\n");
    let mut d = app();
    let e = run_with_files(&mut d, &[sub], "- runFlow: sub.yaml\n").error.unwrap();
    assert!(e.contains("Never there"), "{e}");
    assert_eq!(d.log, vec!["key Back"]);
}

#[cfg(unix)]
#[test]
fn a_shell_command_that_leaves_a_program_running_does_not_hold_the_flow() {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut d = app();
        // The program keeps the command's output open for 20 s.
        let r = run(&mut d, "appId: a\n---\n- runShell:\n    command: echo up; sleep 20 &\n    output: SAID\n- inputText: ${SAID}\n");
        let _ = done.send((r.error, d.log));
    });
    let (error, log) = wait.recv_timeout(Duration::from_secs(8)).expect("the flow went on without waiting for the program");
    assert_eq!((error, log), (None, vec!["text up".to_string()]));
}

#[test]
fn a_recording_a_failed_flow_left_running_is_stopped() {
    let mut d = app();
    let r = run_with_files(&mut d, &[], "- startRecording: take\n- assertVisible: Never there\n- stopRecording\n");
    assert_eq!(r.status, FlowStatus::Failed);
    assert_eq!(d.log, vec!["record take.mp4", "stop recording"]);
    // One the flow stopped itself is not stopped twice.
    let mut d = app();
    let r = run_with_files(&mut d, &[], "- startRecording: take\n- stopRecording\n");
    assert_eq!(r.error, None);
    assert_eq!(d.log, vec!["record take.mp4", "stop recording"]);
}

#[test]
fn a_file_named_with_a_dot_that_is_no_extension_still_gets_one() {
    let dir = tempfile::tempdir().unwrap();
    let r = run_in(&mut app(), dir.path(), dir.path(), "- takeScreenshot: home-1.2\n- takeScreenshot: kept.PNG\n");
    assert_eq!(r.error, None);
    assert!(dir.path().join("home-1.2.png").exists());
    assert!(dir.path().join("kept.PNG").exists());
    let mut d = app();
    assert_eq!(run_in(&mut d, dir.path(), dir.path(), "- startRecording: v1.2\n- stopRecording\n- startRecording: clip.mov\n- stopRecording\n").error, None);
    assert_eq!(d.log, vec!["record v1.2.mp4", "stop recording", "record clip.mov", "stop recording"]);
}

#[test]
fn a_flows_video_is_one_file_in_the_output_folder_whatever_its_name_holds() {
    let dir = tempfile::tempdir().unwrap();
    let flow = parse_flow("appId: a\nname: Login v1.2 / guest\n---\n- back\n", None).unwrap();
    let mut d = app();
    let r = Runner::new(&mut d, RunOptions { output_dir: Some(dir.path().to_path_buf()), video: true, ..opts() }).run_flow(&flow);
    assert_eq!(r.error, None);
    assert_eq!(d.log[0], "record Login v1.2 _ guest.mp4");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "no folder is made for a part of the name");
}

#[test]
fn centring_an_element_in_a_list_of_which_a_line_shows_does_not_crash() {
    use presto::screen::{ENABLED, SCROLLABLE, VISIBLE};
    let mut d = FakeDevice::new();
    let list = node("", [0, 1800, 1080, 1801]).flags(VISIBLE | ENABLED | SCROLLABLE);
    d.add_screen("home", FakeScreen::new(vec![list, node("Row", [0, 1800, 1080, 1801]).depth(2)]));
    d.show("home");
    let r = run(&mut d, "appId: a\n---\n- scrollUntilVisible:\n    element: Row\n    centerElement: true\n");
    assert_eq!(r.error, None);
}

#[test]
fn what_a_script_logs_is_told_before_its_step_ends_with_secrets_masked() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("s.js"), "console.log('user', USER); console.warn('second')").unwrap();
    let flow = parse_flow("appId: a\n---\n- runScript:\n    file: s.js\n    env: {USER: alice-7}\n- evalScript: ${console.log('eval')}\n", Some(&dir.path().join("main.yaml"))).unwrap();
    let said = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (log, step) = (said.clone(), said.clone());
    let mut d = app();
    let mut r = Runner::new(&mut d, opts());
    r.on_log = Some(Box::new(move |line| log.borrow_mut().push(line.to_string())));
    r.on_step = Some(Box::new(move |s| step.borrow_mut().push(format!("step {:?}", s.status))));
    assert_eq!(r.run_flow(&flow).error, None);
    drop(r);
    assert_eq!(*said.borrow(), ["user ${USER}", "second", "step Passed", "eval", "step Passed"]);
}
