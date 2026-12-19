# Contributing

Thank you for helping. This page is how to build, test and send a change.

## Build

You need Rust (CI pins 1.100.1), a JDK (17+) and the Android SDK (`ANDROID_HOME`, with a platform and
build-tools). Then:

```sh
cargo build --release          # target/release/presto, with the Android agent embedded
```

Without a JDK or SDK the binary builds without the agent and refuses Android devices.
`PRESTO_AGENT_JAR=<path>` embeds an agent built elsewhere. For iOS you need a Mac with Xcode;
the first `--platform ios` run builds the iOS agent. See the README's "Building" section.

## Tests

Every change is test first: write a test that fails for the right reason, then the code that
makes it pass. Most tests need no device (the runner runs against a scripted `FakeDevice`).

```sh
cargo test --workspace                                                  # no device needed
PRESTO_DEVICE=emulator-5554 cargo test -p presto -- --test-threads=1    # also on an Android device or emulator
PRESTO_IOS_DEVICE=<udid> cargo test -p presto --test device_ios --test ios_flows -- --test-threads=1
PRESTO_WEB=1 cargo test -p presto --test device_web -- --test-threads=1 # real Chrome
```

Tests that need a device pass trivially unless the variable above names one:
`PRESTO_DEVICE` (Android), `PRESTO_IOS_DEVICE` (an iOS simulator's UDID), `PRESTO_WEB` (Chrome
on this machine; `PRESTO_WEB_BROWSER=firefox` for Firefox). `PRESTO_DEBUG=1` traces every
agent call with its time. Lints are `cargo clippy` (CI runs it on a pinned Rust).

## Coverage

The goal is 95% of the repo's source lines.

- The lines a pull request adds or changes must be at least 95% covered. The `coverage`
  workflow checks this with diff-cover.
- The repo's line coverage must not fall below the figure in `.github/coverage-floor`. When a
  change raises coverage, raise the floor to the new figure (one decimal place, rounded down)
  in the same pull request. Never lower it.

Coverage is measured on Linux and counts the workspace's tests and the real-Chrome web tests.
The Android and iOS device tests need a device, so they are not counted; the parts of that code
that can run without one still need unit tests. Measure locally with:

```sh
cargo llvm-cov --workspace
PRESTO_WEB=1 cargo llvm-cov -p presto --test device_web
```

## Fuzzing

The parsers of untrusted input have fuzz targets, run weekly in CI: see [docs/fuzzing.md](docs/fuzzing.md).

## The benchmark is separate

`crates/presto-bench` and `bench/` compare presto with other tools and produce the README's
medal tables from GitHub Actions runs. They are not part of what ships in the `presto` binary.
A claim that something is faster, smaller or lighter should be backed by a measurement (see
[docs/benchmark.md](docs/benchmark.md)); the benchmark workflows are started by hand, and the
README tables are rebuilt from their results by the maintainers.

## Sending a change

- Open a pull request against `main`. Keep it to one change.
- Use the pull request template's checklist.
- Report a security problem privately, not as an issue: see [SECURITY.md](SECURITY.md).
- By contributing you agree that your contribution is licensed under the project's MIT license.
- Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
