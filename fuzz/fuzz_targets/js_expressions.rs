#![no_main]

use libfuzzer_sys::fuzz_target;

// The script layer of a flow: `${...}`, conditions and scripts, bounded in memory and time.
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        presto::js::fuzzing::exercise(text);
    }
});
