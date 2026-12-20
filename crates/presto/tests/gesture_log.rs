//! The agent's gesture log: what the benchmark's debug build writes for each event the agent
//! injects (the action, x, y, the event's time and when it was sent, in ms from the gesture's
//! start), so a swipe that worked and one that did not can be compared. The shipped agent has none:
//! its Gesture.LOG is a constant false, so javac drops the call and the jar and the binary are no
//! bigger. PRESTO_AGENT_GESTURE_LOG=1 builds the agent with agent/android/gesturelog's Gesture
//! in place of the shipped one. Needs a JDK as agent_java does; without one the run is skipped.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tool(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let p = Path::new(&home).join("bin").join(&exe);
        if p.exists() {
            return Some(p);
        }
    }
    Command::new(name).arg("-version").output().ok().map(|_| PathBuf::from(name))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap().replace("\r\n", "\n")
}

#[test]
fn the_shipped_agent_does_not_log_gestures() {
    let shipped = read("agent/android/src/dev/presto/agent/Gesture.java");
    assert!(shipped.contains("static final boolean LOG = false;"), "{shipped}");
    assert!(!shipped.contains("android.util.Log"), "the shipped Gesture must not log");
    // Input calls it behind the constant, so javac leaves the call out.
    assert!(read("agent/android/src/dev/presto/agent/Input.java").contains("if (Gesture.LOG) Gesture.log("));
    // The build script swaps it in for the log build only.
    let build = read("crates/presto/build.rs");
    assert!(build.contains("PRESTO_AGENT_GESTURE_LOG") && build.contains("gesturelog"));
}

#[test]
fn the_log_build_writes_each_event_as_a_line() {
    let (Some(javac), Some(java)) = (tool("javac"), tool("java")) else { return };
    let fixtures = root().join("crates/presto/tests/fixtures/java");
    let out = std::env::temp_dir().join(format!("presto-gesture-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let status = Command::new(javac)
        .arg("-d")
        .arg(&out)
        .arg(root().join("agent/android/gesturelog/dev/presto/agent/Gesture.java"))
        .arg(fixtures.join("android/util/Log.java"))
        .arg(fixtures.join("GestureCheck.java"))
        .status()
        .unwrap();
    assert!(status.success(), "javac failed");
    let run = Command::new(java).arg("-cp").arg(&out).arg("dev.presto.agent.GestureCheck").output().unwrap();
    let _ = std::fs::remove_dir_all(&out);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = String::from_utf8(run.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "presto-gesture: 5000 DOWN x=100.0 y=900.5 t=0 sent=2",
            "presto-gesture: 5000 MOVE x=80.0 y=900.5 t=16 sent=17",
            "presto-gesture: 5000 MOVE x=60.0 y=900.5 t=24 sent=26",
            "presto-gesture: 5000 UP x=40.0 y=900.5 t=130 sent=131",
            "presto-gesture: 5000 CANCEL x=40.0 y=900.5 t=140 sent=141",
        ]
    );
}
