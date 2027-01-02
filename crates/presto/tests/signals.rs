//! SIGINT and SIGTERM tear down what the run started (cleanup.rs), without a device.
#![cfg(unix)]

use presto::cleanup;
use std::io::{BufRead, BufReader};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn sleeper() -> Child {
    Command::new("sleep").arg("60").spawn().unwrap()
}

fn gone(pid: u32) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    // SAFETY: signal 0 only asks whether the process exists.
    while Instant::now() < end {
        if unsafe { libc::kill(pid as libc::pid_t, 0) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The in-process half: one test, as the teardown acts on what the whole process has noted.
#[test]
fn a_signal_kills_what_is_noted_and_only_that() {
    presto::crash::install();
    let mut kept = sleeper();
    cleanup::watch_pid(kept.id());
    cleanup::forget_pid(kept.id());
    let mut doomed = sleeper();
    cleanup::watch_pid(doomed.id());
    // A run over several devices or browsers starts many (`--shard-split 8`).
    let mut more: Vec<_> = (0..12).map(|_| sleeper()).collect();
    more.iter().for_each(|s| cleanup::watch_pid(s.id()));
    cleanup::hold_exit();
    // SAFETY: the handler cleanup installed on the first note takes it, on this thread.
    unsafe { libc::raise(libc::SIGTERM) };
    assert_eq!(doomed.wait().unwrap().signal(), Some(libc::SIGKILL));
    for s in &mut more {
        let end = Instant::now() + Duration::from_secs(10);
        while s.try_wait().unwrap().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        let stopped = s.try_wait().unwrap().and_then(|st| st.signal());
        let _ = s.kill();
        assert_eq!(stopped, Some(libc::SIGKILL));
    }
    assert!(kept.try_wait().unwrap().is_none());
    kept.kill().unwrap();
    // Nothing left noted: a second teardown does nothing.
    cleanup::run();
}

/// The other half's child: notes a sleeper and waits to be signalled.
#[test]
#[allow(clippy::zombie_processes)]
fn signal_child() {
    if std::env::var("PRESTO_SIGNAL_CHILD").is_err() {
        return;
    }
    presto::crash::install();
    let s = sleeper();
    cleanup::watch_pid(s.id());
    println!("ready {}", s.id());
    std::thread::sleep(Duration::from_secs(60));
}

fn interrupted_by(sig: libc::c_int) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "signal_child", "--nocapture", "--test-threads=1"])
        .env("PRESTO_SIGNAL_CHILD", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let pid: u32 = lines.by_ref().map_while(Result::ok).find_map(|l| l.split_once("ready ").map(|(_, p)| p.trim().parse().unwrap())).unwrap();
    // SAFETY: a signal to the child this test started.
    unsafe { libc::kill(child.id() as libc::pid_t, sig) };
    // Ended the way the signal would have ended it: a shell reads 128 plus its number.
    assert_eq!(child.wait().unwrap().signal(), Some(sig));
    assert!(gone(pid), "the process it started is still running");
}

#[test]
fn sigterm_ends_the_run_after_its_teardown() {
    interrupted_by(libc::SIGTERM);
}

/// SIGINT ignored by whoever started presto (nohup, a background job) stays ignored.
#[test]
fn an_ignored_sigint_stays_ignored() {
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new("sh")
        .args(["-c", "trap '' INT; exec \"$0\" --exact signal_child --nocapture --test-threads=1"])
        .arg(exe)
        .env("PRESTO_SIGNAL_CHILD", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(lines.by_ref().map_while(Result::ok).any(|l| l.contains("ready ")));
    // SAFETY: signals to the child this test started.
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    std::thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none(), "an ignored SIGINT ended the run");
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
}

#[test]
fn sigint_ends_the_run_after_its_teardown() {
    interrupted_by(libc::SIGINT);
}

/// What ends the process: the signal again with its default action. Blocked here, it stays
/// pending, so the test goes on.
#[test]
fn the_end_raises_the_signal_with_its_default_action() {
    // SAFETY: a mask for this thread only; the signal is left pending and dies with the thread.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGUSR2);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::signal(libc::SIGUSR2, libc::SIG_IGN);
    }
    presto::crash::reraise(libc::SIGUSR2);
    // SAFETY: reading back this thread's action for the signal.
    let mut now: libc::sigaction = unsafe { std::mem::zeroed() };
    unsafe { libc::sigaction(libc::SIGUSR2, std::ptr::null(), &mut now) };
    assert_eq!(now.sa_sigaction, libc::SIG_DFL);
}
