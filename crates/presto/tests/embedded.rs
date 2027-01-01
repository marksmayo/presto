//! The text the binary carries (the JS prelude, the faker word lists, the skill text, the scripts
//! the web device runs in a page) is packed at build time and inflated once on first use: what
//! comes out is what the source files hold (the scripts and the prelude without comment lines and
//! indentation).

use std::fs;

fn source(name: &str) -> String {
    fs::read_to_string(format!("{}/src/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap().replace("\r\n", "\n")
}

/// What build.rs keeps of a web script or the prelude: no comment lines, trimmed lines.
fn compact(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_packed_texts_are_their_sources() {
    assert_eq!(*presto::embedded::FAKER_DATA, source("datafaker/data.txt"));
    assert_eq!(*presto::embedded::SKILL, source("skill.md"));
    assert_eq!(*presto::embedded::MCP_TOOLS, compact(&source("mcp_tools.json")));
}

#[test]
fn the_packed_web_scripts_and_prelude_are_their_sources_without_comments() {
    assert_eq!(*presto::embedded::PRELUDE, compact(&source("prelude.js")));
    assert_eq!(*presto::embedded::WEB_SCREEN, compact(&source("web_screen.js")));
    assert_eq!(*presto::embedded::WEB_CONSOLE, compact(&source("web_console.js")));
    assert_eq!(*presto::embedded::WEB_TRACKER, compact(&source("web_tracker.js")));
}

#[test]
fn a_zlib_stream_with_its_length_in_front_is_unpacked() {
    // "hello hello hello" by zlib, behind its length (17) as 4 little-endian bytes.
    let packed = [17u8, 0, 0, 0, 0x78, 0xda, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x90, 0x00, 0x3a, 0x2e, 0x06, 0x7d];
    assert_eq!(presto::embedded::unpack(&packed), "hello hello hello");
}
