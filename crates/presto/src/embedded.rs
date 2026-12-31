//! The text the binary carries, packed at build time (zlib, by zopfli, behind its length as four
//! little-endian bytes; build.rs) and inflated once, on first use, by the decoder the screenshots
//! already need: the JS prelude, the faker word lists, the skill text, the MCP tools and the scripts the web
//! device runs in a page, ~26 KB of source in ~12 KB.

use std::sync::LazyLock;

/// The text a packed blob holds.
pub fn unpack(packed: &[u8]) -> String {
    let len = u32::from_le_bytes(packed[..4].try_into().expect("a packed text starts with its length")) as usize;
    let bytes = crate::image_util::inflate_zlib(&packed[4..], len).expect("the packed text was made by build.rs");
    String::from_utf8(bytes).expect("the packed text is UTF-8")
}

macro_rules! packed {
    ($name:ident, $file:literal) => {
        pub static $name: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!(concat!(env!("OUT_DIR"), "/", $file))));
    };
}

packed!(PRELUDE, "prelude.js.z");
packed!(FAKER_DATA, "faker_data.txt.z");
packed!(SKILL, "skill.md.z");
packed!(MCP_TOOLS, "mcp_tools.json.z");
packed!(WEB_SCREEN, "web_screen.js.z");
packed!(WEB_CONSOLE, "web_console.js.z");
packed!(WEB_TRACKER, "web_tracker.js.z");
