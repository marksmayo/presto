#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../harness/agent_frames.rs"]
mod harness;

// Frames from the Android agent.
fuzz_target!(|data: &[u8]| {
    harness::run(data);
});
