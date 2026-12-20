//! What a crash says. The Linux release aborts on a panic at once, with no message (that is a
//! third of a megabyte the binary does not carry), so a user would see a bare "Illegal
//! instruction". Start-up installs a handler for the signals a crash ends in: it writes one fixed
//! line saying what to report, and then ends the process the way the signal would have.
//!
//! Only what a signal handler may do is done in it: build the line on the stack, `write(2)`, and
//! raise the signal again with its default action. The signals a user sends to stop a run
//! (SIGINT, SIGTERM) take the same handler, without the line: what the run started (cleanup.rs)
//! is killed, and the process ends with the signal.

/// The most a crash line takes.
pub const LINE_MAX: usize = 256;

const HEAD: &[u8] = b"presto crashed (signal ";
const TAIL: &[u8] = b"). Please report it at https://github.com/marksmayo/presto/issues with `presto --version` and the output of the run with PRESTO_DEBUG=1.\n";

/// The crash line for `sig` written into `buf`: how many bytes it is. No allocation, no
/// formatting machinery: it runs inside a signal handler.
pub fn line(sig: u32, buf: &mut [u8; LINE_MAX]) -> usize {
    let mut n = HEAD.len();
    buf[..n].copy_from_slice(HEAD);
    let mut digits = [0u8; 10];
    let (mut d, mut rest) = (0, sig);
    loop {
        digits[d] = b'0' + (rest % 10) as u8;
        d += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    while d > 0 {
        d -= 1;
        buf[n] = digits[d];
        n += 1;
    }
    buf[n..n + TAIL.len()].copy_from_slice(TAIL);
    n + TAIL.len()
}

/// Installs the handler for the signals a crash ends in (a panic of the Linux release is an
/// illegal instruction; an `abort` is SIGABRT). Nothing elsewhere than on Unix.
#[cfg(unix)]
pub fn install() {
    for sig in [libc::SIGABRT, libc::SIGILL, libc::SIGTRAP, libc::SIGFPE, libc::SIGSEGV, libc::SIGBUS, libc::SIGINT, libc::SIGTERM] {
        // The alternate stack std keeps for its stack overflow handler serves this one too.
        let old = hook(sig, handler as *const () as usize, libc::SA_SIGINFO | libc::SA_NODEFER | libc::SA_ONSTACK);
        if old.sa_sigaction != libc::SIG_IGN && old.sa_flags & libc::SA_SIGINFO != 0 && old.sa_sigaction != libc::SIG_DFL {
            // The runtime's own (its stack overflow message, for the guard page): run first.
            PREVIOUS[sig as usize % PREVIOUS.len()].store(old.sa_sigaction, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// Sets the handler for `sig` and returns the action it replaced. One ignored by whoever
/// started presto (nohup, a background job) stays ignored.
#[cfg(unix)]
pub(crate) fn hook(sig: libc::c_int, handler: usize, flags: libc::c_int) -> libc::sigaction {
    // SAFETY: plain sigaction calls with a zeroed, then filled, struct.
    unsafe {
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = handler;
        act.sa_flags = flags;
        libc::sigemptyset(&mut act.sa_mask);
        let mut old: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(sig, &act, &mut old) == 0 && old.sa_sigaction == libc::SIG_IGN {
            libc::sigaction(sig, &old, std::ptr::null_mut());
        }
        old
    }
}

#[cfg(not(unix))]
pub fn install() {}

#[cfg(unix)]
static PREVIOUS: [std::sync::atomic::AtomicUsize; 32] = [const { std::sync::atomic::AtomicUsize::new(0) }; 32];

/// What the handler does before it ends the process: the runtime's own handler for the signal
/// first (if there was one), then the crash line on `fd`. Apart from the file descriptor it is
/// the handler's whole body, so it can be run (and tested) in a process that goes on.
#[cfg(unix)]
pub fn report(sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void, fd: libc::c_int) {
    let before = PREVIOUS[sig as usize % PREVIOUS.len()].load(std::sync::atomic::Ordering::Relaxed);
    if before != 0 {
        // SAFETY: the address of a handler of this signature, kept at install.
        let previous: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = unsafe { std::mem::transmute(before) };
        previous(sig, info, ctx);
    }
    let mut buf = [0u8; LINE_MAX];
    let n = line(sig as u32, &mut buf);
    // SAFETY: write is async-signal-safe; the buffer is on this stack.
    unsafe { libc::write(fd, buf.as_ptr().cast(), n) };
}

/// Ends the process with `sig`, as it would have ended without a handler.
#[cfg(unix)]
pub fn reraise(sig: libc::c_int) {
    // SAFETY: signal and raise are async-signal-safe.
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

#[cfg(unix)]
pub extern "C" fn handler(sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    // What a run started is stopped whatever ends it, a crash or the signal of a stop.
    crate::cleanup::run();
    if sig != libc::SIGINT && sig != libc::SIGTERM {
        report(sig, info, ctx, 2);
    }
    if !crate::cleanup::held() {
        reraise(sig);
    }
}
