//! What the agent on an Android device prints when it starts: the line `launch` looks for in the
//! start's output, with the agent's token and display.

use presto::android::{display_from, listening_token, ready_text};

/// Reads each line of `data` as `launch` does: the ready line in it, then its token and display.
pub fn run(data: &[u8]) {
    for line in String::from_utf8_lossy(data).lines() {
        let Some(ready) = ready_text(line) else { continue };
        let _ = listening_token(ready);
        let _ = ready.find('{').and_then(|i| serde_json::from_str::<serde_json::Value>(&ready[i..]).ok()).map(|v| display_from(&v));
    }
}
