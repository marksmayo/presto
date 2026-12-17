//! What the Windows executable loads before `main`: every DLL it imports is mapped (and its own
//! imports resolved) by the loader before the first line of presto runs, in each `presto --version`.
//! Only checked on Windows (the CRT is a Windows matter).

#![cfg(windows)]

#[path = "common/pe.rs"]
mod pe;

#[test]
fn the_c_runtime_is_linked_in_not_loaded_at_start() {
    // The dynamic CRT is vcruntime140.dll and the api-ms-win-crt-* forwarders to ucrtbase.dll:
    // a dozen DLL loads at every start. `-C target-feature=+crt-static` (.cargo/config.toml) links it in.
    // The release workflow points PRESTO_EXE at the executable it archives.
    let exe = std::env::var("PRESTO_EXE").unwrap_or_else(|_| env!("CARGO_BIN_EXE_presto").to_string());
    let imports = pe::imports(&exe).at_start;
    let crt: Vec<_> = imports.iter().filter(|n| n.starts_with("vcruntime") || n.starts_with("api-ms-win-crt") || n.starts_with("ucrtbase") || n.starts_with("msvcp")).collect();
    assert!(crt.is_empty(), "the C runtime is loaded at start: {crt:?} (all imports: {imports:?})");
}
