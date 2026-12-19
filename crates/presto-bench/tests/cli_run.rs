//! `presto-bench run` as a user runs it, against stand-ins: a presto that only prints its version,
//! an `adb` and an `xcrun` that answer what the harness asks of a device. One test, in order: a
//! script just written can be "busy" (ETXTBSY) to a spawn that races another test's fork.

#![cfg(unix)]

use presto_bench::metrics::{RunRecord, StaticInfo};
use presto_bench::orchestrate::Results;
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn bench(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_presto-bench"));
    c.args(args).current_dir(dir);
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn read(path: &Path) -> Results {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// PATH with `dir` first.
fn path_with(dir: &Path) -> String {
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default())
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

#[test]
fn run_records_versions_and_flows_merges_into_a_file_and_describes_its_device() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    write(&repo.join("bench/web-flows/home.yaml"), "url: x\n");
    write(&repo.join("bench/web-flows/config.yaml"), "x: 1\n");
    write(&repo.join("bench/tam-flows/t.yaml"), "x: 1\n");
    let app = d.path().join("app-flows");
    write(&app.join("a.yaml"), "x: 1\n");
    let presto = d.path().join("presto-stand-in");
    script(&presto, "echo \"presto 1.0\"");
    let (presto_s, app_s) = (presto.display().to_string(), app.display().to_string());
    let env = [("PRESTO_WEB_BIN", presto_s.as_str()), ("PRESTO_BENCH_APP_FLOWS", app_s.as_str())];

    // The web field: the scenario groups named, the version run and each flow's run recorded.
    let out = d.path().join("out").join("r.json");
    let o = bench(
        &repo,
        &["run", "--platform", "web", "--tools", "presto", "--scenarios", "app,tam,web,other/none,", "--iterations", "1", "--version-runs", "1", "--out", out.to_str().unwrap()],
        &env,
    );
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("presto: presto 1.0"), "{}", text(&o));
    let r = read(&out);
    let scenarios: Vec<&str> = r.runs.iter().map(|x| x.scenario.as_str()).collect();
    assert_eq!(scenarios, ["version", "web/home"], "{scenarios:?}");
    assert!(r.runs.iter().all(|x| x.passed && x.batch.is_some() && x.version.as_deref() == Some("presto 1.0")));
    assert_eq!(r.tools, ["presto"]);

    // Rerun into an older file: its runs of other tools keep (and are given their tool's version).
    let base = d.path().join("base.json");
    let old = Results {
        meta: BTreeMap::from([("Device".to_string(), "old".to_string())]),
        tools: vec!["other".into()],
        statics: BTreeMap::from([("other".to_string(), StaticInfo { install_bytes: Some(1e6), version: "other 2".into() })]),
        runs: vec![RunRecord { tool: "other".into(), scenario: "web/home".into(), wall_ms: 5.0, passed: true, ..Default::default() }],
    };
    std::fs::write(&base, serde_json::to_string(&old).unwrap()).unwrap();
    let again = d.path().join("again.json");
    let o = bench(
        &repo,
        &["run", "--platform", "web", "--tools", "presto", "--scenarios", "web", "--iterations", "1", "--version-runs", "1", "--out", again.to_str().unwrap(), "--merge-into", base.to_str().unwrap()],
        &env,
    );
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("merged into"), "{}", text(&o));
    let merged = read(&base);
    assert_eq!(merged.meta["Device"], "old");
    assert!(merged.tools.contains(&"other".to_string()) && merged.tools.contains(&"presto".to_string()), "{:?}", merged.tools);
    assert_eq!(merged.statics["other"].version, "other 2");
    let kept = merged.runs.iter().find(|x| x.tool == "other").expect("the old run is kept");
    assert_eq!(kept.version.as_deref(), Some("other 2"));
    assert!(merged.runs.iter().any(|x| x.tool == "presto" && x.scenario == "web/home"));

    // No --tools and no --scenarios: every web tool, the default scenarios; with no version runs
    // and none of the tools installed here, the harness still writes its results.
    let all = d.path().join("all.json");
    let o = bench(&repo, &["run", "--platform", "web", "--scenarios", "", "--version-runs", "0", "--iterations", "1", "--out", all.to_str().unwrap()], &env);
    assert!(o.status.success(), "{}", text(&o));
    let r = read(&all);
    assert!(r.tools.len() > 3 && r.tools.contains(&"presto".to_string()), "{:?}", r.tools);
    let none = d.path().join("none.json");
    let o = bench(&repo, &["run", "--platform", "web", "--tools", "none", "--version-runs", "0", "--out", none.to_str().unwrap()], &env);
    assert!(o.status.success(), "{}", text(&o));
    assert!(read(&none).runs.is_empty());

    // An unparsable count is an error, not a default.
    let o = bench(&repo, &["run", "--platform", "web", "--tools", "none", "--iterations", "many"], &env);
    assert!(!o.status.success());

    // Android: the device described by what adb says; no Play services, so nothing is waited for.
    let bin = d.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    script(
        &bin.join("adb"),
        "case \"$*\" in\n*ro.product.model*) echo Pixel;;\n*ro.build.version.release*) echo 14;;\n*ro.build.version.sdk*) echo 34;;\n*dumpsys*location*) printf 'Location Providers:\\n  gps provider:\\n    enabled=true\\n';;\nesac",
    );
    let path = path_with(&bin);
    let droid = d.path().join("droid.json");
    let o = bench(&repo, &["run", "--tools", "none", "--version-runs", "0", "--out", droid.to_str().unwrap()], &[("PATH", path.as_str()), ("PRESTO_BENCH_GPU", "software")]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("no fused provider"), "{}", text(&o));
    assert_eq!(read(&droid).meta["Device"], "emulator-5554: Pixel Android 14 (API 34), x86_64 emulator, software");

    // iOS: the simulator by its name and runtime as simctl lists it, else by its id.
    script(
        &bin.join("xcrun"),
        "printf '%s' '{\"devices\":{\"com.apple.CoreSimulator.SimRuntime.iOS-26-2\":[{\"udid\":\"ABC-1\",\"name\":\"iPhone 17\"}]}}'",
    );
    let ios = d.path().join("ios.json");
    let o = bench(&repo, &["run", "--platform", "ios", "--device", "ABC-1", "--tools", "none", "--version-runs", "0", "--out", ios.to_str().unwrap()], &[("PATH", path.as_str())]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(read(&ios).meta["Device"], "iPhone 17 (iOS 26.2 simulator)");
    let o = bench(&repo, &["run", "--platform", "ios", "--device", "ZZZ-9", "--tools", "none", "--version-runs", "0", "--out", ios.to_str().unwrap()], &[("PATH", path.as_str())]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(read(&ios).meta["Device"], "ZZZ-9: iOS simulator");

    // report: an output in a folder that does not exist yet is made.
    std::fs::create_dir_all(repo.join("bench")).unwrap();
    let features = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("bench").join("features.json");
    std::fs::copy(features, repo.join("bench").join("features.json")).unwrap();
    let html: PathBuf = d.path().join("a").join("b").join("report.html");
    let o = bench(&repo, &["report", out.to_str().unwrap(), "--out", html.to_str().unwrap(), "--no-readme"], &[]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(html.is_file());
}
