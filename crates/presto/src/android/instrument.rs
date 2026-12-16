//! The agent started as the instrumentation of an installed app (`am instrument`), where Windows
//! builds (and the `instrument` feature) embed the agent as an APK. The process is forked from
//! the zygote and shares the system's boot image: ~50 MB less of the device's memory than the
//! app_process the shell starts. Where that cannot be (an install a device refuses, a start that
//! never says listening), the agent is started as an app_process from the same file.
//! Not compiled in Linux and macOS builds.

use super::{agent_start_script, launch, Adb, AgentShell, Display, Launched, AGENT_HASH, AGENT_JAR, AGENT_NAME, AGENT_PORT, STOP_AGENT};
use anyhow::{bail, Context, Result};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The APK's versionCode: what the device is asked for, to know the app is this build's.
pub const AGENT_VERSION_CODE: &str = env!("PRESTO_AGENT_VERSION_CODE");
/// The agent's app, and the name of its process as an instrumentation.
pub const AGENT_PACKAGE: &str = "dev.presto.agent";

/// The same as `STOP_AGENT` for an agent running as the instrumentation of its app (the shell
/// cannot signal an app's process: the system stops it): force-stopped, then waited for, 5 s at most.
const STOP_INSTRUMENTATION: &str = "pidof dev.presto.agent >/dev/null && { am force-stop dev.presto.agent; i=0; while pidof dev.presto.agent >/dev/null; do [ $i = 50 ] && break; i=$((i+1)); sleep 0.1; done; };";

/// Whether dropping an agent must force-stop its app: an instrumentation can run on after its quit
/// request (one dropped before it served a request did); an app_process dies with its shell.
pub fn needs_force_stop(instrumented: bool) -> bool {
    instrumented
}

/// Agents started so far in this process: a delayed force-stop checks that none has since.
static STARTS: AtomicU64 = AtomicU64::new(0);

/// Whether a force-stop planned when `then` agents had been started may still go: none has been
/// started since.
pub fn force_stop_is_safe(then: u64, now: u64) -> bool {
    then == now
}

/// The script that starts the agent as the instrumentation of its app (the APK at `remote`):
/// stops an agent already running, says `missing` (doing nothing more) when the APK is not on the
/// device, installs it unless the marker the last install left beside the file holds this build's
/// `version` (a read by the shell itself, not a `pm` call: each process started is 30-100 ms on an
/// emulator; an uninstall first: another build's version may be newer, and a downgrade is refused), says
/// `install-failed` when the device refuses it, runs `animations`, and runs the instrumentation.
/// Hidden API checks are switched off where `am` has the flag (Android 9 on): the agent reads
/// framework classes by reflection, as it does as the shell's process.
pub fn instrument_start_script(remote: &str, version: &str, animations: &str, token: &str, stop: bool) -> String {
    // One pidof for both agents; the stops below run only when it found one.
    let stop = if stop { format!("pidof {AGENT_NAME} {AGENT_PACKAGE} >/dev/null && {{ {STOP_AGENT} {STOP_INSTRUMENTATION} }}; ") } else { String::new() };
    format!(
        "{stop}[ -f {remote} ] || {{ echo missing; exit 0; }}; \
         (touch {remote}; find /data/local/tmp -maxdepth 1 -name '{AGENT_NAME}-*' -mtime +7 -delete) & {animations} \
         v=; {{ read -r v < {remote}.installed; }} 2>/dev/null; \
         [ \"$v\" = {version} ] || {{ rm -f /data/local/tmp/{AGENT_NAME}-*.installed; pm uninstall {AGENT_PACKAGE} >/dev/null 2>&1; \
         pm install -t -g {remote} >&2 || {{ echo install-failed; exit 0; }}; echo {version} > {remote}.installed; }}; \
         f=; [ \"$(getprop ro.build.version.sdk)\" -ge 28 ] && f=--no-hidden-api-checks; \
         exec am instrument -w -e port {AGENT_PORT} -e token {token} $f {AGENT_PACKAGE}/.Instr"
    )
}

/// The agent's ready line in a line of the start's output: as the agent prints it, or as `am`
/// prints an instrumentation's status stream (`INSTRUMENTATION_STATUS: stream=listening ...`).
pub fn ready_line(line: &str) -> Option<&str> {
    line.find("listening on ").map(|at| &line[at..])
}

/// Why the agent did not start as an instrumentation.
#[derive(Debug)]
pub enum StartFailure {
    /// This build of presto has no agent to start.
    NoAgent,
    /// The device refused to install the agent's app.
    InstallRefused,
    /// The start ran but the agent never said it was listening (what it said instead).
    NotListening(String),
}

/// Whether the agent is started again as an app_process (the way it ran before it was an
/// instrumentation): for every refusal; not when there is no agent to start either way.
pub fn launch_fallback(why: &StartFailure) -> bool {
    !matches!(why, StartFailure::NoAgent)
}

/// Runs a start script (`script_for(stop)`): when the agent file is not on the device it is
/// pushed first (from memory through the adb server, else `adb push` of a temp file) and the
/// script run again without the stop, which the first one did.
fn run_start(adb: &Adb, remote: &str, script_for: &dyn Fn(bool) -> String) -> Result<Launched> {
    match launch(adb, &script_for(true))? {
        Launched::Missing => {
            if crate::adb_wire::AdbWire::local().push(&adb.serial, AGENT_JAR, remote, 0o644).is_err() {
                let tmp = std::env::temp_dir().join(format!("{AGENT_NAME}-{}.apk", std::process::id()));
                std::fs::write(&tmp, AGENT_JAR)?;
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

/// Starts the agent as the instrumentation of its app, else as an app_process from the same file:
/// the shell it runs in, what it says of the display, and whether it is an instrumentation.
pub(super) fn start(adb: &Adb, remote: &str, animations: &str, token: &str) -> Result<(AgentShell, Display, bool)> {
    STARTS.fetch_add(1, Ordering::SeqCst);
    let instrumented = run_start(adb, remote, &|stop| instrument_start_script(remote, AGENT_VERSION_CODE, animations, token, stop));
    let started = match instrumented {
        Ok(Launched::Running(child, display)) => Ok((child, display, true)),
        Ok(Launched::Refused) => Err(StartFailure::InstallRefused),
        Ok(Launched::Missing) => Err(StartFailure::NoAgent),
        Err(e) => Err(StartFailure::NotListening(format!("{e:#}"))),
    };
    match started {
        Ok(started) => Ok(started),
        Err(why) if launch_fallback(&why) => match run_start(adb, remote, &|stop| agent_start_script(remote, animations, token, stop))
            .with_context(|| format!("the agent did not start as an instrumentation ({why:?}) or as app_process"))?
        {
            Launched::Running(child, display) => Ok((child, display, false)),
            _ => bail!("the agent did not start as an instrumentation ({why:?}) or as app_process"),
        },
        Err(why) => bail!("the agent did not start: {why:?}"),
    }
}

/// The agent's file on the device carries its hash (`AGENT_HASH`) and this extension.
pub(super) fn remote_path() -> String {
    format!("/data/local/tmp/{AGENT_NAME}-{AGENT_HASH}.apk")
}

/// After the quit request of a dropped agent: an instrumentation the request did not reach is
/// force-stopped a moment later, unless another agent has started since.
pub(super) fn after_quit(adb: &Adb, instrumented: bool) {
    if needs_force_stop(instrumented) {
        let (adb, then) = (adb.clone(), STARTS.load(Ordering::SeqCst));
        std::thread::spawn(move || {
            // Its quit gets a moment first; an agent started meanwhile stops this one itself.
            std::thread::sleep(Duration::from_millis(400));
            if force_stop_is_safe(then, STARTS.load(Ordering::SeqCst)) {
                let _ = adb.run(&["shell", &format!("am force-stop {AGENT_PACKAGE}")]);
            }
        });
    }
}
