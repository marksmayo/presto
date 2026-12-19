#![no_main]

use libfuzzer_sys::fuzz_target;

// A safaridriver HTTP response, read from bytes.
fuzz_target!(|data: &[u8]| {
    let _ = presto::safari::read_response_keeping(&mut std::io::Cursor::new(data));
});
