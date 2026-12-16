//! Text recognised on the screen: what a text selector falls back to, and how it matches.

use serde_json::json;
use presto::flow::Selector;
use presto::recognize::{applies, describe, enabled, find, joined, merged_frames, parse, Line};
use presto::screen::{Element, Rect, ScreenTree, ENABLED, VISIBLE};

fn line(text: &str, b: [i32; 4]) -> Line {
    Line { text: text.into(), bounds: Rect { left: b[0], top: b[1], right: b[2], bottom: b[3] } }
}

fn text(t: &str) -> Selector {
    Selector { text: Some(t.into()), ..Default::default() }
}

/// A screen of the frame and these labelled elements.
fn tree(labels: &[(&str, [i32; 4])]) -> ScreenTree {
    let root = Element { bounds: Rect { left: 0, top: 0, right: 1000, bottom: 2000 }, flags: VISIBLE | ENABLED, ..Default::default() };
    let els = std::iter::once(root).chain(labels.iter().map(|(t, b)| Element {
        depth: 1,
        text: t.to_string(),
        bounds: Rect { left: b[0], top: b[1], right: b[2], bottom: b[3] },
        flags: VISIBLE | ENABLED,
        ..Default::default()
    }));
    ScreenTree::new(els.collect(), 1000, 2000)
}

#[test]
fn recognition_is_on_unless_the_variable_turns_it_off() {
    assert!(enabled(None));
    assert!(enabled(Some("1")));
    assert!(enabled(Some("")));
    for off in ["0", "off", "OFF", "false", "No", " 0 "] {
        assert!(!enabled(Some(off)), "{off:?} turns it off");
    }
}

#[test]
fn only_a_selector_of_text_alone_falls_back_to_recognition() {
    assert!(applies(&text("Coupon")));
    assert!(applies(&Selector { index: Some("1".into()), ..text("Coupon") }), "the lines are in order: an index works");
    assert!(!applies(&Selector::default()), "no text");
    assert!(!applies(&Selector { id: Some("coupon".into()), ..Default::default() }), "an id is not drawn");
    assert!(!applies(&Selector { id: Some("coupon".into()), ..text("Coupon") }));
    assert!(!applies(&Selector { enabled: Some(true), ..text("Coupon") }), "a state is not drawn");
    assert!(!applies(&Selector { below: Some(Box::new(text("Header"))), ..text("Coupon") }), "nor a relation");
    assert!(!applies(&Selector { width: Some(100), ..text("Coupon") }), "nor a size");
    assert!(!applies(&Selector { traits: vec!["text".into()], ..text("Coupon") }), "nor a trait");
}

#[test]
fn the_agents_reply_gives_each_line_and_its_frame() {
    let lines = parse(&json!({"ok": true, "lines": [
        {"t": "SIGN IN", "b": [10, 20.4, 110.6, 60]},
        {"t": "   ", "b": [0, 0, 1, 1]},
        {"t": "no frame"},
        {"t": "short frame", "b": [1, 2, 3]},
        {"b": [1, 2, 3, 4]},
        {"t": "Sequence complete", "b": [5, 6, 7, 8]}
    ]}));
    assert_eq!(lines, vec![line("SIGN IN", [10, 20, 111, 60]), line("Sequence complete", [5, 6, 7, 8])]);
    assert!(parse(&json!({"ok": true})).is_empty());
}

#[test]
fn recognised_text_matches_as_an_elements_text_does() {
    let drawn = [line("Sequence Complete", [100, 900, 500, 960])];
    let screen = tree(&[]);
    let found = |t: &str| find(&drawn, &screen, &text(t)).unwrap();
    // Any case, the whole line.
    let s = found("sequence complete").expect("any case");
    assert_eq!(s.elements.len(), 2, "the frame and the line");
    assert_eq!(s.elements[1].text, "Sequence Complete");
    assert_eq!(s.elements[1].bounds, Rect { left: 100, top: 900, right: 500, bottom: 960 });
    assert_eq!(&*s.elements[1].class, presto::recognize::CLASS);
    assert!(s.matchable(1), "visible and on screen, as the lookup wants");
    assert!(found("Sequence").is_none(), "a part of a line is no match: the selector's text is a whole text");
    assert!(found("Sequence Complete!").is_none());
    // A regex over the whole line, as on the tree.
    assert!(found(".*Complete").is_some());
    assert!(found("Sequence (Complete|Done)").is_some());
    assert!(found("Sequence \\d+").is_none());
}

#[test]
fn an_index_picks_among_the_recognised_lines_in_order() {
    let drawn = [line("Buy", [0, 100, 100, 140]), line("Buy", [0, 300, 100, 340])];
    let second = find(&drawn, &tree(&[]), &Selector { index: Some("1".into()), ..text("Buy") }).unwrap().unwrap();
    assert_eq!(second.elements[1].bounds.top, 300);
}

#[test]
fn a_part_of_a_merged_label_is_found_where_it_is_drawn_inside_that_element() {
    // "SIGN IN" is only a part of one element's label; it is drawn twice, once above the form.
    let screen = tree(&[("Use tester, Email, Password, SIGN IN", [0, 400, 1000, 1000])]);
    let drawn = [line("SIGN IN", [100, 100, 300, 140]), line("SIGN IN", [400, 800, 600, 840])];
    let s = find(&drawn, &screen, &text("SIGN IN")).unwrap().unwrap();
    assert_eq!(s.elements[1].bounds.center(), (500, 820), "the one inside the merged element");
    // With no merged label, the first.
    let s = find(&drawn, &tree(&[]), &text("SIGN IN")).unwrap().unwrap();
    assert_eq!(s.elements[1].bounds.center(), (200, 120));
    // Drawn only outside it: still found.
    let s = find(&drawn[..1], &screen, &text("SIGN IN")).unwrap().unwrap();
    assert_eq!(s.elements[1].bounds.center(), (200, 120));
}

#[test]
fn a_merged_label_is_one_whose_parts_the_text_matches_wholly() {
    let screen = tree(&[
        ("Use tester, Email, Password, SIGN IN", [0, 400, 1000, 1000]),
        ("SIGN IN now, later", [0, 0, 10, 10]),
        ("Email Password SIGN IN", [0, 0, 20, 20]),
        // Off the screen: not one.
        ("Other, SIGN IN", [0, 5000, 100, 5100]),
    ]);
    assert_eq!(merged_frames(&screen, &text("sign in")), vec![Rect { left: 0, top: 400, right: 1000, bottom: 1000 }]);
    assert!(merged_frames(&screen, &Selector::default()).is_empty());
}

#[test]
fn no_line_matching_finds_nothing() {
    assert!(find(&[line("Coupon", [0, 0, 10, 10])], &tree(&[]), &text("Apply")).unwrap().is_none());
    assert!(find(&[], &tree(&[]), &text("Apply")).unwrap().is_none());
}

#[test]
fn the_looser_match_ignores_case_and_reads_the_kelvin_sign_as_k() {
    // "Kelvin" with U+212A KELVIN SIGN: the regex's case folding reads it as k; other non-ASCII
    // letters stay themselves, and so do not make an ASCII text.
    let lines = [line("PROGRESS:  1/ 3", [10, 20, 200, 40]), line("\u{212a}elvin  Tea", [10, 50, 200, 70]), line("\u{c9}clair  Tea", [10, 80, 200, 100])];
    assert_eq!(find(&lines, &tree(&[]), &text("progress: 1 / 3")).unwrap().expect("found").elements[1].text, "PROGRESS:  1/ 3");
    assert_eq!(find(&lines, &tree(&[]), &text("Kelvin Tea")).unwrap().expect("found").elements[1].text, "\u{212a}elvin  Tea");
    assert!(find(&lines, &tree(&[]), &text("Eclair Tea")).unwrap().is_none());
    assert!(find(&lines, &tree(&[]), &text("\u{e9}clair Tea")).unwrap().is_none(), "non-ASCII wanted text is not looked for loosely");
}

#[test]
fn a_failed_lookup_lists_what_was_recognised() {
    assert_eq!(describe(&[line("Coupon", [0, 0, 1, 1]), line("TA-BENCH-50", [0, 0, 1, 1])]), "\"Coupon\" | \"TA-BENCH-50\"");
    assert_eq!(describe(&[]), "no text");
}

#[test]
fn a_text_drawn_with_other_spacing_is_found() {
    // Safari's page text read back as "Progress: 1/ 3" for the page's "Progress: 1 / 3".
    let lines = [line("Progress: 1/ 3", [10, 20, 200, 40])];
    let found = find(&lines, &tree(&[]), &text("Progress: 1 / 3")).unwrap().expect("found");
    assert_eq!(found.elements[1].text, "Progress: 1/ 3");
    assert_eq!(found.elements[1].bounds, Rect { left: 10, top: 20, right: 200, bottom: 40 });
}

#[test]
fn a_text_drawn_over_lines_that_follow_each_other_is_found_as_one() {
    // "Appointment booked for September 17, 2026" wrapped after the comma.
    let lines = [line("Appointment booked for September 17,", [10, 100, 390, 130]), line("2026", [10, 134, 70, 164])];
    let found = find(&lines, &tree(&[]), &text("Appointment booked for September 17, 2026")).unwrap().expect("found");
    assert_eq!(found.elements[1].text, "Appointment booked for September 17, 2026");
    assert_eq!(found.elements[1].bounds, Rect { left: 10, top: 100, right: 390, bottom: 130 }, "where it starts: a tap lands there");
}

#[test]
fn lines_far_apart_are_not_one_text() {
    let lines = [line("Appointment booked for September 17,", [10, 100, 390, 130]), line("2026", [10, 900, 70, 930])];
    assert!(find(&lines, &tree(&[]), &text("Appointment booked for September 17, 2026")).unwrap().is_none());
}

#[test]
fn another_text_is_not_found_by_the_looser_match() {
    let lines = [line("Progress: 1/ 3", [10, 20, 200, 40]), line("Slot 1", [10, 50, 100, 70])];
    assert!(find(&lines, &tree(&[]), &text("Progress: 1 / 4")).unwrap().is_none());
    assert!(find(&lines, &tree(&[]), &text("Progress")).unwrap().is_none(), "a part of a line is still not the line");
}

#[test]
fn a_pattern_is_matched_as_it_is_not_loosely() {
    // A regex that is not plain text keeps its meaning: the looser match is for plain texts.
    let lines = [line("Progress: 1/ 3", [10, 20, 200, 40])];
    assert!(find(&lines, &tree(&[]), &text("Progress: [0-9] / [0-9]")).unwrap().is_none());
}

// A text the tree splits into an element a word or number (iOS Safari's "Progress:", "1", "/",
// "3"): found, with no screenshot, as the neighbours on one line that make it.

#[test]
fn a_text_the_tree_splits_over_neighbours_on_one_line_is_found_as_one() {
    let screen = tree(&[("Progress:", [10, 100, 80, 120]), ("1", [84, 100, 92, 120]), ("/", [96, 100, 104, 120]), ("3", [108, 100, 116, 120]), ("Slot", [10, 140, 50, 160])]);
    let found = joined(&screen, &text("Progress: 1 / 3")).expect("found");
    assert_eq!(found.text, "Progress: 1 / 3");
    assert_eq!(found.bounds, Rect { left: 10, top: 100, right: 116, bottom: 120 }, "the frame of all of them: a tap lands in the middle");
}

#[test]
fn a_currency_sign_the_tree_splits_off_joins_with_no_space() {
    let screen = tree(&[("$", [10, 100, 18, 120]), ("54.00", [19, 100, 70, 120])]);
    assert!(joined(&screen, &text("\\$54.00")).is_some());
    assert!(joined(&screen, &text("\\$ 54.00")).is_some(), "or with one");
}

#[test]
fn a_part_of_a_longer_line_is_found_among_the_others() {
    let screen = tree(&[("Appointment booked for", [10, 100, 200, 120]), ("September 17, 2026", [204, 100, 330, 120]), ("Thanks", [334, 100, 390, 120])]);
    assert_eq!(joined(&screen, &text("Appointment booked for September 17, 2026")).expect("found").bounds, Rect { left: 10, top: 100, right: 330, bottom: 120 });
}

#[test]
fn texts_on_other_lines_or_far_along_one_are_not_joined() {
    let other_lines = tree(&[("Progress:", [10, 100, 80, 120]), ("1", [10, 130, 18, 150])]);
    assert!(joined(&other_lines, &text("Progress: 1")).is_none());
    let far = tree(&[("Progress:", [10, 100, 80, 120]), ("1", [600, 100, 608, 120])]);
    assert!(joined(&far, &text("Progress: 1")).is_none());
}

#[test]
fn one_element_is_not_a_join_and_another_text_is_not_found() {
    let screen = tree(&[("Progress:", [10, 100, 80, 120]), ("1", [84, 100, 92, 120])]);
    assert!(joined(&screen, &text("Progress:")).is_none(), "the tree already has it as it is");
    assert!(joined(&screen, &text("Progress: 2")).is_none());
    assert!(joined(&screen, &text("Progress")).is_none(), "a part of a text is still not the text");
}

#[test]
fn only_a_selector_of_text_alone_is_joined() {
    let screen = tree(&[("Progress:", [10, 100, 80, 120]), ("1", [84, 100, 92, 120])]);
    let with_id = Selector { text: Some("Progress: 1".into()), id: Some("x".into()), ..Default::default() };
    assert!(joined(&screen, &with_id).is_none());
}
