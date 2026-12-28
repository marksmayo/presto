/// The Android version (API level) the device tests' speed checks are required on. A version is
/// supported when every action works on it (docs/supported-versions.md); how fast is a matter of
/// milliseconds and requests that an emulator on a shared runner misses now and then, so it is
/// required of one version, and only once it has missed twice.
pub const SPEED_SDK: u32 = 36;

/// `once` does what the check measures, with its own assertions for what must work everywhere,
/// and gives an error when it was slower than wanted.
pub fn check(sdk: u32, mut once: impl FnMut() -> Result<(), String>) {
    let Err(miss) = once() else { return };
    if sdk != SPEED_SDK {
        say(&format!("speed check missed (required on API {SPEED_SDK} only, this is {sdk}): {miss}"));
        return;
    }
    say(&format!("speed check missed, once more: {miss}"));
    if let Err(again) = once() {
        panic!("speed check missed twice: {miss}; {again}");
    }
}

/// `Ok` when `held`, else what was missed.
#[allow(dead_code)]
pub fn held(held: bool, miss: impl Into<String>) -> Result<(), String> {
    if held { Ok(()) } else { Err(miss.into()) }
}

/// Past the test's own capture, which shows a passing test's output to nobody.
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}
