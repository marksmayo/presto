//! The platforms a release is built for, kept in step everywhere they are named: the release
//! workflow's matrix, `presto update`'s table (`presto::update::TARGETS`), install.sh, the
//! packaging templates and the docs. Each is read as text, so a target added to one and not the
//! others fails here.

use presto::update::{target_for, TARGETS};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
}

/// One leg of the release matrix: `{ os: ubuntu-latest, target: x86_64-unknown-linux-musl, kind: tar }`.
#[derive(Debug)]
struct Leg {
    os: String,
    target: String,
    kind: String,
}

fn matrix() -> Vec<Leg> {
    let field = |line: &str, key: &str| -> String {
        let after = line.split(&format!("{key}: ")).nth(1).unwrap_or_else(|| panic!("no `{key}` in {line}"));
        after.split([',', '}']).next().unwrap().trim().to_string()
    };
    read(".github/workflows/release.yml")
        .lines()
        .filter(|l| l.trim_start().starts_with("- { os:"))
        .map(|l| Leg { os: field(l, "os"), target: field(l, "target"), kind: field(l, "kind") })
        .collect()
}

fn archive(leg: &Leg) -> String {
    format!("presto-{}.{}", leg.target, if leg.kind == "zip" { "zip" } else { "tar.gz" })
}

#[test]
fn the_matrix_builds_six_platforms_on_the_runners_that_match() {
    let legs: Vec<(String, String)> = matrix().into_iter().map(|l| (l.target, l.os)).collect();
    let want = [
        ("x86_64-unknown-linux-musl", "ubuntu-latest"),
        ("aarch64-unknown-linux-musl", "ubuntu-24.04-arm"),
        ("aarch64-apple-darwin", "macos-latest"),
        ("x86_64-apple-darwin", "macos-15-intel"),
        ("x86_64-pc-windows-msvc", "windows-latest"),
        ("aarch64-pc-windows-msvc", "windows-11-arm"),
    ];
    let want: Vec<(String, String)> = want.iter().map(|(t, o)| (t.to_string(), o.to_string())).collect();
    assert_eq!(legs, want);
}

#[test]
fn windows_is_a_zip_and_everything_else_a_tarball() {
    for leg in matrix() {
        assert_eq!(leg.kind, if leg.target.contains("windows") { "zip" } else { "tar" }, "{leg:?}");
    }
}

#[test]
fn every_matrix_target_has_a_mapping_in_update_and_every_mapping_a_matrix_target() {
    let built: BTreeSet<String> = matrix().into_iter().map(|l| l.target).collect();
    let mapped: BTreeSet<String> = TARGETS.iter().map(|(_, _, t)| t.to_string()).collect();
    assert_eq!(built, mapped);
    for (os, arch, target) in TARGETS {
        assert_eq!(target_for(os, arch), Some(*target));
    }
}

#[test]
fn the_linux_x86_64_release_is_still_the_size_optimised_build_and_no_other_target_uses_it() {
    let yml = read(".github/workflows/release.yml");
    let calls: Vec<&str> = yml.lines().filter(|l| l.contains("build-linux.sh")).collect();
    // Named once as the build's command; the guard on its step names the one target.
    assert!(calls.iter().any(|l| l.trim_start().starts_with("sh bench/ci/build-linux.sh")), "{calls:?}");
    let step = yml.split("- name: Build (Linux x86_64)").nth(1).expect("the x86_64 Linux build step").split("- name:").next().unwrap();
    assert!(step.contains("if: matrix.target == 'x86_64-unknown-linux-musl'"), "{step}");
    assert!(step.contains("sh bench/ci/build-linux.sh dist/presto"), "{step}");
    // The other legs are plain release builds.
    let other = yml.split("- name: Build (Linux arm64)").nth(1).expect("the arm64 Linux build step").split("- name:").next().unwrap();
    assert!(other.contains("if: matrix.target == 'aarch64-unknown-linux-musl'") && !other.contains("build-linux.sh"), "{other}");
    assert!(other.contains("cargo build --locked --release -p presto --target aarch64-unknown-linux-musl"), "{other}");
    assert!(yml.contains("if: runner.os != 'Linux'"), "macOS and Windows stay a plain release build");
}

#[test]
fn every_leg_is_smoke_tested_and_its_size_recorded() {
    let yml = read(".github/workflows/release.yml");
    let smoke = yml.split("- name: Smoke test").nth(1).expect("a smoke test step").split("- name:").next().unwrap();
    assert!(smoke.contains("dist/presto --version") && smoke.contains("doctor"), "{smoke}");
    assert!(!smoke.contains("if:"), "the smoke test runs on every leg: {smoke}");
    let size = yml.split("- name: Size").nth(1).expect("a size step").split("- name:").next().unwrap();
    assert!(size.contains("GITHUB_STEP_SUMMARY") && size.contains("${{ matrix.target }}"), "{size}");
}

#[test]
fn the_smoke_test_proves_doctor_ran_its_adb_and_curl_checks() {
    // `doctor` prints one line per check, a tick or a cross; a bare `*curl*` match passed on any
    // text that mentioned curl (a crash message, say). Exit 0 or 1 is a normal answer, a signal
    // or a panic code is not.
    let yml = read(".github/workflows/release.yml");
    let smoke = yml.split("- name: Smoke test").nth(1).expect("a smoke test step").split("- name:").next().unwrap();
    assert!(!smoke.contains("*curl*"), "any text with `curl` in it passes: {smoke}");
    assert!(smoke.contains("status=$?") && smoke.contains("-gt 1"), "the exit code is checked: {smoke}");
    assert!(smoke.contains("for check in adb curl") && smoke.contains(r#"grep -Eq " $check[ :]""#), "both check lines are asserted: {smoke}");
}

#[test]
fn publish_waits_for_the_gate_the_builds_the_sbom_the_attestations_and_the_verify_of_the_artifacts() {
    let yml = read(".github/workflows/release.yml");
    let publish = yml.split("\n  publish:\n").nth(1).expect("a publish job");
    assert!(publish.contains("needs: [gate, build, sbom, attest, verify]"), "{publish}");
}

#[test]
fn the_gate_requires_every_check_that_branch_protection_does() {
    // main requires clippy, coverage, linux, linux-size and windows; a release commit needs the same.
    let yml = read(".github/workflows/release.yml");
    let gate = yml.split("\n  gate:\n").nth(1).expect("a gate job").split("\n  agent:\n").next().unwrap();
    assert!(gate.contains("for check in clippy coverage linux linux-size windows; do"), "{gate}");
}

#[test]
fn a_binary_without_the_android_agent_is_not_released() {
    // build.rs embeds an empty agent when no Android SDK is found, and the binary then refuses
    // every Android device; --version shows the hash of the empty file.
    let yml = read(".github/workflows/release.yml");
    let guard = yml.split("- name: The agent is embedded").nth(1).expect("a step that checks the agent").split("- name:").next().unwrap();
    assert!(guard.contains("cbf29ce484222325") && guard.contains("exit 1"), "{guard}");
}

#[test]
fn the_arm64_runners_take_the_android_agent_from_one_that_has_the_sdk() {
    // The arm64 runner images carry no Android SDK, so their binaries would embed no agent.
    let yml = read(".github/workflows/release.yml");
    let agent = yml.split("\n  agent:\n").nth(1).expect("an `agent` job").split("\n  build:\n").next().unwrap();
    assert!(agent.contains("runs-on: ubuntu-latest") && agent.contains("presto-agent.jar") && agent.contains("upload-artifact"), "{agent}");
    assert!(yml.contains("\n    needs: [agent, notices]\n"), "the build job waits for the agent (and the notices)");
    let used = yml.split("- name: The shared Android agent").nth(1).expect("a step that takes the shared agent").split("- name:").next().unwrap();
    assert!(used.contains("if: runner.arch == 'ARM64'") && used.contains("PRESTO_AGENT_JAR=") && used.contains("GITHUB_ENV"), "{used}");
}

#[test]
fn the_arm64_windows_leg_takes_the_shared_apk_not_only_the_jar() {
    // Windows builds embed a signed APK (cfg instrument), read from PRESTO_AGENT_APK; PRESTO_AGENT_JAR
    // is ignored there, so the windows-11-arm leg (no Android SDK) embedded an empty agent.
    let yml = read(".github/workflows/release.yml");
    let agent = yml.split("\n  agent:\n").nth(1).expect("an `agent` job").split("\n  build:\n").next().unwrap();
    assert!(agent.contains("PRESTO_BUILD_APK=1") && agent.contains("presto-agent.apk"), "the agent job builds the APK too: {agent}");
    let used = yml.split("- name: The shared Android agent").nth(1).expect("a step that takes the shared agent").split("- name:").next().unwrap();
    assert!(used.contains("PRESTO_AGENT_APK=") && used.contains("agent-jar/presto-agent.apk"), "{used}");
}

#[test]
fn install_sh_names_every_unix_target_and_sends_windows_to_the_zip() {
    let script = read("install.sh");
    for (_, _, target) in TARGETS {
        if target.contains("windows") {
            assert!(!script.contains(target), "install.sh serves tarballs only, not {target}");
        } else {
            assert!(script.contains(target), "install.sh has no {target}");
        }
    }
}

#[cfg(unix)]
mod shell {
    use super::*;
    use std::process::Command;

    /// Runs install.sh with a `uname` on PATH that answers `os` and `arch`, against an empty
    /// release folder, and returns what it said: the failed download names the archive it chose.
    fn chosen(os: &str, arch: &str, extra_bin: &[(&str, &str)]) -> String {
        let bin = tempfile::tempdir().unwrap();
        let stub = |name: &str, body: &str| {
            let p = bin.path().join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        stub("uname", &format!("case \"$1\" in -s) echo {os} ;; -m) echo {arch} ;; *) echo {os} ;; esac"));
        for (n, b) in extra_bin {
            stub(n, b);
        }
        let (base, into) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let o = Command::new("/bin/sh")
            .arg(root().join("install.sh"))
            .env("PATH", format!("{}:{}", bin.path().display(), std::env::var("PATH").unwrap()))
            .env("PRESTO_RELEASE_BASE", format!("file://{}", base.path().display()))
            .env("PRESTO_INSTALL_DIR", into.path())
            .env_remove("PRESTO_TARGET")
            .env_remove("PRESTO_UNAME_S")
            .env_remove("PRESTO_UNAME_M")
            .output()
            .unwrap();
        assert!(!o.status.success());
        String::from_utf8_lossy(&o.stderr).into_owned()
    }

    #[test]
    fn install_sh_picks_the_archive_for_each_machine_uname_describes() {
        let cases = [
            ("Linux", "x86_64", "x86_64-unknown-linux-musl"),
            ("Linux", "amd64", "x86_64-unknown-linux-musl"),
            ("Linux", "aarch64", "aarch64-unknown-linux-musl"),
            ("Linux", "arm64", "aarch64-unknown-linux-musl"),
            ("Darwin", "arm64", "aarch64-apple-darwin"),
            ("Darwin", "x86_64", "x86_64-apple-darwin"),
        ];
        for (os, arch, target) in cases {
            let said = chosen(os, arch, &[]);
            assert!(said.contains(&format!("presto-{target}.tar.gz")), "{os}/{arch}: {said}");
        }
    }

    #[test]
    fn an_intel_shell_on_an_apple_silicon_mac_gets_the_arm_build() {
        // Under Rosetta uname says x86_64 while the hardware is arm64 (sysctl hw.optional.arm64).
        let said = chosen("Darwin", "x86_64", &[("sysctl", "echo 1")]);
        assert!(said.contains("presto-aarch64-apple-darwin.tar.gz"), "{said}");
        let said = chosen("Darwin", "x86_64", &[("sysctl", "echo 0")]);
        assert!(said.contains("presto-x86_64-apple-darwin.tar.gz"), "{said}");
    }

    #[test]
    fn a_machine_with_no_release_is_refused_with_the_list_of_those_that_have_one() {
        let said = chosen("Linux", "riscv64", &[]);
        assert!(said.contains("no release for Linux on riscv64"), "{said}");
        for want in ["Linux x86_64 and arm64", "macOS arm64 and x86_64", ".zip"] {
            assert!(said.contains(want), "{want}: {said}");
        }
        assert!(chosen("FreeBSD", "x86_64", &[]).contains("no release for FreeBSD"));
    }
}

#[test]
fn the_packaging_templates_name_every_archive_the_release_makes() {
    let brew = read("packaging/homebrew/presto.rb");
    let winget = read("packaging/winget/presto.installer.yaml");
    for leg in matrix() {
        let name = archive(&leg);
        let (file, text) = if leg.kind == "zip" { ("winget installer", &winget) } else { ("homebrew formula", &brew) };
        assert!(text.contains(&name), "the {file} does not name {name}");
        // And the checksum placeholder for it, which packaging/render.sh fills from the release.
        let key = leg.target.to_uppercase().replace('-', "_");
        assert!(text.contains(&format!("@SHA256_{key}@")), "the {file} has no @SHA256_{key}@");
    }
}

#[test]
fn the_packaging_is_a_draft_with_a_note_on_who_publishes_it() {
    let readme = read("packaging/README.md");
    for want in ["tap", "microsoft/winget-pkgs", "not published", "render.sh"] {
        assert!(readme.contains(want), "packaging/README.md does not say `{want}`");
    }
    let render = read("packaging/render.sh");
    assert!(render.contains(".sha256") && render.contains("@VERSION@"), "render.sh fills the version and the checksums");
    for f in ["packaging/winget/presto.yaml", "packaging/winget/presto.locale.en-US.yaml"] {
        assert!(read(f).contains("PackageIdentifier: marksmayo.presto"), "{f}");
    }
}

#[test]
fn the_docs_name_every_target_and_say_which_are_only_smoke_tested() {
    let release = read("docs/release.md");
    for leg in matrix() {
        assert!(release.contains(&format!("`{}`", leg.target)), "docs/release.md does not name {}", leg.target);
        assert!(release.contains(&format!("`{}`", leg.os)), "docs/release.md does not name the runner {}", leg.os);
    }
    assert!(release.contains("smoke test"), "docs/release.md says nothing of the smoke test");
    let supported = read("docs/supported-versions.md");
    assert!(supported.contains("smoke test only"), "docs/supported-versions.md does not say which platforms are only smoke tested");
}

#[test]
fn getting_started_lists_every_release_target() {
    let doc = read("docs/getting-started.md").replace("\r\n", "\n").replace('\n', " ");
    for (_, _, target) in TARGETS {
        assert!(doc.contains(target), "docs/getting-started.md does not name the release target {target}");
    }
    assert!(!doc.contains("Apple silicon)**") && !doc.contains("are `x86_64-unknown-linux-musl`, `aarch64-apple-darwin` and"), "the install section still says three targets");
}

/// A release says what is in it: the version in Cargo.toml is the changelog's newest, dated.
#[test]
fn the_changelog_describes_the_version_to_be_released() {
    let log = read("CHANGELOG.md");
    let newest = log.lines().filter(|l| l.starts_with("## [")).find(|l| !l.starts_with("## [Unreleased]")).expect("a version");
    let date = newest.strip_prefix(&format!("## [{}] - ", env!("CARGO_PKG_VERSION"))).unwrap_or_else(|| panic!("the newest version in CHANGELOG.md is {newest:?}, Cargo.toml's {}", env!("CARGO_PKG_VERSION")));
    assert!(date.len() == 10 && date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }), "{newest:?}");
}

#[test]
fn the_tag_that_publishing_a_draft_makes_does_not_release_again() {
    // Publishing 0.2.0's draft made its tag, and the tag's push started the whole release over,
    // six builds and all, to fail at the end on a release that was there.
    let yml = read(".github/workflows/release.yml");
    let job = |name: &str| {
        let rest = yml.split(&format!("\n  {name}:\n")).nth(1).unwrap_or_else(|| panic!("a {name} job"));
        rest.lines().take_while(|l| l.is_empty() || l.starts_with("    ")).collect::<Vec<_>>().join("\n")
    };
    let gate = job("gate");
    assert!(gate.contains("repos/$GITHUB_REPOSITORY/releases/tags/$TAG") && gate.contains("already: ${{ steps.released.outputs.already }}"), "{gate}");
    // Only for a pushed tag: a rehearsal by hand may name a version that is out.
    assert!(gate.contains("if: github.event_name == 'push'"), "{gate}");
    // The jobs that start the work; what waits for them is skipped with them.
    for name in ["agent", "notices", "sbom"] {
        assert!(job(name).contains("    if: needs.gate.outputs.already != 'true'"), "{name}");
    }
    // `always()` or the like would run one all the same.
    assert!(!yml.contains("always()") && !yml.contains("!cancelled()"));
}
