//! Text drawn on the screen, as a device recognises it in a screenshot (iOS: Vision's
//! VNRecognizeTextRequest, run in the agent): what a text selector falls back to once the
//! accessibility tree has had the whole of the step's wait to show it and has not.
//!
//! - Only a selector of text alone (an `index` too) falls back: an id, a state, a relation or a
//!   size says nothing about pixels.
//! - Each recognised line stands for an element whose text is the line, and the selector's text
//!   matches it as it matches an element's ([`crate::select::Pattern`]): any case, a regex over
//!   the whole line, never a part of it unless the regex says so (`.*Coupon.*`).
//! - A merged label (iOS joins a container's texts with ", " when it is one accessibility
//!   element: "Email, Password, SIGN IN") names where to look: a line drawn inside the frame of
//!   an element one of whose label's parts the selector matches is taken before one elsewhere.
//! - What a selector finds this way has the line's frame, so a tap lands on the text's centre.

use crate::flow::Selector;
use crate::screen::{Element, Rect, ScreenTree, ENABLED, VISIBLE};
use crate::select::{select, Pattern};
use serde_json::Value;

/// A line of text recognised on the screen, its frame in screen points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub bounds: Rect,
}

/// The kind a recognised line has in the screen a lookup gets back.
pub const CLASS: &str = "RecognizedText";

/// Whether text recognition is on, by PRESTO_TEXT_RECOGNITION's value: on unless it is `0`,
/// `off`, `false` or `no` (any case).
pub fn enabled(var: Option<&str>) -> bool {
    !var.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Whether `sel` can be looked for in recognised text: it asks for a text and nothing else
/// recognition cannot see (an `index` it can: the lines are in order).
pub fn applies(sel: &Selector) -> bool {
    let bare = Selector { text: sel.text.clone(), index: sel.index.clone(), ..Default::default() };
    sel.text.is_some() && *sel == bare
}

/// The lines of an agent's `recognize` reply: `{"lines": [{"t": text, "b": [l, t, r, b]}]}`. A
/// line with no text or no four-number frame is left out.
pub fn parse(reply: &Value) -> Vec<Line> {
    let empty = vec![];
    reply["lines"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter_map(|l| {
            let text = l["t"].as_str().filter(|t| !t.trim().is_empty())?.to_string();
            let b = l["b"].as_array().filter(|b| b.len() == 4)?;
            let n = |i: usize| b[i].as_f64().map(|v| v.round() as i32);
            Some(Line { text, bounds: Rect { left: n(0)?, top: n(1)?, right: n(2)?, bottom: n(3)? } })
        })
        .collect()
}

/// The frames of the elements on `screen` whose label has a part `sel`'s text matches wholly:
/// "SIGN IN" in "Email, Password, SIGN IN".
pub fn merged_frames(screen: &ScreenTree, sel: &Selector) -> Vec<Rect> {
    let Some(text) = sel.text.as_deref() else { return vec![] };
    let p = Pattern::cached(text);
    (0..screen.elements.len())
        .filter(|&i| screen.matchable(i))
        .map(|i| &screen.elements[i])
        .filter(|e| [&e.text, &e.desc, &e.hint].iter().any(|v| v.contains(',') && v.split(',').any(|part| p.matches(part.trim()))))
        .map(|e| e.bounds)
        .collect()
}

/// The screen of the recognised lines: the screen's frame, then a line each.
pub(crate) fn lines_tree(lines: &[Line], width: i32, height: i32) -> ScreenTree {
    let class: std::sync::Arc<str> = CLASS.into();
    let root = Element { bounds: Rect { left: 0, top: 0, right: width, bottom: height }, flags: VISIBLE | ENABLED, ..Default::default() };
    let els = std::iter::once(root).chain(lines.iter().map(|l| Element { depth: 1, text: l.text.clone(), bounds: l.bounds, class: class.clone(), flags: VISIBLE | ENABLED, ..Default::default() }));
    ScreenTree::new(els.collect(), width, height)
}

/// The line `sel` finds among `lines`, as a screen of the screen's frame and that line alone
/// (element 1): what the lookup hands back. A line inside a merged label's frame on `screen`
/// (the tree that did not have the text) comes first. None when no line matches.
pub fn find(lines: &[Line], screen: &ScreenTree, sel: &Selector) -> Result<Option<ScreenTree>, String> {
    let all = lines_tree(lines, screen.width, screen.height);
    let found = select(&all, sel)?;
    let merged = merged_frames(screen, sel);
    let inside = |&&i: &&usize| {
        let (x, y) = all.elements[i].bounds.center();
        merged.iter().any(|m| m.contains(x, y))
    };
    let Some(&i) = found.iter().find(inside).or(found.first()) else {
        return Ok(find_loosely(lines, sel).map(|l| lines_tree(&[l], screen.width, screen.height)));
    };
    let l = &all.elements[i];
    Ok(Some(lines_tree(&[Line { text: l.text.clone(), bounds: l.bounds }], screen.width, screen.height)))
}

/// `s` lowercase and without whitespace, appended to `out`.
fn squeeze(s: &str, out: &mut String) {
    for c in s.chars().filter(|c| !c.is_whitespace()) {
        out.extend(c.to_lowercase());
    }
}

/// A text with its spacing, and its breaks between lines, left out of the match: a page's
/// "Progress: 1 / 3" read back as "Progress: 1/ 3", or its "September 17, 2026" wrapped after the
/// comma. Only for a selector of one plain text (no regex, no index): the line, or the lines that
/// follow each other (each starting within a line's height of the last's end) whose texts make
/// it, as one line with the first's frame.
fn find_loosely(lines: &[Line], sel: &Selector) -> Option<Line> {
    if sel.index.is_some() {
        return None;
    }
    let mut want = String::new();
    squeeze(&crate::select::plain_text(sel.text.as_deref()?)?, &mut want);
    let mut have = String::new();
    for start in 0..lines.len() {
        have.clear();
        for end in start..lines.len() {
            if end > start {
                let (prev, next) = (&lines[end - 1].bounds, &lines[end].bounds);
                if next.top - prev.bottom > prev.bottom - prev.top {
                    break;
                }
            }
            squeeze(&lines[end].text, &mut have);
            if have == want {
                let text = lines[start..=end].iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
                return Some(Line { text, bounds: lines[start].bounds });
            }
            if have.len() >= want.len() {
                break;
            }
        }
    }
    None
}

/// The texts of a screen's elements that follow each other on one line, in reading order: where
/// iOS's tree has a page's text split into an element a word or number ("Progress:", "1", "/",
/// "3"; "$", "54.00"). One run of them ends where the next starts on another line, or further
/// along than a gap of a line's height (16 points at least).
fn runs(screen: &ScreenTree) -> Vec<Vec<(&str, Rect)>> {
    let mut out: Vec<Vec<(&str, Rect)>> = vec![];
    for i in (0..screen.elements.len()).filter(|&i| screen.matchable(i)) {
        let e = &screen.elements[i];
        if e.text.trim().is_empty() {
            continue;
        }
        let next = (e.text.trim(), e.bounds);
        let follows = out.last().and_then(|r| r.last()).is_some_and(|(_, prev)| {
            let (h_prev, h_next) = (prev.bottom - prev.top, next.1.bottom - next.1.top);
            let overlap = prev.bottom.min(next.1.bottom) - prev.top.max(next.1.top);
            let gap = next.1.left - prev.right;
            overlap * 2 >= h_prev.min(h_next) && next.1.left >= prev.left && (-4..=h_prev.max(16)).contains(&gap)
        });
        match out.last_mut() {
            Some(run) if follows => run.push(next),
            _ => out.push(vec![next]),
        }
    }
    out
}

/// A text the tree splits over elements that follow each other on one line, found as the one line
/// they make, with the frame of all of them: tree only, no screenshot. The elements' texts are
/// joined with a space, or with none ("$" and "54.00"); the selector's pattern matches the whole.
/// Only for a selector of a text alone, and only where two or more elements make it: one is for
/// the tree's own match.
pub fn joined(screen: &ScreenTree, sel: &Selector) -> Option<Line> {
    if !applies(sel) || sel.index.is_some() {
        return None;
    }
    let p = Pattern::cached(sel.text.as_deref()?);
    for run in runs(screen).iter().filter(|r| r.len() >= 2) {
        for start in 0..run.len() {
            for end in start + 1..run.len().min(start + 8) {
                let parts = &run[start..=end];
                let texts = parts.iter().map(|(t, _)| *t).collect::<Vec<_>>();
                let spaced = texts.join(" ");
                if p.matches(&spaced) || p.matches(&texts.concat()) {
                    let bounds = parts.iter().skip(1).fold(parts[0].1, |a, (_, b)| Rect { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) });
                    return Some(Line { text: spaced, bounds });
                }
            }
        }
    }
    None
}

/// The recognised texts, for a failed lookup's error: each quoted, in order, the first 40.
pub fn describe(lines: &[Line]) -> String {
    if lines.is_empty() {
        return "no text".into();
    }
    lines.iter().take(40).map(|l| format!("{:?}", l.text)).collect::<Vec<_>>().join(" | ")
}
