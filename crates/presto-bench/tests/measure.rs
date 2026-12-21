//! Measuring tool runs.

use std::time::{Duration, Instant};
use presto_bench::measure::{orphans_to_stop, parse_cputime, parse_ps, parse_time_line, run, run_for, total_cpu, PsProc, Runner, Seen};

#[test]
fn gnu_time_output_is_read_from_among_other_lines() {
    let out = "Flow passed\nsome noise\nPRESTO_BENCH_TIME 12.34 45678 0.50 0.25 1\n";
    assert_eq!(parse_time_line(out), Some((12340.0, 45678.0, 750.0, 1)));
    assert_eq!(parse_time_line("no timing here"), None);
}

#[test]
fn a_native_run_reports_wall_time_exit_status_and_output() {
    let (prog, args): (&str, Vec<&str>) = if cfg!(windows) { ("cmd", vec!["/c", "echo hello& exit 3"]) } else { ("sh", vec!["-c", "echo hello; exit 3"]) };
    let mut argv = vec![prog.to_string()];
    argv.extend(args.iter().map(|s| s.to_string()));
    let m = run(&Runner::Native, &argv, &[], ".").unwrap();
    assert_eq!(m.exit, 3);
    assert!(m.output.contains("hello"));
    assert!(m.wall_ms > 0.0);
    if cfg!(windows) {
        assert!(m.peak_rss_kb.unwrap() > 100.0, "peak working set measured");
        assert!(m.cpu_ms.is_some());
    }
}

#[cfg(windows)]
#[test]
fn native_cpu_time_includes_the_processes_a_tool_starts() {
    // cmd does nothing itself; the PowerShell it starts spins for ~0.6 s. The script is encoded
    // (UTF-16LE base64 of `$t=[DateTime]::Now; while(([DateTime]::Now-$t).TotalMilliseconds -lt 600){}`)
    // so no quoting between cmd and PowerShell can mangle it.
    let argv: Vec<String> = ["cmd", "/c", "powershell -NoProfile -EncodedCommand JAB0AD0AWwBEAGEAdABlAFQAaQBtAGUAXQA6ADoATgBvAHcAOwAgAHcAaABpAGwAZQAoACgAWwBEAGEAdABlAFQAaQBtAGUAXQA6ADoATgBvAHcALQAkAHQAKQAuAFQAbwB0AGEAbABNAGkAbABsAGkAcwBlAGMAbwBuAGQAcwAgAC0AbAB0ACAANgAwADAAKQB7AH0A"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let m = run(&Runner::Native, &argv, &[], ".").unwrap();
    assert!(m.cpu_ms.unwrap() > 300.0, "cpu {:?} ms, wall {} ms, output: {}", m.cpu_ms, m.wall_ms, m.output);
}

#[cfg(windows)]
#[test]
fn a_native_run_counts_the_processes_a_tool_starts() {
    // A tool that starts others (adb.exe, a shell) pays for each: the count shows when it does.
    let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let alone = run(&Runner::Native, &argv(&["cmd", "/c", "exit 0"]), &[], ".").unwrap();
    assert_eq!(alone.processes, Some(1));
    let nested = run(&Runner::Native, &argv(&["cmd", "/c", "cmd /c exit 0"]), &[], ".").unwrap();
    assert_eq!(nested.processes, Some(2));
}

#[cfg(unix)]
#[test]
fn a_native_unix_run_reports_peak_memory_and_the_cpu_of_what_it_starts() {
    // sh does nothing itself; the awk it starts adds up numbers for a few hundred ms. As GNU time
    // counts it: the tool and the processes it waits for.
    let argv: Vec<String> = ["sh", "-c", "awk 'BEGIN{for(i=0;i<20000000;i++)s+=i; print s}'"].iter().map(|s| s.to_string()).collect();
    let m = run(&Runner::Native, &argv, &[], ".").unwrap();
    assert_eq!(m.exit, 0, "{}", m.output);
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
    assert!(m.peak_rss_kb.unwrap() > 100.0, "peak {:?} KB", m.peak_rss_kb);
}

#[test]
fn ps_cpu_times_are_read_in_milliseconds() {
    assert_eq!(parse_cputime("0:01.50"), Some(1500.0));
    assert_eq!(parse_cputime("12:34.56"), Some(754_560.0));
    assert_eq!(parse_cputime("1:02:03.04"), Some(3_723_040.0));
    assert_eq!(parse_cputime("2-03:04:05"), Some(183_845_000.0));
    assert_eq!(parse_cputime("not a time"), None);
}

#[test]
fn a_ps_listing_gives_the_processes_carrying_a_runs_tag() {
    // `ps -Eww -axo pid=,ppid=,rss=,cputime=,command=`: the environment follows the arguments.
    let out = "\
  101     1   2048   0:00.10 /usr/bin/vibium serve HOME=/Users/x PRESTO_BENCH_RUN=500-3 PATH=/bin
  102   101 180000  12:34.56 /Applications/Chrome --headless PRESTO_BENCH_RUN=500-3
  103     1  90000   0:05.00 /Applications/Chrome helper PRESTO_BENCH_RUN=500-30 A=b
  104     1  70000   0:07.00 /Applications/Chrome helper OTHER_PRESTO_BENCH_RUN=500-3
  105     1  50000   0:01.00 /bin/sleep 60 HOME=/Users/x
  garbage line
  106    99   6000   0:02.00 /bin/tool PRESTO_BENCH_RUN=500-3
";
    let found = parse_ps(out, "500-3", 106);
    let pids: Vec<u32> = found.iter().map(|p| p.pid).collect();
    assert_eq!(pids, vec![101, 102], "the run's own tag only (not 500-30, not a longer name), and not the tool itself");
    assert_eq!(found[0].ppid, 1);
    assert_eq!(found[1].ppid, 101);
    assert_eq!(found[1].rss_kb, 180_000.0);
    assert_eq!(found[1].cpu_ms, 754_560.0);
}

const IOS_LISTING: &str = "\
  201     1  90000   0:00.50 /usr/bin/xcodebuild -xctestrun /x/agent.xctestrun test-without-building -destination id=U PRESTO_BENCH_RUN=9-1 HOME=/Users/x
  202   201 120000   0:03.00 /Xcode/XCBBuildService PRESTO_BENCH_RUN=9-1
  203   202   5000   0:00.10 /Xcode/helper PRESTO_BENCH_RUN=9-1
  204     1  70000   0:01.00 /usr/bin/xcodebuild -xctestrun /y test-without-building -destination id=U PRESTO_BENCH_RUN=9-2
  205     1   4000   0:00.20 /usr/bin/vibium serve PRESTO_BENCH_RUN=9-1
  206     1   4000   0:00.20 /usr/bin/xcodebuild -version PRESTO_BENCH_RUN=9-1
  207     1   4000   0:00.20 /bin/sh -c echo test-without-building PRESTO_BENCH_RUN=9-1
  208     1   4000   0:00.20 /usr/bin/awk xcodebuild test-without-building PRESTO_BENCH_RUN=9-1
  299    50   6000   0:02.00 /bin/tool PRESTO_BENCH_RUN=9-1
";

#[test]
fn without_keep_agent_every_orphan_of_the_run_is_stopped() {
    assert_eq!(orphans_to_stop(IOS_LISTING, "9-1", 299, false), vec![201, 202, 203, 205, 206, 207, 208]);
}

#[test]
fn with_keep_agent_the_xcodebuild_host_and_what_it_started_are_spared_and_the_rest_stopped() {
    // The host (201), its build service (202) and that one's helper (203) stay; another tool's
    // run (9-2) is not this run's; an xcodebuild that is no test host, a shell that only
    // mentions it and an unrelated process are stopped.
    assert_eq!(orphans_to_stop(IOS_LISTING, "9-1", 299, true), vec![205, 206, 207, 208]);
}

#[test]
fn with_keep_agent_and_no_agent_left_everything_is_stopped() {
    let out = "  301     1  4000   0:00.20 /usr/bin/vibium serve PRESTO_BENCH_RUN=9-1\n";
    assert_eq!(orphans_to_stop(out, "9-1", 299, true), vec![301]);
    assert!(orphans_to_stop("", "9-1", 299, true).is_empty());
}

fn proc(pid: u32, ppid: u32, rss_kb: f64, cpu_ms: f64) -> PsProc {
    PsProc { pid, ppid, rss_kb, cpu_ms }
}

#[test]
fn a_process_seen_orphaned_while_it_ran_counts_its_cpu_and_memory() {
    // Vibium's daemon leaves Chrome to launchd (parent 1) and Chrome is gone before the tool
    // exits: only the samples taken during the run know it.
    let mut seen = Seen::default();
    seen.observe(&[proc(102, 1, 150_000.0, 200.0)]);
    seen.observe(&[proc(102, 1, 190_000.0, 900.0)]);
    seen.observe(&[]);
    assert_eq!(seen.totals(), (900.0, 190_000.0));
}

#[test]
fn a_process_whose_parent_lives_adds_its_memory_but_not_its_cpu() {
    // The parent waits for it, and wait4 already counts the CPU of a descendant it waited for.
    let mut seen = Seen::default();
    seen.observe(&[proc(201, 100, 80_000.0, 400.0)]);
    seen.observe(&[proc(201, 100, 120_000.0, 700.0)]);
    assert_eq!(seen.totals(), (0.0, 120_000.0));
}

#[test]
fn a_process_orphaned_part_way_counts_all_its_cpu() {
    let mut seen = Seen::default();
    seen.observe(&[proc(301, 100, 50_000.0, 300.0)]);
    seen.observe(&[proc(301, 1, 60_000.0, 800.0)]);
    assert_eq!(seen.totals(), (800.0, 60_000.0));
}

#[test]
fn what_an_orphan_started_counts_its_cpu_too() {
    // Chrome left to launchd, and its GPU and renderer processes (children of that Chrome, which
    // nobody waits for): all of them are the run's, the helpers seen in a sample before the
    // browser itself or after it.
    let mut seen = Seen::default();
    seen.observe(&[proc(402, 401, 90_000.0, 500.0), proc(401, 1, 150_000.0, 300.0)]);
    seen.observe(&[proc(403, 402, 60_000.0, 200.0), proc(402, 401, 95_000.0, 700.0)]);
    seen.observe(&[proc(403, 402, 70_000.0, 400.0)]);
    assert_eq!(seen.totals(), (300.0 + 700.0 + 400.0, 150_000.0));
}

#[test]
fn orphans_are_summed_and_the_memory_is_the_largest_single_process() {
    let mut seen = Seen::default();
    seen.observe(&[proc(1, 1, 10_000.0, 100.0), proc(2, 1, 30_000.0, 250.0), proc(3, 7, 99_000.0, 5.0)]);
    assert_eq!(seen.totals(), (350.0, 99_000.0));
}

#[cfg(target_os = "macos")]
#[test]
fn a_macos_run_counts_the_cpu_and_memory_of_a_process_it_orphans() {
    // As on Linux: the tool exits at once leaving a busy process (as Vibium's daemon leaves
    // Chrome); launchd adopts it and wait4 never counts it.
    let m = run(&Runner::Native, &["sh".into(), "-c".into(), "(awk 'BEGIN{for(i=0;i<30000000;i++)s+=i}' &); sleep 1; exit 0".into()], &[], ".").unwrap();
    assert_eq!(m.exit, 0, "{}", m.output);
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
}

#[cfg(target_os = "macos")]
#[test]
fn a_macos_run_counts_an_orphan_that_ended_before_the_tool_did() {
    // Chrome under Vibium: busy, orphaned at once, and gone while the tool still runs.
    let m = run(&Runner::Native, &["sh".into(), "-c".into(), "(awk 'BEGIN{for(i=0;i<30000000;i++)s+=i}' &); sleep 3; exit 0".into()], &[], ".").unwrap();
    assert_eq!(m.exit, 0, "{}", m.output);
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
}

#[cfg(target_os = "linux")]
fn sh(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

#[cfg(target_os = "linux")]
#[test]
fn a_linux_run_counts_the_cpu_and_memory_of_a_process_it_orphans() {
    // The tool exits at once, leaving a process it never waits for (as Selenium's driver leaves
    // Chrome): reparented away from the tool, wait4 never counts it. It fills a 200 MB buffer
    // (dd) and adds up numbers for a few hundred ms (awk), and the run is charged for both.
    let m = run(&Runner::Native, &sh("( (dd if=/dev/zero of=/dev/null bs=200M count=2 2>/dev/null; awk 'BEGIN{for(i=0;i<20000000;i++)s+=i}') & ); exit 0"), &[], ".").unwrap();
    assert_eq!(m.exit, 0, "{}", m.output);
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
    assert!(m.peak_rss_kb.unwrap() > 150_000.0, "peak {:?} KB", m.peak_rss_kb);
}

#[cfg(target_os = "linux")]
#[test]
fn a_linux_run_counts_an_orphan_that_left_its_session() {
    // A process that starts a session of its own leaves the tool's process group and session;
    // it is still the tool's, and still counted.
    let m = run(&Runner::Native, &sh("(setsid awk 'BEGIN{for(i=0;i<20000000;i++)s+=i}' &); exit 0"), &[], ".").unwrap();
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
}

#[cfg(target_os = "linux")]
#[test]
fn a_linux_run_counts_an_orphan_caught_mid_exec_after_leaving_its_session() {
    // While a process execs, the kernel shows it with an empty environment until the new
    // program's is set up. One that left the session and is mid-exec when the tool exits can't
    // be told by its tag yet: it is looked at again, not taken for someone else's. Here the gap
    // is held open: the orphan goes without an environment for half a second (the tool exits
    // in the middle of it, so it is first seen so), then execs awk with the run's tag back.
    // It takes the tag back in that same exec: a step between with an environment but no tag
    // (`env TAG=... awk`, whose env sees only the PWD dash exports) would be, rightly, taken for
    // someone else's process.
    let script = r#"P='BEGIN{for(i=0;i<20000000;i++)s+=i}'; (setsid env -i sh -c 'sleep 0.5; export PRESTO_BENCH_RUN="$0"; exec awk "$1"' "$PRESTO_BENCH_RUN" "$P" &); sleep 0.2; exit 0"#;
    let m = run(&Runner::Native, &sh(script), &[], ".").unwrap();
    assert!(m.cpu_ms.unwrap() > 100.0, "cpu {:?} ms, wall {} ms", m.cpu_ms, m.wall_ms);
}

#[cfg(target_os = "linux")]
#[test]
fn a_linux_orphan_still_running_after_the_grace_period_is_stopped() {
    // A process the tool leaves running is given a few seconds to finish, then stopped and
    // counted; the run never waits on it for long. The wall time is still the tool's own.
    let start = Instant::now();
    let m = run(&Runner::Native, &sh("(sleep 600.25 &); exit 0"), &[], ".").unwrap();
    assert!(start.elapsed() < Duration::from_secs(30), "returned after {:?}", start.elapsed());
    assert!(m.wall_ms < 3000.0, "wall {} ms", m.wall_ms);
    let left = std::process::Command::new("pgrep").args(["-f", "sleep 600.25"]).output().unwrap();
    assert!(left.stdout.is_empty(), "still running: {}", String::from_utf8_lossy(&left.stdout));
}

#[cfg(target_os = "linux")]
#[test]
fn concurrent_linux_runs_each_count_only_their_own_orphans() {
    // The harness collects orphans process-wide: one run must not take another's.
    let busy = std::thread::spawn(|| run(&Runner::Native, &sh("(awk 'BEGIN{for(i=0;i<20000000;i++)s+=i}' &); exit 0"), &[], ".").unwrap());
    let idle = std::thread::spawn(|| run(&Runner::Native, &sh("(sleep 1 &); sleep 1"), &[], ".").unwrap());
    let (busy, idle) = (busy.join().unwrap(), idle.join().unwrap());
    assert!(busy.cpu_ms.unwrap() > 100.0, "busy run: cpu {:?} ms", busy.cpu_ms);
    assert!(idle.cpu_ms.unwrap() < 50.0, "idle run: cpu {:?} ms", idle.cpu_ms);
}

#[test]
fn a_run_that_hangs_is_stopped_at_its_limit_with_what_it_started() {
    // The shell waits on a child that holds the output pipes: both go at the limit, and the run
    // fails saying why instead of holding up the benchmark.
    let argv: Vec<String> = if cfg!(windows) { vec!["cmd".into(), "/c".into(), "ping -n 30 127.0.0.1".into()] } else { vec!["sh".into(), "-c".into(), "sleep 30; echo done".into()] };
    let start = Instant::now();
    let m = run_for(&Runner::Native, &argv, &[], ".", Duration::from_secs(2)).unwrap();
    assert!(start.elapsed() < Duration::from_secs(15), "stopped after {:?}", start.elapsed());
    assert_ne!(m.exit, 0);
    assert!(m.output.contains("timed out after 2 s"), "{}", m.output);
}

#[test]
fn a_wsl_run_that_hangs_is_stopped_at_its_limit() {
    // Only where a WSL distribution is named (PRESTO_BENCH_WSL).
    let Ok(distro) = std::env::var("PRESTO_BENCH_WSL") else { return };
    let argv: Vec<String> = vec!["sh".into(), "-c".into(), "sleep 30; echo done".into()];
    let start = Instant::now();
    let m = run_for(&Runner::Wsl { distro }, &argv, &[], "/tmp", Duration::from_secs(2)).unwrap();
    assert!(start.elapsed() < Duration::from_secs(20), "stopped after {:?}", start.elapsed());
    assert_ne!(m.exit, 0);
    assert!(m.output.contains("timed out after 2 s"), "{}", m.output);
}

#[test]
fn every_process_seen_counts_in_the_lower_bound_whoever_its_parent() {
    // A browser's helpers: live parents when sampled, so none is an orphan, and their CPU grows.
    let mut seen = Seen::default();
    seen.observe(&[proc(10, 9, 40_000.0, 30.0), proc(11, 10, 50_000.0, 40.0)]);
    seen.observe(&[proc(10, 9, 41_000.0, 500.0), proc(11, 10, 52_000.0, 700.0), proc(12, 10, 9_000.0, 100.0)]);
    assert_eq!(seen.all_cpu_ms(), 500.0 + 700.0 + 100.0);
    // None was orphaned: the orphans' own total stays zero.
    assert_eq!(seen.totals().0, 0.0);
}

#[test]
fn a_run_counts_what_was_sampled_when_the_tools_own_number_misses_it() {
    // The tool's own 260 ms (a launcher nobody waited the browser of), nothing orphaned, while the
    // sampled processes used 1.4 s: the run used at least that.
    assert_eq!(total_cpu(260.0, 0.0, 1_400.0), 1_400.0);
}

#[test]
fn a_run_counts_the_tools_own_number_when_it_is_the_larger() {
    // Waited-for descendants are in the tool's own number, which the samples can only undercount.
    assert_eq!(total_cpu(1_300.0, 0.0, 1_200.0), 1_300.0);
    // Orphans are added to it.
    assert_eq!(total_cpu(1_300.0, 200.0, 1_200.0), 1_500.0);
}
