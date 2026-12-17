//! The latest batch of a tool beside the batch it is scored on: scoring presto on its best batch
//! (like every other tool) must not hide a regression in the newest one.

use presto_bench::latest::{command, drifts, render, Drift};
use presto_bench::metrics::{RunRecord, StaticInfo};
use presto_bench::orchestrate::Results;
use std::collections::BTreeMap;

fn run(tool: &str, scenario: &str, batch: &str, wall: f64, passed: bool) -> RunRecord {
    RunRecord { tool: tool.into(), scenario: scenario.into(), batch: Some(batch.into()), version: Some("1".into()), wall_ms: wall, passed, ..Default::default() }
}

fn batch(tool: &str, scenario: &str, batch: &str, wall: f64) -> Vec<RunRecord> {
    (0..3).map(|i| RunRecord { iteration: i, ..run(tool, scenario, batch, wall, true) }).collect()
}

fn statics() -> BTreeMap<String, StaticInfo> {
    BTreeMap::from([("presto".to_string(), StaticInfo { install_bytes: None, version: "1".into() })])
}

/// presto: version 4 ms in the first batch and 6 ms in the latest, navigate 1000 ms in both,
/// and a flow that only passed in the first batch.
fn runs() -> Vec<RunRecord> {
    let mut v = batch("presto", "version", "100", 4.0);
    v.extend(batch("presto", "version", "200", 6.0));
    v.extend(batch("presto", "navigate", "100", 1000.0));
    v.extend(batch("presto", "navigate", "200", 1000.0));
    v.extend(batch("presto", "scroll", "100", 500.0));
    v.extend((0..3).map(|i| RunRecord { iteration: i, ..run("presto", "scroll", "200", 900.0, false) }));
    v.extend(batch("playwright", "version", "100", 1.0));
    v.extend(batch("playwright", "version", "200", 9.0));
    v
}

#[test]
fn a_scenario_whose_latest_batch_is_slower_than_the_scored_one_is_listed() {
    let d = drifts(&runs(), &statics(), "presto");
    let version = d.iter().find(|x| x.scenario == "version").unwrap();
    assert_eq!((version.scored, version.latest), (4.0, 6.0));
    assert!((version.percent() - 50.0).abs() < 1e-9);
    let navigate = d.iter().find(|x| x.scenario == "navigate").unwrap();
    assert_eq!(navigate.percent(), 0.0);
    assert!(d.iter().all(|x| x.scenario != "scroll"), "a latest batch with no passing run has no figure to compare");
    assert_eq!(Drift { scenario: "x".into(), scored: 0.0, latest: 5.0 }.percent(), 0.0, "no change is reckoned from a zero");
}

#[test]
fn only_the_named_tool_is_read() {
    let d = drifts(&runs(), &statics(), "playwright");
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].scored, d[0].latest), (1.0, 9.0));
}

#[test]
fn the_table_lists_the_slower_scenarios_and_says_when_there_are_none() {
    let d = drifts(&runs(), &statics(), "presto");
    let text = render(&d, "presto", 25.0);
    assert!(text.contains("version") && text.contains("+50.0%") && text.contains("over 25%"), "{text}");
    assert!(!text.contains("navigate"), "{text}");
    let none = render(&[], "presto", 25.0);
    assert!(none.contains("no scenario"), "{none}");
}

fn save(dir: &std::path::Path, name: &str, runs: Vec<RunRecord>) -> String {
    let r = Results { meta: BTreeMap::new(), tools: vec!["presto".into()], statics: statics(), runs };
    let p = dir.join(name);
    std::fs::write(&p, serde_json::to_string(&r).unwrap()).unwrap();
    p.to_str().unwrap().to_string()
}

#[test]
fn the_command_fails_when_the_latest_is_worse_than_the_limit_and_passes_under_it() {
    let d = tempfile::tempdir().unwrap();
    let f = save(d.path(), "r.json", runs());
    let args = |extra: &[&str]| -> Vec<String> { std::iter::once(f.clone()).chain(extra.iter().map(|s| s.to_string())).collect() };
    let err = command(&args(&["--max-percent", "25"])).unwrap_err().to_string();
    assert!(err.contains("version") && err.contains("+50.0%"), "{err}");
    let ok = command(&args(&["--max-percent", "60"])).unwrap();
    assert!(ok.contains("version"), "{ok}");
    // The tool is named with --tool; the default is presto, the default limit 50%.
    assert!(command(&args(&["--tool", "playwright"])).is_err());
    assert!(command(&args(&[])).is_ok());
}

#[test]
fn the_command_needs_a_file_a_number_and_a_readable_one() {
    let usage = |e: anyhow::Error| e.to_string();
    assert!(usage(command(&[]).unwrap_err()).contains("presto-bench latest <results.json>"));
    assert!(usage(command(&["x.json".into(), "--max-percent".into()]).unwrap_err()).contains("presto-bench latest"));
    assert!(usage(command(&["x.json".into(), "--max-percent".into(), "lots".into()]).unwrap_err()).contains("presto-bench latest"));
    assert!(usage(command(&["x.json".into(), "--tool".into()]).unwrap_err()).contains("presto-bench latest"));
    assert!(usage(command(&["gone-file.json".into()]).unwrap_err()).contains("reading"));
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("bad.json");
    std::fs::write(&p, "{").unwrap();
    assert!(usage(command(&[p.to_str().unwrap().into()]).unwrap_err()).contains("parsing"));
}
