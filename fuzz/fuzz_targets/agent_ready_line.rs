#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../harness/agent_ready_line.rs"]
mod harness;

// The Android agent's ready line.
fuzz_target!(|data: &[u8]| {
    harness::run(data);
});
