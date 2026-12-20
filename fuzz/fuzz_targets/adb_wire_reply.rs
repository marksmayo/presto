#![no_main]

use libfuzzer_sys::fuzz_target;

// An adb server's reply: its status word, then a counted string.
fuzz_target!(|data: &[u8]| {
    presto::adb_wire::fuzzing::read_reply(data);
});
