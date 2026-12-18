#![no_main]

use libfuzzer_sys::fuzz_target;

// A flow file is untrusted text: parsing it must return a flow or an error, never panic.
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = presto::flow::parse_flow(text, None);
    }
});
