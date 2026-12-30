//! docs/benchmark-methodology.md says how the benchmark scores tools. These tests keep it true:
//! each rule it states is read back from the source that applies it, every file it names
//! exists, and the workflows and inputs it lists are in .github/workflows. Standard library
//! only, like the other doc checks.

use std::fs;
use std::path::PathBuf;

const DOC: &str = "docs/benchmark-methodology.md";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
}

/// The page with its line breaks and runs of spaces collapsed, lower case, for phrase checks.
fn page() -> String {
    read(DOC).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn says(phrase: &str) {
    assert!(page().contains(&phrase.to_lowercase()), "{DOC} no longer says {phrase:?}");
}

#[test]
fn the_tie_tolerance_is_the_one_medals_rs_applies() {
    let src = read("crates/presto-bench/src/medals.rs");
    let value: String = src
        .split("pub const TIE_TOLERANCE: f64 = ")
        .nth(1)
        .expect("medals.rs has no TIE_TOLERANCE")
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let percent = value.parse::<f64>().unwrap() * 100.0;
    // Measured against the larger of the two values, and a tie is compared with the one before it.
    assert!(src.contains("let scale = a.abs().max(b.abs());"), "ties no longer measures against the larger value");
    assert!(src.contains("(a - b).abs() / scale <= TIE_TOLERANCE"), "ties changed its comparison");
    assert!(src.contains("ties(scored[i].1, scored[i - 1].1)"), "a tie is no longer with the neighbour before it");
    says(&format!("within {percent}% of"));
    says(&format!("`TIE_TOLERANCE` = {value}"));
    says("larger of the two values");
    says("the next rank is skipped");
    says("only the first three places");
    assert!(src.contains("0 => Some(Medal::Gold)") && src.contains("2 => Some(Medal::Bronze)") && src.contains("_ => None"));
}

#[test]
fn the_page_states_which_batch_each_tool_is_scored_on() {
    let src = read("crates/presto-bench/src/metrics.rs");
    // One rule for every tool: no per-tool case, the pass-rate guard, then the best time.
    assert!(!src.contains("keeps_best"), "a tool is scored differently again");
    assert!(!src.contains("starts_with(\"presto\")"), "presto is a special case again");
    assert!(src.contains("let batches: Vec<Vec<&RunRecord>> = all.into_iter().filter(|b| pass_rate(b) >= top).collect();"), "the pass-rate guard changed");
    assert!(src.contains("batches.iter().min_by(|a, b| batch_time(a).total_cmp(&batch_time(b)))"), "the best batch is no longer the fastest of the eligible");
    says("`scored_runs`");
    says("every tool is scored by one rule, presto included");
    says("best batch");
    says("pass rate is not lower than any other batch's");
    says("`max_kept_batches` (20)");
    assert!(read("crates/presto-bench/src/orchestrate.rs").contains("pub const MAX_KEPT_BATCHES: usize = 20;"), "the bound changed");
    // What replaces scoring presto on its latest batch: its newest batch is shown beside it.
    says("`presto-bench latest");
    assert!(read("crates/presto-bench/src/main.rs").contains("Some(\"latest\")"), "the latest command is gone");
    assert!(read(".github/workflows/web-bench.yml").contains("presto-bench latest"), "the web workflow no longer prints it");
    assert!(read("docs/benchmark.md").contains("`presto-bench latest`"));
    // Pooling puts every run in one batch.
    let orch = read("crates/presto-bench/src/orchestrate.rs");
    assert!(orch.contains("pub fn pool_results("), "pool_results is gone");
    assert!(orch.contains("r.batch = batch.clone();"), "pooling no longer gives every run one batch");
    assert!(read("crates/presto-bench/src/main.rs").contains("\"--pool\""), "merge no longer takes --pool");
    says("`merge --pool`");
}

#[test]
fn the_windows_fields_score_the_native_build() {
    let orch = read("crates/presto-bench/src/orchestrate.rs");
    assert!(orch.contains("pub fn native_windows_scored("), "native_windows_scored is gone");
    assert!(orch.contains("\"presto-windows\" => \"presto\".into()"), "the native build is no longer scored as presto");
    assert!(orch.contains("\"presto\" => \"presto-wsl\".into()"), "the Linux build is no longer set aside as presto-wsl");
    assert!(read("crates/presto-bench/src/fields.rs").contains("native_windows_scored(results)"), "Field::new no longer scores the native build");
    says("`native_windows_scored`");
    says("`presto-windows`");
    says("`presto-wsl`");
}

#[test]
fn the_metric_keys_it_describes_exist() {
    let src = read("crates/presto-bench/src/metrics.rs");
    for key in ["install-size", "cli-startup", "error-detection", "first-command", "host-memory", "host-cpu", "agent-memory", "pass-rate", "exec-total"] {
        assert!(src.contains(&format!("\"{key}\"")), "metrics.rs has no metric {key}");
        says(&format!("`{key}`"));
    }
    // The device agent's memory is sampled on Android only.
    assert!(read("crates/presto-bench/src/orchestrate.rs").contains("platform == crate::tools::Platform::Android && !tool.agent_processes.is_empty()"));
    says("android only");
    // A scenario has no time when fewer than half of its runs passed.
    assert!(src.contains("ok.len() * 2 < rs.len()"));
    says("fewer than half");
    // CLI start is the median of the `version` runs, 10 by default.
    assert!(read("crates/presto-bench/src/main.rs").contains("\"--version-runs\"") && read("crates/presto-bench/src/main.rs").contains(".unwrap_or(10)"));
    says("10 runs");
}

#[test]
fn the_run_parameters_it_gives_are_the_ones_in_the_code() {
    let main = read("crates/presto-bench/src/main.rs");
    assert!(main.contains("\"--iterations\"") && main.contains(".unwrap_or(5)"), "the iterations default changed");
    says("5 recorded runs");
    let web = read(".github/workflows/web-bench.yml");
    assert!(web.contains("% 6"), "web-bench no longer deals flows into six groups");
    says("six groups");
    assert!(web.contains("PRESTO_BENCH_RUN_GAP_SECS=12"), "the Safari idle changed");
    says("12 seconds");
    // An A/B job records no `version` runs, and the A/B reading leaves them out.
    assert!(web.contains("--version-runs 0"));
    assert!(read("crates/presto-bench/src/ab.rs").contains("r.scenario != \"version\""));
    says("`version` scenario");
}

#[test]
fn the_workflows_and_inputs_it_lists_exist() {
    let listed: [(&str, &[&str]); 6] = [
        ("web-bench", &["iterations", "systems", "fields", "only", "tools", "browser", "trace", "ab_base"]),
        ("web-android-bench", &["iterations", "only", "tools", "chromium", "ab_base"]),
        ("android-bench", &["iterations", "only", "tools", "ab_base", "meminfo"]),
        ("android-bench-windows", &["iterations", "only", "tools", "ab_base"]),
        ("ios-bench", &["iterations", "only", "tools", "trace", "ab_base"]),
        ("safari-ios-bench", &["iterations", "only", "tools"]),
    ];
    for (name, inputs) in listed {
        let yml = read(&format!(".github/workflows/{name}.yml"));
        let head = yml.split("\nenv:").next().unwrap();
        assert!(head.contains("workflow_dispatch:"), "{name} is not run by hand");
        says(&format!("`{name}`"));
        for input in inputs {
            assert!(head.contains(&format!("\n      {input}:")), "{name}.yml has no input {input}");
            says(&format!("`{input}`"));
        }
    }
    // The page says the iOS Safari workflow has no A/B mode: it must not have one.
    assert!(!read(".github/workflows/safari-ios-bench.yml").contains("ab_base"));
    says("`safari-ios-bench` has no `ab_base`");
}

#[test]
fn the_counts_it_dates_come_with_the_command_that_recounts_them() {
    let text = read(DOC);
    assert!(text.contains("```sh") && text.contains("awk"), "the recount command is gone");
    assert!(text.contains("/^Each of the [0-9]+ performance events/"), "the recount no longer reads the README's event lines");
    says("commit 6e23b8f (30 Dec 2026)");
    says("797 events: 775 gold, 20 silver, 0 bronze, 2 no medal");
    // The README line the recount reads, in the form the report writes it.
    assert!(read("crates/presto-bench/src/report.rs").contains("Each of the {events} is a medal event."));
    assert!(read("crates/presto-bench/src/report.rs").contains("{} performance events"));
}

#[test]
fn every_file_it_names_exists() {
    let text = read(DOC);
    let mut checked = 0;
    for (i, part) in text.split('`').enumerate() {
        // Odd parts are inside backticks.
        if i % 2 == 0 {
            continue;
        }
        let rooted = ["crates/", "docs/", "bench/", ".github/"].iter().any(|p| part.starts_with(p));
        if rooted && !part.contains(|c: char| c.is_whitespace() || "<>*{}".contains(c)) {
            assert!(root().join(part).exists(), "{DOC} names {part}, which does not exist");
            checked += 1;
        }
    }
    assert!(checked >= 10, "only {checked} files named: the page lost its references");
}
