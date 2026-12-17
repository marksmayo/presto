//! What the Windows executable loads before `main`: networking (ws2_32.dll) and the random number
//! and crypto DLLs (bcryptprimitives.dll, bcrypt.dll) are imported by the standard library for
//! sockets and hash seeds, and a `presto --version` uses neither. They are delay-loaded: mapped
//! at their first call, if there is one. Only checked on Windows.

#![cfg(windows)]

#[path = "common/pe.rs"]
mod pe;

const LATE: [&str; 3] = ["ws2_32.dll", "bcrypt.dll", "bcryptprimitives.dll"];

#[test]
fn networking_and_crypto_dlls_are_not_loaded_at_start() {
    let imports = pe::imports(env!("CARGO_BIN_EXE_presto"));
    let early: Vec<_> = imports.at_start.iter().filter(|n| LATE.contains(&n.as_str())).collect();
    assert!(early.is_empty(), "loaded at start: {early:?} (all imports: {:?})", imports.at_start);
}

#[test]
fn they_are_delay_loaded_so_a_run_that_needs_them_still_has_them() {
    let imports = pe::imports(env!("CARGO_BIN_EXE_presto"));
    for dll in LATE {
        assert!(imports.delayed.iter().any(|n| n == dll), "{dll} is not delay-loaded: {:?}", imports.delayed);
    }
}
