//! The `presto-bench` command as a user runs it: `report`, `merge`, `ab`, `readme` and the usage
//! it gives for what it does not know. (`run` drives real tools on a device.) Each command runs
//! in a folder of its own, with the repo's bench/features.json copied into it.

use presto_bench::metrics::{RunRecord, StaticInfo, DEVICE_SCENARIOS};
use presto_bench::orchestrate::Results;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Results of `tools`, each with three passing runs of every device scenario.
fn results(tools: &[&str]) -> Results {
    let mut runs = Vec::new();
    for (k, t) in tools.iter().enumerate() {
        for s in DEVICE_SCENARIOS.iter().chain(&["trivial", "invalid", "version"]) {
            for i in 0..3 {
                runs.push(RunRecord {
                    tool: t.to_string(),
                    scenario: s.to_string(),
                    iteration: i,
                    wall_ms: 1000.0 * (k + 1) as f64 + i as f64,
                    peak_rss_kb: Some(10_000.0 * (k + 1) as f64),
                    cpu_ms: Some(100.0),
                    passed: true,
                    agent_rss_kb: Some(50_000.0),
                    ..Default::default()
                });
            }
        }
    }
    let statics: BTreeMap<_, _> = tools.iter().map(|t| (t.to_string(), StaticInfo { install_bytes: Some(4e6), version: format!("{t} 1.0") })).collect();
    let meta = BTreeMap::from([("device".to_string(), "emulator-5554".to_string())]);
    Results { meta, tools: tools.iter().map(|t| t.to_string()).collect(), statics, runs }
}

/// A folder holding bench/features.json, as the repo's root does.
fn repo() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("bench")).unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("bench").join("features.json");
    std::fs::copy(real, d.path().join("bench").join("features.json")).unwrap();
    d
}

fn save(dir: &Path, name: &str, r: &Results) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, serde_json::to_string(r).unwrap()).unwrap();
    p
}

fn bench(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presto-bench")).args(args).current_dir(dir).output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn an_unknown_command_or_none_prints_the_usage_and_fails() {
    let d = repo();
    for args in [vec![], vec!["bogus"]] {
        let o = bench(d.path(), &args);
        assert!(!o.status.success(), "{args:?}");
        assert!(text(&o).contains("usage: presto-bench run") && text(&o).contains("presto-bench report <results.json>"), "{args:?}: {}", text(&o));
    }
}

#[test]
fn report_writes_the_page_and_puts_the_medal_tables_in_the_readme() {
    let d = repo();
    let input = save(d.path(), "results.json", &results(&["presto", "maestro-runner"]));
    let readme = d.path().join("README.md");
    std::fs::write(&readme, "# T\n\ntext\n\n## License\n\nMIT\n").unwrap();
    let out = d.path().join("site").join("index.html");
    let o = bench(d.path(), &["report", input.to_str().unwrap(), "--out", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("wrote") && text(&o).contains("updated"), "{}", text(&o));
    assert!(std::fs::read_to_string(&out).unwrap().starts_with("<!doctype html>"));
    let text_after = std::fs::read_to_string(&readme).unwrap();
    assert!(text_after.contains("benchmark") && text_after.contains("presto") && text_after.contains("## License"), "{text_after}");
}

#[test]
fn report_with_no_readme_leaves_it_alone_and_a_fragment_is_not_a_whole_page() {
    let d = repo();
    let input = save(d.path(), "results.json", &results(&["presto", "maestro-runner"]));
    let out = d.path().join("frag.html");
    // No README.md in the folder: reading it would fail, so --no-readme is what lets this pass.
    let o = bench(d.path(), &["report", input.to_str().unwrap(), "--out", out.to_str().unwrap(), "--fragment", "--no-readme"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(!text(&o).contains("updated"), "{}", text(&o));
    assert!(!std::fs::read_to_string(&out).unwrap().starts_with("<!doctype html>"));
}

#[test]
fn report_without_a_results_file_or_with_a_missing_readme_fails_saying_so() {
    let d = repo();
    let o = bench(d.path(), &["report"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("presto-bench report <results.json>"), "{}", text(&o));
    let input = save(d.path(), "results.json", &results(&["presto"]));
    let o = bench(d.path(), &["report", input.to_str().unwrap(), "--out", d.path().join("o.html").to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(text(&o).contains("reading") && text(&o).contains("README.md"), "{}", text(&o));
}

#[test]
fn merge_combines_the_results_of_separate_jobs_into_one_file() {
    let d = repo();
    let a = save(d.path(), "a.json", &results(&["presto"]));
    let b = save(d.path(), "b.json", &results(&["maestro-runner"]));
    let out = d.path().join("merged.json");
    let o = bench(d.path(), &["merge", out.to_str().unwrap(), a.to_str().unwrap(), b.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("wrote"), "{}", text(&o));
    let merged: Results = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let mut tools: Vec<&str> = merged.runs.iter().map(|r| r.tool.as_str()).collect();
    tools.sort();
    tools.dedup();
    assert_eq!(tools, ["maestro-runner", "presto"]);
    assert_eq!(merged.runs.len(), results(&["presto"]).runs.len() * 2);
}

#[test]
fn merge_pool_scores_the_runs_of_one_field_together() {
    let d = repo();
    let a = save(d.path(), "a.json", &results(&["presto", "maestro-runner"]));
    let b = save(d.path(), "b.json", &results(&["presto", "maestro-runner"]));
    let out = d.path().join("pooled.json");
    let o = bench(d.path(), &["merge", "--pool", out.to_str().unwrap(), a.to_str().unwrap(), b.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
    let pooled: Results = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(pooled.runs.len(), results(&["presto", "maestro-runner"]).runs.len() * 2);
}

#[test]
fn merge_without_inputs_or_with_one_that_is_not_there_says_what_is_wrong() {
    let d = repo();
    let o = bench(d.path(), &["merge"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("presto-bench merge [--pool]"), "{}", text(&o));
    let o = bench(d.path(), &["merge", "out.json"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("presto-bench merge [--pool]"), "{}", text(&o));
    let o = bench(d.path(), &["merge", "out.json", "gone.json"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("reading gone.json"), "{}", text(&o));
    assert!(!d.path().join("out.json").exists());
}

#[test]
fn ab_prints_the_comparison_of_the_pr_against_the_base_and_needs_a_file() {
    let d = repo();
    let o = bench(d.path(), &["ab"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("presto-bench ab <results.json>"), "{}", text(&o));
    let a = save(d.path(), "ab.json", &results(&["presto", "presto-base"]));
    let o = bench(d.path(), &["ab", a.to_str().unwrap(), "--pr", "presto", "--base", "presto-base"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(!o.stdout.is_empty());
    let o = bench(d.path(), &["ab", d.path().join("gone.json").to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(text(&o).contains("reading"), "{}", text(&o));
}

#[test]
fn latest_prints_the_latest_batch_against_the_scored_one_and_needs_a_file() {
    let d = repo();
    let o = bench(d.path(), &["latest"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("presto-bench latest <results.json>"), "{}", text(&o));
    let a = save(d.path(), "latest.json", &results(&["presto", "speedrun"]));
    let o = bench(d.path(), &["latest", a.to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(!o.stdout.is_empty());
}

#[test]
fn readme_writes_a_chart_for_each_field_and_updates_the_readme() {
    let d = repo();
    let f = save(d.path(), "android.json", &results(&["presto", "maestro-runner"]));
    let readme = d.path().join("README.md");
    std::fs::write(&readme, "# T\n\n## License\n\nMIT\n").unwrap();
    let spec = format!("Android (Linux runner)={}", f.display());
    let o = bench(d.path(), &["readme", "--field", &spec, "--charts", "charts"]);
    assert!(o.status.success(), "{}", text(&o));
    let charts: Vec<String> = std::fs::read_dir(d.path().join("charts")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(charts.iter().any(|c| c.ends_with("-scenarios.svg")) && charts.iter().any(|c| !c.ends_with("-scenarios.svg") && c.ends_with(".svg")), "{charts:?}");
    let after = std::fs::read_to_string(&readme).unwrap();
    assert!(after.contains("charts/") && after.contains("## License"), "{after}");
}

#[test]
fn readme_for_a_web_section_needs_no_feature_matrix_and_goes_between_its_own_markers() {
    let d = tempfile::tempdir().unwrap();
    let f = save(d.path(), "web.json", &results(&["presto", "maestro-runner"]));
    let readme = d.path().join("README.md");
    std::fs::write(&readme, "# T\n\n<!-- benchmark-web:start -->\nold\n<!-- benchmark-web:end -->\n\n## License\n").unwrap();
    // No bench/features.json in this folder: a --section run does not read it.
    let o = bench(d.path(), &["readme", "--field", &format!("chrome:desktop:linux={}", f.display()), "--section", "web"]);
    assert!(o.status.success(), "{}", text(&o));
    let after = std::fs::read_to_string(&readme).unwrap();
    assert!(!after.contains("\nold\n") && after.contains("<!-- benchmark-web:end -->"), "{after}");
}

#[test]
fn readme_with_no_field_or_a_field_that_is_not_name_equals_file_gives_the_usage() {
    let d = repo();
    for args in [vec!["readme"], vec!["readme", "--field"], vec!["readme", "--field", "nofile"]] {
        let o = bench(d.path(), &args);
        assert!(!o.status.success(), "{args:?}");
        assert!(text(&o).contains("presto-bench readme --field <name>=<results.json>"), "{args:?}: {}", text(&o));
    }
    let o = bench(d.path(), &["readme", "--field", "X=gone.json"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("reading gone.json"), "{}", text(&o));
}
