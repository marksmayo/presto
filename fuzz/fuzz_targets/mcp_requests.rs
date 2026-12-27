#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../harness/mcp_requests.rs"]
mod harness;

// A JSON-RPC message to presto mcp.
fuzz_target!(|data: &[u8]| {
    harness::run(data);
});
