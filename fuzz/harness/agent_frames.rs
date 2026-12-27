//! Frames from the agent on an Android device: a four-byte length, then JSON.

use presto::agent::{read_body, read_frame};

/// Reads frames from `data` until it runs out, then reads it again as bodies.
pub fn run(data: &[u8]) {
    let mut r = std::io::Cursor::new(data);
    while read_frame(&mut r).is_ok() {}
    let mut r = std::io::Cursor::new(data);
    while read_body(&mut r).is_ok() {}
}
