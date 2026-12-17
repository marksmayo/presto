# Releasing presto

How a release is built and published, and the rules a change must keep so the next release can
be. Everything here is read from the files named; if one changes, update this page.

## Cutting a release

1. Set the workspace `version` in `Cargo.toml`.
2. Push a tag `v<version>` (for example `v0.1.0`). The `release` workflow
   (`.github/workflows/release.yml`) runs on any `v*` tag.
3. Or start the workflow by hand (`workflow_dispatch`) with the tag. By default that creates a
   draft release, so nothing is public until it is published. Untick `draft` to publish at once.

To try the build without releasing anything, start the workflow by hand with `dry_run` ticked: every
leg builds and is checked against the version in `Cargo.toml` (the tag is not used), its archive is
uploaded as a workflow artifact, and `publish` does not run, so no release or tag is made.

A pushed tag is not a draft: `publish` makes the release public straight away. Only a manual run
can make a draft, so use one when you want to look at the archives first.

The `build` job builds natively on six runners and archives each binary:

| Runner             | Target                        | Archive   |
| ------------------ | ----------------------------- | --------- |
| `ubuntu-latest`    | `x86_64-unknown-linux-musl`   | `.tar.gz` |
| `ubuntu-24.04-arm` | `aarch64-unknown-linux-musl`  | `.tar.gz` |
| `macos-latest`     | `aarch64-apple-darwin`        | `.tar.gz` |
| `macos-15-intel`   | `x86_64-apple-darwin`         | `.tar.gz` |
| `windows-latest`   | `x86_64-pc-windows-msvc`      | `.zip`    |
| `windows-11-arm`   | `aarch64-pc-windows-msvc`     | `.zip`    |

The arm64 Linux and Windows runners and the Intel macOS runner are GitHub's hosted runners, free
for a public repository (labels from the `actions/runner-images` list). `macos-15-intel` is the
last Intel macOS image GitHub offers; when it is retired, drop that leg and its row in
`docs/supported-versions.md` (or cross-build `x86_64-apple-darwin` from `macos-latest`).

The x86_64 Linux build is made by `bench/ci/build-linux.sh`, the static build the benchmark
measures (the size budget below applies to it alone). Every other target runs
`cargo build --locked --release -p presto` (Linux arm64 with `--target aarch64-unknown-linux-musl`
and `musl-gcc`, a static binary like the x86_64 one). Each job then:

- checks that `presto --version` says the version the tag names (a mismatch fails the job);
- checks that the Android agent is embedded: `build.rs` embeds an empty one when the runner has
  no Android SDK, and such a binary would refuse every Android device, so the job fails;
- runs a smoke test on the runner that built it (`presto --version`, `presto --help` and
  `presto doctor`, which needs no device and must run its checks);
- records the binary's size in the job summary;
- archives the binary and writes a SHA-256 checksum file next to it.

The arm64 Linux and Windows and the Intel macOS builds get that smoke test and nothing more;
`docs/supported-versions.md` says so.

`presto update` and `install.sh` pick the archive for the machine from the same list: the table
`TARGETS` in `crates/presto/src/update.rs`, and the `case` in `install.sh` (tarballs only;
Windows takes the `.zip`). `crates/presto/tests/release_targets.rs` fails when the matrix, that
table, `install.sh`, the packaging templates and these docs disagree.

The `publish` job downloads the six archives and runs `gh release create` with the title
`presto <version>` and generated notes. It is the only job with `contents: write`. The archives
and checksums are what `install.sh` and `presto update` fetch.

## Packaging (drafts)

`packaging/` holds a Homebrew formula template and winget manifests fed by a release's
checksums. They are not published anywhere; `packaging/README.md` says how a maintainer does it.

## The Linux size budget

The Linux release must stay at or under the budget in `crates/presto/tests/size.rs`
(`LINUX_BUDGET`; the current figure is in that file). The comment there gives the reason: the benchmark
reports this file's size as the install size, and the budget is the largest size that still
earns gold, which is within 2% of uiautomator's 1,980,258 bytes (2,019,863). Going over it loses
the install-size medal. `docs/install-size-backlog.md` records the work that got the binary
there.

The test only runs when `PRESTO_SIZE_BIN` points at a build made by `bench/ci/build-linux.sh`
(a plain `cargo build` is larger on purpose), so run it on that build before a release:

```sh
PRESTO_SIZE_BIN=<path to the built binary> cargo test --release -p presto --test size
```

Make a change smaller before raising the budget. If no safe trim is left, the budget may rise a
little, but never past the gold limit above (2,019,863 bytes): over that the install-size gold is
lost. Merge `main` into a pull request before its final size check, because a size measured
before another change landed does not include that change.

## Tests and coverage

From `CLAUDE.md`:

- Every change is test first: a test that fails for the right reason, then the code that makes
  it pass.
- The target is 95% of the repo's source lines. The lines a pull request adds or changes must be
  at least 95% covered; the `coverage` workflow checks this with diff-cover on every pull
  request.
- The repo's line coverage must never fall below the figure in `.github/coverage-floor`. When a
  change raises coverage, raise the floor to the new figure (one decimal place, rounded down) in
  the same pull request. Never lower it.
- Coverage is measured on Linux and counts the workspace's tests and the real-Chrome web tests
  (`PRESTO_WEB=1`). Android and iOS device tests need a device and are not counted.

## Supply-chain rules for workflows

`crates/presto/tests/workflows.rs` reads every file in `.github/workflows` and fails the test
suite unless:

- each workflow has a workflow-level `permissions:` block that grants no write access. A job
  that needs more declares it itself, as `publish` does with `contents: write`;
- every `uses:` of an action is pinned to a full commit SHA (a trailing `# v7` style comment
  names the version). Local actions (`./.github/actions/...`) are exempt;
- every `cargo build`, `test`, `clippy` and `llvm-cov` run passes `--locked`;
- no workflow floats on `stable` Rust. The toolchain is pinned (the release workflow uses
  `dtolnay/rust-toolchain` at a pinned SHA with `toolchain: 1.100.1`).

Add a new workflow, or change an action, with these in mind. To move to a newer action, pin its
new commit SHA and update the version comment.
