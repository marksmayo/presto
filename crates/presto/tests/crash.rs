//! A crash says what to do: the one line `presto` writes when a signal that kills it arrives (the
//! Linux release aborts on a panic without a message, so this is all a user would see).

#[test]
fn the_crash_line_names_the_signal_and_where_to_report_it() {
    let mut buf = [0u8; presto::crash::LINE_MAX];
    let n = presto::crash::line(4, &mut buf);
    let text = std::str::from_utf8(&buf[..n]).unwrap();
    assert!(text.starts_with("presto crashed (signal 4)"), "{text}");
    assert!(text.contains("PRESTO_DEBUG=1"), "{text}");
    assert!(text.contains("https://github.com/marksmayo/presto/issues"), "{text}");
    assert!(text.ends_with('\n') && text.matches('\n').count() == 1, "one line: {text:?}");
}

#[test]
fn a_signal_number_of_any_size_fits_the_line() {
    for sig in [0, 9, 11, 127, 255, 4096] {
        let mut buf = [0u8; presto::crash::LINE_MAX];
        let n = presto::crash::line(sig, &mut buf);
        let text = std::str::from_utf8(&buf[..n]).unwrap();
        assert!(text.starts_with(&format!("presto crashed (signal {sig})")), "{text}");
    }
}

#[cfg(unix)]
mod process {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::fd::FromRawFd;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};

    /// A running `presto mcp` (it waits for requests on stdin), once it has answered a ping:
    /// what start-up installs is in place by then.
    fn running() -> (std::process::Child, std::process::ChildStdin) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_presto")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"ping"}}"#).unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        assert!(line.contains(r#""id":1"#), "{line}");
        (child, stdin)
    }

    #[test]
    fn the_crash_line_goes_to_the_descriptor_it_is_given() {
        presto::crash::install();
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: a pipe of our own, read back after the write.
        unsafe {
            assert_eq!(libc::pipe(fds.as_mut_ptr()), 0);
            let mut info: libc::siginfo_t = std::mem::zeroed();
            // SIGSEGV has the runtime's handler kept at install: it runs first, finds no guard
            // page in a zeroed siginfo, and the line follows.
            presto::crash::report(libc::SIGSEGV, &mut info, std::ptr::null_mut(), fds[1]);
            presto::crash::report(libc::SIGUSR1, &mut info, std::ptr::null_mut(), fds[1]);
            libc::close(fds[1]);
            let mut said = String::new();
            std::fs::File::from_raw_fd(fds[0]).read_to_string(&mut said).unwrap();
            assert!(said.contains("presto crashed (signal 11)"), "{said:?}");
            assert!(said.contains(&format!("presto crashed (signal {})", libc::SIGUSR1)), "{said:?}");
        }
    }

    #[test]
    fn the_handler_writes_the_line_and_restores_the_default_action() {
        // SIGUSR1 blocked on this thread: the handler's own raise stays pending, so the test
        // goes on (a pending signal is dropped with the thread).
        // SAFETY: signal masks and a handler called by hand with a signal that has no other use here.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGUSR1);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            let mut info: libc::siginfo_t = std::mem::zeroed();
            presto::crash::handler(libc::SIGUSR1, &mut info, std::ptr::null_mut());
            let mut now: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGUSR1, std::ptr::null(), &mut now);
            assert_eq!(now.sa_sigaction, libc::SIG_DFL);
            let mut pending: libc::sigset_t = std::mem::zeroed();
            libc::sigpending(&mut pending);
            assert_eq!(libc::sigismember(&pending, libc::SIGUSR1), 1, "it raised the signal again");
        }
    }

    #[test]
    fn a_signal_ignored_at_start_stays_ignored() {
        use std::os::unix::process::CommandExt;
        let mut command = Command::new(env!("CARGO_BIN_EXE_presto"));
        command.arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // SAFETY: only signal(2), between fork and exec; an ignored signal stays ignored over exec.
        unsafe { command.pre_exec(|| { libc::signal(libc::SIGABRT, libc::SIG_IGN); Ok(()) }) };
        let mut child = command.spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut ping = |id: u32| {
            writeln!(stdin, r#"{{"jsonrpc":"2.0","id":{id},"method":"ping"}}"#).unwrap();
            let mut line = String::new();
            out.read_line(&mut line).unwrap();
            assert!(line.contains(&format!(r#""id":{id}"#)), "{line}");
        };
        ping(1);
        // SAFETY: a signal to our own child.
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGABRT) };
        ping(2);
        drop(stdin);
        let status = child.wait().unwrap();
        let mut said = String::new();
        child.stderr.take().unwrap().read_to_string(&mut said).unwrap();
        assert!(!said.contains("crashed"), "{said:?}");
        assert_eq!(status.signal(), None, "it ended on its own: {status:?}");
    }

    fn crash_with(signal: libc::c_int) -> (std::process::ExitStatus, String) {
        let (mut child, _stdin) = running();
        // SAFETY: a signal to our own child.
        unsafe { libc::kill(child.id() as libc::pid_t, signal) };
        let status = child.wait().unwrap();
        let mut said = String::new();
        child.stderr.take().unwrap().read_to_string(&mut said).unwrap();
        (status, said)
    }

    #[test]
    fn an_abort_prints_the_line_and_still_ends_as_an_abort() {
        let (status, said) = crash_with(libc::SIGABRT);
        assert!(said.contains("presto crashed (signal 6)"), "{said:?}");
        assert_eq!(status.signal(), Some(libc::SIGABRT), "the exit status stays the signal's: {status:?}");
    }

    #[test]
    fn an_illegal_instruction_prints_the_line_too() {
        // What a panic in the Linux release is: panics abort at once, with a trap instruction.
        let (status, said) = crash_with(libc::SIGILL);
        assert!(said.contains("presto crashed (signal 4)"), "{said:?}");
        assert_eq!(status.signal(), Some(libc::SIGILL), "{status:?}");
    }

    #[test]
    fn a_segmentation_fault_prints_the_line_after_the_runtimes_own_handler() {
        // std keeps a handler for the stack's guard page (its overflow message): it runs first,
        // finds nothing of its own in a signal sent from outside, and the line follows.
        let (status, said) = crash_with(libc::SIGSEGV);
        assert!(said.contains("presto crashed (signal 11)"), "{said:?}");
        assert_eq!(status.signal(), Some(libc::SIGSEGV), "{status:?}");
    }

    #[test]
    fn a_stop_the_user_asked_for_is_left_alone() {
        // Ctrl-C and `kill` are the user's own: no crash line.
        let (status, said) = crash_with(libc::SIGTERM);
        assert!(!said.contains("crashed"), "{said:?}");
        assert_eq!(status.signal(), Some(libc::SIGTERM), "{status:?}");
    }
}
