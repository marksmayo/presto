# Releasing presto

How a release is built and published, and the rules a change must keep so the next release can
be. Everything here is read from the files named; if one changes, update this page.

## Cutting a release

1. Set the workspace `version` in `Cargo.toml`.
2. Push a tag `v<version>` (for example `v0.1.0`). The `release` workflow
   (`.github/workflows/release.yml`) runs on any `v*` tag.
3. Or start the workflow by hand (`workflow_dispatch`) with the tag. By default that creates a
   draft release, so nothing is public until it is published. Untick `draft` to publish at once.

A pushed tag is not a draft: `publish` makes the release public straight away. Only a manual run
can make a draft, so use one when you want to look at the archives first.

The `build` job builds natively on three runners and archives each binary:

| Runner           | Target                      | Archive  |
| ---------------- | --------------------------- | -------- |
| `ubuntu-latest`  | `x86_64-unknown-linux-musl` | `.tar.gz` |
| `macos-latest`   | `aarch64-apple-darwin`      | `.tar.gz` |
| `windows-latest` | `x86_64-pc-windows-msvc`    | `.zip`   |

Linux is built by `bench/ci/build-linux.sh`, the static build the benchmark measures. macOS and
Windows run `cargo build --locked --release -p presto`. Each job then checks that
`presto --version` says the version the tag names (a mismatch fails the job), archives the
binary, and writes a SHA-256 checksum file next to it.

The `publish` job downloads the three archives and runs `gh release create` with the title
`presto <version>` and generated notes. It is the only job with `contents: write`. The archives
and checksums are what `install.sh` and `presto update` fetch.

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
