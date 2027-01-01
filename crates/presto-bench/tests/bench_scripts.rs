//! What the benchmark's Node scripts build from a text: an Appium selector, and JavaScript a page
//! runs. Run with node, as the benchmark does (CI's runners have it).

use std::path::PathBuf;
use std::process::Command;

/// What `script` prints, run from bench/ as an ES module.
fn node(script: &str) -> Option<String> {
    let bench = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench");
    let out = match Command::new("node").args(["--input-type=module", "-e", script]).current_dir(&bench).output() {
        Ok(out) => out,
        Err(e) if std::env::var_os("CI").is_none() => {
            eprintln!("skipped: node does not run ({e})");
            return None;
        }
        Err(e) => panic!("node: {e}"),
    };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    Some(String::from_utf8(out.stdout).unwrap().trim_end().to_string())
}

#[test]
fn a_quote_in_a_pattern_does_not_end_the_selectors_string() {
    // CodeQL alert 3 (js/incomplete-sanitization): the quote was escaped but not a backslash
    // before it, so `\"` came out as `\\"`, which closes the string. The quote goes as the
    // regex's own \x22 instead, and a backslash as it is (see the function's comment).
    let Some(got) = node(
        r#"import { textMatches } from './appium/common.mjs';
           for (const re of ['Total \\$.*', 'Photos: \\d+', 'say "hi"', 'say \\"hi\\"', 'a\\\\"b'])
             console.log(textMatches(re));"#,
    ) else {
        return;
    };
    let want = [
        r#"new UiSelector().textMatches("Total \$.*")"#,
        r#"new UiSelector().textMatches("Photos: \d+")"#,
        r#"new UiSelector().textMatches("say \x22hi\x22")"#,
        r#"new UiSelector().textMatches("say \x22hi\x22")"#,
        // An escaped backslash, then a quote.
        r#"new UiSelector().textMatches("a\\\x22b")"#,
    ];
    assert_eq!(got.lines().collect::<Vec<_>>(), want);
}

#[test]
fn a_selector_in_a_pages_script_is_a_string_and_nothing_more() {
    // CodeQL alert 2 (js/bad-code-sanitization): JSON is not quite JavaScript. `</script>` ends
    // an inline script, and U+2028 and U+2029 ended a line in a string before ES2019.
    let Some(got) = node(
        r#"import { nodes } from './web/vibium/scenarios.mjs';
           const text = '</script>\u2028\u2029"\\';
           for (const sel of [{ css: text }, { xpath: text }]) {
             const js = nodes(sel);
             let seen;
             const document = { querySelectorAll: (q) => ((seen = q), []), evaluate: (q) => ((seen = q), { snapshotLength: 0 }) };
             new Function('document', `return ${js}`)(document);
             console.log(/[<>\u2028\u2029]/.test(js.replaceAll('=>', '').replace('i < ', '')), seen === text);
           }"#,
    ) else {
        return;
    };
    assert_eq!(got, "false true\nfalse true");
}
