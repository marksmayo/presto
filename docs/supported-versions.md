# Supported versions

`docs/supported.toml` is the source of this table, and `crates/presto/tests/supported.rs` fails
when the two disagree or when a version here is not what the code or CI says.

- **Minimum** is what the code allows. "None stated" means no file in the repository sets a
  floor, so older versions may work but nothing says so.
- **Tested** is what CI runs. The oldest version of Android, iOS, Chrome and Firefox is run by
  `.github/workflows/supported-versions.yml` (weekly, on dispatch, and on Chrome alone when the
  manifest changes); the legs read their versions from the manifest's `oldest`.

| Platform | Minimum | Tested in CI | Where the minimum comes from |
|---|---|---|---|
| Android | 35 | 35, 36 | the oldest API level the agent's device tests passed on (below); `Main.java` still branches on `SDK_INT < 30`; the emulators run API 36, and API 35 weekly |
| iOS | 16.0 | 16.4, 26.2 | the agent's deployment target (`project.yml`, `project.pbxproj`); the simulator runs 26.2, and 16.4 weekly |
| Chrome | none stated | 130.0.6723.116, 159.0.8154.59 | Chrome for Testing 159 and the runner's stable Chrome; 130 weekly and when this manifest changes |
| Firefox | 158.0 | 158.0, 162.0 | WebDriver BiDi only; the oldest the device tests passed on (below); Firefox 162 has no BiDi touch override; 158 weekly |
| Safari | none stated | runner image | whichever Safari the macOS runner image carries, driven by safaridriver |
| Linux | none stated | ubuntu-latest | x86_64 static musl build: no glibc floor |
| macOS | none stated | macos-latest | arm64 only; no deployment target is set, so rustc's default applies (not verified) |
| Windows | none stated | windows-latest | x86_64; the minimum Windows version is not stated (not verified) |
| Linux (arm64) | none stated | ubuntu-24.04-arm | aarch64 static musl build, a plain release build (not the size-tuned x86_64 one); smoke test only |
| macOS (Intel) | none stated | macos-15-intel | x86_64; no deployment target is set (not verified); smoke test only |
| Windows (arm64) | none stated | windows-11-arm | aarch64, a native build; smoke test only |

How the minimums were found, by dispatching `supported-versions.yml` with a version per run:

- Android 30 fails the mock location (`cmd location providers` is unknown) and the settle that is
  told what comes next (it answers `events`, not `until`). 31, 33 and 34 fail the tap that settles
  at input focus (no focus event, so `focusMs` is negative); 31 failed it in two runs. 35 passed that
  test; one timing test of the other 30 failed in each of two runs (a different one each time), so those
  are shared-runner timing flakes, not a missing feature. 32 was not run.
- Firefox 128, 140 and 144 fail the two device_firefox tests (`emulation.setUserAgentOverride` is an
  unknown BiDi command); 153, 155 and 156 pass those but fail the camera permission test
  (`Browser.setPermission` camera is unsupported); 158 passes every test. 157 was not run.

Not tested: Android below 35, iOS 17 to 25, Chrome and Firefox between and below the two, older macOS and Windows,
and any device or browser flow run from the arm64 and Intel release builds.

"Smoke test only" means the release workflow builds the binary on that runner and runs
`presto --version`, `presto --help` and `presto doctor` (no device needed), and nothing else
runs on it: none of the flow, web or device tests do. The x86_64 Linux, macOS arm64 and
Windows x86_64 builds are the ones the rest of CI runs. Older versions and other platforms may
work.
