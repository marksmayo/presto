//! Guards on the workflows, the actions and the scripts they run, each for a kind of fault this
//! repo has had and fixed (the commit is named at each test): a step that did not parse, an input
//! nobody declared, a failure a pipe hid, a wait or a download with no end. The first run of a
//! workflow found them then; these find them before one.

use serde_norway::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The files under `dir` (its folders too) that end in one of `ends`, by their path from the root.
fn files(dir: &str, ends: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(root().join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}")) {
        let e = e.unwrap();
        let path = format!("{dir}/{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            if !path.ends_with("/node_modules") {
                found.extend(files(&path, ends));
            }
        } else if ends.iter().any(|x| path.ends_with(x)) {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn workflows() -> Vec<String> {
    let w = files(".github/workflows", &[".yml", ".yaml"]);
    assert!(w.len() >= 14, "the repo's workflows, found {}", w.len());
    w
}

fn actions() -> Vec<String> {
    let a = files(".github/actions", &["action.yml"]);
    assert!(a.len() >= 2, "the repo's actions, found {}", a.len());
    a
}

fn parsed(text: &str) -> Result<Value, String> {
    serde_norway::from_str(text).map_err(|e| e.to_string())
}

fn yaml(path: &str) -> Value {
    parsed(&read(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The jobs of a workflow, by name; an action's steps are one job, "action".
fn jobs(y: &Value) -> Vec<(String, Value)> {
    match y["jobs"].as_mapping() {
        Some(m) => m.iter().map(|(k, v)| (k.as_str().unwrap().to_string(), v.clone())).collect(),
        None => vec![("action".to_string(), y["runs"].clone())],
    }
}

fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

/// The names after `prefix` (`inputs.`, `needs.`...) in the expressions of `text`: what stands in
/// `${{ }}`, and the whole of an `if:`.
fn names_after(text: &str, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut expressions: Vec<&str> = text.split("${{").skip(1).map(|e| e.split("}}").next().unwrap()).collect();
    expressions.extend(text.lines().map(|l| l.trim_start().trim_start_matches("- ")).filter_map(|l| l.strip_prefix("if:")));
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    for e in expressions {
        for (at, _) in e.match_indices(prefix) {
            if e[..at].ends_with(|c: char| word(c) || c == '.') {
                continue;
            }
            let name: String = e[at + prefix.len()..].chars().take_while(|c| word(*c)).collect();
            if !name.is_empty() {
                found.insert(name);
            }
        }
    }
    found
}

/// What each expression of a workflow or an action reads that nothing there gives it.
fn unknown_names(text: &str) -> Vec<String> {
    let y = parsed(text).unwrap();
    let mut bad = Vec::new();
    let mut inputs = BTreeSet::new();
    for from in [&y["on"]["workflow_dispatch"]["inputs"], &y["on"]["workflow_call"]["inputs"], &y["inputs"]] {
        inputs.extend(from.as_mapping().into_iter().flatten().map(|(k, _)| k.as_str().unwrap().to_string()));
    }
    for prefix in ["inputs.", "github.event.inputs."] {
        bad.extend(names_after(text, prefix).difference(&inputs).map(|n| format!("the input `{n}` is not declared")));
    }
    for (name, job) in jobs(&y) {
        let text = serde_norway::to_string(&job).unwrap();
        let ids: BTreeSet<String> = steps(&job).iter().filter_map(|s| s["id"].as_str().map(String::from)).collect();
        bad.extend(names_after(&text, "steps.").difference(&ids).map(|n| format!("{name}: no step has the id `{n}`")));
        let needs: BTreeSet<String> = match &job["needs"] {
            Value::String(n) => [n.clone()].into(),
            n => n.as_sequence().into_iter().flatten().map(|n| n.as_str().unwrap().to_string()).collect(),
        };
        bad.extend(names_after(&text, "needs.").difference(&needs).map(|n| format!("{name}: does not wait for the job `{n}` it reads")));
    }
    bad
}

/// Every problem `check` finds in the files, each with its file's name.
fn problems(files: &[String], check: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    files.iter().flat_map(|f| check(&read(f)).into_iter().map(move |p| format!("{f}: {p}"))).collect()
}

/// A script's lines with none of its comments, a line that goes on (`\`) joined to its next.
fn lines(script: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for l in script.lines().map(str::trim) {
        if l.starts_with('#') {
            continue;
        }
        let (text, more) = match l.strip_suffix('\\') {
            Some(t) => (t.trim_end(), true),
            None => (l, false),
        };
        match out.last_mut() {
            Some(last) if open => *last = format!("{last} {text}"),
            _ => out.push(text.to_string()),
        }
        open = more;
    }
    out
}

/// The `run:` scripts of a workflow or an action that a POSIX shell runs: the step, and its shell.
fn run_blocks(y: &Value) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for (job, j) in jobs(y) {
        for (k, s) in steps(&j).iter().enumerate() {
            let shell = [&s["shell"], &j["defaults"]["run"]["shell"], &y["defaults"]["run"]["shell"]].into_iter().find_map(|v| v.as_str()).unwrap_or("").to_string();
            let windows = shell.is_empty() && serde_norway::to_string(&j["runs-on"]).unwrap().contains("windows");
            let named = s["name"].as_str().map_or(format!("step {}", k + 1), String::from);
            // The emulator action's script is a shell script too.
            for script in [&s["run"], &s["with"]["script"]].into_iter().filter_map(|v| v.as_str()) {
                if !windows && !matches!(shell.as_str(), "pwsh" | "powershell" | "cmd" | "python") {
                    found.push((format!("{job}, {named}"), shell.clone(), script.to_string()));
                }
            }
        }
    }
    found
}

/// Each script of a workflow, an action or a file: where it is, the shell named for it, its text.
fn scripts() -> Vec<(String, String, String)> {
    let mut all = Vec::new();
    for f in workflows().into_iter().chain(actions()) {
        all.extend(run_blocks(&yaml(&f)).into_iter().map(|(at, shell, text)| (format!("{f}: {at}"), shell, text)));
    }
    let mut files = files("bench", &[".sh"]);
    files.push("install.sh".to_string());
    all.extend(files.into_iter().map(|f| (f.clone(), "file".to_string(), read(&f))));
    assert!(all.len() > 100, "found {} scripts", all.len());
    all
}

// 03fac378: a colon in a retry action's `run: echo "...: ..."` ended the scalar, and every job that
// used the action failed. 91fb275d: a quoted program and its argument (`run: "$PWD/x" --version`).
#[test]
fn every_workflow_and_action_is_valid_yaml() {
    let all: Vec<String> = workflows().into_iter().chain(actions()).chain([".github/dependabot.yml".to_string()]).collect();
    let bad = problems(&all, |t| parsed(t).err().into_iter().collect());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(parsed("steps:\n  - run: echo \"::warning::it failed: trying again in 20 s\" && sleep 20\n").is_err());
    assert!(parsed("steps:\n  - run: \"$PWD/out-presto\" --version\n").is_err());
}

// 8f232cc8: a switch read `inputs.nav`, which the workflow did not declare: it was always empty, and
// the experiment it was for never ran.
#[test]
fn an_expression_reads_only_inputs_steps_and_jobs_that_are_there() {
    let all: Vec<String> = workflows().into_iter().chain(actions()).collect();
    let bad = problems(&all, unknown_names);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let w = "on:\n  workflow_dispatch:\n    inputs:\n      flows: {}\njobs:\n  a:\n    steps:\n      - id: one\n        run: echo ${{ inputs.flows }} ${{ steps.one.outputs.x }}\n";
    assert_eq!(unknown_names(w), Vec::<String>::new());
    assert_eq!(unknown_names(&w.replace("${{ inputs.flows }}", "${{ inputs.nav || 'x' }}")), ["the input `nav` is not declared"]);
    assert_eq!(unknown_names(&w.replace("steps.one.", "steps.two.")), ["a: no step has the id `two`"]);
    assert_eq!(unknown_names(&format!("{w}  b:\n    if: needs.a.result == 'success'\n    steps: []\n")), ["b: does not wait for the job `a` it reads"]);
}

// The scripts run on a runner first: one that does not parse is a red job an hour into a benchmark.
#[cfg(target_os = "linux")]
#[test]
fn every_script_parses() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let check = |script: &str| {
        let mut sh = Command::new("bash").arg("-n").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
        sh.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
        let o = sh.wait_with_output().unwrap();
        (!o.status.success()).then(|| String::from_utf8_lossy(&o.stderr).trim().to_string())
    };
    // An expression is text by the time the shell sees it.
    let filled = |s: &str| s.split("${{").enumerate().map(|(i, p)| if i == 0 { p.to_string() } else { format!("x{}", p.split_once("}}").unwrap().1) }).collect::<String>();
    let bad: Vec<String> = scripts().iter().filter_map(|(at, _, s)| check(&filled(s)).map(|e| format!("{at}: {e}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(check("if true; then echo ${{ a").is_some());
}

/// The lines of a script whose failure a pipe hides. A step's own shell is `bash -e`, with no
/// pipefail (`shell: bash` has it): `cargo test | tee log` passes whatever cargo says.
fn hidden_failures(shell: &str, script: &str) -> Vec<String> {
    if shell == "bash" || script.contains("pipefail") || script.contains("PIPESTATUS") {
        return Vec::new();
    }
    lines(script)
        .into_iter()
        .filter(|l| !l.contains("|| true"))
        .filter(|l| {
            let Some((before, after)) = l.rsplit_once(" | ") else { return false };
            let first = before.split("; ").last().unwrap().split_whitespace().next().unwrap_or("");
            (after.starts_with("tee ") || after.starts_with("tail ")) && !l.contains("$(") && !matches!(first, "echo" | "printf")
        })
        .collect()
}

// 474e42df: ffmpeg's install went through `| tail -5`, and one that had failed passed.
#[test]
fn no_pipe_hides_a_step_that_failed() {
    let bad: Vec<String> = scripts().iter().filter(|(_, shell, _)| shell != "file").flat_map(|(at, shell, s)| hidden_failures(shell, s).into_iter().map(move |l| format!("{at}: {l}"))).collect();
    assert!(bad.is_empty(), "add `set -o pipefail`:\n{}", bad.join("\n"));
    assert_eq!(hidden_failures("", "$apt install -y ffmpeg | tail -5").len(), 1);
    assert_eq!(hidden_failures("", "cargo test \\\n  2>&1 | tee log").len(), 1);
    assert!(hidden_failures("bash", "cargo test | tee log").is_empty());
    assert!(hidden_failures("", "set -o pipefail\ncargo test | tee log").is_empty());
    assert!(hidden_failures("", "echo \"a=b\" | tee -a \"$GITHUB_OUTPUT\"").is_empty());
}

/// The lines that wait for a device with no end.
fn endless_waits(script: &str) -> Vec<String> {
    let ends = |l: &str, call: &str| l.split(call).next().unwrap().trim_end().rsplit(' ').nth(1).is_some_and(|w| w == "timeout");
    lines(script).into_iter().filter(|l| ["adb wait-for-device", "adb logcat"].iter().any(|c| l.contains(c) && !ends(l, c))).collect()
}

// 5c61d1e0, 63382e90: with the emulator gone, `adb logcat -d` and `adb wait-for-device` wait for one
// for ever, and the job sat there to GitHub's limit.
#[test]
fn a_wait_for_a_device_ends() {
    let bad: Vec<String> = scripts().iter().flat_map(|(at, _, s)| endless_waits(s).into_iter().map(move |l| format!("{at}: {l}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(endless_waits("adb wait-for-device\nadb logcat -d > log").len(), 2);
    assert!(endless_waits("timeout 60 adb logcat -d > log\ntimeout 300 adb wait-for-device || exit 1").is_empty());
}

/// The downloads that are tried once.
fn single_tries(script: &str) -> Vec<String> {
    lines(script)
        .into_iter()
        .filter(|l| l.contains("https://") || l.contains("$@") || l.contains("$bucket"))
        .filter(|l| (l.contains("curl ") && !l.contains("--retry ")) || (l.contains("Invoke-WebRequest ") && !l.contains("-MaximumRetryCount ")))
        .collect()
}

// 588eb5fb, 70d9d9f8: GitHub's release downloads answer 504 on and off, and one failed a whole setup.
#[test]
fn a_download_in_ci_is_tried_again() {
    let mut all = scripts();
    all.retain(|(at, _, _)| at != "install.sh");
    all.extend(files("bench", &[".ps1"]).into_iter().map(|f| (f.clone(), String::new(), read(&f))));
    let bad: Vec<String> = all.iter().flat_map(|(at, _, s)| single_tries(s).into_iter().map(move |l| format!("{at}: {l}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(single_tries("curl -fsSL -o a https://x/y\nInvoke-WebRequest https://x/y -OutFile a").len(), 2);
    assert!(single_tries("curl -fsSL --retry 5 -o a https://x/y\nInvoke-WebRequest https://x/y -OutFile a -MaximumRetryCount 10").is_empty());
}

/// What is wrong with a script's apt installs: the package lists not refreshed first, or a mirror
/// that stops answering given apt's own 120 s, again and again.
fn apt_problems(script: &str) -> Vec<String> {
    let text = lines(script).join("\n");
    let Some(at) = ["apt-get install", "$apt install"].iter().filter_map(|i| text.find(i)).min() else { return Vec::new() };
    let mut bad = Vec::new();
    if !text[..at].contains(" update") {
        bad.push("installs before the package lists are refreshed".to_string());
    }
    if !text.contains("Acquire::http::Timeout=") || !text.contains("Acquire::Retries=") {
        bad.push("a mirror that stops answering is waited for".to_string());
    }
    bad
}

// 3010bd87: the image's own lists named packages the mirror had dropped. 474e42df: a mirror that
// stopped answering held the step for its whole 10 minutes, some days one run in ten.
#[test]
fn an_apt_install_refreshes_its_lists_and_gives_up_on_a_silent_mirror() {
    let bad: Vec<String> = scripts().iter().filter(|(_, shell, _)| shell != "file").flat_map(|(at, _, s)| apt_problems(s).into_iter().map(move |l| format!("{at}: {l}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(apt_problems("sudo apt-get install -y ffmpeg").len(), 2);
    assert_eq!(apt_problems("sudo apt-get -q update\nsudo apt-get install -y ffmpeg").len(), 1);
}

/// The tests a workflow names one by one: to leave out (`--skip x`), or to run once more (`known`).
fn tests_named(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text.split("--skip ").skip(1).map(|t| t.split_whitespace().next().unwrap().to_string()).collect();
    found.extend(text.split("known=\"").skip(1).flat_map(|t| t.split('"').next().unwrap().split_whitespace()).map(String::from));
    found
}

// 9485c7e2: the coverage run leaves out the tests instrumented code cannot pass, by name. Renamed,
// a test comes back into that run unseen, or its name stays there for nothing.
#[test]
fn a_test_a_workflow_names_is_there() {
    let code: String = files("crates", &[".rs"]).iter().map(|f| read(f)).collect();
    let gone = |text: &str| tests_named(text).into_iter().filter(|t| !code.contains(&format!("fn {}()", t.rsplit("::").next().unwrap()))).collect::<Vec<_>>();
    let bad = problems(&workflows(), gone);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(workflows().iter().filter(|f| !tests_named(&read(f)).is_empty()).count(), 2, "coverage's and the web tests'");
    assert_eq!(gone("cargo test -- --skip linux::no_such_test --skip x::a_test_a_workflow_names_is_there"), ["linux::no_such_test"]);
}

// a610b953: each push cancelled the run of the one before it, and Windows' cold build never ended.
#[test]
fn only_a_newer_push_to_a_pull_request_cancels_a_run() {
    let cancels = |t: &str| {
        let c = parsed(t).unwrap()["concurrency"].clone();
        let when = serde_norway::to_string(&c["cancel-in-progress"]).unwrap();
        // The iOS tests' pushes are to branches alone, and take turns by branch.
        let by_event = when.contains("github.event_name == 'pull_request'") || c["group"].as_str().is_some_and(|g| g.contains("github.event_name == 'push' && github.ref || github.run_id"));
        (when.trim() != "null" && when.trim() != "false" && !by_event).then(|| format!("cancels on {}", when.trim())).into_iter().collect::<Vec<_>>()
    };
    let bad = problems(&workflows(), cancels);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(cancels("concurrency:\n  group: web-${{ github.ref }}\n  cancel-in-progress: true\n").len(), 1);
}

// 3c66af7d and others: a step that never returned held its runner for GitHub's six hours.
#[test]
fn every_job_has_a_time_limit() {
    let bad = problems(&workflows(), |t| {
        jobs(&parsed(t).unwrap()).into_iter().filter(|(_, j)| j["uses"].is_null() && j["timeout-minutes"].is_null()).map(|(n, _)| format!("{n} has no timeout-minutes")).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ffed8c21: macOS's bash 3.2 calls an empty array unbound under `set -u`: a setup of presto alone,
// with nothing to start in the background, stopped there.
#[test]
fn a_script_macos_runs_expands_a_list_that_may_be_empty_only_when_it_is_set() {
    let unguarded = |s: &str| lines(s).into_iter().filter(|l| l.replace("[@]+\"${", "").split("\"${").skip(1).any(|e| e.split('}').next().unwrap().ends_with("[@]")) && !l.contains("[@]+")).collect::<Vec<_>>();
    for f in ["bench/ci/setup-macos.sh", "bench/ci/setup-web.sh"] {
        assert_eq!(unguarded(&read(f)), Vec::<String>::new(), "{f}");
    }
    assert_eq!(unguarded("for p in \"${pids[@]}\"; do wait \"$p\"; done").len(), 1);
    assert!(unguarded("for p in ${pids[@]+\"${pids[@]}\"}; do wait \"$p\"; done").is_empty());
}

// e4504686, 9ac3e34f: Appium moved to 4 twice while its driver, UiAutomator2 8.0.0, needs 3: every
// Linux setup failed.
#[test]
fn appium_stays_on_the_version_its_drivers_need_on_every_system() {
    let package: serde_json::Value = serde_json::from_str(&read("bench/appium/package.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&read("bench/appium/package-lock.json")).unwrap();
    let wanted = package["dependencies"]["appium"].as_str().unwrap();
    assert_eq!(lock["packages"]["node_modules/appium"]["version"], wanted);
    let drivers: BTreeSet<String> = ["setup-linux.sh", "setup-web.sh", "setup-windows.ps1"]
        .iter()
        .map(|f| read(&format!("bench/ci/{f}")).split("driver install uiautomator2@").nth(1).unwrap_or_else(|| panic!("{f} installs no driver")).split_whitespace().next().unwrap().to_string())
        .collect();
    assert_eq!(drivers.len(), 1, "one driver on every system: {drivers:?}");
    // Move both together: 8.x is Appium 3's.
    assert!(drivers.first().unwrap().starts_with("8.") && wanted.starts_with("3."), "UiAutomator2 {drivers:?} with Appium {wanted}");
    // 28bcb04f: a driver a cache restored could not find the Appium it imports: 150 runs failed.
    for f in ["android-bench.yml", "android-bench-windows.yml", "web-android-bench.yml"] {
        for (_, j) in jobs(&yaml(&format!(".github/workflows/{f}"))) {
            assert!(steps(&j).iter().all(|s| !s["with"]["path"].as_str().unwrap_or("").contains(".appium")), "{f} caches Appium's drivers");
        }
    }
}

// 4912c3da: a flow the generator writes had been changed by hand, and the generator's own tests, which
// say so, ran only when somebody ran them. The benchmark's scripts' tests run with the rest.
#[cfg(target_os = "linux")]
#[test]
fn the_benchmark_scripts_own_tests_pass() {
    for (program, args) in [("python3", &["-W", "ignore", "bench/ci/test_safari_ios_flows.py"][..]), ("node", &["--test", "bench/web/browser.test.mjs"])] {
        let o = std::process::Command::new(program).args(args).env("PYTHONDONTWRITEBYTECODE", "1").current_dir(root()).output().unwrap_or_else(|e| panic!("{program}: {e}"));
        assert!(o.status.success(), "{program} {args:?}:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
}

// 3b475a34: the prebuilt cargo-fuzz is a musl binary, and built for musl, where the sanitizers do not
// work. 7d9289c9: cargo-about has no program without its cli feature. 9b474e20: the `js` test binary
// was taken from a build output of the same name.
#[test]
fn a_tool_is_run_with_the_flag_it_does_nothing_without() {
    for f in workflows() {
        for (at, _, s) in run_blocks(&yaml(&f)) {
            for l in lines(&s) {
                let needs = |call: &str, flag: &str| assert!(!l.contains(call) || l.contains(flag), "{f}: {at}: `{call}` without `{flag}`: {l}");
                needs("cargo fuzz run", "--target x86_64-unknown-linux-gnu");
                needs("cargo install --locked cargo-about", "--features cli");
                needs(".executable != null", ".profile.test == true");
            }
        }
    }
}

// 48642a3d: the benches' harness, as a dev-dependency of presto, switched on regex's default features
// in every test build of it: the size test measured a binary 490 KB larger than the release.
#[test]
fn the_benches_harness_is_no_dependency_of_presto() {
    let manifest = read("crates/presto/Cargo.toml");
    for harness in ["divan", "criterion"] {
        assert!(!manifest.contains(harness), "{harness} belongs in crates/presto-benches");
    }
    assert!(read("crates/presto-benches/Cargo.toml").contains("divan"));
}

// 5c2d52cb: on Windows a text the binary embeds came out of Git with CRLF, and faker's lists with a
// carriage return on every name. 45888088: a fuzz seed's CRLFs, its bytes, went the other way.
#[test]
fn embedded_text_is_checked_out_with_lf_and_fuzz_seeds_as_they_are() {
    let attributes = read(".gitattributes");
    let build = read("crates/presto/build.rs");
    let embedded: Vec<&str> = ["web_screen.js", "web_tracker.js", "prelude.js", "datafaker/data.txt", "skill.md", "mcp_tools.json", "web_console.js"].into_iter().inspect(|n| assert!(build.contains(&format!("\"{n}\"")), "{n} is not embedded")).collect();
    for name in embedded {
        assert!(attributes.contains(&format!("crates/presto/src/{name} text eol=lf\n")), "{name}");
    }
    assert!(read("fuzz/.gitattributes").contains("/seeds/** -text"));
    // These two are whole answers off the wire: each header's line ends as HTTP has it.
    for seed in ["chunked", "length"] {
        assert!(read(&format!("fuzz/seeds/http_response/{seed}")).contains("\r\n\r\n"), "{seed}");
    }
}

#[test]
fn a_build_made_before_the_android_sdk_was_there_is_made_again_once_it_is() {
    // The agent embedded was the empty one until something else changed: the SDK found later
    // (ANDROID_HOME set) did not run build.rs again.
    let build = read("crates/presto/build.rs");
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        assert!(build.contains(&format!("cargo:rerun-if-env-changed={var}\"")), "{var}");
    }
}

#[test]
fn a_windows_tool_that_does_not_install_stops_the_setup() {
    // PowerShell goes on after a program that failed, $ErrorActionPreference or not: the tool was
    // then missing, and the benchmark recorded every scenario as one it fails.
    let script = read("bench/ci/setup-windows.ps1");
    let lines: Vec<&str> = script.lines().map(str::trim).filter(|l| !l.starts_with('#')).collect();
    let mut seen = 0;
    for (n, line) in lines.iter().enumerate() {
        if ["npm ci", "go build ", "npx "].iter().any(|p| line.contains(p)) {
            seen += 1;
            assert!(lines[n + 1].starts_with("if ($LASTEXITCODE -ne 0) { throw "), "no check after: {line}");
        }
    }
    assert_eq!(seen, 3);
}

#[test]
fn coverage_is_measured_on_a_build_that_is_not_optimised() {
    // Optimised, a function of a few lines is copied into each test program that calls it, and the
    // report keeps the count of the first program it meets: one that never calls it, and the lines
    // were missed though others ran them. Which was first changed with the version number, and the
    // figure by more than it stood above its floor.
    let wf = read(".github/workflows/coverage.yml");
    let runs: Vec<&str> = wf.lines().map(str::trim).filter(|l| !l.starts_with('#') && l.contains("cargo llvm-cov")).collect();
    assert!(runs.len() >= 7, "{runs:?}");
    for line in runs {
        assert!(!line.contains("--release") && !line.contains("--profile"), "{line}");
    }
}

#[test]
fn an_ffmpeg_install_has_time_for_a_slow_mirror() {
    // A mirror that sent 138 kB/s, and stopped for up to two minutes, had sent all but the last of
    // 82 packages when the step's 10 minutes were over (2 Jan 2027).
    let minutes = |line: &str| line.trim().strip_prefix("timeout-minutes: ").and_then(|m| m.parse::<u32>().ok());
    for name in ["web", "coverage", "supported-versions"] {
        let wf = read(&format!(".github/workflows/{name}.yml"));
        let (before, step) = wf.split_once("- name: ffmpeg").unwrap();
        let step = step.lines().find_map(minutes).unwrap();
        // The job's own limit is the nearest one above, less indented than a step's.
        let job = before.lines().rev().filter(|l| l.starts_with("    timeout-minutes")).find_map(minutes).unwrap();
        assert!(step >= 20, "{name}: {step}");
        assert!(job >= step + 20, "{name}: the job's {job} leave its tests too little after {step}");
    }
}
