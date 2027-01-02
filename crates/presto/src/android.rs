//! Android devices through adb, and the agent's lifecycle on them.

use crate::agent::AgentClient;
use anyhow::{anyhow, bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[cfg(instrument)]
mod instrument;
#[cfg(instrument)]
pub use instrument::*;

/// The agent, built by build.rs from agent/android: a jar, or in a build that starts the agent as
/// an instrumentation (`cfg(instrument)`: Windows) an APK, which app_process runs as a jar too.
pub static AGENT_JAR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/presto-agent.jar"));
/// The agent's FNV-1a hash (an APK's without its signature), in its file name on the device and in `--version`.
pub const AGENT_HASH: &str = env!("PRESTO_AGENT_HASH");

const AGENT_PORT: u16 = 7999;
/// How long the agent may take to say it is listening: on a slow emulator the system can take
/// a while to grant it the UiAutomation. The agent waits up to Pace.CONNECT_TIMEOUT_MS (60 s)
/// for it, after asking again for up to Pace.HELD_WAIT_MS (10 s) while an old one is let go, and
/// its JVM's start comes before both.
pub const AGENT_START_TIMEOUT: Duration = Duration::from_secs(80);
const AGENT_NAME: &str = "presto-agent";
/// Stops a running agent and waits for it to exit, so its UiAutomation and port are free: a
/// SIGTERM, 2 s for it to act, then a SIGKILL, and 5 s in all. A new agent started beside the old
/// one is refused the UiAutomation. With no agent running it is one pidof.
const STOP_AGENT: &str = "p=$(pidof presto-agent) && { kill $p; i=0; while pidof presto-agent >/dev/null; do [ $i = 20 ] && kill -9 $p; [ $i = 50 ] && break; i=$((i+1)); sleep 0.1; done; };";

#[derive(Clone, Debug)]
pub struct Adb {
    pub serial: String,
}

/// adb from ANDROID_HOME when it is there (the same build the emulator talks to), else PATH.
pub fn adb_path() -> PathBuf {
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(home) = std::env::var(var) {
            let p = PathBuf::from(home).join("platform-tools").join(if cfg!(windows) { "adb.exe" } else { "adb" });
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from("adb")
}

/// The emulator next to adb in the SDK, else on PATH.
pub fn emulator_path() -> PathBuf {
    let exe = if cfg!(windows) { "emulator.exe" } else { "emulator" };
    adb_path()
        .parent()
        .and_then(Path::parent)
        .map(|sdk| sdk.join("emulator").join(exe))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(exe))
}

/// The AVD to start from `emulator -list-avds` output: `wanted`, or the first one listed.
pub fn pick_avd(listed: &str, wanted: Option<&str>) -> Option<String> {
    // The emulator mixes log lines ("INFO | ...") into the list.
    let mut avds = listed.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains('|') && !l.contains(' '));
    match wanted {
        Some(w) => avds.find(|a| *a == w).map(str::to_string),
        None => avds.next().map(str::to_string),
    }
}

/// Starts an emulator (`wanted`, or the first AVD) and waits until it has booted; its serial.
pub fn start_emulator(wanted: Option<&str>, timeout: Duration) -> Result<String> {
    let emulator = emulator_path();
    let listed = Command::new(&emulator).arg("-list-avds").output().with_context(|| format!("running {}", emulator.display()))?;
    let listed = String::from_utf8_lossy(&listed.stdout).to_string();
    let avd = pick_avd(&listed, wanted).ok_or_else(|| match wanted {
        Some(w) => anyhow!("no AVD named {w} (emulator -list-avds: {})", listed.split_whitespace().collect::<Vec<_>>().join(", ")),
        None => anyhow!("no AVD to start: create one in Android Studio's Device Manager"),
    })?;
    let before = devices()?;
    eprintln!("starting emulator {avd}...");
    Command::new(&emulator)
        .args(["-avd", &avd, "-no-snapshot-save"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .with_context(|| format!("starting {}", emulator.display()))?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(serial) = devices()?.into_iter().find(|d| d.starts_with("emulator-") && !before.contains(d)) {
            let booted = Adb::new(&serial).shell("getprop sys.boot_completed").map(|v| v.trim() == "1").unwrap_or(false);
            if booted {
                return Ok(serial);
            }
        }
        if std::time::Instant::now() >= deadline {
            bail!("emulator {avd} did not boot within {} s", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// How long a bounded adb call may run.
pub const ADB_TIMEOUT: Duration = Duration::from_secs(30);

/// A new file in the temp dir under an unguessable name, made exclusively (never through a path
/// or symlink someone planted first) and, on Unix, readable by this user only.
pub fn private_file(stem: &str, ext: &str) -> std::io::Result<(std::path::PathBuf, std::fs::File)> {
    use std::hash::{BuildHasher, Hasher};
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let path = std::env::temp_dir().join(format!("{stem}-{:016x}.{ext}", std::collections::hash_map::RandomState::new().build_hasher().finish()));
    o.open(&path).map(|f| (path, f))
}

/// `Command::output` that cannot hang: stdin is null and stdout and stderr go to temp files, so
/// a daemon the command starts (adb's server) and leaves holding them open never keeps this
/// waiting for the end of a pipe. A command still running after `limit` is killed (TimedOut).
pub fn output_bounded(mut cmd: Command, limit: Duration) -> std::io::Result<std::process::Output> {
    #[cfg(windows)]
    let _private = crate::winstd::private_std_handles();
    let ((so, fo), (se, fe)) = (private_file("presto-out", "out")?, private_file("presto-out", "err")?);
    let status = (|| -> std::io::Result<std::process::ExitStatus> {
        let mut child = cmd.stdin(Stdio::null()).stdout(fo).stderr(fe).spawn()?;
        let start = std::time::Instant::now();
        loop {
            if let Some(s) = child.try_wait()? {
                return Ok(s);
            }
            if start.elapsed() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the command did not finish in time"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })();
    // The command holds the files it was given until it is dropped.
    drop(cmd);
    let out = status.map(|status| std::process::Output { status, stdout: std::fs::read(&so).unwrap_or_default(), stderr: std::fs::read(&se).unwrap_or_default() });
    let _ = std::fs::remove_file(&so);
    let _ = std::fs::remove_file(&se);
    out
}

/// How long one `Adb::run` call may take: the slowest legitimate one is installing a large APK
/// over a slow link, which can take minutes; a wedged adb never finishes.
pub const ADB_RUN_TIMEOUT: Duration = Duration::from_secs(600);

/// `cmd` (adb with `args`) run for at most `limit`: its stdout, else an error with its output
/// when it exits non-zero. One still running at `limit` is killed and the error names the
/// command and the limit.
pub fn run_bounded(cmd: Command, args: &[&str], limit: Duration) -> Result<String> {
    let out = output_bounded(cmd, limit).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            unfinished(args, limit)
        } else {
            anyhow::Error::new(e).context("running adb")
        }
    })?;
    adb_result(args, out.status.success(), &out.stdout, &out.stderr)
}

/// The error of adb with `args` still running after `limit`.
fn unfinished(args: &[&str], limit: Duration) -> anyhow::Error {
    anyhow!("adb {} did not finish in {} s and was stopped", args.join(" "), limit.as_secs_f64())
}

/// Serials of the devices adb can use now (state `device`).
pub fn devices() -> Result<Vec<String>> {
    if let Ok(d) = crate::adb_wire::AdbWire::local().devices() {
        return Ok(d);
    }
    let mut adb = Command::new(adb_path());
    adb.arg("devices");
    let out = output_bounded(adb, ADB_TIMEOUT).context("running adb")?;
    Ok(parse_devices(&String::from_utf8_lossy(&out.stdout)))
}

pub fn parse_devices(out: &str) -> Vec<String> {
    out.lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(serial), Some("device")) => Some(serial.to_string()),
                _ => None,
            }
        })
        .collect()
}

impl Adb {
    pub fn new(serial: &str) -> Self {
        Adb { serial: serial.to_string() }
    }

    pub fn command(&self) -> Command {
        let mut c = Command::new(adb_path());
        c.arg("-s").arg(&self.serial);
        c
    }

    /// Runs adb with `args`; fails with adb's output when it exits non-zero.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        let mut c = self.command();
        c.args(args);
        run_bounded(c, args, ADB_RUN_TIMEOUT)
    }

    /// `run`, through the adb server's socket when it answers (no `adb` started) for the
    /// commands it speaks there (see `AdbWire::adb`), else through `adb`: the same result and
    /// the same error either way.
    pub fn call(&self, args: &[&str]) -> Result<String> {
        self.call_via(&crate::adb_wire::AdbWire::local(), args, &|a| self.run(a))
    }

    /// `call` through the server `wire`, with `spawn` (`run`) when the server can't serve it:
    /// not listening, refusing, or a command it doesn't speak there. adb then reports its own
    /// result.
    pub fn call_via(&self, wire: &crate::adb_wire::AdbWire, args: &[&str], spawn: &dyn Fn(&[&str]) -> Result<String>) -> Result<String> {
        match wire.adb(&self.serial, args) {
            Some(Ok(out)) => adb_result(args, out.success, &out.stdout, &out.stderr),
            // Not run again through adb, which would wait on the frozen device as long once more.
            Some(Err(e)) => e.downcast_ref::<crate::adb_wire::Unfinished>().map_or_else(|| spawn(args), |u| Err(unfinished(args, u.0))),
            None => spawn(args),
        }
    }

    pub fn shell(&self, cmd: &str) -> Result<String> {
        self.run(&["shell", cmd])
    }

    /// Forwards local TCP `local` to the device's `remote`, through the adb server directly
    /// when it answers, else through `adb`.
    pub fn forward(&self, local: u16, remote: u16) -> Result<()> {
        if crate::adb_wire::AdbWire::local().forward(&self.serial, local, remote).is_ok() {
            return Ok(());
        }
        self.run(&["forward", &format!("tcp:{local}"), &format!("tcp:{remote}")]).map(|_| ())
    }
}

/// What adb with `args` gave, as `Adb::run` reports it: its stdout, else an error with its
/// output when it did not exit 0 (`success`).
fn adb_result(args: &[&str], success: bool, stdout: &[u8], stderr: &[u8]) -> Result<String> {
    let text = String::from_utf8_lossy(stdout).to_string();
    if !success {
        bail!("adb {} failed: {}{}", args.join(" "), text, String::from_utf8_lossy(stderr));
    }
    Ok(text)
}

/// The adb shell the agent runs in: a socket to the adb server, or an `adb` process.
enum AgentShell {
    Wire(std::net::TcpStream),
    Process(Child),
    /// A stand-in agent (tests): nothing of its own to stop.
    Nothing,
    /// A stand-in agent (tests) whose restart is the one listening at this address, with this token.
    Again(SocketAddr, String),
}

impl AgentShell {
    fn kill(&mut self) {
        match self {
            AgentShell::Wire(s) => {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
            AgentShell::Process(c) => {
                let _ = c.kill();
                crate::cleanup::forget_pid(c.id());
            }
            AgentShell::Nothing | AgentShell::Again(..) => {}
        }
    }
}

/// A running agent and the connection to it. Dropping it stops the agent.
pub struct AndroidAgent {
    adb: Adb,
    child: AgentShell,
    client: AgentClient,
    display: Display,
    /// Already torn down: dropping it must not stop the agent that replaced it.
    stopped: bool,
    /// Running as the instrumentation of its app, not as an app_process of the shell's.
    #[cfg(instrument)]
    instrumented: bool,
}

/// Windows sleeps in 15.6 ms ticks by default: a 10 ms poll would wait 15.6 ms. This asks for
/// 1 ms ticks until the process exits. winmm is loaded by name, not imported, so commands that
/// need no device do not pay its ~250 KB.
fn fine_timer() {
    #[cfg(windows)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        // SAFETY: plain Win32 calls; timeBeginPeriod has this signature in winmm.
        ONCE.call_once(|| unsafe {
            use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
            // UTF-16 built here: an ASCII "winmm.dll" literal in the binary would read as an import.
            const NAME: [u16; 10] = {
                let b = *b"winmm.dll\0";
                let mut w = [0u16; 10];
                let mut i = 0;
                while i < 10 {
                    w[i] = b[i] as u16;
                    i += 1;
                }
                w
            };
            let lib = LoadLibraryW(NAME.as_ptr());
            if lib.is_null() {
                return;
            }
            if let Some(f) = GetProcAddress(lib, c"timeBeginPeriod".as_ptr().cast()) {
                let time_begin_period: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(f);
                time_begin_period(1);
            }
        });
    }
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// What the agent reports about the display when it starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Display {
    pub width: i32,
    pub height: i32,
    pub rotation: i32,
    pub sdk: i32,
}

/// The local port forwarded to a device's agent: the same every run, so the forward is simply
/// rebound and never needs removing.
pub fn local_port_for(serial: &str) -> u16 {
    20000 + (fnv1a(serial.as_bytes()) % 10000) as u16
}

const ANIMATION_KEYS: &str = "window_animation_scale transition_animation_scale animator_duration_scale";

/// A shell script that turns the device's animations off, writing only the settings not off yet.
pub fn animations_off_script() -> String {
    format!("l=$(cmd settings list global); for k in {ANIMATION_KEYS}; do echo \"$l\" | grep -qxE \"$k=0(\\.0)?\" || cmd settings put global $k 0 & done; wait")
}

impl AndroidAgent {
    pub fn start(adb: &Adb) -> Result<Self> {
        Self::start_with(adb, false)
    }

    /// Starts the agent in one adb shell: stop an agent already running, drop other builds,
    /// turn animations off (`animations_off`), start this build (pushed first when missing). The
    /// port forward is set up while the agent boots.
    pub fn start_with(adb: &Adb, animations_off: bool) -> Result<Self> {
        Self::start_traced(adb, animations_off, crate::phases::Steps::off())
    }

    /// `start_with`, its steps marked on `steps` (the trace of a launch's start).
    pub fn start_traced(adb: &Adb, animations_off: bool, steps: crate::phases::Steps) -> Result<Self> {
        steps.mark("agent start began");
        if AGENT_JAR.is_empty() {
            bail!("this build of presto has no Android agent (built without a JDK or Android SDK)");
        }
        fine_timer();
        #[cfg(not(instrument))]
        let remote = format!("/data/local/tmp/{AGENT_NAME}-{AGENT_HASH}.jar");
        #[cfg(instrument)]
        let remote = instrument::remote_path();
        let port = local_port_for(&adb.serial);
        let forward = {
            let adb = adb.clone();
            std::thread::spawn(move || adb.forward(port, AGENT_PORT))
        };
        // Animations go off in a shell of their own while the agent boots (~300 ms), joined
        // before this returns: inline, the settings reads and writes (~100 ms when all three were
        // on) came before the agent could start. Inline still when the adb server cannot be
        // reached directly.
        let prep = animations_off_script();
        let side = if animations_off { crate::adb_wire::AdbWire::local().shell(&adb.serial, &prep).ok() } else { None };
        let animations = if animations_off && side.is_none() { format!("{prep};") } else { String::new() };
        // As the instrumentation of the agent's app; app_process from the same file where that cannot be.
        #[cfg(instrument)]
        let start = instrument::start;
        #[cfg(not(instrument))]
        let start = start_app_process;
        let (child, display, token, instrumented) = start(adb, &remote, &animations)?;
        steps.mark(if instrumented { "agent listening (instrumentation up)" } else { "agent listening (app_process up)" });

        if let Some(mut side) = side {
            // Its output to its end: the shell has exited, the settings are written.
            side.set_read_timeout(Some(ADB_RUN_TIMEOUT))?;
            std::io::Read::read_to_end(&mut side, &mut Vec::new()).context("turning animations off")?;
        }
        // A port someone else holds: let adb pick one.
        let local_port: u16 = match forward.join().map_err(|_| anyhow!("adb forward panicked"))? {
            Ok(_) => port,
            Err(_) => {
                let fwd = adb.run(&["forward", "tcp:0", &format!("tcp:{AGENT_PORT}")])?;
                fwd.trim().parse().map_err(|_| anyhow!("unexpected adb forward output '{}'", fwd.trim()))?
            }
        };
        let addr: SocketAddr = ([127, 0, 0, 1], local_port).into();
        let mut client = AgentClient::connect(addr, &token)?;
        steps.mark("agent socket connected");
        client.set_timeout(Some(Duration::from_secs(60)))?;
        let mut agent = AndroidAgent { adb: adb.clone(), child, client, display, stopped: false, #[cfg(instrument)] instrumented };
        if agent.display == Display::default() {
            // An agent that could not read the display at start-up.
            let info = agent.client.call(serde_json::json!({ "op": "info" })).context("the agent does not answer")?;
            agent.display = display_from(&info);
        }
        Ok(agent)
    }

    pub fn display(&self) -> Display {
        self.display
    }

    /// An agent already listening, reached by `client`, on a screen of `display`: a stand-in
    /// for tests, with no adb or device behind it.
    #[doc(hidden)]
    pub fn stand_in(client: AgentClient, display: Display) -> Self {
        AndroidAgent { adb: Adb::new("stand-in"), child: AgentShell::Nothing, client, display, stopped: false, #[cfg(instrument)] instrumented: false }
    }

    /// `stand_in`, restarted as the stand-in listening at `again`.
    #[doc(hidden)]
    pub fn stand_in_restarting(client: AgentClient, display: Display, again: SocketAddr, token: &str) -> Self {
        let mut agent = Self::stand_in(client, display);
        agent.child = AgentShell::Again(again, token.to_string());
        agent
    }

    pub fn client(&mut self) -> &mut AgentClient {
        &mut self.client
    }

    /// Replaces a lost agent with a fresh one.
    pub fn restart(&mut self) -> Result<()> {
        self.child.kill();
        let fresh = match &self.child {
            AgentShell::Again(addr, token) => AndroidAgent::stand_in(AgentClient::connect(*addr, token)?, self.display),
            _ => AndroidAgent::start(&self.adb)?,
        };
        let mut old = std::mem::replace(self, fresh);
        old.stopped = true;
        Ok(())
    }
}

/// What the housekeeping's pattern ends with: this build's agent files are `.jar`; with the
/// instrumentation's APK and its install marker beside it, every file of an old agent.
#[cfg(not(instrument))]
const KEEP_EXT: &str = ".jar";
#[cfg(instrument)]
const KEEP_EXT: &str = "";
/// The script that starts the agent from the jar at `remote`: stops one already running (with
/// `stop`), runs `animations`, and says `missing` (doing nothing more) when the jar is not on
/// the device. The agent makes its own token and says it on its ready line (see
/// `listening_token`): in the arguments it would show in `ps` on the device.
pub fn agent_start_script(remote: &str, animations: &str, stop: bool) -> String {
    let stop = if stop { STOP_AGENT } else { "" };
    // The instrumentation's install marker is spoiled when the app_process agent runs: that is
    // when the instrumentation did not start, so the app may be gone or broken.
    let stale = if cfg!(instrument) { format!("echo stale > {remote}.installed; ") } else { String::new() };
    format!(
        // Other builds' agents stay (two builds sharing a device would push over each other's
        // on every run) unless unused for a week; starting an agent marks it used. That
        // housekeeping runs alongside the start, not before it: this start does not need it.
        "{stop} [ -f {remote} ] || {{ echo missing; exit 0; }}; \
         (touch {remote}; find /data/local/tmp -maxdepth 1 -name '{AGENT_NAME}-*{KEEP_EXT}' -mtime +7 -delete) & {animations} \
         {stale}CLASSPATH={remote} exec app_process / --nice-name={AGENT_NAME} dev.presto.agent.Main {AGENT_PORT}"
    )
}

/// Runs a start script (`script_for(stop)`): when the agent file is not on the device it is
/// pushed first (from memory through the adb server, else `adb push` of a temp file) and the
/// script run again without the stop, which the first one did.
fn run_start(adb: &Adb, remote: &str, script_for: &dyn Fn(bool) -> String) -> Result<Launched> {
    match launch(adb, &script_for(true))? {
        Launched::Missing => {
            if crate::adb_wire::AdbWire::local().push(&adb.serial, AGENT_JAR, remote, 0o644).is_err() {
                let ext = if cfg!(instrument) { "apk" } else { "jar" };
                let (tmp, mut f) = private_file(AGENT_NAME, ext)?;
                std::io::Write::write_all(&mut f, AGENT_JAR)?;
                drop(f);
                let pushed = adb.run(&["push", &tmp.to_string_lossy(), remote]);
                let _ = std::fs::remove_file(&tmp);
                pushed?;
            }
            match launch(adb, &script_for(false))? {
                Launched::Missing => bail!("the agent is still missing on the device after pushing it"),
                started => Ok(started),
            }
        }
        started => Ok(started),
    }
}

/// Starts the agent as an app_process from the file at `remote`: the shell it runs in, what it says
/// of the display, and `false`: not an instrumentation.
fn start_app_process(adb: &Adb, remote: &str, animations: &str) -> Result<(AgentShell, Display, String, bool)> {
    let Launched::Running(child, display, token) = run_start(adb, remote, &|stop| agent_start_script(remote, animations, stop))? else { bail!("the agent did not start") };
    Ok((child, display, token, false))
}

enum Launched {
    /// The jar is not on the device yet.
    Missing,
    /// The device refused to install the agent's app.
    #[cfg(instrument)]
    Refused,
    Running(AgentShell, Display, String),
}

/// The token in an agent's ready line (`listening on 127.0.0.1:P token=T {display}`).
pub fn listening_token(line: &str) -> Option<&str> {
    let rest = &line[line.find(" token=")? + " token=".len()..];
    let token = rest.split_whitespace().next()?;
    (token.len() >= 16).then_some(token)
}

/// Runs the start script and waits for the agent's ready line.
fn launch(adb: &Adb, script: &str) -> Result<Launched> {
    let (mut child, stdout): (AgentShell, Box<dyn std::io::Read + Send>) = match crate::adb_wire::AdbWire::local().shell(&adb.serial, script) {
        Ok(s) => {
            let reader = s.try_clone()?;
            (AgentShell::Wire(s), Box::new(reader))
        }
        Err(_) => {
            let mut child = adb
                .command()
                .args(["shell", script])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .context("starting the agent")?;
            let stdout = child.stdout.take().unwrap();
            crate::cleanup::watch_pid(child.id());
            (AgentShell::Process(child), Box::new(stdout))
        }
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    let mut said = Vec::new();
    loop {
        match rx.recv_timeout(AGENT_START_TIMEOUT) {
            Ok(line) if line.trim() == "missing" => {
                child.kill();
                return Ok(Launched::Missing);
            }
            #[cfg(instrument)]
            Ok(line) if line.trim() == "install-failed" => {
                child.kill();
                return Ok(Launched::Refused);
            }
            Ok(line) if ready_text(&line).is_some() => {
                let (display, token) = ready(&mut child, ready_text(&line).unwrap_or_default())?;
                return Ok(Launched::Running(child, display, token));
            }
            Ok(line) => said.push(line),
            Err(_) => {
                child.kill();
                bail!("the agent did not start: {}", said.join("\n"));
            }
        }
    }
}

/// The agent's ready line in a line of the start's output: as the agent prints it, or (an
/// instrumentation) as `am` prints its status stream. The same for both kinds of start.
#[doc(hidden)]
pub fn ready_text(line: &str) -> Option<&str> {
    line.find("listening on ").map(|at| &line[at..])
}

/// What an agent's ready line says: the display (empty when it gave none) and its token. An agent
/// that says no token cannot be reached: it is stopped.
fn ready(child: &mut AgentShell, line: &str) -> Result<(Display, String)> {
    let display = line.find('{').and_then(|i| serde_json::from_str::<serde_json::Value>(&line[i..]).ok()).map(|v| display_from(&v)).unwrap_or_default();
    let Some(token) = listening_token(line) else {
        child.kill();
        bail!("the agent did not say a token on its ready line");
    };
    Ok((display, token.to_string()))
}

/// `launch` for tests: the display and token of the agent `script` starts, or what went wrong.
#[doc(hidden)]
pub fn launch_ready(adb: &Adb, script: &str) -> Result<Option<(Display, String)>> {
    Ok(match launch(adb, script)? {
        // The shell is shut down: the reader thread's copy of the stream would keep it open.
        Launched::Running(mut child, display, token) => {
            child.kill();
            Some((display, token))
        }
        // Missing (and, in an instrument build, Refused): no agent started.
        _ => None,
    })
}

#[doc(hidden)]
pub fn display_from(v: &serde_json::Value) -> Display {
    let n = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
    Display { width: n("width"), height: n("height"), rotation: n("rotation"), sdk: n("sdk") }
}

impl Drop for AndroidAgent {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        // The agent exits on its own; the next start stops one that did not. The forward stays
        // for the next run, which rebinds it.
        self.client.quit();
        self.child.kill();
        #[cfg(instrument)]
        instrument::after_quit(&self.adb, self.instrumented);
    }
}

/// Android permissions behind a Maestro permission name (`camera`, `location`...), or the name
/// itself when it is already a permission (`android.permission.CAMERA`).
pub fn android_permissions(name: &str) -> Vec<String> {
    let p = |names: &[&str]| names.iter().map(|n| format!("android.permission.{n}")).collect();
    match name.to_ascii_lowercase().as_str() {
        "location" => p(&["ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION"]),
        "camera" => p(&["CAMERA"]),
        "contacts" => p(&["READ_CONTACTS", "WRITE_CONTACTS"]),
        "phone" => p(&["CALL_PHONE", "READ_PHONE_STATE"]),
        "microphone" => p(&["RECORD_AUDIO"]),
        "bluetooth" => p(&["BLUETOOTH_CONNECT", "BLUETOOTH_SCAN"]),
        "storage" | "medialibrary" | "photos" => {
            p(&["READ_EXTERNAL_STORAGE", "WRITE_EXTERNAL_STORAGE", "READ_MEDIA_IMAGES", "READ_MEDIA_VIDEO", "READ_MEDIA_AUDIO"])
        }
        "notifications" => p(&["POST_NOTIFICATIONS"]),
        "sms" => p(&["SEND_SMS", "READ_SMS", "RECEIVE_SMS"]),
        "calendar" => p(&["READ_CALENDAR", "WRITE_CALENDAR"]),
        _ if name.contains('.') => vec![name.to_string()],
        _ => vec![],
    }
}

/// The runtime permissions `dumpsys package <app>` lists for the app, granted or not.
pub fn runtime_permissions(dumpsys: &str) -> Vec<String> {
    runtime_permission_states(dumpsys).into_iter().map(|(p, _)| p).collect()
}

/// The app's runtime permissions that are not granted yet.
pub fn ungranted_runtime_permissions(dumpsys: &str) -> Vec<String> {
    runtime_permission_states(dumpsys).into_iter().filter(|(_, granted)| !granted).map(|(p, _)| p).collect()
}

fn runtime_permission_states(dumpsys: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in dumpsys.lines() {
        let t = line.trim();
        if t.starts_with("runtime permissions:") {
            inside = true;
            continue;
        }
        if inside {
            match t.split_once(": granted=") {
                Some((perm, rest)) if perm.contains('.') => {
                    if !out.iter().any(|(p, _)| p == perm) {
                        out.push((perm.to_string(), rest.starts_with("true")));
                    }
                }
                _ => inside = false,
            }
        }
    }
    out
}

pub use crate::android_device::AndroidDevice;
