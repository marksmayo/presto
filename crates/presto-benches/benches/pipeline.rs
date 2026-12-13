//! Host-side micro-benchmarks of what presto does around each command of a flow, under
//! CodSpeed: the runner itself, the agent's wire frames, a web screenshot's decoding, the
//! glyph and text lookups, and every flow of the repo parsed. `core.rs` times the pieces
//! (parse, select, PNG); these time them together, so a change that makes each step cost more
//! shows here before a field run is spent on it.

use divan::{black_box, Bencher};
use presto::agent::{read_frame, write_frame};
use presto::flow::{parse_flow, Selector};
use presto::glyph::{locate, Gray};
use presto::image_util::Rgba;
use presto::recognize;
use presto::runner::{FlowStatus, RunOptions, Runner};
use presto::screen::{Element, Rect, ScreenTree, ENABLED, VISIBLE};
use presto::testing::{arrow, draw_glyph, fill_rect, filled, node, FakeDevice, FakeScreen};
use serde_json::json;
use std::path::Path;

fn main() {
    divan::main();
}

// ---------------------------------------------------------------------------------------------
// The runner, over a device that answers at once

/// An app of two screens, as the flows below walk them: a list of labels, one of which opens
/// the second screen.
fn app() -> FakeDevice {
    let mut d = FakeDevice::new();
    let mut nodes = vec![node("Sign in", [100, 100, 300, 160]).goes_to("welcome")];
    nodes.extend((0..20).map(|i| node(&format!("Item {i}"), [100, 200 + i * 80, 900, 270 + i * 80]).id(&format!("item_{i}"))));
    d.add_screen("home", FakeScreen::new(nodes).scrolls_to("end"));
    d.add_screen("welcome", FakeScreen::new(vec![node("Welcome", [100, 100, 300, 160]), node("Back to list", [100, 200, 300, 260]).goes_to("home")]));
    d.add_screen("end", FakeScreen::new(vec![node("The end", [100, 100, 300, 160])]));
    d.show("home");
    d
}

/// A flow of `n` commands that taps, asserts and types, none of which waits: the runner's own
/// work for each, on a screen of 21 elements.
fn flow_text(n: usize) -> String {
    let body: String = (0..n)
        .map(|i| match i % 5 {
            0 => format!("- tapOn: \"Item {}\"\n", i % 20),
            1 => "- assertVisible: \"Item 3\"\n".to_string(),
            2 => "- tapOn:\n    id: \"item_7\"\n".to_string(),
            3 => "- assertVisible:\n    text: \"Item \\\\d+\"\n    index: 2\n".to_string(),
            _ => "- assertNotVisible: \"Missing\"\n".to_string(),
        })
        .collect();
    format!("appId: com.example.app\n---\n{body}")
}

fn options() -> RunOptions {
    RunOptions { lookup_timeout: std::time::Duration::from_millis(300), optional_lookup_timeout: std::time::Duration::from_millis(150), ..Default::default() }
}

#[divan::bench(args = [10, 50])]
fn run_flow_over_a_fake_device(bencher: Bencher, commands: usize) {
    let flow = parse_flow(&flow_text(commands), None).unwrap();
    bencher.with_inputs(app).bench_local_values(|mut d| {
        let r = Runner::new(&mut d, options()).run_flow(&flow);
        assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
        black_box(r)
    });
}

#[divan::bench]
fn run_flow_with_scripts_and_a_repeat(bencher: Bencher) {
    let text = "appId: com.example.app\nenv:\n  N: 3\n---\n\
        - evalScript: ${output.count = 0}\n\
        - repeat:\n    times: 5\n    commands:\n      - evalScript: ${output.count = output.count + 1}\n      - assertVisible: \"Item 1\"\n\
        - assertTrue: ${output.count == 5}\n\
        - runFlow:\n    commands:\n      - tapOn: \"Item 2\"\n      - assertVisible: \"Item 2\"\n";
    let flow = parse_flow(text, None).unwrap();
    bencher.with_inputs(app).bench_local_values(|mut d| {
        let r = Runner::new(&mut d, options()).run_flow(&flow);
        assert_eq!(r.status, FlowStatus::Passed, "{:?}", r.error);
        black_box(r)
    });
}

// ---------------------------------------------------------------------------------------------
// The agent's wire

/// An agent request as the runner sends a tap.
fn tap_request() -> serde_json::Value {
    json!({"op": "tap", "x": 540, "y": 1210, "seq": 42, "if_unchanged": true})
}

/// A reply the size of a settings screen: 250 nodes of a screen's JSON.
fn big_reply() -> serde_json::Value {
    let nodes: Vec<_> = (0..250)
        .map(|i| json!({"d": 3, "w": 0, "f": 34, "t": format!("Item {i}"), "k": "android.widget.TextView", "i": "com.example.app:id/title", "b": [180, i * 20, 1040, i * 20 + 60]}))
        .collect();
    json!({"ok": true, "seq": 42, "nodes": nodes})
}

#[divan::bench]
fn agent_frame_round_trip_of_a_tap(bencher: Bencher) {
    let v = tap_request();
    bencher.bench(|| {
        let mut wire = Vec::with_capacity(128);
        write_frame(&mut wire, black_box(&v)).unwrap();
        black_box(read_frame(&mut wire.as_slice()).unwrap())
    });
}

#[divan::bench]
fn agent_frame_round_trip_of_a_screen(bencher: Bencher) {
    let v = big_reply();
    bencher.bench(|| {
        let mut wire = Vec::with_capacity(64 * 1024);
        write_frame(&mut wire, black_box(&v)).unwrap();
        black_box(read_frame(&mut wire.as_slice()).unwrap())
    });
}

// ---------------------------------------------------------------------------------------------
// A web screenshot

/// Base64 as Chrome returns a screenshot: `size` bytes of a PNG's worth of mixed data.
fn base64_of(size: usize) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = (0..size).map(|i| ((i * 31) ^ (i >> 3)) as u8).collect();
    let mut out = String::with_capacity(size.div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { ALPHABET[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { ALPHABET[n as usize & 63] as char } else { '=' });
    }
    out
}

#[divan::bench(args = [200_000, 800_000])]
fn base64_decode_a_screenshot(bencher: Bencher, bytes: usize) {
    let text = base64_of(bytes);
    bencher.bench(|| black_box(presto::websocket::base64_decode(black_box(&text))));
}

// ---------------------------------------------------------------------------------------------
// Finding a symbol and a recognised text

fn r(l: i32, t: i32, rt: i32, b: i32) -> Rect {
    Rect { left: l, top: t, right: rt, bottom: b }
}

/// A 200x400 point screen with one label, the arrow's container.
fn label_screen() -> ScreenTree {
    let root = Element { bounds: r(0, 0, 200, 400), flags: VISIBLE | ENABLED, ..Default::default() };
    let label = Element { depth: 1, text: "Enter the code 7291 and press the arrow, →".into(), bounds: r(0, 100, 200, 300), flags: VISIBLE | ENABLED, ..Default::default() };
    ScreenTree::new(vec![root, label], 200, 400)
}

/// The code screen at 2x (400x800 pixels): words, a field's border and a green button with the
/// arrow drawn on it.
fn code_screen(glyph: &Gray) -> Rgba {
    let mut img = filled(400, 800, [255, 255, 255]);
    let px = |b: Rect| r(b.left * 2, b.top * 2, b.right * 2, b.bottom * 2);
    for (l, rt) in [(20, 60), (66, 100), (106, 150), (156, 180)] {
        fill_rect(&mut img, px(r(l, 120, rt, 128)), [30, 30, 30]);
    }
    fill_rect(&mut img, px(r(120, 170, 176, 226)), [42, 157, 42]);
    draw_glyph(&mut img, glyph, 2 * 134, 2 * 190, 2, [255, 255, 255]);
    img
}

#[divan::bench]
fn glyph_locate_an_arrow_among_five_renderings(bencher: Bencher) {
    let renderings: Vec<Gray> = vec![arrow(10, 1), arrow(14, 1), arrow(20, 2), arrow(26, 2), arrow(32, 3)];
    let shot = code_screen(&renderings[2]);
    let screen = label_screen();
    bencher.bench(|| black_box(locate(black_box(&shot), black_box(&screen), 1, black_box(&renderings))));
}

#[divan::bench]
fn recognize_find_a_line_among_sixty(bencher: Bencher) {
    let lines: Vec<_> = (0..60).map(|i| json!({"t": format!("Recognised line number {i}"), "b": [20, i * 40, 360, i * 40 + 30]})).collect();
    let reply = json!({"lines": lines});
    let screen = label_screen();
    let sel = Selector { text: Some("Recognised line number 42".into()), ..Default::default() };
    bencher.bench(|| {
        let parsed = recognize::parse(black_box(&reply));
        black_box(recognize::find(&parsed, &screen, &sel).unwrap())
    });
}

// ---------------------------------------------------------------------------------------------
// The repo's own flows

/// Every flow file under bench/ (the benchmark's flows for each platform).
fn bench_flows() -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "yaml") {
                if let Ok(text) = std::fs::read_to_string(&p) {
                    out.push(text);
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench");
    let mut out = vec![];
    for sub in ["flows", "flows-ios"] {
        walk(&root.join(sub), &mut out);
    }
    out
}

#[divan::bench]
fn parse_every_flow_of_the_repo(bencher: Bencher) {
    let flows = bench_flows();
    assert!(!flows.is_empty(), "no flows found under bench/");
    bencher.bench(|| {
        // A subflow or a deliberately invalid flow may not parse alone: the parse is what's timed.
        for text in &flows {
            let _ = black_box(parse_flow(black_box(text), None));
        }
    });
}
