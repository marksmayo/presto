# Packaging drafts

Templates for package managers, fed by a release's checksums. They are drafts: not published
anywhere, and nothing in CI publishes them. A maintainer does that, and it is the owner's call.

- `homebrew/presto.rb`: a formula for macOS and Linux, arm64 and Intel.
- `winget/`: the three manifests winget wants (version, default locale, installer) for the
  Windows `.zip` as a portable app, x64 and arm64.
- `render.sh`: `sh packaging/render.sh <version> [out-dir]` downloads each target's `.sha256`
  from the release `v<version>` and writes the finished files to `packaging/out/` (delete it
  after use; it is not ignored by git). It fails if a checksum is missing or a placeholder
  is left.

`crates/presto/tests/release_targets.rs` checks that the templates name every archive
`.github/workflows/release.yml` builds, so a new target must be added to them too.

## Publishing (by hand, after a release is public)

Homebrew: a tap is a separate repository named `homebrew-<name>` (for example
`marksmayo/homebrew-tap`) with the formula in `Formula/presto.rb`. Create the repository, run
`render.sh`, copy `out/homebrew/presto.rb` to `Formula/`, commit. Users then run
`brew install marksmayo/tap/presto`. Each release needs the formula updated.

winget: a pull request to `microsoft/winget-pkgs` adding `manifests/m/marksmayo/presto/<version>/`
with the three files from `out/winget/` (rename them `marksmayo.presto.yaml`,
`marksmayo.presto.locale.en-US.yaml` and `marksmayo.presto.installer.yaml`). Validate first with
`winget validate --manifest <folder>`, or submit with `wingetcreate`. The first submission is
reviewed by Microsoft's moderators.

Neither the tap repository nor the winget pull request exists yet.
