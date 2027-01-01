//! Guards on the CI workflows (supply chain): every workflow declares read-only default
//! `permissions:`, every action is pinned to a full commit SHA, cargo runs with `--locked`, and no
//! workflow floats on `stable` Rust. The workflows are read as text, line by line.

use std::path::PathBuf;

fn workflows() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the workflows directory") {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            found.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
    found.sort();
    assert!(found.len() >= 14, "expected the repo's workflows, found {}", found.len());
    found
}

/// The lines that are not comments, with their 1-based numbers.
fn code_lines(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l))
        .filter(|(_, l)| !l.trim_start().starts_with('#'))
        .collect()
}

/// Problems with the workflow-level `permissions:`: missing, or granting any write.
fn permission_problems(text: &str) -> Vec<String> {
    let lines = code_lines(text);
    let Some(at) = lines.iter().position(|(_, l)| l.starts_with("permissions:")) else {
        return vec!["no workflow-level `permissions:` block".to_string()];
    };
    let mut problems = Vec::new();
    if lines[at].1.trim() != "permissions:" {
        // `permissions: read-all` / `write-all` / `{}` on the same line.
        let value = lines[at].1["permissions:".len()..].trim();
        if value.starts_with("write") {
            problems.push(format!("line {}: workflow-level `{}`", lines[at].0, value));
        }
    }
    for (n, l) in &lines[at + 1..] {
        if !l.starts_with(' ') && !l.trim().is_empty() {
            break;
        }
        if l.contains(": write") {
            problems.push(format!("line {n}: workflow-level write permission `{}`", l.trim()));
        }
    }
    problems
}

/// Every `uses:` of a non-local action must be `owner/repo[/path]@<40 hex>` plus a `# tag`.
fn pin_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (n, l) in code_lines(text) {
        let Some(rest) = l.trim_start().trim_start_matches("- ").strip_prefix("uses:") else {
            continue;
        };
        let (target, comment) = match rest.split_once('#') {
            Some((t, c)) => (t.trim(), c.trim()),
            None => (rest.trim(), ""),
        };
        if target.starts_with("./") {
            continue;
        }
        let sha = target.rsplit_once('@').map(|(_, r)| r).unwrap_or("");
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            problems.push(format!("line {n}: `{target}` is not pinned to a full commit SHA"));
        } else if comment.is_empty() {
            problems.push(format!("line {n}: `{target}` has no trailing `# tag` comment"));
        }
    }
    problems
}

/// cargo build/test/clippy/llvm-cov runs must use `--locked`; Rust must not float on `stable`.
fn cargo_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (n, l) in code_lines(text) {
        let t = l.trim();
        let after = t.find("cargo ").map(|i| &t[i + "cargo ".len()..]);
        if let Some(sub) = after {
            // Only the real invocations, not prose that mentions cargo.
            let is_run = t.starts_with("cargo ")
                || t.contains("run: cargo ")
                || t.contains("&& cargo ")
                || t.contains("; cargo ")
                || t.contains("\" cargo ")
                || t.contains("ROOT= cargo ")
                || t.contains("HOME= cargo ");
            let word = sub.split_whitespace().next().unwrap_or("");
            let is_target = matches!(word, "build" | "test" | "clippy" | "llvm-cov")
                && !sub.starts_with("llvm-cov report");
            if is_run && is_target && !t.contains("--locked") {
                problems.push(format!("line {n}: cargo without --locked: `{t}`"));
            }
        }
        if t.contains("rust-toolchain@stable")
            || t.starts_with("toolchain: stable")
            || t.starts_with("channel: stable")
        {
            problems.push(format!("line {n}: a floating `stable` Rust: `{t}`"));
        }
    }
    problems
}

fn offenders(check: fn(&str) -> Vec<String>) -> Vec<String> {
    let mut all = Vec::new();
    for (name, text) in workflows() {
        for p in check(&text) {
            all.push(format!("{name}: {p}"));
        }
    }
    all
}

#[test]
fn every_workflow_declares_read_only_default_permissions() {
    let bad = offenders(permission_problems);
    assert!(bad.is_empty(), "permissions:\n{}", bad.join("\n"));
}

/// A checkout of someone else's repository takes a full commit: a tag can be moved to other code,
/// which the job then builds and runs. (A `ref:` from an `env:` value is a commit named there.)
fn checkout_problems(text: &str) -> Vec<String> {
    let lines = code_lines(text);
    let mut problems = Vec::new();
    for (i, (n, l)) in lines.iter().enumerate() {
        let Some(repo) = l.trim_start().strip_prefix("repository:") else { continue };
        let indent = |l: &str| l.len() - l.trim_start().len();
        let at = indent(l);
        let beside = |l: &&(usize, &str)| indent(l.1) == at;
        let around = lines[..i].iter().rev().take_while(beside).chain(lines[i + 1..].iter().take_while(beside));
        let value = around.filter_map(|(_, l)| l.trim_start().strip_prefix("ref:")).next().unwrap_or("").split('#').next().unwrap_or("").trim();
        let commit = value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit());
        if !commit && !value.starts_with("${{ env.") {
            problems.push(format!("line {n}: {} is checked out at `{value}`, not a full commit SHA", repo.trim()));
        }
    }
    problems
}

#[test]
fn another_repository_is_checked_out_at_a_commit_sha() {
    let bad = offenders(checkout_problems);
    assert!(bad.is_empty(), "checkouts:\n{}", bad.join("\n"));
}

#[test]
fn every_action_is_pinned_to_a_commit_sha() {
    let bad = offenders(pin_problems);
    assert!(bad.is_empty(), "unpinned actions:\n{}", bad.join("\n"));
}

#[test]
fn cargo_is_locked_and_rust_is_pinned() {
    let bad = offenders(cargo_problems);
    assert!(bad.is_empty(), "cargo:\n{}", bad.join("\n"));
}

#[test]
fn the_checks_catch_what_they_guard() {
    assert_eq!(permission_problems("name: x\njobs:\n  a:\n    permissions:\n      contents: read\n").len(), 1);
    assert_eq!(permission_problems("permissions:\n  contents: write\njobs: {}\n").len(), 1);
    assert_eq!(permission_problems("permissions: write-all\n").len(), 1);
    assert!(permission_problems("permissions:\n  contents: read\njobs:\n  a:\n    permissions:\n      contents: write\n").is_empty());
    assert!(permission_problems("permissions: {}\njobs: {}\n").is_empty());

    let sha = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(pin_problems("- uses: actions/checkout@v4\n").len(), 1);
    assert_eq!(pin_problems(&format!("- uses: actions/checkout@{sha}\n")).len(), 1);
    assert!(pin_problems(&format!("- uses: actions/checkout@{sha} # v4\n")).is_empty());
    assert!(pin_problems(&format!("  uses: a/b/c@{sha} # v1\n")).is_empty());
    assert!(pin_problems("- uses: ./.github/actions/upload-retry\n").is_empty());
    assert!(pin_problems("# uses: actions/checkout@v4\n").is_empty());

    assert_eq!(cargo_problems("run: cargo test --workspace\n").len(), 1);
    assert_eq!(cargo_problems("  cargo build --release -p presto\n").len(), 1);
    assert_eq!(cargo_problems("  ANDROID_HOME= cargo build -q -p presto\n").len(), 1);
    assert!(cargo_problems("run: cargo test --locked --workspace\n").is_empty());
    assert!(cargo_problems("  cargo llvm-cov report --release\n").is_empty());
    assert!(cargo_problems("  # cargo test is slow\n").is_empty());
    assert!(cargo_problems("description: \"prints (cargo test --nocapture)\"\n").is_empty());
    assert_eq!(cargo_problems("- uses: dtolnay/rust-toolchain@stable\n").len(), 1);
    assert_eq!(cargo_problems("  channel: stable\n").len(), 1);
}

// ---- The release process: provenance, SBOM, checksums, rehearsal, docs. ----

fn repo_file(path: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The text of one job of a workflow: from `  <job>:` to the next job (two-space key) or the end.
fn job_text(text: &str, job: &str) -> Option<String> {
    let head = format!("  {job}:");
    let mut out = String::new();
    let mut inside = false;
    for l in text.lines() {
        if l.trim_end() == head {
            inside = true;
        } else if inside && !l.starts_with("   ") && !l.trim().is_empty() && !l.trim_start().starts_with('#') {
            break;
        }
        if inside {
            out.push_str(l);
            out.push('\n');
        }
    }
    inside.then_some(out)
}

/// The jobs of a workflow that grant `key: write` (at job level), by job name.
fn jobs_granting(text: &str, key: &str) -> Vec<String> {
    let jobs_at = text.lines().position(|l| l.trim_end() == "jobs:").expect("a jobs: block");
    let mut names = Vec::new();
    let mut current = String::new();
    for l in text.lines().skip(jobs_at + 1) {
        if l.starts_with("  ") && !l.starts_with("   ") && l.trim_end().ends_with(':') && !l.trim_start().starts_with('#') {
            current = l.trim().trim_end_matches(':').to_string();
        }
        let t = l.trim_start();
        if t.starts_with(&format!("{key}: write")) && !names.contains(&current) {
            names.push(current.clone());
        }
    }
    names
}

/// Problems with `cargo install` runs: each must be `--locked` and name an exact version.
fn install_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (n, l) in code_lines(text) {
        let t = l.trim();
        let is_run = t.starts_with("cargo install ") || t.contains("run: cargo install ") || t.contains("&& cargo install ");
        if !is_run {
            continue;
        }
        if !t.contains("--locked") {
            problems.push(format!("line {n}: cargo install without --locked: `{t}`"));
        }
        let pinned = t.contains("--version ") || t.split_whitespace().any(|w| w.contains('@') && w.chars().any(|c| c.is_ascii_digit()));
        if !pinned {
            problems.push(format!("line {n}: cargo install without an exact version: `{t}`"));
        }
    }
    problems
}

#[test]
fn cargo_install_is_locked_and_pinned() {
    let bad = offenders(install_problems);
    assert!(bad.is_empty(), "cargo install:\n{}", bad.join("\n"));
    assert_eq!(install_problems("run: cargo install cargo-cyclonedx\n").len(), 2);
    assert_eq!(install_problems("run: cargo install --locked cargo-cyclonedx\n").len(), 1);
    assert!(install_problems("run: cargo install --locked cargo-cyclonedx@0.5.10\n").is_empty());
    assert!(install_problems("run: cargo install --locked --version 0.5.10 cargo-cyclonedx\n").is_empty());
    assert!(install_problems("run: cargo build --locked\n").is_empty());
}

#[test]
fn the_job_finder_reads_jobs() {
    let wf = "permissions:\n  contents: read\njobs:\n  a:\n    steps: []\n  b:\n    permissions:\n      id-token: write\n    steps: []\n";
    assert_eq!(jobs_granting(wf, "id-token"), vec!["b".to_string()]);
    assert!(jobs_granting(wf, "attestations").is_empty());
    assert!(job_text(wf, "b").unwrap().contains("id-token"));
    assert!(!job_text(wf, "a").unwrap().contains("id-token"));
    assert!(job_text(wf, "c").is_none());
}

#[test]
fn every_release_archive_is_attested() {
    let wf = repo_file(".github/workflows/release.yml");
    let attest = job_text(&wf, "attest").expect("release.yml has an `attest` job");
    assert!(attest.contains("actions/attest-build-provenance@"), "the attest job uses actions/attest-build-provenance");
    assert!(attest.contains("subject-checksums:"), "it attests every line of SHA256SUMS");
    assert!(attest.contains("SHA256SUMS"));
    // Publishing waits for the attestations.
    let publish = job_text(&wf, "publish").expect("a publish job");
    assert!(publish.contains("attest"), "publish needs attest");
}

#[test]
fn the_weekly_audit_may_open_the_issue_it_reports_an_advisory_in() {
    // On a schedule the action tells of an advisory in an issue. Not allowed to, it failed on a
    // notice that a crate is unmaintained, with no vulnerability found (run 52286743137).
    let wf = repo_file(".github/workflows/supply-chain.yml");
    assert_eq!(jobs_granting(&wf, "issues"), vec!["audit".to_string()], "the audit job, and no other");
}

#[test]
fn attestation_permissions_belong_to_the_attest_job_alone() {
    let wf = repo_file(".github/workflows/release.yml");
    assert_eq!(jobs_granting(&wf, "id-token"), vec!["attest".to_string()]);
    assert_eq!(jobs_granting(&wf, "attestations"), vec!["attest".to_string()]);
    // And the attest job cannot write releases.
    assert!(!job_text(&wf, "attest").unwrap_or_default().contains("contents: write"));
    // The default stays read-only (the other guard) and publish keeps its own write.
    assert_eq!(jobs_granting(&wf, "contents"), vec!["publish".to_string()]);
}

#[test]
fn the_release_has_an_sbom_with_its_checksum() {
    let wf = repo_file(".github/workflows/release.yml");
    let sbom = job_text(&wf, "sbom").expect("release.yml has an `sbom` job");
    assert!(sbom.contains("cargo install --locked") && sbom.contains("cargo-cyclonedx@"), "a pinned, locked cargo-cyclonedx");
    assert!(sbom.contains(".cdx.json"), "a CycloneDX JSON file");
    assert!(sbom.contains(".sha256"), "with its checksum file");
    assert!(sbom.contains("actions/upload-artifact@"));
    let attest = job_text(&wf, "attest").unwrap_or_default();
    assert!(attest.contains("sbom"), "attest waits for the sbom");
}

#[test]
fn one_sha256sums_file_lists_every_release_file() {
    let wf = repo_file(".github/workflows/release.yml");
    let attest = job_text(&wf, "attest").unwrap_or_default();
    assert!(attest.contains("sha256sum"), "attest writes SHA256SUMS");
    assert!(attest.contains("actions/upload-artifact@"), "and hands it on to publish");
    assert!(attest.contains(".cdx.json") || attest.contains("presto-*"), "it covers the archives and the SBOM");
    let publish = job_text(&wf, "publish").unwrap_or_default();
    assert!(publish.contains("release-*"), "publish attaches everything `release-*` brought");
}

#[test]
fn a_dry_run_releases_nothing() {
    let wf = repo_file(".github/workflows/release.yml");
    assert!(wf.contains("dry_run:") && wf.contains("default: false"), "a `dry_run` input, off by default");
    let publish = job_text(&wf, "publish").unwrap_or_default();
    assert!(publish.contains("if: ${{ !inputs.dry_run }}"), "publish is skipped on a dry run");
    // Nothing that creates a release lives outside the publish job.
    for job in ["build", "sbom", "attest"] {
        let text = job_text(&wf, job).unwrap_or_default();
        assert!(!text.contains("gh release"), "{job} must not touch releases");
    }
    // With no real tag the version is Cargo.toml's.
    let build = job_text(&wf, "build").unwrap_or_default();
    assert!(build.contains("DRY_RUN") && build.contains("Cargo.toml"), "the version check reads Cargo.toml on a dry run");
}

#[test]
fn the_published_release_is_verified_by_the_script() {
    let wf = repo_file(".github/workflows/release.yml");
    let publish = job_text(&wf, "publish").unwrap_or_default();
    assert!(publish.contains("gh release download"), "publish downloads what it published");
    assert!(publish.contains("bench/ci/verify-release.sh"), "and runs the verify script on it");
    let script = repo_file("bench/ci/verify-release.sh");
    assert!(script.contains("sha256sum -c") || script.contains("shasum -a 256 -c"), "it checks SHA256SUMS");
    assert!(script.contains("gh attestation verify"), "it verifies each attestation");
    assert!(script.contains("install.sh") && script.contains("--version"), "it installs with install.sh and runs the binary");
}

#[test]
fn the_release_page_documents_the_new_process() {
    let doc = repo_file("docs/release.md");
    for needle in [
        "gh attestation verify",
        "SHA256SUMS",
        "SBOM",
        "dry_run",
        "## Verifying a release",
        "## Pulling a bad release",
        "## Platform signing: not done, needs a certificate",
        "Authenticode",
        "notarization",
    ] {
        assert!(doc.contains(needle), "docs/release.md says `{needle}`");
    }
    let security = repo_file("SECURITY.md");
    assert!(security.contains("attestation"), "SECURITY.md mentions the attestations");
}

#[test]
fn every_run_verifies_its_own_artifacts_on_linux() {
    let wf = repo_file(".github/workflows/release.yml");
    let verify = job_text(&wf, "verify").expect("release.yml has a `verify` job");
    assert!(verify.contains("attest"), "verify waits for attest");
    assert!(verify.contains("runs-on: ubuntu-latest"));
    assert!(verify.contains("bench/ci/verify-release.sh"), "and runs the verify script on the artifacts");
    assert!(!verify.contains(": write"), "verify writes nothing");
    assert!(!verify.contains("gh release"), "and never touches a release");
}

#[test]
fn the_shipped_windows_exe_is_checked_for_c_runtime_imports() {
    let wf = repo_file(".github/workflows/release.yml");
    let build = job_text(&wf, "build").expect("release.yml has a `build` job");
    let at = build.find("windows_imports_crt").expect("the build job runs the windows_imports_crt test");
    let step = &build[build[..at].rfind("- name:").unwrap()..];
    let step = &step[..step.find("\n      - ").unwrap_or(step.len())];
    assert!(step.contains("PRESTO_EXE=") && step.contains("dist/presto.exe"), "against the exe that is archived, not a debug build");
    assert!(step.contains("--locked"), "cargo is locked");
    assert!(step.contains("x86_64-pc-windows-msvc"), "in the Windows x86_64 leg");
    assert!(!step.contains("continue-on-error"), "a violation fails the run");
    let archive = build.find("- name: Archive").unwrap();
    assert!(at < archive, "before the exe is archived");
}

#[test]
fn the_release_smoke_test_cannot_hang() {
    // A hung `presto doctor` (adb's daemon holding a pipe open) once burned four hours.
    let wf = repo_file(".github/workflows/release.yml");
    let build = job_text(&wf, "build").unwrap_or_default();
    let at = build.find("- name: Smoke test").expect("a Smoke test step");
    let step = &build[at..];
    let step = &step[..step[1..].find("- name:").map_or(step.len(), |i| i + 1)];
    assert!(step.contains("timeout-minutes:"), "the Smoke test step needs a timeout-minutes");
}

// ---- The release gate: a release is main's commit, tagged for Cargo.toml's version, with green CI. ----

/// The jobs a job's `needs:` names (`needs: a` or `needs: [a, b]`).
fn needs_of(job: &str) -> Vec<String> {
    for l in job.lines() {
        if let Some(rest) = l.trim().strip_prefix("needs:") {
            return rest.trim().trim_matches(|c| c == '[' || c == ']').split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        }
    }
    Vec::new()
}

/// The names of a workflow's jobs, in order.
fn job_names(text: &str) -> Vec<String> {
    let jobs_at = text.lines().position(|l| l.trim_end() == "jobs:").expect("a jobs: block");
    text.lines()
        .skip(jobs_at + 1)
        .filter(|l| l.starts_with("  ") && !l.starts_with("   ") && l.trim_end().ends_with(':') && !l.trim_start().starts_with('#'))
        .map(|l| l.trim().trim_end_matches(':').to_string())
        .collect()
}

/// Whether `job` waits for `target`, directly or through the jobs it needs.
fn waits_for(text: &str, job: &str, target: &str) -> bool {
    let mut seen = vec![job.to_string()];
    let mut todo = vec![job.to_string()];
    while let Some(j) = todo.pop() {
        for n in needs_of(&job_text(text, &j).unwrap_or_default()) {
            if n == target {
                return true;
            }
            if !seen.contains(&n) {
                seen.push(n.clone());
                todo.push(n);
            }
        }
    }
    false
}

#[test]
fn the_needs_readers_read_needs() {
    let wf = "jobs:\n  a:\n    steps: []\n  b:\n    needs: a\n  c:\n    needs: [a, b]\n  d:\n    needs: c\n";
    assert_eq!(job_names(wf), ["a", "b", "c", "d"]);
    assert_eq!(needs_of(&job_text(wf, "a").unwrap()), Vec::<String>::new());
    assert_eq!(needs_of(&job_text(wf, "b").unwrap()), ["a"]);
    assert_eq!(needs_of(&job_text(wf, "c").unwrap()), ["a", "b"]);
    assert!(waits_for(wf, "d", "a"));
    assert!(!waits_for(wf, "a", "d"));
    assert!(!waits_for(wf, "b", "c"));
}

#[test]
fn every_release_job_waits_for_the_gate() {
    let wf = repo_file(".github/workflows/release.yml");
    assert!(job_text(&wf, "gate").is_some(), "release.yml has a `gate` job");
    for job in job_names(&wf) {
        if job != "gate" {
            assert!(waits_for(&wf, &job, "gate"), "the `{job}` job must wait for the gate");
        }
    }
    // The jobs that start the work and the one that publishes name it themselves.
    for job in ["agent", "sbom", "publish"] {
        assert!(needs_of(&job_text(&wf, job).unwrap()).contains(&"gate".to_string()), "`{job}` needs the gate directly");
    }
    assert!(needs_of(&job_text(&wf, "gate").unwrap()).is_empty(), "the gate is first");
}

#[test]
fn the_gate_checks_main_the_version_and_ci() {
    let wf = repo_file(".github/workflows/release.yml");
    let gate = job_text(&wf, "gate").expect("a gate job");
    assert!(gate.contains("git merge-base --is-ancestor"), "the commit must be reachable from main");
    assert!(gate.contains("origin/main"));
    assert!(gate.contains("fetch-depth: 0"), "the checkout has main's history");
    assert!(gate.contains("persist-credentials: false"));
    assert!(gate.contains("Cargo.toml") && gate.contains("TAG"), "the tag's version is Cargo.toml's");
    assert!(gate.contains("commits/$GITHUB_SHA/check-runs") || gate.contains("commits/${{ github.sha }}/check-runs"), "the check runs of that exact commit");
    assert!(gate.contains("${{ github.repository }}"));
    assert!(gate.contains("clippy coverage linux linux-size"), "the gate requires exactly the clippy, coverage, linux and linux-size checks");
    // A dry run reports and never fails; a real release fails.
    assert!(gate.contains("DRY_RUN"), "the gate reads the dry-run flag");
    assert!(gate.contains("would fail"), "a dry run prints what would fail");
    assert!(gate.contains("exit 1"), "a real release fails the job");
    assert!(!gate.contains("continue-on-error"), "the gate is not allowed to be skipped over");
    assert!(!gate.contains("gh release"), "the gate touches no release");
}

#[test]
fn the_gate_alone_reads_checks() {
    let wf = repo_file(".github/workflows/release.yml");
    let gate = job_text(&wf, "gate").expect("a gate job");
    assert!(gate.contains("checks: read"), "the gate reads check runs");
    assert!(gate.contains("contents: read"));
    assert!(!gate.contains(": write"), "the gate writes nothing");
    for job in job_names(&wf) {
        if job != "gate" {
            assert!(!job_text(&wf, &job).unwrap().contains("checks:"), "`{job}` has no checks permission");
        }
    }
    // The top-level default stays read-only (the other guard).
    assert!(!wf.contains("checks: write"));
}

#[test]
fn publish_waits_for_a_reviewed_release_environment() {
    let wf = repo_file(".github/workflows/release.yml");
    let publish = job_text(&wf, "publish").expect("a publish job");
    assert!(publish.lines().any(|l| l.split('#').next().unwrap().trim_end() == "    environment: release"), "publish runs in the `release` environment (required reviewers)");
    for job in job_names(&wf) {
        if job != "publish" {
            assert!(!job_text(&wf, &job).unwrap().contains("environment:"), "only publish uses an environment");
        }
    }
}

#[test]
fn every_release_archive_carries_the_licence_and_the_third_party_notices() {
    let wf = repo_file(".github/workflows/release.yml");
    // The notices are generated once, by a pinned cargo-about, and handed to every build leg.
    let notices = job_text(&wf, "notices").expect("release.yml has a `notices` job");
    assert!(notices.contains("cargo install --locked") && notices.contains("cargo-about@"), "a pinned, locked cargo-about");
    assert!(notices.contains("bench/ci/third-party-notices.sh"), "generated by the script");
    assert!(notices.contains("name: notices") && notices.contains("actions/upload-artifact@"), "and uploaded");
    let build = job_text(&wf, "build").expect("a build job");
    assert!(build.contains("notices"), "build waits for and downloads the notices");
    // The Archive step copies both files next to the binary, for the tar and the zip.
    let at = build.find("- name: Archive").expect("an Archive step");
    let archive = &build[at..];
    let archive = &archive[..archive.find("- uses:").unwrap_or(archive.len())];
    assert!(archive.contains("cp ../LICENSE") && archive.contains("THIRD-PARTY-NOTICES"), "Archive copies both files");
    assert!(archive.contains("tar -czf \"$name.tar.gz\" presto LICENSE THIRD-PARTY-NOTICES"), "the tar holds them");
    assert!(archive.contains("presto.exe LICENSE THIRD-PARTY-NOTICES"), "the zip holds them");
    // And the release-time check lists the archives and fails when either is missing.
    let script = repo_file("bench/ci/verify-release.sh");
    assert!(script.contains("== archive contents"), "verify-release.sh checks the archive contents");
    assert!(script.contains("tar -tzf") && script.contains("unzip -Z1"), "by listing tarballs and zips");
    assert!(script.contains("LICENSE") && script.contains("THIRD-PARTY-NOTICES"), "for both files");
}

#[test]
fn the_notices_generator_is_configured_like_cargo_deny() {
    let about = repo_file("about.toml");
    let deny = repo_file("deny.toml");
    for lic in ["MIT", "Apache-2.0", "Unicode-3.0", "BSD-3-Clause", "ISC"] {
        let quoted = format!("\"{lic}\"");
        assert!(about.contains(&quoted) && deny.contains(&quoted), "{lic} is accepted by both about.toml and deny.toml");
    }
    for target in ["x86_64-unknown-linux-musl", "aarch64-apple-darwin", "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"] {
        assert!(about.contains(target), "about.toml covers {target}");
    }
    // What no crate carries: QuickJS and the Datafaker word lists.
    let assets = repo_file("packaging/third-party-assets.md");
    assert!(assets.contains("Fabrice Bellard") && assets.contains("QuickJS"));
    assert!(assets.contains("Datafaker") && assets.contains("Apache License"));
    let script = repo_file("bench/ci/third-party-notices.sh");
    assert!(script.contains("cargo about generate --locked"), "generated from Cargo.lock");
    assert!(script.contains("packaging/third-party-assets.md") && script.contains("datafaker/LICENSE"));
}

#[test]
fn security_md_warns_that_mcp_and_do_run_host_code() {
    // The MCP `run` tool and `presto do` take flow YAML, and a flow can run host commands.
    let security = repo_file("SECURITY.md").replace("\r\n", "\n");
    for needle in ["MCP", "runShell", "runScript", "presto do", "prompt injection", "sandbox"] {
        assert!(security.contains(needle), "SECURITY.md says `{needle}` in its MCP section");
    }
    let cli = repo_file("docs/cli.md");
    assert!(cli.contains("SECURITY.md") && cli.contains("runShell"), "docs/cli.md points `presto mcp` at the warning");
}

#[test]
fn windows_unit_tests_run_on_every_change() {
    // Code under cfg(windows) (winstd's tests, for one) is compiled by no Linux job.
    let wf = repo_file(".github/workflows/ci.yml");
    let job = job_text(&wf, "windows").expect("ci.yml has a `windows` job");
    assert!(job.contains("runs-on: windows-latest"));
    assert!(job.contains("timeout-minutes:"), "a hung test cannot burn hours");
    assert!(job.contains("cargo test --locked --workspace --lib"), "the library tests, locked");
    assert!(job.contains("cargo test --locked -p presto --lib --bins"), "and the binary's, locked");
    assert!(job.contains("actions/setup-java@"), "build.rs needs a JDK for the agent");
    assert!(!job.contains(": write"), "it writes nothing");
    assert!(!job.contains("continue-on-error"), "a failure shows");
    for needs_a_device in ["PRESTO_WEB", "PRESTO_DEVICE", "VIRTUOSO_DEVICE", "--test device_"] {
        assert!(!job.contains(needs_a_device), "no device or browser here: {needs_a_device}");
    }
}

#[test]
fn the_windows_job_can_be_run_by_hand_against_another_ref() {
    let wf = repo_file(".github/workflows/ci.yml");
    assert!(wf.contains("workflow_dispatch:"));
    let job = job_text(&wf, "windows").expect("a `windows` job");
    assert!(job.contains("ref: ${{ inputs.ref }}"), "the checkout takes the ref input");
    for other in ["linux", "linux-size", "clippy"] {
        let j = job_text(&wf, other).unwrap();
        assert!(j.contains("github.event_name != 'workflow_dispatch'"), "{other} stays out of a by-hand Windows run");
    }
}

#[test]
fn the_fuzz_workflow_runs_weekly_by_hand_and_on_parser_changes_with_least_privilege() {
    let wf = repo_file(".github/workflows/fuzz.yml").replace("\r\n", "\n");
    assert!(wf.contains("schedule:") && wf.contains("workflow_dispatch:"), "weekly and by hand");
    let on_pr = wf.split("pull_request:").nth(1).expect("a pull_request trigger");
    let paths = on_pr.split("schedule:").next().unwrap();
    assert!(paths.contains("paths:"), "only for a change to a parser or the fuzz crate");
    for file in ["fuzz/**", "crates/presto/src/mcp.rs", "crates/presto/src/agent.rs", "crates/presto/src/android.rs"] {
        assert!(paths.contains(file), "{file} is a path of the pull request trigger");
    }
    assert!(!wf.contains("push:"), "nor on a push");
    assert!(wf.contains("\npermissions:\n  contents: read\n"), "read-only permissions");
    assert!(!wf.contains(": write"), "it writes nothing");
    assert!(!wf.contains("continue-on-error"), "a crash shows");
    let job = job_text(&wf, "fuzz").expect("a `fuzz` job");
    assert!(job.contains("timeout-minutes:"), "a hung run cannot burn hours");
    assert!(job.contains("toolchain: nightly"), "cargo-fuzz needs a nightly compiler");
    assert!(job.contains("-max_total_time="), "each target runs for a bounded time");
    assert!(job.contains("actions/upload-artifact@") && job.contains("fuzz/artifacts/"), "crashes are uploaded");
    for target in ["flow_yaml", "js_expressions", "websocket_frames", "http_response", "adb_wire_reply", "mcp_requests", "agent_frames", "agent_ready_line"] {
        assert!(job.contains(target), "{target} runs");
        assert!(repo_file(&format!("fuzz/fuzz_targets/{target}.rs")).contains("fuzz_target!"));
        assert!(repo_file("fuzz/Cargo.toml").contains(&format!("name = \"{target}\"")));
        let seeds = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds").join(target);
        assert!(std::fs::read_dir(&seeds).map(|d| d.count()).unwrap_or(0) >= 3, "{target} has seeds");
    }
}

#[test]
fn the_fuzz_crate_is_not_part_of_the_workspace() {
    let root = repo_file("Cargo.toml").replace("\r\n", "\n");
    assert!(root.contains("exclude = [\"fuzz\"]"), "the root workspace excludes fuzz");
    assert!(!root.lines().any(|l| l.starts_with("members") && l.contains("fuzz")), "and does not list it");
    let fuzz = repo_file("fuzz/Cargo.toml").replace("\r\n", "\n");
    assert!(fuzz.contains("\n[workspace]\n"), "the fuzz crate is a workspace of its own");
    assert!(fuzz.contains("cargo-fuzz = true"));
}

#[test]
fn a_workflow_that_builds_the_ios_fixture_app_generates_the_project_first() {
    // The fixture app's Info.plist is written by `xcodegen generate`, not committed: without it
    // the build fails ("Build input file cannot be found"), as the weekly oldest iOS leg did.
    let mut built = 0;
    for (name, text) in workflows() {
        let Some(build) = text.find("-scheme PrestoFixture") else { continue };
        built += 1;
        let generate = text.find("xcodegen generate");
        assert!(generate.is_some_and(|g| g < build), "{name} builds the fixture app without `xcodegen generate` before it");
    }
    assert!(built >= 2, "ios.yml and supported-versions.yml build the fixture app, found {built}");
}
