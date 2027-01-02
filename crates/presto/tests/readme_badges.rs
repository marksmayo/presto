//! The README's badges whose figures are written in it say what the repository holds.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

/// The badge's message: what follows its label in `img.shields.io/badge/<label>-<message>-<colour>`.
fn badge(label: &str) -> String {
    let readme = read("README.md");
    let at = format!("img.shields.io/badge/{label}-");
    let rest = readme.split_once(&at).unwrap_or_else(|| panic!("README.md has no {label} badge")).1;
    rest.split('-').next().unwrap().replace("%20", " ").replace("%2C", ",").replace("%25", "%").replace("%2B", "+").replace("%E2%89%A5", "≥")
}

/// The repository's files with one of these extensions.
fn files(extensions: &[&str]) -> Vec<PathBuf> {
    let out = Command::new("git").args(["ls-files", "-z"]).current_dir(root()).output().unwrap();
    let names = String::from_utf8(out.stdout).unwrap();
    let wanted = |f: &&str| Path::new(f).extension().is_some_and(|e| extensions.iter().any(|x| e == *x));
    names.split('\0').filter(wanted).map(|f| root().join(f)).filter(|p| p.is_file()).collect()
}

fn lines(paths: &[PathBuf], counted: impl Fn(&str) -> bool) -> f64 {
    paths.iter().map(|p| String::from_utf8_lossy(&std::fs::read(p).unwrap()).lines().filter(|l| counted(l.trim())).count()).sum::<usize>() as f64
}

/// `said` ("62.4k lines", "950 lines", "2,100 tests") is within a tenth of `real`.
fn close(said: &str, real: f64) -> bool {
    let n = said.split(' ').next().unwrap().replace(',', "");
    let n = match n.strip_suffix('k') {
        Some(k) => k.parse::<f64>().unwrap() * 1000.0,
        None => n.parse().unwrap(),
    };
    (n - real).abs() <= real / 10.0
}

#[test]
fn a_figure_is_close_within_a_tenth() {
    assert!(close("62.4k lines", 62_385.0) && close("2,100 tests", 2_133.0) && close("950 lines", 952.0));
    assert!(!close("62.4k lines", 70_000.0) && !close("950 lines", 800.0));
}

#[test]
fn each_languages_lines_are_about_what_its_badge_says() {
    // Lines with something on them, comments too, of every file in the repository.
    for (label, extensions) in [
        ("Rust", &["rs"][..]),
        ("JavaScript", &["js", "mjs"]),
        ("Swift", &["swift"]),
        ("Java", &["java"]),
        ("TypeScript", &["ts", "tsx"]),
        ("Kotlin", &["kt"]),
        ("Shell", &["sh"]),
        ("Python", &["py"]),
        ("PowerShell", &["ps1"]),
    ] {
        let real = lines(&files(extensions), |l| !l.is_empty());
        let said = badge(label);
        assert!(close(&said, real), "the {label} badge says {said}, and there are {real}: update it in README.md");
    }
}

#[test]
fn the_tests_are_about_as_many_as_their_badge_says() {
    let real = lines(&files(&["rs"]), |l| l == "#[test]");
    let said = badge("tests");
    assert!(close(&said, real), "the tests badge says {said}, and there are {real}: update it in README.md");
}

#[test]
fn the_coverage_badge_says_the_floor() {
    assert_eq!(badge("coverage"), format!("≥ {}%", read(".github/coverage-floor").trim()), "update the coverage badge in README.md with the floor");
}

#[test]
fn the_oldest_android_and_ios_are_those_supported() {
    let supported = read("docs/supported.toml");
    let minimum = |section: &str| {
        let section = supported.split_once(&format!("[{section}]")).unwrap().1;
        section.split_once("minimum = \"").unwrap().1.split('"').next().unwrap().to_string()
    };
    // API 30 is Android 11.
    assert_eq!((minimum("android").as_str(), badge("Android").as_str()), ("30", "11+"));
    assert_eq!(format!("{}+", minimum("ios").trim_end_matches(".0")), badge("iOS"));
}
