//! The fuzz targets' harnesses (fuzz/harness), run on the seed inputs: the same entry points the
//! fuzzer calls, so the harness code is exercised, and a seed that panics fails here without a
//! fuzzer. The seeds are the checked-in valid and tricky inputs in fuzz/seeds/<target>.

use std::path::PathBuf;

#[path = "../../../fuzz/harness/agent_frames.rs"]
mod agent_frames;
#[path = "../../../fuzz/harness/agent_ready_line.rs"]
mod agent_ready_line;
#[path = "../../../fuzz/harness/mcp_requests.rs"]
mod mcp_requests;

fn seeds(target: &str) -> Vec<(String, Vec<u8>)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds").join(target);
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|f| f.unwrap().path())
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
        .collect();
    out.sort();
    assert!(out.len() >= 5, "{target} has seeds");
    out
}

#[test]
fn the_mcp_requests_seeds_do_not_panic_the_server() {
    for (_, bytes) in seeds("mcp_requests") {
        mcp_requests::run(&bytes);
    }
}

#[test]
fn the_agent_frames_seeds_do_not_panic_the_frame_reader() {
    for (_, bytes) in seeds("agent_frames") {
        agent_frames::run(&bytes);
    }
}

#[test]
fn the_agent_ready_line_seeds_do_not_panic_the_ready_line_reader() {
    for (_, bytes) in seeds("agent_ready_line") {
        agent_ready_line::run(&bytes);
    }
}

#[test]
fn the_harnesses_handle_input_that_is_not_text_or_is_empty() {
    for bytes in [&b""[..], &[0xff, 0xfe, 0x00], &[b'{'; 300]] {
        mcp_requests::run(bytes);
        agent_frames::run(bytes);
        agent_ready_line::run(bytes);
    }
}
