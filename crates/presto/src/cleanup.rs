//! What a signal that ends the run (SIGINT from a Ctrl-C, SIGTERM from a kill or a CI cancel)
//! tears down. The backends stop what they started in `Drop`, which a signal never runs: a
//! Chrome or Firefox (and the processes under it) and its profile folder, safaridriver, an adb
//! shell and a simctl recording were left behind. Each backend now notes the process and the
//! folder it made here, and forgets them when its own teardown has run; a signal runs what is
//! left, then ends presto with the signal (the status a shell reads as 128 plus its number).
//!
//! The handler itself only writes the signal's number to a pipe (all a handler may do); a
//! thread reads it and does the work, so the teardown can use anything. Nothing is installed
//! until something is noted, and nothing on Windows (a job object ends its processes there).

use std::path::Path;

#[cfg(unix)]
mod unix {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    #[derive(PartialEq)]
    enum Item {
        /// A process, and with `true` the processes under it too (Linux).
        Pid(u32, bool),
        Path(PathBuf),
    }

    static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
    static PIPE: AtomicI32 = AtomicI32::new(-1);
    static LAST: AtomicI32 = AtomicI32::new(0);
    static HOLD: AtomicBool = AtomicBool::new(false);

    fn items() -> std::sync::MutexGuard<'static, Vec<Item>> {
        ITEMS.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add(item: Item) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(install);
        items().push(item);
    }

    pub fn watch_pid(pid: u32, tree: bool) {
        add(Item::Pid(pid, tree));
    }

    pub fn watch_path(p: &Path) {
        add(Item::Path(p.to_path_buf()));
    }

    pub fn forget_pid(pid: u32) {
        items().retain(|i| !matches!(i, Item::Pid(p, _) if *p == pid));
    }

    pub fn forget_path(p: &Path) {
        items().retain(|i| !matches!(i, Item::Path(q) if q == p));
    }

    /// Kills what is noted (the processes first, then the folders they held) and forgets it.
    pub fn run() {
        let all = std::mem::take(&mut *items());
        for item in &all {
            if let Item::Pid(pid, _tree) = item {
                #[cfg(target_os = "linux")]
                if *_tree {
                    crate::chrome::kill_tree(*pid);
                }
                // SAFETY: a signal to a process this run started and has not yet reaped.
                unsafe { libc::kill(*pid as libc::pid_t, libc::SIGKILL) };
            }
        }
        for item in &all {
            if let Item::Path(p) = item {
                // The processes just killed may hold files a moment longer.
                for _ in 0..50 {
                    if std::fs::remove_dir_all(p).is_ok() || !p.exists() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }

    /// Ends the process with `sig`, as it would have ended without a handler.
    fn reraise(sig: libc::c_int) {
        // SAFETY: restoring the default action and raising the signal again.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// For tests: the process is not ended after a teardown; `last_signal` says what came.
    pub fn hold_exit() {
        HOLD.store(true, Ordering::SeqCst);
    }

    pub fn last_signal() -> i32 {
        LAST.load(Ordering::SeqCst)
    }

    extern "C" fn on_signal(sig: libc::c_int) {
        let byte = sig as u8;
        // SAFETY: write is async-signal-safe; the buffer is on this stack.
        unsafe { libc::write(PIPE.load(Ordering::Relaxed), (&raw const byte).cast(), 1) };
    }

    fn install() {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: pipe fills the two descriptors; fcntl and sigaction are plain calls on them
        // and on zeroed, then filled, structs.
        unsafe {
            if libc::pipe(fds.as_mut_ptr()) != 0 {
                return;
            }
            // Not handed on to the browsers and adb this run starts.
            for fd in fds {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            PIPE.store(fds[1], Ordering::Relaxed);
            for sig in [libc::SIGINT, libc::SIGTERM] {
                let mut act: libc::sigaction = std::mem::zeroed();
                act.sa_sigaction = on_signal as *const () as usize;
                act.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut act.sa_mask);
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(sig, &act, &mut old) == 0 && old.sa_sigaction == libc::SIG_IGN {
                    // Ignored by whoever started presto (nohup, a background job): stays so.
                    libc::sigaction(sig, &old, std::ptr::null_mut());
                }
            }
        }
        let read = fds[0];
        std::thread::spawn(move || loop {
            let mut byte = 0u8;
            // SAFETY: a read of one byte into a local.
            if unsafe { libc::read(read, (&raw mut byte).cast(), 1) } == 1 {
                run();
                LAST.store(i32::from(byte), Ordering::SeqCst);
                if !HOLD.load(Ordering::SeqCst) {
                    reraise(i32::from(byte));
                }
            }
        });
    }
}

#[cfg(unix)]
pub use unix::{hold_exit, last_signal};

/// Notes a process this run started (and with `tree` the processes under it): a signal kills it.
pub fn watch_pid(pid: u32, tree: bool) {
    #[cfg(unix)]
    unix::watch_pid(pid, tree);
    #[cfg(not(unix))]
    let _ = (pid, tree);
}

/// Notes a folder this run made: a signal removes it, after the processes are killed.
pub fn watch_path(p: &Path) {
    #[cfg(unix)]
    unix::watch_path(p);
    #[cfg(not(unix))]
    let _ = p;
}

/// The process is stopped (call before it is reaped, so its number is not another's).
pub fn forget_pid(pid: u32) {
    #[cfg(unix)]
    unix::forget_pid(pid);
    #[cfg(not(unix))]
    let _ = pid;
}

/// The folder is removed.
pub fn forget_path(p: &Path) {
    #[cfg(unix)]
    unix::forget_path(p);
    #[cfg(not(unix))]
    let _ = p;
}

/// The teardown a signal runs, for tests.
#[cfg(unix)]
pub fn run() {
    unix::run();
}
