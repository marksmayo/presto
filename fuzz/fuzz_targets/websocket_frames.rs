#![no_main]

use libfuzzer_sys::fuzz_target;

// Frames from a browser's DevTools socket.
fuzz_target!(|data: &[u8]| {
    presto::websocket::fuzzing::read_messages(data);
});
