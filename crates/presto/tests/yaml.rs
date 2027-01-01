//! The YAML reader against serde_yaml, which it replaced (its maintained copy, serde_norway): the
//! same values from the same text, and an error where that gave one. Over every YAML file of the
//! repo, those files damaged, and text made up of YAML's own pieces.

use presto::yaml::{parse, Mapping, Value};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The old reader's value as one of ours.
fn ours(v: &serde_norway::Value) -> Value {
    match v {
        serde_norway::Value::Null => Value::Null,
        serde_norway::Value::Bool(b) => Value::Bool(*b),
        serde_norway::Value::Number(n) => Value::Number(n.to_string()),
        serde_norway::Value::String(s) => Value::String(s.clone()),
        serde_norway::Value::Sequence(s) => Value::Sequence(s.iter().map(ours).collect()),
        serde_norway::Value::Mapping(m) => Value::Mapping(Mapping(m.iter().map(|(k, v)| (ours(k), ours(v))).collect())),
        serde_norway::Value::Tagged(t) => {
            let tag = t.tag.to_string();
            Value::Tagged(tag[1..].to_string(), Box::new(ours(&t.value)))
        }
    }
}

/// What the old reader makes of every document of `text`.
fn theirs(text: &str) -> Result<Vec<serde_norway::Value>, String> {
    serde_norway::Deserializer::from_str(text).map(|d| serde_norway::Value::deserialize(d).map_err(|e| e.to_string())).collect()
}

/// What differs between the two readings of `text`, if anything does.
fn difference(text: &str) -> Option<String> {
    let (new, old) = (parse(text), theirs(text));
    let same = match (&new, &old) {
        (Ok(new), Ok(old)) => old.iter().map(ours).collect::<Vec<_>>() == *new,
        // A whole number too long for it is read all the same, and so is `[?, a]` (libyaml took
        // the `,` for the value's `:`).
        (Ok(_), Err(e)) => e.contains("as u128") || e.contains("as i128") || (text.contains('?') && e.contains("while parsing a flow ")),
        // Nor is its reading of `[? ]]` (it took the first `]` for that `:`) kept.
        // `%41` in a tag is not read.
        (Err(e), Ok(_)) => text.replace(' ', "").contains("?]") || (e.msg.starts_with("the tag `") && e.msg.contains('%')),
        (Err(_), Err(_)) => true,
    };
    (!same).then(|| format!("{text:?}\n  now {new:?}\n  was {old:?}"))
}

fn check(texts: impl IntoIterator<Item = String>) {
    let (mut n, mut read, mut differ) = (0, 0, Vec::new());
    for t in texts {
        n += 1;
        read += usize::from(parse(&t).is_ok());
        differ.extend(difference(&t));
    }
    differ.sort_by_key(String::len);
    assert!(differ.is_empty(), "{} of {n} differ, the shortest:\n{}", differ.len(), differ[..differ.len().min(12)].join("\n"));
    println!("{n} texts, {read} of them valid");
}

/// Numbers in an order that is the same every run.
struct Dice(u64);

impl Dice {
    /// PRESTO_YAML_SEED starts it elsewhere.
    fn new(start: u64) -> Self {
        let seed: u64 = std::env::var("PRESTO_YAML_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        Dice(start ^ seed.wrapping_mul(0xbf58_476d_1ce4_e5b9))
    }

    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.roll(from.len())]
    }
}

fn yaml_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let (p, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if p.is_dir() && !matches!(name.as_str(), "target" | "node_modules" | ".git") {
            yaml_files(&p, found);
        } else if name.ends_with(".yaml") || name.ends_with(".yml") {
            found.push(p);
        }
    }
}

fn repo_texts() -> Vec<String> {
    let mut files = Vec::new();
    yaml_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), &mut files);
    assert!(files.len() > 50, "{}", files.len());
    files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect()
}

/// How many made-up texts: a few seconds' worth, or as many as PRESTO_YAML_TEXTS says.
fn how_many() -> usize {
    std::env::var("PRESTO_YAML_TEXTS").ok().and_then(|n| n.parse().ok()).unwrap_or(60_000)
}

const PIECES: &[&str] = &[
    "a", "b", "é", "- ", "- ", "-", "? ", "?", ": ", ": ", ":", ", ", ",", "[", "]", "{", "}", "\n", "\n", "\n", "\n  ", "\n  ", "\n    ", "\n ", " ", "  ", "\t", "#", " # c", "'", "\"", "''", "\\n", "\\", "\\x41", "\\u00e9", "|", ">", "|-", ">+", "|2", ">-\n", "|\n", "&x ", "*x", "&y", "*y ", "!!str ", "!!int ", "!", "!t ", "---", "\n---\n", "\n...\n", "%", "@", "`", "1", "0", "-1", "1.5", "1e3", "0x1f", "true", "null", "~", ".inf", "\r\n", "\r", "\u{85}", "\u{2028}", "text here", "k: v", "k: ", "- x\n",
];

#[test]
fn every_yaml_file_of_the_repo_reads_as_before() {
    check(repo_texts());
}

#[test]
fn the_repos_files_damaged_read_as_before() {
    let files = repo_texts();
    let mut dice = Dice::new(0x9e37_79b9_7f4a_7c15);
    check((0..how_many() / 6).map(|_| {
        let text: Vec<char> = files[dice.roll(files.len())].chars().collect();
        // A piece of a file, so that the damage is a good part of it.
        let from = dice.roll(text.len().max(1));
        let mut text: Vec<char> = text[from.min(text.len())..].iter().take(20 + dice.roll(400)).copied().collect();
        for _ in 0..1 + dice.roll(3) {
            let at = dice.roll(text.len() + 1);
            let cut = dice.roll(3).min(text.len() - at);
            text.splice(at..at + cut, dice.pick(PIECES).chars());
        }
        text.into_iter().collect()
    }));
}

#[test]
fn made_up_texts_read_as_before() {
    let mut dice = Dice::new(0x2545_f491_4f6c_dd1d);
    check((0..how_many()).map(|_| (0..1 + dice.roll(14)).map(|_| dice.pick(PIECES)).collect()));
}

#[test]
fn made_up_maps_and_lists_read_as_before() {
    // Lines that are each right, at indents that may not be.
    const LINES: &[&str] = &["k: v", "k:", "j: 1", "- a", "-", "- k: v", "- - x", "? k", ": v", "k: |", "k: >", "- |+", "text", "more text", "", "# c", "k: [a, b: c]", "k: {a: 1, b}", "[a,", "b]", "k: &x {a: 1}", "j: *x", "- \"a", "b\"", "k: 'a", "b'", "\ttab", "é: 1"];
    let mut dice = Dice::new(0x6a09_e667_f3bc_c908);
    check((0..how_many() / 2).map(|_| {
        (0..1 + dice.roll(8)).map(|_| format!("{}{}\n", " ".repeat(dice.roll(4)), dice.pick(LINES))).collect()
    }));
}

#[test]
fn scalars_read_as_before() {
    let mut texts: Vec<String> = "~ null Null NULL nUll true True TRUE tRue yes on false False FALSE 0 -0 +0 00 007 -007 +7 -7 1_000 0x1F 0xfg 0x 0X1F -0x1f +0x1f 0x+1 0o17 0o8 -0o7 0b101 0b2 -0b1 0x-1 1. .5 -.5 +.5 1.0 1.50 -1.50 +1.5 1e3 1E3 1e+3 1e-3 -1e3 1e400 -1e400 1e15 1e16 1e17 123456789012345678 1.5e300 1e-4 1e-5 1e-6 0.00001 0.000012345 123456789.125 9007199254740993.0 0.1 0.30000000000000004 5e-324 1.7976931348623157e308 .inf -.inf +.inf .Inf .INF .nan .NaN .NAN -.nan inf nan infinity -inf +-1 -+1 ++1 --1 18446744073709551615 9223372036854775807 -9223372036854775808 -0.0 0.0 1:2 12:30 2026-01-01 1,2 0777 08 0.0.1 - -- +"
        .split(' ')
        .map(String::from)
        .collect();
    for tag in ["!!str", "!!int", "!!float", "!!bool", "!!null", "!!other", "!", "!t", "!t!x", "!!", "!!!x", "!<x>", "!<!x>", "!<>", "!a/b:c", "!a[b", "!!seq", "!<tag:yaml.org,2002:int>"] {
        for v in ["1", "x", "true", "null", "1.5", "'1'", "\"true\"", "|\n  1", "", "[1]", "{a: 1}", "0x10", "~"] {
            texts.push(format!("{tag} {v}"));
            texts.push(format!("&a {tag} {v}"));
            texts.push(format!("{tag} &a {v}"));
        }
    }
    for c in (0u8..128).map(char::from) {
        texts.extend([format!("\"\\{c}41004100x\""), format!("a{c}b"), format!("{c}a"), format!("[a{c}b]"), format!("'{c}'"), format!("\"{c}\""), format!("{c}")]);
    }
    let long = |n: usize| "k".repeat(n);
    texts.extend([1022, 1023, 1024, 1025, 1026].iter().flat_map(|n| [format!("{}: v", long(*n)), format!("? {}: v", long(*n)), format!("a: 1\n{}: v", long(*n)), format!("{{{}: v}}", long(*n))]));
    for deep in 126..131 {
        texts.extend([format!("{}{}", "[".repeat(deep), "]".repeat(deep)), format!("{}x{}", "{a: ".repeat(deep), "}".repeat(deep)), "- ".repeat(deep) + "x", format!("{}a: 1{}", "[".repeat(deep), "]".repeat(deep))]);
    }
    texts.extend(
        ["\u{feff}a: 1", "a: 1\n\u{feff}b: 2", "%YAML 1.2\n---\na", "%YAML 1.1 # c\n---\na", "%YAML 1.3\n---\na", "%YAML 2.0\n---\na", "%YAML\n---\na", "%YAML 1.2\na", "%YAML 1.2\n%YAML 1.2\n---\na", "%NO x\n---\na", "a\n%YAML 1.2\n---\nb", "a\n...\n%YAML 1.2\n---\nb", "", "\n", "# c", "---", "---\n---", "...", "...\n...", "a\n...\n...\n---\nb", "a\n...\nb", "--- a\n--- b", "a: 1\na: 2", "1: a\n0x1: b", "{a: 1, a: 2}", "[a: 1]", "? [a, b]\n: 1\n? [a, b]\n: 2", "&a x: *a", "- &a 1\n- &a 2\n- *a", "&a [*a]", "*a", "- &a {x: &a 1}\n- *a", "a: &x\nb: *x", "\"\\ud800\"", "\"\\U00110000\"", "\"\\U0001F600\"", "\"\\xg0\"", "\"a\\\n  b\"", "\"a\\\n\n  b\"", "<<: {a: 1}", "a\u{fffe}", "a\0b", "a: b: c", "\u{2028}a", "a\u{2029}b"].map(String::from),
    );
    check(texts.iter().flat_map(|t| [t.clone(), format!("k: {t}"), format!("- {t}\n- z"), format!("[{t}, z]"), format!("{{{t}: {t}}}")]).collect::<Vec<_>>());
}

#[test]
fn a_few_lines_of_aliases_that_make_billions_are_an_error() {
    let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_string();
    for i in 1..12 {
        text += &format!("a{i}: &a{i} [{}]\n", vec![format!("*a{}", i - 1); 10].join(", "));
    }
    let e = parse(&text).unwrap_err();
    assert_eq!(e.msg, "aliases repeat too much");
}

#[test]
fn a_number_too_long_for_64_bits_is_kept_as_written() {
    // The old reader gave an error: a card number or an id is typed as it is.
    assert_eq!(parse("- 99999999999999999999999\n- -99999999999999999999999").unwrap(), [Value::Sequence(vec![Value::Number("99999999999999999999999".into()), Value::Number("-99999999999999999999999".into())])]);
}

#[test]
fn an_error_says_what_is_wrong_and_where() {
    for (text, says) in [
        ("a: 1\nb: [1, 2\nc: 3", "did not find expected ',' or ']' at line 3 column 2"),
        ("a: 'x", "a quote is not closed at line 1 column 4"),
        ("a: b: c", "mapping values are not allowed in this context at line 1 column 5"),
        ("a: 1\n b: 2", "mapping values are not allowed in this context at line 2 column 3"),
        ("- a\nb", "could not find expected ':' at line 2 column 1"),
        ("- a\n? b", "did not find expected '-' indicator at line 2 column 1"),
        ("a: 1\nb", "could not find expected ':' at line 2 column 1"),
        ("a: \"\\d+\"", "found unknown escape character (in double quotes a backslash is written `\\\\`) at line 1 column 5"),
        ("a: 1\na: 2", "the key `a` is there twice at line 2 column 1"),
        ("a: !a!b 1", "the tag `!a!b` is not one that can be read at line 1 column 4"),
        ("a: *b", "unknown anchor at line 1 column 4"),
        ("a: @b", "found character that cannot start any token at line 1 column 4"),
        ("a:\n\tb: 1", "found character that cannot start any token at line 2 column 1"),
        ("a: !!int x", "`x` is not a whole number at line 1 column 10"),
    ] {
        assert_eq!(parse(text).unwrap_err().to_string(), says, "{text:?}");
    }
}

#[test]
fn a_value_is_got_at_through_its_tag() {
    let doc = &parse("!flow\na: !x text\nb: !x true\nc: !x [1]\n!x d: 1").unwrap()[0];
    assert_eq!(doc.get("a").and_then(Value::as_str), Some("text"));
    assert_eq!(doc.get("b").and_then(Value::as_bool), Some(true));
    assert_eq!(doc.get("c").and_then(Value::as_sequence).map(<[_]>::len), Some(1));
    assert_eq!((doc.get("d"), doc.get("a").and_then(|a| a.get("b"))), (None, None));
    assert_eq!((doc.as_str(), doc.as_bool(), doc.as_sequence()), (None, None, None));
}
