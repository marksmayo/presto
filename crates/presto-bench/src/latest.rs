//! A tool's newest batch beside the batch it is scored on. Scoring presto on its best batch, as
//! every other tool is, would hide a regression while an older batch is faster; this lists every
//! scenario whose newest batch is slower than the scored one, and fails past a limit.
//! `presto-bench latest <results.json>... [--tool presto] [--max-percent 50]`.

use crate::metrics::{latest_runs, scored_runs, RunRecord, StaticInfo};
use crate::orchestrate::Results;
use crate::stats::median;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fmt::Write;

/// A scenario's median wall time (ms, passing runs) in the scored batch and in the newest.
#[derive(Debug, Clone, PartialEq)]
pub struct Drift {
    pub scenario: String,
    pub scored: f64,
    pub latest: f64,
}

impl Drift {
    /// How much slower the newest batch is than the scored one, in percent (negative: faster).
    pub fn percent(&self) -> f64 {
        if self.scored > 0.0 {
            (self.latest / self.scored - 1.0) * 100.0
        } else {
            0.0
        }
    }
}

fn medians(runs: &[RunRecord], tool: &str) -> BTreeMap<String, f64> {
    let mut by: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for r in runs.iter().filter(|r| r.tool == tool && r.passed) {
        by.entry(r.scenario.as_str()).or_default().push(r.wall_ms);
    }
    by.into_iter().filter_map(|(s, v)| median(&v).map(|m| (s.to_string(), m))).collect()
}

/// Every scenario of `tool` with a figure in both its scored batch and its newest, by name.
pub fn drifts(runs: &[RunRecord], statics: &BTreeMap<String, StaticInfo>, tool: &str) -> Vec<Drift> {
    let scored = medians(&scored_runs(runs, statics), tool);
    let latest = medians(&latest_runs(runs, statics), tool);
    scored.into_iter().filter_map(|(scenario, s)| latest.get(&scenario).map(|l| Drift { scenario, scored: s, latest: *l })).collect()
}

/// The scenarios whose newest batch is slower, as a table, and how many are over `max_percent`.
pub fn render(drifts: &[Drift], tool: &str, max_percent: f64) -> String {
    let slower: Vec<&Drift> = drifts.iter().filter(|d| d.percent() > 0.0).collect();
    if slower.is_empty() {
        return format!("{tool}: no scenario is slower in its newest batch than in the one scored\n");
    }
    let mut t = format!("{tool}: scenarios whose newest batch is slower than the batch scored (median wall ms of passing runs)\n");
    let _ = writeln!(t, "{:<28} {:>12} {:>12} {:>9}", "scenario", "scored", "newest", "change");
    for d in &slower {
        let _ = writeln!(t, "{:<28} {:>12.3} {:>12.3} {:>+8.1}%", d.scenario, d.scored, d.latest, d.percent());
    }
    let over = slower.iter().filter(|d| d.percent() > max_percent).count();
    let _ = writeln!(t, "{over} of {} over {max_percent}%", slower.len());
    t
}

/// The table for the files' runs; an error carrying it when a scenario is over the limit.
pub fn command(args: &[String]) -> Result<String> {
    let usage = "presto-bench latest <results.json>... [--tool presto] [--max-percent 50]";
    let (mut tool, mut max, mut files) = ("presto".to_string(), 50.0, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tool" => tool = it.next().context(usage)?.clone(),
            "--max-percent" => max = it.next().and_then(|v| v.parse().ok()).context(usage)?,
            f => files.push(f),
        }
    }
    if files.is_empty() {
        bail!("{usage}");
    }
    let mut runs = Vec::new();
    let mut statics = BTreeMap::new();
    for f in files {
        let r: Results = serde_json::from_str(&std::fs::read_to_string(f).with_context(|| format!("reading {f}"))?).with_context(|| format!("parsing {f}"))?;
        runs.extend(r.runs);
        statics.extend(r.statics);
    }
    let d = drifts(&runs, &statics, &tool);
    let text = render(&d, &tool, max);
    if d.iter().any(|x| x.percent() > max) {
        bail!("{text}");
    }
    Ok(text)
}
