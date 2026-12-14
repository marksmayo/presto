//! PRESTO_TIMINGS: each step's own time, one line a step, on stderr.

use presto::runner::{step_timing_line, StepResult, StepStatus};
use std::time::Duration;

fn step(name: &str, depth: usize, status: StepStatus, ms: u64) -> StepResult {
    StepResult { name: name.into(), depth, status, duration: Duration::from_millis(ms), error: None }
}

#[test]
fn a_step_says_its_name_its_status_and_its_time_in_milliseconds() {
    assert_eq!(step_timing_line(&step("Tap on \"Next\"", 1, StepStatus::Passed, 412)), "timing: step 412 ms passed: Tap on \"Next\"");
    assert_eq!(step_timing_line(&step("Assert visible \"Done\"", 1, StepStatus::Failed, 7003)), "timing: step 7003 ms failed: Assert visible \"Done\"");
}

#[test]
fn a_step_inside_a_subflow_is_indented_by_its_depth() {
    assert_eq!(step_timing_line(&step("Tap on \"Log in\"", 2, StepStatus::Passed, 90)), "timing: step 90 ms passed:   Tap on \"Log in\"");
}

#[test]
fn a_step_name_is_one_line_so_each_step_is_one_line_of_output() {
    let line = step_timing_line(&step("Input text \"a\nb\"", 1, StepStatus::Passed, 5));
    assert_eq!(line.lines().count(), 1, "{line:?}");
}

#[test]
fn a_skipped_or_warned_step_says_so() {
    assert!(step_timing_line(&step("Tap on \"x\"", 1, StepStatus::Skipped, 0)).contains(" skipped: "));
    assert!(step_timing_line(&step("Tap on \"x\"", 1, StepStatus::Warned, 3000)).contains(" warned: "));
}
