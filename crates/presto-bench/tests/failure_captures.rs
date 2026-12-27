//! The failure captures: after a failed Android run, with PRESTO_BENCH_FAILURE_CAPTURES set, what
//! the device shows (input, frames, focus, two screenshots a second apart) is saved; with
//! PRESTO_BENCH_CAPTURE_ALL=1 after every run, the folder ending -pass or -fail. One test:
//! it sets the process's PATH and environment.
#![cfg(unix)]

use presto_bench::orchestrate::{capture_failure, clear_gesture_log, execute, Plan, Tool};
use presto_bench::tools::Platform;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

fn tool(name: &str, script: &str) -> Tool {
    Tool {
        name: name.into(),
        runner: presto_bench::measure::Runner::Native,
        test_argv: vec!["sh".into(), "-c".into(), script.into()],
        version_argv: vec![],
        env: vec![],
        flows_dir: ".".into(),
        suite_dirs: [("app".to_string(), ".".to_string())].into_iter().collect(),
        flow_ext: "yaml".into(),
        skips: vec![],
        install_files: vec![],
        agent_processes: vec![],
        flow_variant: None,
    }
}

/// Runs one iteration of `scenario` with `t` on a device that is the stand-in adb.
fn run_one(t: &Tool, scenario: &str) {
    let plan = Plan {
        serial: "emulator-5554",
        platform: Platform::Android,
        web_android_browser: None,
        tools: std::slice::from_ref(t),
        known: std::slice::from_ref(t),
        scenarios: &[scenario.to_string()],
        iterations: 1,
        version_runs: 0,
        first_round: 0,
        progress: &|_| {},
        checkpoint: &|_| {},
        outputs: None,
    };
    execute(&plan).unwrap();
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|r| r.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn a_failed_android_run_saves_what_the_device_shows_only_when_asked() {
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("adb.log");
    // The stand-in adb: records its arguments, answers each command with a line naming it, and
    // gives a screenshot whose bytes change from one to the next when SHOTS=differ, or that does
    // not come for 10 s when SHOTS=hang, as the clearing of its log does not end then.
    let adb = bin.path().join("adb");
    std::fs::write(
        &adb,
        format!(
            "#!/bin/sh\necho \"$@\" >> {log}\ncase \"$*\" in\n*\"logcat -c\"*) if [ \"$SHOTS\" = hang ]; then exec sleep 10; fi;;\n*screencap*) case \"$SHOTS\" in differ) date +%s%N;; hang) exec sleep 10;; *) echo same;; esac;;\n*) echo \"answer to $*\";;\nesac\n",
            log = log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.path().display(), std::env::var("PATH").unwrap());
    std::env::set_var("PATH", path);
    let caps = tempfile::tempdir().unwrap();
    let failing = tool("fails", "exit 1");
    let passing = tool("passes", "exit 0");
    let asked = |what: &str| std::fs::read_to_string(&log).unwrap_or_default().lines().filter(|l| l.contains(what)).count();

    // Unset: a failed run runs nothing.
    std::env::remove_var("PRESTO_BENCH_FAILURE_CAPTURES");
    run_one(&failing, "app/x");
    assert_eq!(asked("dumpsys input"), 0);
    assert_eq!(asked("screencap"), 0);
    assert_eq!(asked("logcat"), 0);
    assert!(names(caps.path()).is_empty());

    // Set: a passing run saves nothing.
    std::env::set_var("PRESTO_BENCH_FAILURE_CAPTURES", caps.path());
    run_one(&passing, "app/x");
    assert_eq!(asked("dumpsys input"), 0);
    assert!(names(caps.path()).is_empty());
    // The gesture log (the agent's, in logcat) is cleared before each run, so a capture holds that run's alone.
    assert_eq!(asked("logcat -c"), 1);

    // Set: a failed run saves the captures, in a folder of the scenario, the tool and the iteration.
    std::env::set_var("SHOTS", "same");
    run_one(&failing, "app/x");
    assert_eq!(names(caps.path()), ["app_x-fails-0"]);
    let dir = caps.path().join("app_x-fails-0");
    assert_eq!(names(&dir), ["gestures.txt", "gfxinfo.txt", "input.txt", "shot1.png", "shot2.png", "shots.txt", "window.txt"]);
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    assert!(read("input.txt").contains("answer to -s emulator-5554 shell dumpsys input"), "{}", read("input.txt"));
    assert!(read("gfxinfo.txt").contains("dumpsys gfxinfo dev.speedrun.bench framestats"));
    assert!(read("window.txt").contains("dumpsys window windows"));
    assert!(read("gestures.txt").contains("logcat -d -s presto-gesture:I"), "{}", read("gestures.txt"));
    assert_eq!(read("shot1.png"), "same\n");
    assert!(read("shots.txt").contains("identical"), "{}", read("shots.txt"));
    assert!(!read("shots.txt").contains("different"));
    assert_eq!(asked("exec-out screencap -p"), 2);

    // Screenshots that differ are said to.
    std::fs::remove_dir_all(&dir).unwrap();
    std::env::set_var("SHOTS", "differ");
    run_one(&failing, "app/x");
    assert!(read("shots.txt").contains("different"), "{}", read("shots.txt"));

    // PRESTO_BENCH_CAPTURE_ALL=0 or empty changes nothing: a pass saves nothing, a failure keeps its name.
    std::fs::remove_dir_all(caps.path().join("app_x-fails-0")).unwrap();
    for off in ["0", ""] {
        std::env::set_var("PRESTO_BENCH_CAPTURE_ALL", off);
        run_one(&passing, "app/x");
        assert!(names(caps.path()).is_empty());
    }
    run_one(&failing, "app/x");
    assert_eq!(names(caps.path()), ["app_x-fails-0"]);
    std::fs::remove_dir_all(caps.path().join("app_x-fails-0")).unwrap();

    // PRESTO_BENCH_CAPTURE_ALL=1: every run is saved, in a folder ending -pass or -fail.
    std::env::set_var("PRESTO_BENCH_CAPTURE_ALL", "1");
    run_one(&passing, "app/x");
    run_one(&failing, "app/x");
    assert_eq!(names(caps.path()), ["app_x-fails-0-fail", "app_x-passes-0-pass"]);
    assert_eq!(names(&caps.path().join("app_x-passes-0-pass")), ["gestures.txt", "gfxinfo.txt", "input.txt", "shot1.png", "shot2.png", "shots.txt", "window.txt"]);
    std::env::remove_var("PRESTO_BENCH_CAPTURE_ALL");

    // A device too stuck to give a screenshot does not hold the benchmark up: each command is
    // given up on at the limit, the rest saved, and no screenshot is not said to be a frozen screen.
    std::env::set_var("SHOTS", "hang");
    let stuck = caps.path().join("stuck");
    let start = std::time::Instant::now();
    capture_failure(&adb, "emulator-5554", &stuck, Duration::ZERO, Duration::from_secs(1));
    let took = start.elapsed();
    assert!(took < Duration::from_secs(8), "the captures took {took:?}");
    let read = |n: &str| std::fs::read_to_string(stuck.join(n)).unwrap();
    assert!(read("input.txt").contains("dumpsys input"), "{}", read("input.txt"));
    assert_eq!(read("shot1.png"), "");
    assert_eq!(read("shots.txt"), "no screenshot\n");

    // Nor does the clearing of its log before a run.
    let start = std::time::Instant::now();
    clear_gesture_log(&adb, "emulator-5554", Duration::from_secs(1));
    let took = start.elapsed();
    assert!(took < Duration::from_secs(5), "clearing the log took {took:?}");
}
