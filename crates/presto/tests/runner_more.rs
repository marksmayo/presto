//! Running flows against a scripted fake device: swipe and scroll directions, retries,
//! host commands, labels, and the scroll's step sizing.

use presto::flow::{parse_flow, Selector};
use presto::runner::{describe_selector, FlowResult, FlowStatus, RunOptions, Runner, StepStatus, WheelSteps};
use presto::testing::{node, FakeDevice, FakeScreen};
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

fn run(d: &mut FakeDevice, cmds: &str) -> FlowResult {
    let flow = parse_flow(&format!("appId: com.app\n---\n{cmds}"), None).unwrap();
    Runner::new(d, opts()).run_flow(&flow)
}

fn passes(d: &mut FakeDevice, cmds: &str) -> FlowResult {
    let r = run(d, cmds);
    assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
    r
}

fn fails(d: &mut FakeDevice, cmds: &str) -> String {
    let r = run(d, cmds);
    assert_eq!(r.status, FlowStatus::Failed, "{:?}", r.steps);
    r.error.unwrap()
}

#[test]
fn a_swipe_down_or_right_with_no_start_crosses_the_screen() {
    let mut d = app();
    passes(&mut d, "- swipe:\n    direction: DOWN\n- swipe:\n    direction: RIGHT\n");
    assert_eq!(d.log, vec!["swipe 540,480 -> 540,2160 400ms fling", "swipe 108,1200 -> 972,1200 400ms fling"]);
}

#[test]
fn a_swipe_from_an_element_runs_to_the_screens_edge_in_its_direction() {
    let mut d = app();
    passes(
        &mut d,
        "- swipe:\n    from: Sign in\n    direction: UP\n- swipe:\n    from: Sign in\n    direction: DOWN\n- swipe:\n    from: Sign in\n    direction: LEFT\n",
    );
    assert_eq!(d.log, vec!["swipe 200,130 -> 200,0 400ms fling", "swipe 200,130 -> 200,2400 400ms fling", "swipe 200,130 -> 0,130 400ms fling"]);
}

#[test]
fn a_swipe_in_a_direction_that_is_not_one_says_which() {
    let e = fails(&mut app(), "- swipe:\n    direction: SIDEWAYS\n");
    assert!(e.contains("`SIDEWAYS` is not a direction"), "{e}");
}

#[test]
fn scroll_until_visible_left_swipes_to_the_right() {
    let mut d = app();
    let _ = run(&mut d, "- scrollUntilVisible:\n    element: Nowhere\n    direction: LEFT\n    timeout: 50\n");
    let x = |p: &str| p.split(',').next().unwrap().parse::<i32>().unwrap();
    let (from, to) = d.log[0].strip_prefix("swipe ").unwrap().split_once(" -> ").unwrap();
    assert!(x(to) > x(from), "{}", d.log[0]);
}

#[test]
fn scroll_until_visible_in_a_direction_that_is_not_one_says_which() {
    let e = fails(&mut app(), "- scrollUntilVisible:\n    element: Nowhere\n    direction: SIDEWAYS\n    timeout: 50\n");
    assert!(e.contains("`SIDEWAYS` is not a direction"), "{e}");
}

#[test]
fn a_steps_label_is_its_name_in_the_results() {
    let mut d = app();
    let r = passes(&mut d, "- tapOn:\n    text: Sign in\n    label: Open the app\n");
    assert_eq!(r.steps[0].name, "Open the app");
}

#[test]
fn a_tap_may_be_given_its_own_settle_limit() {
    let mut d = app();
    passes(&mut d, "- tapOn:\n    text: Sign in\n    waitToSettleTimeoutMs: 100\n");
    assert_eq!(d.log, vec!["tap 200,130"]);
}

#[test]
fn a_retry_without_a_count_tries_once_more() {
    let mut d = app();
    let r = run(&mut d, "- retry:\n    commands:\n      - tapOn: Never there\n");
    assert_eq!(r.status, FlowStatus::Failed);
    let warned = r.steps.iter().filter(|s| s.status == StepStatus::Warned).count();
    assert_eq!(warned, 1, "{:?}", r.steps);
}

#[test]
fn a_retry_gives_its_commands_its_env() {
    let mut d = app();
    passes(&mut d, "- retry:\n    env:\n      WORD: again\n    commands:\n      - inputText: ${WORD}\n");
    assert_eq!(d.log, vec!["text again"]);
}

#[test]
fn a_retry_can_run_a_file_and_gives_up_when_it_keeps_failing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("flaky.yaml"), "appId: com.app\n---\n- tapOn: Never there\n").unwrap();
    std::fs::write(dir.path().join("fine.yaml"), "appId: com.app\n---\n- inputText: ok\n").unwrap();
    let main = dir.path().join("main.yaml");
    let go = |d: &mut FakeDevice, file: &str| {
        let src = format!("appId: com.app\n---\n- retry:\n    maxRetries: 1\n    file: {file}\n");
        std::fs::write(&main, &src).unwrap();
        Runner::new(d, opts()).run_flow(&parse_flow(&src, Some(&main)).unwrap())
    };
    let mut d = app();
    assert_eq!(go(&mut d, "fine.yaml").status, FlowStatus::Passed);
    assert_eq!(d.log, vec!["text ok"]);
    assert_eq!(go(&mut d, "flaky.yaml").status, FlowStatus::Failed);
}

#[cfg(unix)]
#[test]
fn run_shell_gives_the_command_its_env_and_keeps_its_output() {
    let mut d = app();
    passes(&mut d, "- runShell:\n    command: echo \"got $WORD\"\n    env:\n      WORD: there\n    output: SAID\n- inputText: ${SAID}\n");
    assert_eq!(d.log, vec!["text got there"]);
}

#[cfg(unix)]
#[test]
fn run_shell_that_outlasts_its_timeout_fails_the_step() {
    let start = std::time::Instant::now();
    let e = fails(&mut app(), "- runShell:\n    command: sleep 30\n    timeout: 150\n");
    assert!(e.contains("did not finish within 150 ms"), "{e}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[cfg(unix)]
#[test]
fn run_shell_that_times_out_kills_the_children_too() {
    let pidfile = std::env::temp_dir().join(format!("presto-runshell-{}-{:?}", std::process::id(), std::time::Instant::now()));
    let flow = format!("- runShell:\n    command: \"sleep 60 & echo $! > {}; sleep 60\"\n    timeout: 400\n", pidfile.display());
    let e = fails(&mut app(), &flow);
    assert!(e.contains("did not finish within 400 ms"), "{e}");
    let pid = std::fs::read_to_string(&pidfile).unwrap().trim().to_string();
    let _ = std::fs::remove_file(&pidfile);
    let gone = |pid: &str| {
        let out = std::process::Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
        let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
        stat.is_empty() || stat.starts_with('Z')
    };
    let start = std::time::Instant::now();
    while !gone(&pid) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(gone(&pid), "the background child {pid} survived the timeout");
}

#[cfg(unix)]
#[test]
fn run_shell_keeps_only_the_first_mebibyte_of_output() {
    let mut d = app();
    passes(&mut d, "- runShell:\n    command: head -c 3000000 /dev/zero | tr '\\0' a\n    output: SAID\n- inputText: ${SAID}\n");
    assert_eq!(d.log.len(), 1);
    assert_eq!(d.log[0].len(), "text ".len() + (1 << 20));
}

#[test]
fn a_selector_with_nothing_in_it_is_any_element() {
    assert_eq!(describe_selector(&Selector::default()), "any element");
}

#[test]
fn a_step_past_rows_that_never_landed_shrinks_the_scroll_to_the_box_alone() {
    let mut w = WheelSteps::default();
    assert_eq!(w.step(500, 100), 500, "no step has gone past rows: the full step");
    w.landed(300);
    w.went_past(300, 100);
    assert_eq!(w.step(500, 100), 100, "nothing longer landed than the step that went past: the box alone");
}
