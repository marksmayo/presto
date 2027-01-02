# Releasing presto

How a release is built and published, and the rules a change must keep so the next release can
be. Everything here is read from the files named; if one changes, update this page.

## Cutting a release

1. Set the workspace `version` in `Cargo.toml`, and give the changelog's unreleased entries that
   version and the date (`crates/presto/tests/release_targets.rs` fails until they agree).
2. Push a tag `v<version>` (for example `v0.1.0`). The `release` workflow
   (`.github/workflows/release.yml`) runs on any `v*` tag.
3. Or start the workflow by hand (`workflow_dispatch`) with the tag. By default that creates a
   draft release, so nothing is public until it is published. Untick `draft` to publish at once.
   Publishing the draft makes the tag, which starts the workflow once more: it sees the release is
   there and builds nothing.

A pushed tag is not a draft: `publish` makes the release public straight away. Only a manual run
can make a draft, so use one when you want to look at the archives first. Better still, rehearse
first (below).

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
  `presto doctor`, which needs no device: it may exit 0 or 1, but must print its `adb` and `curl`
  check lines);
- records the binary's size in the job summary;
- archives the binary with `LICENSE` and `THIRD-PARTY-NOTICES` and writes a SHA-256 checksum
  file next to it.

The arm64 Linux and Windows and the Intel macOS builds get that smoke test and nothing more;
`docs/supported-versions.md` says so.

`presto update` and `install.sh` pick the archive for the machine from the same list: the table
`TARGETS` in `crates/presto/src/update.rs`, and the `case` in `install.sh` (tarballs only;
Windows takes the `.zip`). `crates/presto/tests/release_targets.rs` fails when the matrix, that
table, `install.sh`, the packaging templates and these docs disagree.

The rest of the workflow, in order:

- `notices` installs `cargo-about` (a pinned version, `--locked`) and runs
  `bench/ci/third-party-notices.sh`: the licence text of every crate in `Cargo.lock` (configured
  by `about.toml`, which accepts the same licences as `deny.toml`), then QuickJS and the Datafaker
  licences (`packaging/third-party-assets.md`). `build` puts the file in every archive.
- `sbom` installs `cargo-cyclonedx` (a pinned version, `--locked`) and writes the SBOM:
  `presto-<version>.cdx.json`, a CycloneDX 1.5 list of every crate the `presto` binary is built
  from (taken from `Cargo.lock`), with its own `.sha256`.
- `attest` writes `SHA256SUMS`, one line for each archive and the SBOM, and attests every line
  with `actions/attest-build-provenance`. It is the only job that may ask for an identity token
  (`id-token: write`) and write attestations (`attestations: write`); the workflow's default
  permissions stay read-only.
- `publish` waits for `gate`, `build`, `sbom`, `attest` and `verify`, downloads everything, runs `gh release create` with the title `presto <version>`
  and generated notes, then downloads the release again and runs
  `bench/ci/verify-release.sh` on it (checksums, attestations, an `install.sh` install on the
  runner). It is the only job with `contents: write`.

A release therefore holds: six archives (each with a `.sha256`), `presto-<version>.cdx.json`
(with a `.sha256`), and `SHA256SUMS`, which lists the archives and the SBOM in one file. The
archives and their `.sha256` files are what `install.sh` and `presto update` fetch.

## Rehearsing a release (dry run)

Rehearse before the first real release, and after any change to the release workflow. Start the
workflow by hand (Actions, release, Run workflow) on the branch to test, with `dry_run` ticked
(the `tag` input is required but not used: give `v<version>`). A dry run builds every archive,
the SBOM and `SHA256SUMS`, and attests them, but the `publish` job is skipped: no release, draft or
otherwise, and no tag. The version check compares `presto --version` with `Cargo.toml`.

When it finishes, check the artifacts like a user would check a release:

```sh
mkdir rehearsal && gh run download <run id> --repo marksmayo/presto --dir rehearsal --pattern 'release-*' --merge-multiple
GH_TOKEN=$(gh auth token) sh bench/ci/verify-release.sh rehearsal
```

On Windows also unzip `presto-x86_64-pc-windows-msvc.zip` and run `presto.exe --version`
(the script checks checksums and attestations there, and skips the `install.sh` leg).
Attestations made by a dry run stay in GitHub's attestation store and in the public Sigstore
log; they name only the rehearsal's files.

## Verifying a release

Every archive and the SBOM carry a GitHub build-provenance attestation: a signed statement that
this repository's `release` workflow built that exact file from a given commit. With the GitHub
CLI:

```sh
gh release download v0.1.0 --repo marksmayo/presto --dir presto-release
cd presto-release
sha256sum -c SHA256SUMS                      # shasum -a 256 -c SHA256SUMS on macOS
gh attestation verify presto-x86_64-unknown-linux-musl.tar.gz --repo marksmayo/presto \
  --signer-workflow marksmayo/presto/.github/workflows/release.yml
```

`sha256sum -c SHA256SUMS` only shows the files agree with the list; the attestation is what ties
a file to the workflow and commit that built it, so verify it for anything you install by hand.
Run `bench/ci/verify-release.sh <folder>` to do all of it, including an `install.sh` install.
The SBOM (`presto-<version>.cdx.json`) is a standard CycloneDX file; feed it to any scanner that
reads one.

`presto update` and `install.sh` do not verify the attestation. They check the archive against
the `.sha256` beside it, which comes from the same release, so they detect a bad download but
not a bad release. (`presto update` has no way to run `gh attestation verify`: it needs only
`curl` and `tar` on the machine, and `gh` is not one of them. Checking a Sigstore bundle inside
the binary would add a verifier to it, and the Linux binary has a size budget.)

## Pulling a bad release

1. Stop new installs at once: edit the release on GitHub and mark it as a pre-release (or
   delete the release). GitHub's `releases/latest` answer, which both `presto update` and
   `install.sh` (`.../releases/latest/download/...`) use, skips pre-releases and drafts, so
   both go back to the previous release.
2. If the files themselves are dangerous, delete the assets or the whole release and its tag
   (`gh release delete <tag> --cleanup-tag --yes`). A deleted asset makes `presto update` fail
   with a download error and `install.sh` stop with `could not download`.
3. Say so: add a note to the release (or a security advisory, see `SECURITY.md`) naming the bad
   version and the fix.
4. Ship the fix as a new, higher version. `presto update` only moves forward (a release that is
   not newer than the installed version is "up to date"), so anyone already on the bad version
   is not downgraded and gets nothing until the fixed release exists.

What this cannot do: `presto update` has no list of versions to skip and no way to be told a
version is yanked, and `install.sh` with `PRESTO_VERSION=<bad version>` still installs it while
its assets exist (a pre-release is still downloadable by its tag). Only deleting the assets
stops that. Deleting a release does not delete its attestations from GitHub's store or the
Sigstore log; they stay valid statements that the workflow built those files.

## Platform signing: not done, needs a certificate

The archives are not signed with any platform certificate; none exists. Provenance attestations
are not a replacement for these, because the operating systems check these and not ours. What the
owner must supply:

- macOS: an Apple Developer ID Application certificate (Apple Developer Program membership), and
  an App Store Connect API key or Apple ID app-specific password for notarization. The release
  would then run `codesign --options runtime` on the binary and submit it with `xcrun notarytool`
  (a bare binary in a `.tar.gz` cannot be stapled; Gatekeeper checks notarization online).
- Windows: a code-signing certificate for Authenticode, ideally an EV certificate or a cloud
  signing service (Azure Trusted Signing or similar) so SmartScreen trusts it at once, with its
  credentials as repository secrets. The release would then run `signtool sign` on `presto.exe`
  before it is zipped.
- Linux needs nothing (no platform signature is checked).

Until then macOS may warn about an unidentified developer for a downloaded binary (`install.sh`
and `presto update` fetch with `curl`, which does not set the quarantine flag, so they are not
affected) and Windows SmartScreen may warn on the `.zip`'s `presto.exe`.

## Packaging (drafts)

`packaging/` holds a Homebrew formula template and winget manifests fed by a release's
checksums. They are not published anywhere; `packaging/README.md` says how a maintainer does it.

## The Linux size budget

The Linux release must stay at or under the budget in `crates/presto/tests/size.rs`
(`LINUX_BUDGET`; the current figure is in that file). The comment there gives the reason: the benchmark
reports this file's size as the install size, and gold is a size within 2% of uiautomator's
1,980,258 bytes (2,019,863). Since 27 December 2026 the budget is over that: the QuickJS with the
fixes of RUSTSEC-2026-0709 is about 51 KB larger, and the security fix was put before the medal. `docs/install-size-backlog.md` records the work that got the binary
there.

The test only runs when `PRESTO_SIZE_BIN` points at a build made by `bench/ci/build-linux.sh`
(a plain `cargo build` is larger on purpose), so run it on that build before a release:

```sh
PRESTO_SIZE_BIN=<path to the built binary> cargo test --release -p presto --test size
```

Make a change smaller before raising the budget. If no safe trim is left, the budget may rise a
little. A rise past the gold limit above needs the owner's approval, as the one of 27 December
2026 had. Merge `main` into a pull request before its final size check, because a size measured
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
- every `cargo install` is `--locked` and names an exact version;
- no workflow floats on `stable` Rust. The toolchain is pinned (the release workflow uses
  `dtolnay/rust-toolchain` at a pinned SHA with `toolchain: 1.100.1`).

Add a new workflow, or change an action, with these in mind. To move to a newer action, pin its
new commit SHA and update the version comment.
