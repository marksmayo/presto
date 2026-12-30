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
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
}

#[derive(Debug, Default)]
struct Platform {
    name: String,
    minimum: Option<String>,
    minimum_source: Vec<String>,
    tested: Vec<String>,
    tested_source: Vec<String>,
    oldest: Option<String>,
    smoke_only: bool,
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
            "oldest" => p.oldest = strings(value).into_iter().next(),
            "smoke_only" => p.smoke_only = value == "true",
            other => panic!("unknown key {other}"),
        }
    }
    out
}

#[test]
fn the_manifest_names_every_platform() {
    let m = manifest();
    for k in ["android", "ios", "chrome", "firefox", "safari", "linux", "macos", "windows", "linux_arm64", "macos_intel", "windows_arm64"] {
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
    // The agent still has a pre-Android-11 path, but the device tests only pass from the
    // minimum up: the minimum may be above the level the code branches on, never below.
    if let Some(minimum) = m["android"].minimum.as_deref() {
        assert!(minimum.parse::<u32>().unwrap() >= level.parse::<u32>().unwrap(), "minimum {minimum} is below the code's level {level}");
    }
}

#[test]
fn the_minimums_are_the_oldest_versions_the_device_tests_passed_on() {
    // Bisected with supported-versions.yml (see docs/supported-versions.md). Firefox below 158 has
    // no `emulation.setUserAgentOverride` or camera permission over BiDi. Android 10 does not let
    // the shell change dark mode; 11 and every later one passed every device test three times.
    let m = manifest();
    assert_eq!(m["firefox"].minimum.as_deref(), Some("158.0"));
    assert_eq!(m["firefox"].oldest.as_deref(), Some("158.0"), "the minimum is what CI runs weekly");
    assert_eq!(m["android"].minimum.as_deref(), Some("30"));
    assert_eq!(m["android"].oldest.as_deref(), Some("30"), "the minimum is what CI runs weekly");
    let doc = read("docs/supported-versions.md");
    let android = doc.lines().find(|l| l.starts_with("| Android ")).unwrap();
    assert!(android.contains("Android 11 (API 30)"), "{android}");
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
        for v in p.tested.iter().filter(|v| Some(*v) != p.oldest.as_ref()) {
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
fn the_oldest_versions_are_run_by_a_workflow_that_reads_them_from_the_manifest() {
    let m = manifest();
    let wf = read(".github/workflows/supported-versions.yml");
    assert!(wf.contains("docs/supported.toml"), "the workflow does not read the manifest");
    // Each leg takes its version from the manifest job's output, in the workflow's own words.
    let legs = [
        ("android", "api-level: ${{ needs.versions.outputs.android }}"),
        ("ios", "IOS_RUNTIME: ${{ needs.versions.outputs.ios }}"),
        ("chrome", "CHROME_VERSION: ${{ needs.versions.outputs.chrome }}"),
        ("firefox", "firefox-version: ${{ needs.versions.outputs.firefox }}"),
    ];
    for (k, want) in legs {
        let p = &m[k];
        let oldest = p.oldest.as_deref().unwrap_or_else(|| panic!("[{k}] has no oldest"));
        assert!(p.tested.iter().any(|v| v == oldest), "[{k}] oldest {oldest} is not in tested {:?}", p.tested);
        assert!(wf.contains(want), "the workflow has no `{want}`");
        let loop_line = wf.lines().find(|l| l.contains("for p in")).expect("the workflow has no loop over the platforms");
        assert!(loop_line.split_whitespace().any(|w| w.trim_end_matches(';') == k), "the workflow does not read [{k}]'s oldest");
        // The manifest is the one place the version is written.
        assert!(!wf.contains(&format!("\"{oldest}\"")), "the workflow hard-codes {oldest} for [{k}]");
        // And the oldest is the lowest of what is tested.
        assert_eq!(p.tested.first().map(String::as_str), Some(oldest), "[{k}] lists its oldest first");
    }
}

#[test]
fn the_heavy_legs_never_run_on_a_pull_request() {
    let wf = read(".github/workflows/supported-versions.yml");
    assert!(wf.contains("schedule:") && wf.contains("workflow_dispatch:"));
    assert!(wf.contains("permissions:\n  contents: read"), "no explicit least-privilege permissions");
    let pr = wf.split("pull_request:").nth(1).expect("no pull_request trigger");
    let pr = pr.split("\n\n").next().unwrap();
    assert!(pr.contains("docs/supported.toml") && pr.contains("supported-versions.yml"), "{pr}");
    for job in ["android", "ios", "firefox"] {
        let body = wf.split(&format!("\n  {job}:\n")).nth(1).unwrap_or_else(|| panic!("no {job} job"));
        let head = body.split("steps:").next().unwrap();
        assert!(head.contains("github.event_name != 'pull_request'"), "the {job} leg can run on a pull request");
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

#[test]
fn the_release_platforms_that_only_build_and_start_say_so() {
    let m = manifest();
    let smoke: Vec<&str> = m.iter().filter(|(_, p)| p.smoke_only).map(|(k, _)| k.as_str()).collect();
    assert_eq!(smoke, ["linux_arm64", "macos_intel", "windows_arm64"]);
    let doc = read("docs/supported-versions.md");
    for k in smoke {
        let row = doc.lines().find(|l| l.starts_with(&format!("| {} ", m[k].name))).unwrap();
        assert!(row.contains("smoke test only"), "{row}");
        assert_eq!(m[k].tested_source, [".github/workflows/release.yml"], "[{k}]");
    }
}

#[test]
fn every_runner_the_release_builds_on_is_a_tested_version_of_its_platform() {
    let release = read(".github/workflows/release.yml");
    let runners: Vec<String> = release
        .lines()
        .filter(|l| l.trim_start().starts_with("- { os:"))
        .map(|l| l.split("os: ").nth(1).unwrap().split(',').next().unwrap().to_string())
        .collect();
    assert_eq!(runners.len(), 6);
    let tested: Vec<String> = manifest().into_values().filter(|p| p.tested_source.iter().any(|f| f.ends_with("release.yml"))).flat_map(|p| p.tested).collect();
    for r in &runners {
        assert!(tested.contains(r), "docs/supported.toml does not list the release runner {r}");
    }
}

#[test]
fn android_levels_asked_for_by_hand_run_every_device_test() {
    // What "passes on Android X" is said from: both device suites, on each level asked for, as
    // often as asked, and none of it on a schedule or a pull request.
    let wf = read(".github/workflows/supported-versions.yml");
    let job = wf.split("\n  android-levels:\n").nth(1).expect("no android-levels job");
    let job = job.split("\n  ios:\n").next().unwrap();
    assert!(job.contains("github.event_name == 'workflow_dispatch' && inputs.android_levels != ''"), "{job}");
    assert!(job.contains("--test device_agent --test device_flows"), "{job}");
    let weekly = wf.split("\n  android:\n").nth(1).expect("no android job").split("\n  android-levels:\n").next().unwrap();
    assert!(weekly.contains("--test device_agent --test device_flows"), "the minimum is held to the same tests weekly: {weekly}");
    assert!(job.contains("fail-fast: false"), "one level's failure must not stop the others");
}

#[path = "common/speed.rs"]
#[allow(dead_code)]
mod speed;

#[test]
fn the_android_version_the_speed_checks_are_required_on_is_tested_and_said() {
    let level = speed::SPEED_SDK.to_string();
    assert!(manifest()["android"].tested.contains(&level), "CI does not run API {level}");
    let doc = read("docs/supported-versions.md").replace('\n', " ");
    assert!(doc.contains(&format!("are required on API {level} alone")), "docs/supported-versions.md");
}
