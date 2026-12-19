//! The corners of matching text and of selecting: the pattern cache that is emptied, alternatives
//! that spell nothing, text folded as a regex folds it, a long alternative, traits, and an
//! anchor that is not on the screen.

use presto::flow::Selector;
use presto::screen::{Element, Rect, ScreenTree, ENABLED, VISIBLE};
use presto::select::{select, Pattern};

fn el(text: &str, b: [i32; 4]) -> Element {
    Element { text: text.into(), bounds: Rect { left: b[0], top: b[1], right: b[2], bottom: b[3] }, flags: VISIBLE | ENABLED, ..Default::default() }
}

fn screen(nodes: Vec<Element>) -> ScreenTree {
    ScreenTree::new(nodes, 1080, 2400)
}

#[test]
fn a_cache_of_many_patterns_is_emptied_and_every_pattern_still_matches() {
    for i in 0..700 {
        let p = Pattern::cached(&format!("item number {i}"));
        assert!(p.matches(&format!("Item Number {i}")), "{i}");
    }
    // One asked for again after the cache was emptied is made anew.
    assert!(Pattern::cached("item number 0").matches("ITEM NUMBER 0"));
}

#[test]
fn an_alternation_with_an_empty_text_is_a_regex_that_matches_the_empty_text_too() {
    for p in ["|a", "a|", "a||b"] {
        let pat = Pattern::new(p);
        assert!(pat.compiled(), "{p}");
        assert!(pat.matches("a"), "{p}");
    }
    assert!(Pattern::new("a||b").matches("b"));
}

#[test]
fn text_is_folded_as_a_case_insensitive_regex_folds_it() {
    let short = Pattern::new("k|x");
    assert!(!short.compiled());
    assert!(short.matches("\u{212a}"), "KELVIN SIGN is k");
    assert!(short.matches("X"));
    assert!(!short.matches("\u{e9}"), "no other non-ASCII letter is");
    assert!(!short.matches("kk"), "longer than any of its texts");
    // An alternative longer than the stack buffer a value is folded in.
    let long_k = "k".repeat(70);
    let long = Pattern::new(&format!("{long_k}|b"));
    assert!(long.matches(&format!("\u{212a}{}", "k".repeat(69))));
    assert!(long.matches(&long_k.to_uppercase()));
    let long_s = "s".repeat(70);
    let long = Pattern::new(&format!("{long_s}|b"));
    assert!(long.matches(&format!("\u{17f}{}", "s".repeat(69))));
    assert!(!long.matches(&format!("\u{e9}{}", "s".repeat(69))));
    assert!(!long.matches(&"s".repeat(71)));
}

#[test]
fn a_trait_is_text_long_text_or_a_square_and_an_unknown_one_is_nothing() {
    let long = "x".repeat(200);
    let s = screen(vec![el("", [0, 0, 100, 100]), el("hello", [0, 200, 300, 250]), el(&long, [0, 300, 900, 350]), el("", [0, 400, 100, 600])]);
    let by = |t: &str| select(&s, &Selector { traits: vec![t.into()], ..Default::default() }).unwrap();
    assert_eq!(by("text"), vec![1, 2]);
    assert_eq!(by("long-text"), vec![2]);
    assert_eq!(by("square"), vec![0], "within 3% of square");
    assert!(by("round").is_empty());
}

#[test]
fn a_selector_relative_to_what_is_not_on_the_screen_selects_nothing() {
    let s = screen(vec![el("Name", [0, 0, 100, 50]), el("Bob", [0, 60, 100, 110])]);
    let anchor = Some(Box::new(Selector { text: Some("Nowhere".into()), ..Default::default() }));
    for sel in [
        Selector { below: anchor.clone(), ..Default::default() },
        Selector { above: anchor.clone(), ..Default::default() },
        Selector { left_of: anchor.clone(), ..Default::default() },
        Selector { right_of: anchor.clone(), ..Default::default() },
    ] {
        assert_eq!(select(&s, &sel).unwrap(), Vec::<usize>::new());
    }
}
