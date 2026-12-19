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
fn a_signal_kills_what_is_noted_removes_the_folders_and_ends_the_run() {
    let mut kept = sleeper();
    cleanup::watch_pid(kept.id(), false);
    cleanup::forget_pid(kept.id());
    let mut doomed = sleeper();
    cleanup::watch_pid(doomed.id(), true);
    let mut plain = sleeper();
    cleanup::watch_pid(plain.id(), false);
    let dir = tempfile::tempdir().unwrap();
    let (taken, spared) = (dir.path().join("profile"), dir.path().join("kept"));
    for d in [&taken, &spared] {
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub").join("f"), b"x").unwrap();
    }
    cleanup::watch_path(&taken);
    cleanup::watch_path(&spared);
    cleanup::forget_path(&spared);

    cleanup::hold_exit();
    // SAFETY: the handler cleanup installed on the first note takes it.
    unsafe { libc::raise(libc::SIGTERM) };
    let end = Instant::now() + Duration::from_secs(10);
    while cleanup::last_signal() == 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(cleanup::last_signal(), libc::SIGTERM);
    assert_eq!(doomed.wait().unwrap().signal(), Some(libc::SIGKILL));
    assert_eq!(plain.wait().unwrap().signal(), Some(libc::SIGKILL));
    assert!(!taken.exists());
    assert!(spared.exists());
    assert!(kept.try_wait().unwrap().is_none());
    kept.kill().unwrap();
    // Nothing left noted: a second teardown does nothing.
    cleanup::run();
}

/// The other half's child: notes a sleeper and a folder and waits to be signalled.
#[test]
#[allow(clippy::zombie_processes)]
fn signal_child() {
    let Ok(dir) = std::env::var("PRESTO_SIGNAL_DIR") else { return };
    let s = sleeper();
    cleanup::watch_pid(s.id(), false);
    cleanup::watch_path(std::path::Path::new(&dir));
    println!("ready {}", s.id());
    std::thread::sleep(Duration::from_secs(60));
}

fn interrupted_by(sig: libc::c_int) {
    let dir = tempfile::tempdir().unwrap();
    let held = dir.path().join("profile");
    std::fs::create_dir_all(&held).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "signal_child", "--nocapture", "--test-threads=1"])
        .env("PRESTO_SIGNAL_DIR", &held)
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
    assert!(!held.exists());
}

#[test]
fn sigterm_ends_the_run_after_its_teardown() {
    interrupted_by(libc::SIGTERM);
}

/// SIGINT ignored by whoever started presto (nohup, a background job) stays ignored.
#[test]
fn an_ignored_sigint_stays_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let held = dir.path().join("profile");
    std::fs::create_dir_all(&held).unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new("sh")
        .args(["-c", "trap '' INT; exec \"$0\" --exact signal_child --nocapture --test-threads=1"])
        .arg(exe)
        .env("PRESTO_SIGNAL_DIR", &held)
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
    cleanup::reraise(libc::SIGUSR2);
    // SAFETY: reading back this thread's action for the signal.
    let mut now: libc::sigaction = unsafe { std::mem::zeroed() };
    unsafe { libc::sigaction(libc::SIGUSR2, std::ptr::null(), &mut now) };
    assert_eq!(now.sa_sigaction, libc::SIG_DFL);
}
