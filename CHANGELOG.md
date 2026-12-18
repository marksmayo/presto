# Changelog

All notable changes to presto are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/) (while the major version is 0, any release may
change behaviour).

## [Unreleased]

### Added

- Contributor and project documents: security policy, contributing guide, code of conduct,
  issue and pull request templates, and a page of the command line's exit codes.
- Every release archive holds `LICENSE` and `THIRD-PARTY-NOTICES` (the licence of each crate the
  binary is built from, QuickJS and the Datafaker word lists) next to the binary; the release
  workflow and `verify-release.sh` fail when either is missing.
- A supply-chain check (cargo-deny and cargo-audit) and Dependabot updates for the Rust
  workspace and the GitHub Actions workflows.

### Security

- The Android agent's token is no longer in the agent's command line (where `ps` on the device
  showed it): the agent makes it and says it on its ready line, which only the host reads.

## [0.1.0] - 2026-12-15

The first release.

### Added

- `presto`, a Maestro-compatible end-to-end test runner for mobile apps and the web: it runs
  Maestro flow files (YAML) against Android devices and emulators, iOS simulators, and web
  pages in Chrome, Firefox and Safari.
- Commands: `test`, `lint`, `devices`, `mcp`, `screenshot`, `skills`, `doctor`, `update`,
  `session` (`start`, `log`, `save`, `clear`, `stop`) with `look` and `do`, `latency` and
  `hierarchy`.
- JavaScript in flows on an embedded QuickJS engine (`runScript`, `evalScript`, `${...}`,
  `assertTrue`, `when:`), with `http`, `faker` and CommonJS `require()`.
- Reports in JUnit, HTML, JSON and Allure formats.
- A small on-device agent for Android that reads the accessibility tree and injects input, and
  an XCUITest agent for iOS built on first use.
- Release archives for Linux (x86_64, musl), macOS (Apple silicon) and Windows (x86_64), each
  with a SHA-256 checksum, an `install.sh` that checks it, and `presto update`.
- `presto-bench`, a benchmark harness that runs the same flows with other tools and writes the
  results and medal tables reported in the README.
