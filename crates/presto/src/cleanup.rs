//! What a signal that ends the run (SIGINT from a Ctrl-C, SIGTERM from a kill or a CI cancel)
//! tears down. The backends stop what they started in `Drop`, which a signal never runs: a
//! Chrome or Firefox, safaridriver, an adb shell and a simctl recording were left behind. Each
//! backend notes the process it started here, and forgets it when its own teardown has run; a
//! signal kills what is left, then ends presto with the signal (the status a shell reads as 128
//! plus its number). A profile folder left behind is taken by the next start's sweep.
//!
//! Only what a signal handler may do is done in it: a fixed table of process numbers read with
//! atomics, `kill(2)`, and the signal raised again with its default action. Nothing is
//! installed until something is noted, and nothing on Windows (a job object ends its
//! processes there).

#[cfg(unix)]
mod unix {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    const SLOTS: usize = 16;
    static PIDS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
    static HOLD: AtomicBool = AtomicBool::new(false);

    pub fn watch_pid(pid: u32) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(install);
        for slot in &PIDS {
            if slot.compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                break;
            }
        }
    }

    pub fn forget_pid(pid: u32) {
        for slot in &PIDS {
            let _ = slot.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
        }
    }

    /// Kills what is noted and forgets it.
    pub fn run() {
        for slot in &PIDS {
            let pid = slot.swap(0, Ordering::SeqCst);
            if pid != 0 {
                // SAFETY: a signal to a process this run started and has not yet reaped.
                unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
            }
        }
    }

    /// Ends the process with `sig`, as it would have ended without a handler.
    pub fn reraise(sig: libc::c_int) {
        // SAFETY: restoring the default action and raising the signal again.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// For tests: the process is not ended after a teardown.
    pub fn hold_exit() {
        HOLD.store(true, Ordering::SeqCst);
    }

    extern "C" fn on_signal(sig: libc::c_int) {
        run();
        if !HOLD.load(Ordering::SeqCst) {
            reraise(sig);
        }
    }

    fn install() {
        for sig in [libc::SIGINT, libc::SIGTERM] {
            // SAFETY: plain sigaction calls with a zeroed, then filled, struct.
            unsafe {
                let mut act: libc::sigaction = std::mem::zeroed();
                act.sa_sigaction = on_signal as *const () as usize;
                libc::sigemptyset(&mut act.sa_mask);
                let mut old: libc::sigaction = std::mem::zeroed();
                // Ignored by whoever started presto (nohup, a background job): stays so.
                if libc::sigaction(sig, &act, &mut old) == 0 && old.sa_sigaction == libc::SIG_IGN {
                    libc::sigaction(sig, &old, std::ptr::null_mut());
                }
            }
        }
    }
}

#[cfg(unix)]
pub use unix::{hold_exit, reraise, run};

/// Notes a process this run started: a signal kills it.
pub fn watch_pid(pid: u32) {
    #[cfg(unix)]
    unix::watch_pid(pid);
    #[cfg(not(unix))]
    let _ = pid;
}

/// The process is stopped (call before it is reaped, so its number is not another's).
pub fn forget_pid(pid: u32) {
    #[cfg(unix)]
    unix::forget_pid(pid);
    #[cfg(not(unix))]
    let _ = pid;
}
