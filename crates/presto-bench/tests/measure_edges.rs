//! What a measured run says when something is wrong with it, and what it passes to the tool.

use presto_bench::measure::{parse_time_line, run, Runner};

fn sh(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

#[test]
fn a_timing_line_with_fields_missing_is_no_timing() {
    assert_eq!(parse_time_line("PRESTO_BENCH_TIME 1.0 2"), None);
    assert_eq!(parse_time_line("PRESTO_BENCH_TIME 1.0 x 0.1 0.1 0"), None, "a field that is no number");
    assert_eq!(parse_time_line(""), None);
}

#[test]
fn the_last_timing_line_is_the_one_read() {
    let out = "PRESTO_BENCH_TIME 1.00 10 0.10 0.10 0\nnoise\nPRESTO_BENCH_TIME 2.00 20 0.30 0.20 7\ntrailing";
    assert_eq!(parse_time_line(out), Some((2000.0, 20.0, 500.0, 7)));
}

#[test]
fn a_program_that_does_not_exist_is_an_error_naming_it() {
    let e = run(&Runner::Native, &["presto-no-such-program".to_string()], &[], ".").unwrap_err();
    assert!(format!("{e:#}").contains("starting presto-no-such-program"), "{e:#}");
}

#[cfg(unix)]
#[test]
fn the_tool_gets_its_environment_and_its_folder_and_both_its_outputs_are_kept() {
    let dir = std::env::temp_dir();
    let m = run(&Runner::Native, &sh("echo \"var=$PRESTO_EDGE_VAR\"; pwd; echo oops >&2"), &[("PRESTO_EDGE_VAR".into(), "set".into())], dir.to_str().unwrap()).unwrap();
    assert_eq!(m.exit, 0);
    assert!(m.output.contains("var=set"), "{}", m.output);
    assert!(m.output.contains("oops"), "stderr is in the output: {}", m.output);
    let want = std::fs::canonicalize(&dir).unwrap();
    assert!(m.output.lines().any(|l| std::fs::canonicalize(l).ok().as_deref() == Some(want.as_path())), "ran in {want:?}: {}", m.output);
    assert_eq!(m.processes, None, "only a Windows run counts its processes through a job");
}

#[cfg(unix)]
#[test]
fn a_nonzero_exit_is_reported_as_it_was() {
    assert_eq!(run(&Runner::Native, &sh("exit 42"), &[], ".").unwrap().exit, 42);
}

#[cfg(not(windows))]
#[test]
fn a_wsl_run_without_wsl_says_it_could_not_run_it() {
    let e = run(&Runner::Wsl { distro: "none".into() }, &sh("true"), &[], "/").unwrap_err();
    assert!(format!("{e:#}").contains("running wsl"), "{e:#}");
}
