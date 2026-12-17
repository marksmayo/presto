# How the benchmark scores tools

This page says what the README's medal tables count and what they leave out, so you can judge
them. [`docs/benchmark.md`](benchmark.md) has the scenarios and the reasons for each fairness
step; this page is the scoring rules, each checked against the code of `presto-bench`
(`crates/presto-bench/src`). `crates/presto/tests/methodology.rs` fails when a rule below stops
matching the source.

Contents: what is measured, how runs are taken, the medal rule, which batch is scored, the
Windows fields, what the tables do not show, and how to rerun it.

## What is measured

Every metric is computed in `crates/presto-bench/src/metrics.rs` (`compute`). A metric is one
number per tool. A tool with no number gets no medal for it.

| Metric (key) | Better | The number |
|---|---|---|
| Install size (`install-size`) | lower | Bytes on disk of the files the tool needs to drive the device (what is counted for each tool is in `docs/benchmark.md`). |
| CLI start (`cli-startup`) | lower | Median wall time of the tool's own `--version` command, over 10 runs (`--version-runs`, default 10). Every run counts, passed or not. |
| Invalid flow reported (`error-detection`) | lower | Median wall time of the passing runs of the `invalid` scenario. A run passes only if the tool rejects the flow (non-zero exit) without hanging. |
| One-command flow (`first-command`) | lower | Median wall time of the passing runs of the `trivial` scenario. |
| Scenario times (`exec-<scenario>`) | lower | Median wall time of the passing runs of the scenario, from the start of the command to its exit. No value when fewer than half of its runs passed. |
| Whole suite (`exec-total`) | lower | The sum of the scenario medians; no value unless the tool has all of them. |
| Peak host memory (`host-memory`) | lower | The median, over every run of the suite, of the peak resident memory of the tool's process. When the tool leaves processes behind (a browser), the largest single process counts, not the sum. |
| Host CPU time (`host-cpu`) | lower | Per scenario, the median CPU time (user plus kernel) of the tool and every process it started; the sum over scenarios. |
| Peak device agent memory (`agent-memory`) | lower | The median, over every run, of the highest resident memory of the tool's on-device agent processes, sampled every 0.5 s. Android only: it is not sampled on iOS or the web. |
| Runs passed (`pass-rate`) | higher | The share of all runs of the suite that passed. Unlike the times, it has no half-passed cutoff. |
| App flows, web flows | as above | The same per-flow times, suite total and share passed, for the Speedrun Bench app, Tester Army's mobile benchmark and Tester Army's web benchmark. |
| Features | higher | Not measured: each tool's support is a table in `bench/features.json`. A feature every tool supports the same way is not an event. Full support beats partial; none wins nothing. |

A metric a field never ran (the web fields run only flows) is left out of that field, not shown
blank.

## How runs are taken

- A run is one command line of the tool (`presto-bench run`, `execute` in `orchestrate.rs`),
  timed by the harness as a child process. Before every run the harness resets the device (see
  Fairness in `docs/benchmark.md`).
- Each tool and scenario gets one unrecorded warm-up, then `--iterations` recorded runs
  (default 5; the workflows' `iterations` input defaults to 5: "5 recorded runs per tool and
  scenario, after one warm-up").
- On Android and the web the tools take turns within each iteration. On iOS each tool runs its
  warm-up and all its runs as one block (`schedule_from`).
- The `version` runs (CLI start) are taken once per tool before the scenarios.
- The web workflow deals the flows into six groups. Each group is a separate job on its own
  runner, for each field and system, so one web field is six jobs per system, and a flow is
  compared with the other tools only inside its job.
- Desktop Safari: the harness idles 12 seconds between runs, outside every run's timer, for every
  tool, because a Safari session started within about 10 s of the last waits for Safari to
  finish closing it (9 s against 0.9 s, per the comment in the workflow and the README; the probe
  script they name, `safari-startup-probe.py`, is not in the repository, so that figure is
  unverified here). Only the
  `web-bench` workflow with `browser: safari` sets it.

## The medal rule

`crates/presto-bench/src/medals.rs`, `rank` and `ties`.

1. Tools with a value for the metric are sorted best first (lowest, or for a higher-is-better
   metric the highest).
2. Two neighbouring values tie when they are within 2% of each other: `|a - b| / max(|a|, |b|)
   <= TIE_TOLERANCE`, where `TIE_TOLERANCE` = 0.02. The difference is measured against the
   larger of the two values, so 100 and 102 tie (1.96%) and 100 and 103 do not (2.9%).
3. A tie is checked against the neighbour before it, not against the leader. A chain of values
   each within 2% of the one before it shares one place even when its ends are further apart:
   1.000, 1.019 and 1.030 s are all gold, though the first and last differ by 2.9%.
4. The place of a tied group is the position of its first member. Tied tools all get that
   place's medal, and the next rank is skipped: two golds, then the next tool is third (bronze);
   there is no silver.
5. Only the first three places get a medal (gold, silver, bronze). Fourth place or lower, and a
   tool with no value, gets none.
6. A metric is an event for every tool at once, so one event can have several golds.

What follows from the rule: a tool 2% slower than the leader still takes gold, and a field
with only two tools has no bronze. A medal is a rank among the tools measured in that field,
and the tools differ by field (the Safari desktop field has two tools; the Chrome ones have ten).
Medals say nothing about how large a gap is; the per-field charts (`docs/bench/*.svg`) show
each tool's time against Presto's as a geometric mean over the scenarios both passed.

### How events are counted

`medal_table` counts, per tool, the metrics it won each medal in. A performance metric is a
separate event in each field (`field_metrics` prefixes each key with the field), so a tool that
wins on one platform and not another shows both. Features count once. The README's "Overall"
table (under "Latest results", for Android and iOS) is performance plus features; every
"Performance" table is performance alone, and the web sections have no features.

## Which batch is scored

Every tool is scored by one rule, Presto included. A batch is one `presto-bench run`
invocation; the harness keeps batches and scores them in `scored_runs` in `metrics.rs`:

- Only a tool's runs at its current version are scored; batches at an older version are dropped.
- Per tool and scenario, a batch is eligible only if its pass rate is not lower than any other
  batch's. Among the eligible batches the best batch is the one with the fastest median time (a
  batch where fewer than half the runs passed counts as infinitely slow). Its peak memory, CPU and
  agent memory are each taken from the eligible batch where that median was lowest, which can be a
  different batch from the one that supplied the time. The pass-rate guard means a faster batch
  that passed less never replaces a more reliable one, so scoring on the best batch cannot lower a
  tool's pass rate. It can change a score only for a tool and scenario with more than one batch,
  and only when a faster batch had a lower pass rate.
- A rerun into an existing file (`--merge-into`, `merge_runs`) adds a batch for every tool alike
  and keeps earlier batches of the same version, at most `MAX_KEPT_BATCHES` (20) per tool and
  scenario, the oldest going first.

Scoring Presto on its best batch hides a Presto regression while an older batch is faster. So
`presto-bench latest <results.json>` (`latest_runs`) lists every scenario whose newest batch is
slower than the batch scored, and fails when one is over `--max-percent` (default 50); the web
workflow prints it with its A/B reading. The A/B reading itself (`presto-bench ab`) compares
every run of the PR's Presto against the base's and does not depend on the batch rule.
More batches can only help a tool's numbers, and the same number of batches for every tool is
what keeps that even. Until this rule, Presto was scored on its latest batch only (a "known
asymmetry"); results published before the change were scored that way. Pooling
(`merge --pool`, below) is the other way to score every tool alike.

`presto-bench merge --pool` (`pool_results`) removes it for the runs it is given: every run of
every tool goes in one batch, so each tool and scenario is scored on all its runs together, the
same for every tool. Pooling refuses inputs where a tool has more than one version. The
Iterations line of the results file then says "pooled from N benchmark runs". The workflows
merge their jobs without `--pool` (`presto-bench merge`: their jobs cover different scenarios, so
each scenario has one batch). Which published README fields were pooled is not recorded in the
repository: unverified. The results file of a field says.

## The Windows fields

On a Windows runner Presto has two builds: the native Windows build (`presto-windows`) and its
Linux build, run in WSL, because speedrun can only run in WSL. The README scores the native
build, as every other tool there also runs natively. `native_windows_scored` in
`orchestrate.rs`, called from `Field::new` in `fields.rs` when `presto-bench readme` runs,
renames `presto-windows` to `presto` and the Linux build `presto` to `presto-wsl`, which no
medal table lists. The README's Android (Windows runner) section says so. Two consequences:
in the raw results JSON of `android-bench-windows`, `presto` is the Linux build, and the
medals there are the native build's.

## What the tables do not show

- Events Presto does not win. In a metric table a cell is in bold when its tool took gold (a
  tie for gold is bold for each tool tied); look for Presto's cells that are not bold, and for
  the tools whose cells are. The Overall and Performance tables count golds, silvers and
  bronzes; the gap to the total is the events with no medal.
- How much faster. A medal ignores the size of a gap; see the charts and the per-scenario rows.
- Everything outside the scenarios: `bench/flows` (Android's Settings app), `bench/flows-ios`,
  the two app suites and `bench/web-flows`. The README says each field's device, host and what
  was not measured.
- Absolute times. CI emulators draw in software and runners are shared machines; the README's
  field notes say so. The rankings are the claim, not the numbers.

Counts of Presto's performance events in the README at commit 2b94a73 (17 Dec 2026): 797 events:
758 gold, 20 silver, 2 bronze, 17 no medal. The 53 feature events are separate (46 gold). These
numbers go stale when the README does; recount from the README's own tables:

```sh
git show origin/main:README.md | awk '
/^Each of the [0-9]+ performance events/ { events += $4; next }
/^\*\*Performance\*\*/ { want = 1; next }
want && /^\| \[presto\]/ { split($0, c, "|"); gold += c[3]; silver += c[4]; bronze += c[5]; want = 0 }
END { printf "%d events: %d gold, %d silver, %d bronze, %d no medal\n", events, gold, silver, bronze, events - gold - silver - bronze }'
```

It adds, over every field's section, the event count of each "Each of the N performance events"
line, and Presto's row of the first Performance table after it.

## Rerunning it

The published results come from workflows run by hand (`workflow_dispatch`), one per field.

| Workflow | Fields | Inputs |
|---|---|---|
| `android-bench` | Android, Linux runner | `iterations`, `only`, `tools`, `ab_base`, `meminfo` |
| `android-bench-windows` | Android, Windows runner | `iterations`, `only`, `tools`, `ab_base` |
| `ios-bench` | iOS simulator, macOS runner | `iterations`, `only`, `tools`, `trace`, `ab_base` |
| `web-bench` | Chrome, Firefox, desktop and as a Pixel 7; Safari desktop; Linux, Windows and macOS runners | `iterations`, `systems`, `fields`, `only`, `tools`, `browser`, `trace`, `ab_base` |
| `web-android-bench` | Chrome on a Pixel 7 emulator | `iterations`, `only`, `tools`, `chromium`, `ab_base` |
| `safari-ios-bench` | Safari on the iOS simulator | `iterations`, `only`, `tools` |

`safari-ios-bench` has no `ab_base`. Locally: `presto-bench run` and `presto-bench report` after
`sh bench/build.sh` (see "Running it" in `docs/benchmark.md`).

Raw results are the workflow runs' artifacts: `results-<name>` (Android, iOS), `web-results-<name>`,
`safari-ios-results-<group>`, one JSON file per job with every run's wall time, memory, CPU, pass
or fail and the error text; and the merged results and reports of each field (`android-report`,
`android-windows-report`, `ios-report`, `web-report-<field>-<system>`). Failed runs' output is
in `outputs-<name>` and `debug-<name>`; `debug-*` and the web outputs are kept 7 days, the rest
for the repository's default. `presto-bench readme --field "<name>=<results.json>"...` turns
results into the README's tables and charts.

### A/B mode

Setting `ab_base` to a git ref makes each job check that ref out, build its `presto` and run it as
`presto-base` in turn with the PR's build, run by run on the same runner or device, who goes
first alternating by round. Only Presto runs (no other tool). No `version` runs are recorded, and
the `version` scenario is excluded from the reading. `presto-bench ab <results.json>...` prints,
per flow and for the suite, each build's median wall time, CPU and peak memory over its passing
runs, and in how many rounds both passed the PR build did better.
