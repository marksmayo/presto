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
