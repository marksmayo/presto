//! External tools (simctl, sqlite3, xcodebuild, curl, tar) run with a time limit: one that
//! hangs is killed, not waited for forever. Built on `android::output_bounded`.

use std::process::{Command, Output};
use std::time::Duration;

/// `cmd`'s output, or a TimedOut error once it has run `secs` seconds. PRESTO_TOOL_TIMEOUT_MS
/// (milliseconds) replaces the limit, for tests.
pub fn output(cmd: Command, secs: u64) -> std::io::Result<Output> {
    let limit = std::env::var("PRESTO_TOOL_TIMEOUT_MS").ok().and_then(|v| v.parse().ok()).map_or(Duration::from_secs(secs), Duration::from_millis);
    crate::android::output_bounded(cmd, limit)
}

/// `output` of `program` run with `args`.
pub fn run(program: &str, args: &[&str], secs: u64) -> std::io::Result<Output> {
    let mut c = Command::new(program);
    c.args(args);
    output(c, secs)
}
