//! docs/supported.toml says what Presto supports (`minimum`: what the code allows) and what CI
//! proves (`tested`). These tests keep it true: every minimum is read back from the file that
//! sets it, every tested version from the workflow that runs it, and every row is in the
//! human-readable table. Standard library only: the manifest is simple enough to parse by line.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[derive(Debug, Default)]
struct Platform {
    name: String,
    minimum: Option<String>,
    minimum_source: Vec<String>,
    tested: Vec<String>,
    tested_source: Vec<String>,
}

fn strings(v: &str) -> Vec<String> {
    v.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn manifest() -> BTreeMap<String, Platform> {
    let mut out: BTreeMap<String, Platform> = BTreeMap::new();
    let mut at = String::new();
    for line in read("docs/supported.toml").lines() {
        let line = line.split(" #").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            at = section.to_string();
            out.entry(at.clone()).or_default();
            continue;
        }
        let (key, value) = line.split_once('=').unwrap_or_else(|| panic!("not a key = value line: {line}"));
        let p = out.get_mut(&at).unwrap_or_else(|| panic!("a key outside a section: {line}"));
        let value = value.trim();
        match key.trim() {
            "name" => p.name = strings(value).remove(0),
            "minimum" => p.minimum = strings(value).into_iter().next().filter(|m| m != "none"),
            "minimum_source" => p.minimum_source = strings(value),
            "tested" => p.tested = strings(value),
            "tested_source" => p.tested_source = strings(value),
            other => panic!("unknown key {other}"),
        }
    }
    out
}

#[test]
fn the_manifest_names_every_platform() {
    let m = manifest();
    for k in ["android", "ios", "chrome", "firefox", "safari", "linux", "macos", "windows"] {
        assert!(m.contains_key(k), "docs/supported.toml has no [{k}] section");
        let p = &m[k];
        assert!(!p.name.is_empty(), "[{k}] has no name");
        assert!(!p.tested.is_empty(), "[{k}] has no tested versions");
        assert!(!p.tested_source.is_empty(), "[{k}] has no tested_source");
    }
}

#[test]
fn the_android_minimum_is_the_level_the_agent_branches_on() {
    let m = manifest();
    let main = read("agent/android/src/dev/presto/agent/Main.java");
    let level: String = main
        .split("SDK_INT < ")
        .nth(1)
        .expect("Main.java no longer branches on SDK_INT")
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    assert_eq!(m["android"].minimum.as_deref(), Some(level.as_str()));
}

#[test]
fn the_ios_minimum_is_the_deployment_target_of_the_agent() {
    let m = manifest();
    let minimum = m["ios"].minimum.clone().expect("[ios] has no minimum");
    assert!(read("agent/ios/project.yml").contains(&format!("iOS: \"{minimum}\"")), "project.yml");
    let pbx = read("agent/ios/PrestoAgent.xcodeproj/project.pbxproj");
    let targets: Vec<&str> = pbx.lines().filter(|l| l.contains("IPHONEOS_DEPLOYMENT_TARGET")).collect();
    assert!(!targets.is_empty(), "project.pbxproj sets no deployment target");
    for t in targets {
        assert!(t.contains(&format!("= {minimum};")), "project.pbxproj: {t}");
    }
}

#[test]
fn every_minimum_names_the_file_that_sets_it() {
    for (k, p) in manifest() {
        if p.minimum.is_some() {
            assert!(!p.minimum_source.is_empty(), "[{k}] has a minimum but no minimum_source");
        }
        for f in p.minimum_source.iter().chain(&p.tested_source) {
            assert!(root().join(f).exists(), "[{k}] names {f}, which does not exist");
        }
    }
}

#[test]
fn every_tested_version_is_in_the_workflow_that_runs_it() {
    // The strings each tested version must sit in, in the workflow's own words.
    let spelled = |platform: &str, v: &str| match platform {
        "android" => format!("api-level: {v}"),
        "ios" => format!("IOS_RUNTIME: \"{v}\""),
        "chrome" => format!("CHROME_VERSION: \"{v}\""),
        "firefox" => format!("firefox-version: \"{v}\""),
        _ => v.to_string(),
    };
    for (k, p) in manifest() {
        if !["android", "ios", "chrome", "firefox"].contains(&k.as_str()) {
            continue;
        }
        for v in &p.tested {
            let want = spelled(&k, v);
            assert!(
                p.tested_source.iter().any(|f| read(f).contains(&want)),
                "[{k}] says {v} is tested, but none of {:?} has `{want}`",
                p.tested_source
            );
        }
    }
}

#[test]
fn every_row_of_the_manifest_is_in_the_table() {
    let doc = read("docs/supported-versions.md");
    for (k, p) in manifest() {
        let row = doc
            .lines()
            .find(|l| l.starts_with(&format!("| {} ", p.name)))
            .unwrap_or_else(|| panic!("docs/supported-versions.md has no row for {} ([{k}])", p.name));
        if let Some(m) = &p.minimum {
            assert!(row.contains(m.as_str()), "{}: minimum {m} is not in `{row}`", p.name);
        }
        for v in &p.tested {
            assert!(row.contains(v.as_str()), "{}: tested {v} is not in `{row}`", p.name);
        }
    }
}
