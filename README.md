# Presto

[![CI](https://github.com/marksmayo/presto/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/marksmayo/presto/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2021-orange.svg?logo=rust)](https://www.rust-lang.org)
[![Platforms](https://img.shields.io/badge/platforms-Android%20%7C%20iOS%20%7C%20Web-lightgrey.svg)](#benchmark)
[![Maestro compatible](https://img.shields.io/badge/flows-Maestro%20compatible-6f42c1.svg)](https://github.com/mobile-dev-inc/maestro)
[![CodSpeed](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://app.codspeed.io/marksmayo/presto?utm_source=badge)

A 2.2 MB, Maestro-compatible end-to-end test runner for Android, iOS, and Chrome, written in Rust.
One binary with its device agents built in—waiting for the app to settle instead of sleeping on the
clock, and reading the accessibility/DOM tree without screenshots.

### At a glance (Android on Linux CI, median of 5 runs)

| Metric | Maestro (JVM) | maestro-runner (Go) | speedrun | **Presto (Rust)** |
|---|---:|---:|---:|---:|
| **Install size** | 361.5 MB | 49.5 MB | 3.7 MB | **2.2 MB** |
| **One-command flow (connect + run)** | 13.54 s | 3.47 s | 1.32 s | **0.47 s** |
| **Core suite (sum of medians)** | 198.01 s | 100.00 s | 43.10 s | **38.80 s** |
| **Peak host memory** | 654.6 MB | 26.9 MB | 5.8 MB | **4.6 MB** |
| **App flows passed** | 60% | 40% | 95% | **100%** |

*(Full methodology, Windows/macOS runners, and 186 individual scenario metrics in [Benchmark](#benchmark).)*

```yaml
appId: com.example.app
---
- launchApp
- tapOn: "Sign in"
- inputText: "user@example.com"
- tapOn: "Continue"
- assertVisible: "Welcome"
```

```sh
presto test flows/                                   # a folder, as `maestro test` takes it
presto test login.yaml -e PASSWORD=secret --format junit --output report.xml
presto --device emulator-5554,emulator-5556 test flows/ --shard-split 2
presto lint flows/                                   # check flows without a device
presto hierarchy                                     # what is on screen now
presto test flows/ --app-file app.apk --video --format allure
presto test flows/ --continuous                      # run again on every change
presto --auto-start-emulator test flows/             # boot an AVD when nothing is connected
presto --platform web test web-flows/                # a headless Chrome (url: in the flow)
presto --platform web --emulate pixel-7 test web-flows/  # the same, as a phone (size, touch, UA)
presto --platform web --device firefox --emulate pixel-7 test web-flows/  # Firefox as the phone
presto --platform web --device android test web-flows/  # Chrome on an Android device, over adb
presto session start --app com.example.app           # drive an app a command at a time:
presto do launchApp 'tapOn: Sign in' && presto look  #   run commands, read the screen
presto session save flows/sign-in.yaml               #   the commands that passed, as a flow
presto doctor | presto latency | presto skills       # toolchain check, agent round trips, AI skill
```

## What it supports

The Maestro flow format: every command a Maestro Android flow uses (taps, text, swipes,
scrolling, assertions, app control, links, keys, clipboard, screenshots and visual assertions,
recordings, location and travel, orientation, permissions, media, airplane and dark mode,
`runFlow` (with maestro-runner's `else`), `repeat`, `retry`, scripts) plus maestro-runner's
`wait`, `runShell`, `dragAndDrop`, `openNotifications`, `acceptAlert` and `dismissAlert`; every
selector (text and id regexes with the full syntax, index, states, relative positions,
hierarchy, size, traits), `${...}` JavaScript expressions on QuickJS with `http` (multipart
forms too), `faker` and `require()`, `config.yaml` with globs, tags and execution order, hooks,
JUnit / HTML / JSON / Allure reports, videos, variable values masked in reports, sharding across
devices, and a restart of the device agent if it dies mid-run. `bench/features.json` lists every feature, against maestro-runner and
speedrun, with the reason behind each partial or missing one.

Android devices and emulators, iOS simulators (`--platform ios`, on a Mac with Xcode; not real
iPhones yet), and web pages in Chrome (`--platform web`, headless unless `--headed`). Runs on Windows (natively), Linux and macOS. On iOS, what a simulator does not
have is not supported, as in Maestro: airplane mode, the Back key, the volume keys; the camera and
notification permissions are the app's to ask for (simctl cannot set them).

On the web a flow names its page with `url:` where a phone flow has `appId:`, and selectors match
as in Maestro's web mode: `id` is the element's `id`, else its `data-testid`; text is the
element's own text (text inside an inline tag is that tag's), a field's value or its placeholder.
`launchApp` opens the page in a fresh tab (`clearState` first forgets the site's cookies and
storage), a swipe is the mouse wheel, `dragAndDrop` a mouse drag (HTML5 drag and drop too), and
the browser's dialogs, the tabs a page opens, frames (from another origin too) and open shadow
roots are on the screen like the rest. `setLocation`, `setPermissions`, dark mode, airplane mode
(offline), `setOrientation` (the viewport turned) and screenshots work; a recording needs ffmpeg
on the PATH. `--device` is `chrome`, a browser's path, or `ws://...` to drive one already
running. What a page has no use for (the volume keys, notifications, media) is not supported.

## Documentation

- [Getting started](docs/getting-started.md): install, a first flow on each platform.
- [Command line](docs/cli.md): every command, option and exit code.
- [Flow syntax](docs/flow-syntax.md): commands, selectors, variables and JavaScript, `config.yaml`.
- [Maestro compatibility](docs/maestro-compatibility.md): what runs, what differs, what does not.
- [Troubleshooting](docs/troubleshooting.md): the error messages and what to do about them.
- [Architecture](docs/architecture.md): how the agents, the host and the web drivers fit together.
- [How the benchmark scores tools](docs/benchmark-methodology.md): the medal rule, which batch is scored, what the tables leave out, and how to rerun it.

## How it works

- `agent/android` — a small Java agent (no Gradle: `javac` + `d8`, built by `build.rs` and
  embedded in the binary). It runs as the shell user through `app_process`, reads every
  window's accessibility tree through a hidden `UiAutomation`, injects input straight into the
  input manager, runs device commands without an adb round trip, and tells when the UI has
  settled (accessibility events going quiet, a main-thread idle probe, and a stable-tree
  check for screens that never stop animating). It speaks length-prefixed JSON over one TCP
  connection through `adb forward`, after a per-run token.
- `agent/ios` — the iOS agent: an XCUITest bundle (Swift) that the binary carries as source and
  builds for the simulator on first use. It serves the same protocol as the Android agent on
  the simulator's (shared) network, sends the screen in the same node format, and answers taps,
  drags, keys and text through XCUITest; the host does the rest with `xcrun simctl` (links,
  location, permissions, media, dark mode, video, clipboard, keychain).
- The web has no agent: Presto drives Chrome over its DevTools Protocol, on a WebSocket client
  of its own (`websocket`, `chrome`). The screen is one script run in the page (`web_screen.js`);
  a settle waits on a second, installed before each page's own scripts (`web_tracker.js`), that
  knows the last DOM change, the requests in flight, the short timers and the animations running.
- `crates/presto` — the host: flow parser (`flow`), selector matching (`select`), the runner
  (`runner`, against a `Device` trait), the Android device (`android`, `android_device`), the
  iOS simulator (`ios`), the web (`web`),
  JavaScript (`js`), suites (`workspace`), reports (`report`) and the CLI (`main`).
- `crates/presto-bench` — the benchmark harness and the HTML medal report.

## Building

You need Rust, a JDK (17+) and the Android SDK (`ANDROID_HOME`, with a platform and
build-tools). Then:

```sh
cargo build --release          # target/release/presto, agent included
```

Without a JDK or SDK the binary builds with no agent and refuses Android devices.
`PRESTO_AGENT_JAR=<path>` embeds an agent built elsewhere (cross builds).

For iOS, nothing more at build time: on a Mac with Xcode, the first `--platform ios` run
builds the iOS agent for the simulator (about a minute) into `~/Library/Caches/presto` and
keeps it until the agent changes. `PRESTO_IOS_AGENT=<path>` uses one built elsewhere (its
`.xctestrun`). The agent's Xcode project is generated from `agent/ios/project.yml` with
XcodeGen and committed; CI checks the two match.

## Tests

Every feature was built test first (red, then green). Most tests need no device: the runner
runs against a scripted `FakeDevice` (`crates/presto/src/testing.rs`), the parser and
selectors against literals. Tests that need a real device or emulator pass trivially unless
`PRESTO_DEVICE` names one:

```sh
cargo test --workspace                                            # no device needed
PRESTO_DEVICE=emulator-5554 cargo test -p presto -- --test-threads=1   # also on a device
```

The iOS tests need a booted simulator with the fixture app (`agent/ios/Fixture`) installed:
`PRESTO_IOS_DEVICE=<udid> cargo test -p presto --test device_ios --test ios_flows --
--test-threads=1`. GitHub Actions runs them on a macOS runner for every push
(`.github/workflows/ios.yml`): it boots a simulator, builds the fixture app, and lets Presto
build its agent as it would on any Mac.

`PRESTO_DEBUG=1` traces every agent call with its time.

The host-side hot paths (flow parsing, screen replies, selectors, `${...}` expansion, PNG
decode/compare) have micro-benchmarks in `crates/presto-benches/benches/core.rs`, tracked on every
push and pull request by [CodSpeed](https://app.codspeed.io/marksmayo/presto)
(`.github/workflows/codspeed.yml`):

```sh
cargo bench -p presto --bench core
```

## Benchmark

`presto-bench` runs the same flows with each tool — Presto, maestro-runner, speedrun,
Maestro, Appium, Tester Army's e2e and Software Mansion's Argent — resets the device before
every run, and writes a results file; `presto-bench report` turns it into a self-contained
HTML page with the medal tables. Three sets of flows: `bench/flows` against Android's Settings
app, speedrun's own benchmark app, and Tester Army's mobile benchmark app (`bench/tam-flows`).
See [docs/benchmark.md](docs/benchmark.md) for the metrics and how to run it, and
[docs/benchmark-methodology.md](docs/benchmark-methodology.md) for how the scores are computed.

```sh
cargo build --release -p presto -p presto-bench
target/release/presto-bench run --iterations 5 --out bench/results/results.json
target/release/presto-bench report bench/results/results.json --out report/index.html
```

The results below (between the `benchmark` markers) come from GitHub Actions runs, one field per
platform and host, every tool measured together on the same device: `presto-bench readme
--field <name>=<results.json>... --charts docs/bench` writes them and their charts. A metric is
a medal event of its own in each field, so a tool that wins on one platform and loses on another
shows it.

### Latest results

Medals are awarded within 2% of the leader. Every tool, Presto included, is scored on its best batch: see [the methodology](docs/benchmark-methodology.md#which-batch-is-scored). Events Presto does not win, and how to recount them, are in [what the tables do not show](docs/benchmark-methodology.md#what-the-tables-do-not-show).

<!-- benchmark:start -->
Each of the 182 performance events and 53 features is a medal event. A performance metric is an event of its own on each platform and host (Android (Linux runner), Android (Windows runner), iOS (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Overall**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 216 | 9 | 1 | 226 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 36 | 26 | 42 | 104 |
| [speedrun](https://github.com/hubastard/speedrun) | 32 | 78 | 14 | 124 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 24 | 4 | 8 | 36 |
| [argent](https://github.com/software-mansion/argent) | 4 | 27 | 29 | 60 |
| uiautomator | 3 | 10 | 32 | 45 |
| [e2e](https://github.com/tester-army/e2e) | 3 | 8 | 37 | 48 |
| [appium](https://github.com/appium/appium) | 2 | 2 | 13 | 17 |

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 170 | 9 | 1 | 180 |
| [speedrun](https://github.com/hubastard/speedrun) | 12 | 77 | 12 | 101 |
| [argent](https://github.com/software-mansion/argent) | 4 | 27 | 29 | 60 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 3 | 25 | 39 | 67 |
| uiautomator | 3 | 10 | 32 | 45 |
| [e2e](https://github.com/tester-army/e2e) | 3 | 8 | 37 | 48 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 3 | 1 | 4 | 8 |
| [appium](https://github.com/appium/appium) | 2 | 2 | 13 | 17 |

### Android (Linux runner)

![Android (Linux runner)](docs/bench/android-linux-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub ubuntu-latest runner (4 vCPU, 16 GB), Android emulator on KVM.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 60 | 0 | 1 | 61 |
| uiautomator | 3 | 10 | 32 | 45 |
| [speedrun](https://github.com/hubastard/speedrun) | 2 | 47 | 8 | 57 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 11 | 13 |
| [argent](https://github.com/software-mansion/argent) | 2 | 0 | 2 | 4 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 2 | 0 | 0 | 2 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 0 | 7 | 8 |
| [appium](https://github.com/appium/appium) | 0 | 0 | 1 | 1 |

![Android (Linux runner): every scenario](docs/bench/android-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | speedrun | presto | maestro | appium | uiautomator | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | 49.5 MB | 3.7 MB | **2.0 MB** | 396.3 MB | 147.7 MB | **2.0 MB** | 42.8 MB | 244.2 MB |
| CLI start (--version) | 7 ms | 2 ms | **1 ms** | 1826 ms | 547 ms | 35 ms | 35 ms | 39 ms |
| Invalid flow reported | 13 ms | 2 ms | **2 ms** | 3357 ms | — | — | — | 1257 ms |
| One-command flow (connect + run) | 3.13 s | 1.21 s | **0.57 s** | 17.14 s | 12.46 s | 1.87 s | 9.33 s | 2.36 s |
| App launch | 7.46 s | 2.48 s | **2.06 s** | 20.05 s | 11.90 s | 4.97 s | 13.82 s | 6.48 s |
| Navigation | 19.97 s | 6.74 s | **6.43 s** | 40.89 s | 27.19 s | 19.92 s | 28.91 s | 23.54 s |
| Scroll to element | 17.46 s | 4.74 s | **4.12 s** | 31.25 s | 28.45 s | 13.46 s | 20.44 s | 17.15 s |
| Text input | 14.86 s | 7.69 s | **5.94 s** | 48.67 s | 35.79 s | 12.68 s | 21.09 s | 17.00 s |
| Assertion burst | 7.76 s | 2.89 s | **1.95 s** | 22.38 s | 11.95 s | 4.96 s | 14.12 s | 7.73 s |
| Repeated taps | 26.25 s | 9.19 s | **8.61 s** | 52.41 s | 34.25 s | 26.49 s | 36.45 s | 32.95 s |
| Whole suite (sum of medians) | 93.76 s | 33.71 s | **29.11 s** | 215.65 s | 149.53 s | 82.48 s | 134.83 s | 104.85 s |
| Peak host memory | 26.6 MB | 5.4 MB | **2.3 MB** | 626.6 MB | 176.5 MB | 47.3 MB | 154.5 MB | 136.5 MB |
| Host CPU time, whole suite | 2.41 s | 1.22 s | **0.04 s** | 160.89 s | 17.01 s | 0.27 s | 26.01 s | 11.32 s |
| Peak device agent memory | 132.2 MB | 148.0 MB | 133.4 MB | 159.4 MB | 285.3 MB | 117.1 MB | — | **89.7 MB** |
| Runs passed | **100%** | **100%** | **100%** | **100%** | 97% | **100%** | **100%** | **100%** |
| app/animations | 147.15 s | 65.33 s | **30.44 s** | 754.54 s | 65.88 s | 45.51 s | 66.88 s | 184.29 s |
| app/appearance | 47.21 s | 12.28 s | **9.81 s** | 227.92 s | 59.09 s | 29.93 s | 36.00 s | 57.25 s |
| app/cart | 58.59 s | 21.92 s | **15.77 s** | — | 66.31 s | 50.23 s | 48.44 s | — |
| app/chat | 41.24 s | 21.25 s | **19.17 s** | 205.54 s | 51.00 s | 27.11 s | 37.24 s | 63.30 s |
| app/deep_links | 40.92 s | 26.43 s | **5.00 s** | 96.16 s | 19.27 s | 9.12 s | 18.02 s | 17.39 s |
| app/device | — | 36.44 s | **31.62 s** | 329.93 s | 102.23 s | 55.11 s | — | — |
| app/drag | — | 23.75 s | **19.62 s** | — | 115.93 s | 173.09 s | 78.13 s | 140.92 s |
| app/feed | — | 34.22 s | **20.85 s** | — | — | 264.97 s | 96.53 s | 341.36 s |
| app/gestures | 29.16 s | 9.23 s | **7.86 s** | 152.09 s | 33.81 s | 26.84 s | 25.22 s | 44.58 s |
| app/inputs | — | — | **36.65 s** | — | — | 71.76 s | — | — |
| app/native | — | 16.84 s | **16.12 s** | — | — | — | — | — |
| app/onboarding | — | 7.67 s | **6.26 s** | — | 32.36 s | 31.58 s | 39.46 s | 69.07 s |
| app/popups | — | 33.36 s | **30.33 s** | 207.79 s | 73.25 s | 50.80 s | 58.84 s | 67.79 s |
| app/profile | — | 29.26 s | **26.96 s** | 348.24 s | 101.90 s | 63.14 s | 55.87 s | 125.90 s |
| app/remember_me | — | 12.01 s | **10.64 s** | 194.16 s | 61.48 s | 28.66 s | 28.73 s | 60.26 s |
| app/scripting | — | 13.66 s | **6.14 s** | 138.32 s | 30.01 s | 12.44 s | 22.17 s | 30.97 s |
| app/selectors | — | 22.59 s | **14.59 s** | 150.09 s | 32.41 s | 18.94 s | 26.65 s | 43.03 s |
| app/shop_checkout | — | 65.70 s | **61.03 s** | — | 165.82 s | — | 92.95 s | — |
| app/sign_in | 45.80 s | 12.97 s | **11.24 s** | 245.75 s | 66.26 s | 33.19 s | 36.94 s | 80.38 s |
| app/timing | 51.19 s | 16.82 s | **15.15 s** | 185.51 s | 56.46 s | 28.19 s | 38.03 s | 70.79 s |
| app/Whole app suite (sum) | — | — | **395.24 s** | — | — | — | — | — |
| app/App flows passed | 40% | 95% | **100%** | 65% | 82% | 88% | 82% | 73% |
| tam/async_states | 24.12 s | 16.76 s | **9.75 s** | 34.13 s | 18.86 s | 11.84 s | 18.53 s | 18.74 s |
| tam/bottom_tabs | 10.12 s | 3.77 s | **3.23 s** | 26.93 s | 14.85 s | 6.53 s | 15.77 s | 10.39 s |
| tam/broken_accessibility | 10.99 s | 4.68 s | **4.00 s** | 28.56 s | 16.47 s | 6.77 s | 15.13 s | 14.28 s |
| tam/choice_controls | 17.15 s | 4.72 s | **4.30 s** | 34.79 s | 17.33 s | 7.39 s | 15.95 s | 13.14 s |
| tam/control_inventory | 19.65 s | 11.23 s | **9.38 s** | 54.92 s | — | 9.81 s | 18.02 s | 24.59 s |
| tam/debounced_search | 10.51 s | 5.79 s | **5.37 s** | 33.74 s | 18.50 s | 7.50 s | 15.23 s | 15.58 s |
| tam/error_recovery | 14.17 s | 7.23 s | **6.29 s** | 31.77 s | 18.57 s | 10.38 s | 19.33 s | 14.96 s |
| tam/flattened_login | 12.58 s | 7.64 s | **7.17 s** | 37.85 s | 19.60 s | 8.40 s | 15.93 s | 20.07 s |
| tam/flattened_registration_form | 15.06 s | 7.54 s | **7.00 s** | 40.08 s | 19.21 s | 8.01 s | 13.28 s | 20.44 s |
| tam/gestures | 9.31 s | 4.77 s | **4.10 s** | 26.37 s | 13.72 s | 13.32 s | 13.69 s | — |
| tam/huge_virtualized_list | — | 18.90 s | **14.77 s** | 207.23 s | 174.48 s | 291.61 s | 87.84 s | 144.50 s |
| tam/infinite_scroll_list | 46.92 s | 8.13 s | **6.98 s** | 57.92 s | 42.63 s | 57.63 s | 25.19 s | 37.95 s |
| tam/login_form | 11.93 s | 7.02 s | **6.71 s** | 41.94 s | 20.51 s | 7.60 s | 15.58 s | 18.91 s |
| tam/modal_flow | 11.16 s | 4.17 s | **3.61 s** | 26.19 s | 13.29 s | 9.53 s | 14.67 s | — |
| tam/permission_prompt | 14.28 s | 10.50 s | **3.20 s** | 31.47 s | 15.16 s | 5.73 s | 15.78 s | — |
| tam/photo_picker | 12.39 s | 6.43 s | **5.49 s** | 29.82 s | 17.83 s | 9.03 s | 18.25 s | 14.86 s |
| tam/product_catalog | 9.82 s | 3.33 s | **2.66 s** | 27.76 s | 14.00 s | 5.71 s | 13.10 s | 10.67 s |
| tam/sequential_onboarding | 21.19 s | 9.37 s | **7.22 s** | 52.64 s | 30.61 s | 10.88 s | 14.87 s | 25.34 s |
| tam/sticky_chrome_target | 18.05 s | 4.78 s | **3.55 s** | 34.42 s | 20.31 s | 18.65 s | 18.47 s | 15.26 s |
| tam/text_input_variations | 16.11 s | 7.98 s | **7.52 s** | 44.86 s | 19.86 s | 8.19 s | 15.58 s | 21.14 s |
| tam/vision_only | 9.14 s | 3.10 s | **2.55 s** | 21.54 s | 11.67 s | 5.27 s | 11.37 s | 7.98 s |
| tam/webview_accessibility | 21.05 s | 8.49 s | **7.39 s** | 36.96 s | 22.02 s | 10.14 s | 18.79 s | 18.90 s |
| tam/Whole app suite (sum) | — | 166.33 s | **132.25 s** | 961.90 s | — | 529.90 s | 430.35 s | — |
| tam/App flows passed | 94% | **100%** | **100%** | **98%** | 92% | **98%** | **100%** | 86% |

</details>

### Android (Windows runner)

![Android (Windows runner)](docs/bench/android-windows-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub windows-latest runner (4 vCPU, 16 GB), Android emulator on WHPX.

Not measured: speedrun, which runs on Linux and macOS only, so here in WSL: under WSL 1 it finds no flows, and WSL 2 cannot reach the emulator's adb-forwarded ports on GitHub's Windows runners (mirrored networking is unsupported there).

presto here is its native Windows build, as every other tool here runs natively; its Linux build, run in WSL, is not scored.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 61 | 0 | 0 | 61 |
| [argent](https://github.com/software-mansion/argent) | 1 | 25 | 14 | 40 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 19 | 20 | 40 |
| [appium](https://github.com/appium/appium) | 1 | 2 | 7 | 10 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 1 | 2 | 4 |
| [e2e](https://github.com/tester-army/e2e) | 0 | 7 | 11 | 18 |

![Android (Windows runner): every scenario](docs/bench/android-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | presto | maestro | appium | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|
| Install size | 59.0 MB | **2.8 MB** | 396.3 MB | 129.8 MB | 41.5 MB | 239.1 MB |
| CLI start (--version) | 15 ms | **5 ms** | 2068 ms | 745 ms | 55 ms | 61 ms |
| Invalid flow reported | 44 ms | **6 ms** | 2405 ms | — | — | 263 ms |
| One-command flow (connect + run) | 5.22 s | **1.23 s** | 18.38 s | 20.97 s | — | 3.30 s |
| App launch | 15.24 s | **4.17 s** | 28.46 s | 20.00 s | — | 12.31 s |
| Navigation | 44.16 s | **17.45 s** | 63.14 s | 48.74 s | — | 38.59 s |
| Scroll to element | 34.22 s | **10.02 s** | 44.95 s | 44.09 s | — | 27.54 s |
| Text input | 25.48 s | **14.93 s** | 73.87 s | 59.62 s | — | 27.54 s |
| Assertion burst | 15.76 s | **4.78 s** | 27.90 s | 20.32 s | — | 13.97 s |
| Repeated taps | 52.31 s | **25.56 s** | 79.03 s | 59.30 s | — | 49.32 s |
| Whole suite (sum of medians) | 187.17 s | **76.91 s** | 317.34 s | 252.07 s | — | 169.28 s |
| Peak host memory | 30.1 MB | **6.3 MB** | 613.2 MB | 142.7 MB | 32.7 MB | 68.0 MB |
| Host CPU time, whole suite | 12.08 s | **0.09 s** | 159.08 s | 25.95 s | 9.34 s | 2.11 s |
| Peak device agent memory | 134.2 MB | **93.6 MB** | 163.8 MB | 302.0 MB | — | 96.3 MB |
| Runs passed | **100%** | **100%** | **100%** | **100%** | 0% | **100%** |
| app/animations | 320.03 s | **92.78 s** | — | — | 231.12 s | 275.39 s |
| app/appearance | 88.15 s | **29.35 s** | 446.16 s | 136.41 s | 101.04 s | — |
| app/cart | — | **30.23 s** | — | — | — | — |
| app/chat | 72.36 s | **34.80 s** | 340.32 s | — | 84.19 s | 77.98 s |
| app/deep_links | 72.31 s | **15.86 s** | 215.63 s | 62.78 s | 61.64 s | 32.22 s |
| app/device | — | **66.72 s** | 585.03 s | 177.23 s | — | — |
| app/drag | — | **46.75 s** | — | 174.92 s | 146.88 s | 179.54 s |
| app/feed | — | **59.08 s** | — | — | 332.84 s | — |
| app/gestures | — | **79.15 s** | — | — | — | — |
| app/inputs | — | **101.06 s** | — | — | — | — |
| app/native | — | **40.44 s** | — | — | — | — |
| app/onboarding | — | **12.83 s** | — | 63.33 s | 85.08 s | 81.09 s |
| app/popups | — | **33.74 s** | 237.95 s | 90.82 s | 81.16 s | 61.23 s |
| app/profile | 145.63 s | **57.04 s** | — | 245.30 s | 149.12 s | 178.79 s |
| app/remember_me | — | **26.67 s** | 306.31 s | 156.53 s | 77.11 s | 93.98 s |
| app/scripting | — | **16.19 s** | 304.35 s | 85.73 s | 63.43 s | 52.47 s |
| app/selectors | — | **30.66 s** | 383.19 s | — | 101.64 s | 73.36 s |
| app/shop_checkout | — | **109.58 s** | — | — | 207.43 s | — |
| app/sign_in | 59.30 s | **17.20 s** | 248.04 s | 95.00 s | 68.19 s | 78.73 s |
| app/timing | 62.72 s | **22.78 s** | 300.23 s | 91.58 s | 78.79 s | 75.70 s |
| app/Whole app suite (sum) | — | **922.93 s** | — | — | — | — |
| app/App flows passed | 32% | **95%** | 48% | 54% | 71% | 60% |
| tam/async_states | 38.84 s | **17.22 s** | 65.49 s | 40.46 s | 50.34 s | 29.35 s |
| tam/bottom_tabs | 16.16 s | **5.85 s** | 34.27 s | 23.15 s | — | 14.29 s |
| tam/broken_accessibility | 30.15 s | **12.49 s** | 58.68 s | 37.86 s | 41.81 s | 29.08 s |
| tam/choice_controls | 33.11 s | **12.17 s** | 62.86 s | 37.66 s | 46.56 s | 24.72 s |
| tam/control_inventory | 32.40 s | **18.72 s** | 84.93 s | 37.76 s | — | 33.98 s |
| tam/debounced_search | 33.79 s | **15.60 s** | 71.49 s | 42.43 s | 47.59 s | 32.41 s |
| tam/error_recovery | 29.73 s | **13.32 s** | 57.09 s | 36.72 s | 44.15 s | 25.85 s |
| tam/flattened_login | 31.29 s | **17.26 s** | 71.54 s | 43.99 s | 46.98 s | 36.09 s |
| tam/flattened_registration_form | 25.99 s | **16.53 s** | 65.77 s | 36.38 s | — | 36.13 s |
| tam/gestures | 27.68 s | **11.31 s** | 54.99 s | 35.45 s | 43.39 s | — |
| tam/huge_virtualized_list | — | **48.82 s** | 273.80 s | 365.55 s | — | 173.20 s |
| tam/infinite_scroll_list | — | **22.47 s** | 102.83 s | 109.76 s | 80.49 s | 55.37 s |
| tam/login_form | 32.71 s | **18.23 s** | 78.60 s | — | 48.48 s | 37.49 s |
| tam/modal_flow | 21.02 s | **7.90 s** | 43.06 s | 26.34 s | — | — |
| tam/permission_prompt | 33.68 s | **11.43 s** | 59.89 s | 36.50 s | 43.86 s | — |
| tam/photo_picker | 35.97 s | **18.11 s** | 59.63 s | 42.21 s | 50.35 s | 28.36 s |
| tam/product_catalog | 22.88 s | **8.35 s** | 48.10 s | 29.26 s | — | 19.81 s |
| tam/sequential_onboarding | 47.25 s | **26.26 s** | 101.54 s | — | 58.83 s | 50.99 s |
| tam/sticky_chrome_target | 36.07 s | **11.50 s** | — | 46.05 s | 54.22 s | 27.12 s |
| tam/text_input_variations | 37.39 s | **23.32 s** | 88.28 s | — | 50.30 s | 44.71 s |
| tam/vision_only | 15.72 s | **5.53 s** | 33.13 s | 21.91 s | — | — |
| tam/webview_accessibility | 37.30 s | **19.17 s** | 65.78 s | 44.35 s | 48.39 s | 34.14 s |
| tam/Whole app suite (sum) | — | **361.57 s** | — | — | — | — |
| tam/App flows passed | 89% | **100%** | 95% | 82% | 60% | 81% |

</details>

### iOS (macOS runner)

![iOS (macOS runner)](docs/bench/ios-macos-runner.svg)

bench (iOS 26.2 simulator); GitHub macos-26 runner (Apple Silicon, 3 vCPU, 7 GB).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 49 | 9 | 0 | 58 |
| [speedrun](https://github.com/hubastard/speedrun) | 10 | 30 | 4 | 44 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 6 | 12 | 19 |
| [argent](https://github.com/software-mansion/argent) | 1 | 2 | 13 | 16 |
| [e2e](https://github.com/tester-army/e2e) | 1 | 1 | 15 | 17 |
| [appium](https://github.com/appium/appium) | 1 | 0 | 5 | 6 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 2 | 2 |

![iOS (macOS runner): every scenario](docs/bench/ios-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | speedrun | presto | maestro | appium | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|---:|
| Install size | 48.7 MB | 4.9 MB | **2.5 MB** | 396.3 MB | 122.1 MB | 41.7 MB | 239.6 MB |
| CLI start (--version) | 37 ms | **9 ms** | 12 ms | 2277 ms | 633 ms | 53 ms | 76 ms |
| Invalid flow reported | 27 ms | **5 ms** | 6 ms | 4283 ms | — | — | 318 ms |
| One-command flow (connect + run) | 6.46 s | 2.09 s | **1.77 s** | 47.43 s | 314.45 s | 20.74 s | 2.38 s |
| App launch | 16.14 s | 8.58 s | **6.84 s** | 60.22 s | 321.39 s | 16.82 s | 9.69 s |
| Navigation | 35.71 s | **19.47 s** | 20.76 s | 121.12 s | 314.41 s | 44.06 s | — |
| Scroll to element | 28.06 s | **14.54 s** | 16.03 s | 85.22 s | 320.98 s | 42.31 s | 27.96 s |
| Text input | 30.18 s | — | **22.91 s** | — | 316.97 s | 51.20 s | 37.63 s |
| Assertion burst | 23.17 s | 9.99 s | **8.44 s** | 88.40 s | 338.73 s | 26.34 s | 12.61 s |
| Repeated taps | 31.25 s | **25.16 s** | 28.46 s | 80.63 s | 256.10 s | 43.93 s | 35.62 s |
| Whole suite (sum of medians) | 164.50 s | — | **103.45 s** | — | 1868.58 s | 224.66 s | — |
| Peak host memory | 29.8 MB | **20.8 MB** | **20.9 MB** | 220.3 MB | 191.9 MB | 138.2 MB | 87.5 MB |
| Host CPU time, whole suite | 24.57 s | 6.62 s | **1.65 s** | 153.23 s | 75.88 s | 14.97 s | 2.66 s |
| Runs passed | **100%** | 83% | **100%** | 83% | **100%** | **100%** | 77% |
| app/animations | — | 74.50 s | **51.30 s** | — | 427.99 s | 84.58 s | — |
| app/appearance | — | 23.01 s | **17.97 s** | 149.12 s | 409.17 s | 122.82 s | — |
| app/cart | — | 27.96 s | **27.39 s** | — | 432.90 s | 57.99 s | — |
| app/chat | — | 26.03 s | **22.48 s** | — | 284.94 s | 58.05 s | — |
| app/deep_links | 49.90 s | 37.96 s | **11.37 s** | 138.34 s | 357.73 s | 36.04 s | 15.86 s |
| app/device | — | 96.08 s | **49.83 s** | 241.67 s | — | — | — |
| app/drag | — | 56.28 s | **43.40 s** | — | 385.99 s | — | — |
| app/feed | — | 76.81 s | **70.42 s** | — | 444.43 s | — | — |
| app/gestures | 32.33 s | 18.36 s | **14.07 s** | 123.92 s | 327.76 s | 42.93 s | — |
| app/inputs | — | — | **67.25 s** | — | — | — | — |
| app/native | — | **30.81 s** | **31.19 s** | — | 253.68 s | — | — |
| app/onboarding | — | 21.45 s | **18.16 s** | — | — | — | 48.70 s |
| app/popups | — | 43.28 s | **34.58 s** | 129.13 s | 365.71 s | 58.25 s | — |
| app/profile | — | **39.97 s** | 46.11 s | — | — | 98.98 s | — |
| app/remember_me | 63.14 s | 41.67 s | **26.25 s** | 153.39 s | — | — | — |
| app/scripting | 31.29 s | 17.67 s | **16.69 s** | 89.34 s | 236.51 s | 23.76 s | — |
| app/selectors | — | 37.13 s | **30.03 s** | — | — | — | — |
| app/shop_checkout | — | 96.01 s | **83.97 s** | — | — | 151.78 s | — |
| app/sign_in | 33.16 s | 30.86 s | **23.68 s** | 131.11 s | 384.92 s | — | — |
| app/timing | 40.34 s | **18.99 s** | 22.04 s | — | 336.95 s | 46.97 s | — |
| app/Whole app suite (sum) | — | — | **708.18 s** | — | — | — | — |
| app/App flows passed | 30% | 95% | **100%** | 41% | 60% | 51% | 19% |
| tam/async_states | 35.70 s | 21.34 s | 19.67 s | 74.27 s | — | 25.30 s | **16.03 s** |
| tam/bottom_tabs | 22.72 s | **8.34 s** | 8.80 s | 82.66 s | 305.39 s | 27.50 s | 9.43 s |
| tam/broken_accessibility | — | — | **10.98 s** | — | — | — | — |
| tam/choice_controls | 23.29 s | 10.04 s | **9.36 s** | 63.25 s | 267.65 s | 17.55 s | 10.55 s |
| tam/control_inventory | — | — | **17.65 s** | — | — | — | — |
| tam/debounced_search | 30.40 s | — | **11.69 s** | 84.93 s | — | 26.57 s | — |
| tam/error_recovery | 25.42 s | 11.40 s | **9.78 s** | 64.46 s | 296.93 s | 24.03 s | 12.73 s |
| tam/flattened_login | — | — | **15.57 s** | — | — | — | — |
| tam/flattened_registration_form | — | — | **16.59 s** | — | — | — | — |
| tam/gestures | — | 11.33 s | **9.84 s** | — | 313.74 s | — | — |
| tam/huge_virtualized_list | 168.39 s | 65.27 s | **49.01 s** | 325.15 s | 434.43 s | 165.96 s | 105.06 s |
| tam/infinite_scroll_list | 57.35 s | 18.26 s | **15.04 s** | 124.67 s | 292.03 s | 51.86 s | 27.81 s |
| tam/login_form | 26.14 s | — | **11.40 s** | — | — | — | — |
| tam/modal_flow | 28.70 s | 10.71 s | **10.18 s** | 70.88 s | 308.32 s | 25.56 s | — |
| tam/permission_prompt | — | 14.82 s | **13.67 s** | 71.96 s | — | — | — |
| tam/photo_picker | 39.36 s | 21.22 s | **16.56 s** | 100.71 s | — | 38.69 s | — |
| tam/product_catalog | 28.92 s | 8.40 s | **7.69 s** | 77.96 s | 319.38 s | 29.32 s | 11.19 s |
| tam/sequential_onboarding | 33.59 s | 62.84 s | **17.04 s** | — | — | 65.43 s | — |
| tam/sticky_chrome_target | 31.45 s | 12.03 s | **10.67 s** | 84.42 s | 332.40 s | 28.85 s | 14.72 s |
| tam/text_input_variations | 27.68 s | — | **12.08 s** | — | 225.02 s | 30.01 s | — |
| tam/vision_only | — | — | **27.42 s** | — | — | — | — |
| tam/webview_accessibility | — | — | — | — | — | — | — |
| tam/Whole app suite (sum) | — | — | — | — | — | — | — |
| tam/App flows passed | 64% | 60% | **95%** | 54% | 45% | 61% | 36% |

</details>
<!-- benchmark:end -->

## Web benchmark

Presto also drives web pages (`--platform web`: Chrome, headless), and has a benchmark of its
own there: Tester Army's web benchmark app (`tester-army/e2e`, `apps/web-benchmark`, served from
the same pinned commit as the mobile one), 34 flows in `bench/web-flows` in Maestro's syntax
(eight of its scenarios left out, each with its reason in `bench/web-flows/README.md`: a canvas,
hover, a file download and the like have no Maestro command). The field is Presto and Maestro,
which run the flows as written, against Playwright, Puppeteer, Selenium, Cypress and Tester
Army's e2e, each running its own port of every flow (`bench/web/<tool>`), written the way a user
of that tool writes it. Every tool drives the same Chrome for Testing build, headless, in a
1280 × 800 window, natively on each GitHub runner (`.github/workflows/web-bench.yml`); five runs
per tool and flow, the tools taking turns.

The code tools pass everything but Cypress's deferred dialog (its double click reaches the page as
one task, so the page opens two confirms). Maestro's web support has no iframes, browser dialogs,
second tabs, Tab key, or focus and enabled checks, and fails the flows that need them (and a few
whose scrolls never find their element, or whose list rebuilds under its tap). Its own Chrome is
not the pinned one.

<!-- benchmark-web:start -->
Each of the 123 performance events is a medal event. A performance metric is an event of its own on each platform and host (Chrome (Linux runner), Chrome (Windows runner), Chrome (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 123 | 0 | 0 | 123 |
| [playwright](https://github.com/microsoft/playwright) | 8 | 13 | 23 | 44 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 7 | 13 | 22 | 42 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 6 | 23 | 64 | 93 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 0 | 2 | 8 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 6 | 0 | 0 | 6 |
| [chromedp](https://github.com/chromedp/chromedp) | 5 | 76 | 6 | 87 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 3 | 3 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome (Linux runner)

![Chrome (Linux runner)](docs/bench/chrome-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 1 | 2 | 6 |
| [chromedp](https://github.com/chromedp/chromedp) | 2 | 36 | 2 | 40 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 2 | 34 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 0 | 2 | 4 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Linux runner): every scenario](docs/bench/chrome-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 54.3 MB | 18.3 MB | 73.6 MB | 6.6 MB |
| CLI start (--version) | **1 ms** | 1311 ms | 320 ms | 133 ms | 93 ms | 263 ms | 31 ms | 28 ms | 27 ms | 2 ms |
| Peak host memory | **227.0 MB** | 297.3 MB | **227.9 MB** | 240.5 MB | 233.8 MB | 239.5 MB | 232.6 MB | 469.2 MB | 257.0 MB | 242.0 MB |
| Host CPU time, whole suite | **23.44 s** | 663.39 s | 41.86 s | 34.71 s | 51.73 s | 95.55 s | 47.00 s | 432.86 s | 150.22 s | 35.56 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 98% | **100%** | **100%** |
| aria_hidden_flow | **0.39 s** | 11.07 s | 1.01 s | 0.82 s | 0.97 s | 1.66 s | 3.23 s | 5.32 s | 2.66 s | 0.67 s |
| async_states | **2.34 s** | — | 3.14 s | 2.71 s | 2.93 s | 3.43 s | 5.12 s | 6.62 s | 4.27 s | 2.60 s |
| cart_totals | **0.40 s** | 11.98 s | 1.06 s | 0.92 s | 1.06 s | 1.71 s | 3.19 s | 5.32 s | 2.70 s | 0.66 s |
| checkout_review | **0.40 s** | 10.06 s | 1.01 s | 0.82 s | 0.97 s | 1.69 s | 3.19 s | 5.38 s | 2.75 s | 0.68 s |
| context_menu_trap | **0.46 s** | 18.34 s | 1.11 s | 0.97 s | 1.19 s | 1.91 s | 3.36 s | 5.71 s | 4.44 s | 0.76 s |
| control_inventory | **0.96 s** | — | 1.91 s | 1.62 s | 2.15 s | 2.83 s | 4.39 s | 5.79 s | 3.14 s | 1.43 s |
| date_picker | **0.43 s** | 19.86 s | 1.18 s | 0.93 s | 1.20 s | 1.93 s | 3.56 s | 5.70 s | 2.86 s | 0.71 s |
| debounced_search | **1.56 s** | 12.01 s | 2.12 s | 1.94 s | 2.05 s | 2.63 s | 4.29 s | 5.73 s | 4.91 s | 1.80 s |
| deferred_dialog | **1.30 s** | — | 2.24 s | 1.73 s | 2.00 s | 2.53 s | 4.11 s | — | 3.57 s | 1.58 s |
| div_soup | **0.42 s** | 20.15 s | 1.19 s | 1.12 s | 1.22 s | 1.92 s | 3.59 s | 5.75 s | 3.05 s | 0.69 s |
| filter_deep_link | **0.42 s** | 9.63 s | 0.98 s | 0.86 s | 0.93 s | 1.61 s | 3.15 s | 5.43 s | 2.78 s | 0.74 s |
| gift_card_purchase | **0.37 s** | — | 0.88 s | 0.83 s | 0.93 s | 1.46 s | 3.12 s | 4.51 s | 2.24 s | 0.63 s |
| iframe_form | **0.44 s** | — | 1.11 s | 0.91 s | 1.13 s | 1.80 s | 3.26 s | 5.43 s | 3.01 s | 0.75 s |
| infinite_scroll | **2.39 s** | — | 3.16 s | 3.06 s | 3.17 s | 3.97 s | 5.44 s | 7.30 s | 5.00 s | 2.96 s |
| kanban_board | **0.73 s** | 12.03 s | 1.21 s | 1.07 s | 1.82 s | 2.47 s | 3.61 s | 5.85 s | 2.86 s | 1.06 s |
| login_form | **0.46 s** | 18.82 s | 1.06 s | 0.94 s | 1.12 s | 1.85 s | 3.34 s | 5.73 s | 2.87 s | 0.79 s |
| lying_labels | **0.43 s** | 13.76 s | 1.05 s | 0.90 s | 1.07 s | 1.77 s | 3.31 s | 5.58 s | 2.95 s | 0.73 s |
| native_dialogs | **0.36 s** | — | 0.83 s | 0.69 s | 0.78 s | 1.29 s | 3.04 s | 4.31 s | 2.14 s | 0.57 s |
| new_tab_flow | **0.48 s** | — | 1.08 s | 0.94 s | 1.19 s | 1.84 s | 3.37 s | 5.55 s | 2.79 s | 0.78 s |
| newsletter_signup | **0.37 s** | 14.10 s | 0.86 s | 0.79 s | 0.86 s | 1.40 s | 3.14 s | 4.63 s | 2.25 s | 0.69 s |
| onboarding_wizard | **0.94 s** | — | 2.24 s | 1.82 s | 2.98 s | 4.01 s | 5.96 s | 9.06 s | 4.65 s | 1.08 s |
| order_history | **0.41 s** | 13.37 s | 1.09 s | 0.91 s | 1.03 s | 1.75 s | 3.40 s | 5.51 s | 3.06 s | 0.69 s |
| otp_auto_advance | **0.73 s** | — | 1.81 s | 1.19 s | 1.38 s | 1.96 s | 3.60 s | 5.84 s | 3.15 s | 1.05 s |
| overlay_trap | **0.81 s** | 11.63 s | 1.65 s | 1.19 s | 1.42 s | 1.83 s | 3.61 s | 4.93 s | 2.60 s | 1.08 s |
| playbook_cleanup | **0.45 s** | 18.55 s | 1.14 s | 0.98 s | 1.18 s | 1.87 s | 3.44 s | 5.67 s | 2.77 s | 0.80 s |
| price_sorting | **0.33 s** | 7.75 s | 0.81 s | 0.71 s | 0.81 s | 1.37 s | 3.09 s | 4.51 s | 2.18 s | 0.60 s |
| product_reviews | **0.39 s** | 8.77 s | 0.98 s | 0.83 s | 0.92 s | 1.66 s | 3.24 s | 5.37 s | 2.56 s | 0.69 s |
| promo_storefront | **1.58 s** | 17.66 s | 2.39 s | 2.03 s | 2.15 s | 2.65 s | 4.44 s | 6.54 s | 3.89 s | 1.87 s |
| saved_addresses | **0.44 s** | 11.70 s | 1.04 s | 0.94 s | 1.02 s | 1.71 s | 3.37 s | 5.57 s | 2.89 s | 0.73 s |
| shadow_dom_form | **0.38 s** | — | 0.88 s | 0.77 s | 0.89 s | 1.48 s | — | 4.50 s | 2.23 s | 0.63 s |
| stale_dom | **0.43 s** | — | 1.07 s | 0.86 s | 1.04 s | 1.76 s | 3.43 s | 5.50 s | 2.68 s | 0.71 s |
| sticky_chrome | **0.36 s** | — | 0.83 s | 0.72 s | 0.79 s | 1.39 s | 3.23 s | 4.44 s | 2.19 s | 0.68 s |
| virtualized_table | **1.39 s** | — | 7.79 s | 14.34 s | 14.54 s | 22.33 s | 16.75 s | 60.09 s | 24.28 s | 14.15 s |
| wishlist | **0.43 s** | 16.25 s | 1.12 s | 0.95 s | 1.14 s | 1.86 s | 3.51 s | 5.58 s | 3.05 s | 0.70 s |
| Whole app suite (sum) | **24.18 s** | — | 53.04 s | 52.82 s | 60.00 s | 89.34 s | — | — | 125.44 s | 46.73 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 98% | **100%** | **100%** |

</details>

### Chrome (Windows runner)

![Chrome (Windows runner)](docs/bench/chrome-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 15 | 13 | 30 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 12 | 18 | 32 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 7 | 8 | 17 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 0 | 2 |
| [chromedp](https://github.com/chromedp/chromedp) | 1 | 9 | 0 | 10 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |

![Chrome (Windows runner): every scenario](docs/bench/chrome-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 19.1 MB | 18.3 MB | 78.4 MB | 6.7 MB |
| CLI start (--version) | **3 ms** | 1336 ms | 288 ms | 157 ms | 118 ms | 340 ms | 45 ms | 40 ms | 42 ms | 6 ms |
| Peak host memory | **6.7 MB** | 265.8 MB | 95.6 MB | 58.2 MB | 51.0 MB | 107.3 MB | 39.5 MB | 36.2 MB | 37.9 MB | 9.0 MB |
| Host CPU time, whole suite | **51.02 s** | 850.86 s | 110.83 s | 86.02 s | 97.83 s | 156.14 s | 132.56 s | 717.34 s | 227.81 s | **51.02 s** |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | 41% |
| aria_hidden_flow | **0.77 s** | 15.40 s | 2.51 s | 2.41 s | 2.41 s | 3.48 s | 3.17 s | 9.78 s | 3.34 s | — |
| async_states | **2.81 s** | — | 3.95 s | 3.70 s | 4.26 s | 5.01 s | 4.98 s | 12.50 s | 5.63 s | — |
| cart_totals | **0.59 s** | 13.19 s | 1.61 s | 1.80 s | 1.72 s | 2.15 s | 2.25 s | 6.23 s | 2.30 s | — |
| checkout_review | **0.74 s** | 14.32 s | 2.09 s | 2.06 s | 2.20 s | 2.93 s | 2.76 s | 10.34 s | 3.72 s | — |
| context_menu_trap | **0.86 s** | 25.41 s | 2.02 s | 2.15 s | 2.13 s | 3.09 s | 2.88 s | 11.13 s | 3.98 s | — |
| control_inventory | **1.48 s** | — | 3.06 s | 2.69 s | 3.60 s | 4.68 s | 4.52 s | 12.12 s | 4.74 s | — |
| date_picker | **0.77 s** | 26.77 s | 2.48 s | 3.42 s | 2.29 s | 3.18 s | 3.51 s | 10.47 s | 3.50 s | — |
| debounced_search | **2.00 s** | 16.76 s | 2.81 s | 2.71 s | 3.34 s | 4.11 s | 4.03 s | 11.44 s | 4.82 s | 3.01 s |
| deferred_dialog | **1.42 s** | — | 2.29 s | 1.97 s | 2.71 s | 3.15 s | 3.12 s | — | 3.29 s | 2.45 s |
| div_soup | **0.80 s** | 28.49 s | 2.09 s | 2.04 s | 2.34 s | 3.24 s | 3.15 s | 10.54 s | 4.04 s | — |
| filter_deep_link | **0.81 s** | 13.55 s | 2.02 s | 2.04 s | 1.93 s | 2.74 s | 2.61 s | 10.45 s | 3.75 s | — |
| gift_card_purchase | **0.81 s** | — | 2.23 s | 2.16 s | 2.39 s | 3.12 s | 3.01 s | 10.47 s | 3.70 s | — |
| iframe_form | **0.80 s** | — | 2.22 s | 1.94 s | 2.25 s | 3.46 s | 2.79 s | 9.22 s | 3.49 s | 1.78 s |
| infinite_scroll | **2.80 s** | — | 3.83 s | 3.95 s | 4.41 s | 5.45 s | 5.05 s | 12.86 s | 6.36 s | — |
| kanban_board | **0.89 s** | 13.06 s | 1.74 s | 1.85 s | 2.57 s | 3.00 s | 2.59 s | 6.68 s | 2.50 s | — |
| login_form | **0.82 s** | 25.77 s | 2.10 s | 2.21 s | 2.21 s | 3.07 s | 2.84 s | 10.40 s | 3.85 s | — |
| lying_labels | **0.82 s** | 20.05 s | 1.94 s | 1.99 s | 2.02 s | 2.86 s | 2.75 s | 10.39 s | 3.84 s | 1.68 s |
| native_dialogs | **0.79 s** | — | 2.20 s | 2.15 s | 2.10 s | 2.92 s | 2.90 s | 10.48 s | 3.62 s | — |
| new_tab_flow | **0.74 s** | — | 2.24 s | 2.06 s | 2.37 s | 3.03 s | 3.24 s | 8.76 s | 3.39 s | — |
| newsletter_signup | **0.76 s** | 19.98 s | 1.96 s | 2.11 s | 2.02 s | 2.85 s | 2.60 s | 10.25 s | 3.52 s | — |
| onboarding_wizard | **1.16 s** | — | 2.12 s | 1.87 s | 2.81 s | 3.72 s | 4.53 s | 9.59 s | 4.15 s | — |
| order_history | **0.81 s** | 19.24 s | 2.05 s | 1.99 s | 2.06 s | 3.01 s | 2.83 s | 10.25 s | 3.85 s | — |
| otp_auto_advance | **1.06 s** | — | 2.19 s | 2.15 s | 2.44 s | 3.10 s | 3.08 s | 10.47 s | 4.08 s | — |
| overlay_trap | **1.30 s** | 19.34 s | 2.50 s | 2.44 s | 2.61 s | 3.48 s | 3.49 s | 11.21 s | 4.15 s | — |
| playbook_cleanup | **0.78 s** | 23.90 s | 2.55 s | 2.50 s | 2.07 s | 3.07 s | 3.33 s | 9.29 s | 3.61 s | — |
| price_sorting | **0.70 s** | 12.25 s | 1.94 s | 2.04 s | 1.82 s | 2.78 s | 2.59 s | 10.00 s | 3.38 s | — |
| product_reviews | **0.54 s** | 9.04 s | 1.63 s | 1.73 s | 1.62 s | 2.14 s | 2.16 s | 6.07 s | 2.17 s | 1.59 s |
| promo_storefront | **1.94 s** | 24.00 s | 2.98 s | 2.60 s | 3.28 s | 4.00 s | 3.91 s | 11.39 s | 4.82 s | — |
| saved_addresses | **0.78 s** | 16.64 s | 2.03 s | 2.02 s | 1.96 s | 2.92 s | 2.73 s | 10.18 s | 3.80 s | 1.69 s |
| shadow_dom_form | **0.81 s** | — | 2.09 s | 2.28 s | 2.27 s | 3.19 s | — | 10.66 s | 3.72 s | — |
| stale_dom | **0.74 s** | — | 2.04 s | 1.93 s | 2.25 s | 3.05 s | 3.18 s | 8.62 s | 3.19 s | — |
| sticky_chrome | **0.74 s** | — | 1.98 s | 2.00 s | 1.92 s | 2.77 s | 2.69 s | 10.01 s | 3.51 s | 1.71 s |
| virtualized_table | **3.58 s** | — | 7.70 s | 14.56 s | 15.18 s | 22.32 s | 15.87 s | 47.43 s | 19.80 s | — |
| wishlist | **0.78 s** | 22.43 s | 2.06 s | 2.07 s | 2.13 s | 3.09 s | 2.94 s | 10.30 s | 3.91 s | 1.79 s |
| Whole app suite (sum) | **38.01 s** | — | 83.24 s | 89.61 s | 95.69 s | 130.16 s | — | — | 145.51 s | — |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | 41% |

</details>

### Chrome (macOS runner)

![Chrome (macOS runner)](docs/bench/chrome-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 3 | 6 | 12 | 21 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 0 | 3 | 6 |
| [chromedp](https://github.com/chromedp/chromedp) | 2 | 31 | 4 | 37 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 6 | 17 | 25 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 0 | 0 |

![Chrome (macOS runner): every scenario](docs/bench/chrome-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 51.6 MB | 18.3 MB | 66.6 MB | 6.4 MB |
| CLI start (--version) | **4 ms** | 1238 ms | 376 ms | 155 ms | 98 ms | 273 ms | 44 ms | 44 ms | 41 ms | 5 ms |
| Peak host memory | **179.9 MB** | 263.4 MB | **181.4 MB** | 188.9 MB | **182.4 MB** | 189.9 MB | 222.9 MB | 451.2 MB | 210.4 MB | 187.9 MB |
| Host CPU time, whole suite | **56.44 s** | 658.73 s | 114.15 s | 108.27 s | 95.71 s | 122.58 s | 139.80 s | 375.45 s | 221.48 s | 80.04 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | **99%** |
| aria_hidden_flow | **1.16 s** | 23.72 s | 3.01 s | 2.48 s | 2.76 s | 4.74 s | 7.21 s | 11.91 s | 4.80 s | 2.01 s |
| async_states | **3.67 s** | — | 6.52 s | 5.39 s | 4.26 s | 6.33 s | 8.29 s | 15.82 s | 7.07 s | 4.97 s |
| cart_totals | **1.32 s** | 25.16 s | 3.66 s | 2.91 s | 3.17 s | 4.33 s | 7.15 s | 13.69 s | 5.04 s | 1.96 s |
| checkout_review | **1.06 s** | 22.37 s | 3.18 s | 2.57 s | 2.21 s | 4.09 s | 7.50 s | 13.78 s | 5.33 s | 1.60 s |
| context_menu_trap | **1.29 s** | 42.86 s | 2.61 s | 1.85 s | 2.12 s | 3.97 s | 6.04 s | 12.29 s | 4.86 s | 1.87 s |
| control_inventory | **2.42 s** | — | 5.84 s | 4.06 s | 4.76 s | 6.01 s | 8.10 s | 15.02 s | 6.25 s | 2.72 s |
| date_picker | **1.45 s** | 45.86 s | 3.22 s | 2.47 s | 2.33 s | 4.04 s | 6.74 s | 13.16 s | 5.86 s | 2.32 s |
| debounced_search | **2.78 s** | 26.73 s | 4.27 s | 3.76 s | 3.94 s | 5.25 s | 7.08 s | 12.04 s | 6.90 s | 3.40 s |
| deferred_dialog | **2.14 s** | — | 3.69 s | 2.91 s | 3.11 s | 3.78 s | 6.06 s | — | 5.33 s | 2.74 s |
| div_soup | **1.09 s** | 46.30 s | 3.34 s | 2.94 s | 1.94 s | 3.55 s | 5.08 s | 9.92 s | 5.39 s | 1.58 s |
| filter_deep_link | **0.98 s** | 17.87 s | 2.21 s | 1.60 s | 1.52 s | 2.73 s | 4.54 s | 8.87 s | 4.13 s | 1.46 s |
| gift_card_purchase | **0.94 s** | — | 2.87 s | 2.47 s | 2.70 s | 3.86 s | 5.18 s | 8.68 s | 4.36 s | 1.69 s |
| iframe_form | **1.53 s** | — | 2.86 s | 2.10 s | 2.47 s | 3.63 s | 5.47 s | 9.39 s | 5.17 s | 2.30 s |
| infinite_scroll | **3.90 s** | — | 5.97 s | 6.25 s | 5.38 s | 7.95 s | 9.99 s | 15.38 s | 10.49 s | 5.74 s |
| kanban_board | **1.77 s** | 22.71 s | 2.91 s | 2.54 s | 3.80 s | 4.74 s | 6.38 s | 11.00 s | 5.24 s | 3.01 s |
| login_form | **1.13 s** | 45.82 s | 2.65 s | 2.43 s | 2.67 s | 3.65 s | 4.70 s | 10.88 s | 4.42 s | 1.57 s |
| lying_labels | **0.99 s** | 25.64 s | 2.30 s | 1.75 s | 2.06 s | 3.25 s | 4.67 s | 8.06 s | 4.16 s | 1.58 s |
| native_dialogs | **1.05 s** | — | 2.22 s | 1.60 s | 1.56 s | 2.72 s | 4.49 s | 7.50 s | 3.76 s | 1.47 s |
| new_tab_flow | **1.25 s** | — | 2.74 s | 2.01 s | 1.97 s | 3.29 s | 4.88 s | 9.58 s | 5.11 s | 1.93 s |
| newsletter_signup | **1.07 s** | 47.72 s | 2.92 s | 2.18 s | 2.20 s | 2.97 s | 4.88 s | 9.82 s | 4.62 s | 1.74 s |
| onboarding_wizard | **1.84 s** | — | 5.64 s | 5.16 s | 4.47 s | 6.10 s | 7.96 s | 13.88 s | 9.76 s | 2.31 s |
| order_history | **1.07 s** | 25.75 s | 2.74 s | 2.08 s | 1.87 s | 3.33 s | 5.05 s | 9.36 s | 4.75 s | 1.69 s |
| otp_auto_advance | **1.28 s** | — | 3.16 s | 2.27 s | 2.44 s | 3.38 s | 5.32 s | 9.42 s | 4.59 s | 1.93 s |
| overlay_trap | **1.40 s** | 22.22 s | 2.48 s | 2.14 s | 2.21 s | 3.67 s | 4.95 s | 8.19 s | 4.39 s | 2.04 s |
| playbook_cleanup | **1.19 s** | 47.03 s | 3.37 s | 2.63 s | 2.68 s | 4.88 s | 5.73 s | 11.70 s | 5.42 s | 2.12 s |
| price_sorting | **1.03 s** | 17.70 s | 2.20 s | 1.85 s | 1.83 s | 3.42 s | 5.25 s | 9.73 s | 4.41 s | 2.14 s |
| product_reviews | **0.82 s** | 14.86 s | 1.87 s | 1.48 s | 1.92 s | 2.66 s | 4.19 s | 7.16 s | 3.25 s | 1.39 s |
| promo_storefront | **2.35 s** | 45.42 s | 2.90 s | 2.67 s | 2.64 s | 3.32 s | 5.21 s | 7.42 s | 4.72 s | 2.91 s |
| saved_addresses | **0.94 s** | 19.31 s | 2.14 s | 1.62 s | 1.80 s | 2.62 s | 4.30 s | 6.92 s | 3.77 s | 1.23 s |
| shadow_dom_form | **1.01 s** | — | 2.28 s | 1.79 s | 2.03 s | 3.28 s | — | 8.42 s | 4.05 s | 1.85 s |
| stale_dom | **1.59 s** | — | 3.68 s | 2.88 s | 2.72 s | 4.46 s | 5.91 s | 12.03 s | 5.24 s | 2.06 s |
| sticky_chrome | **1.24 s** | — | 2.82 s | 2.34 s | 2.45 s | 3.81 s | 5.12 s | 10.01 s | 5.23 s | 2.11 s |
| virtualized_table | **4.81 s** | — | 34.30 s | 45.06 s | 45.90 s | 46.83 s | 47.09 s | 51.64 s | 75.17 s | 32.99 s |
| wishlist | **0.83 s** | 46.55 s | 2.30 s | 1.57 s | 1.60 s | 2.53 s | 4.34 s | 6.54 s | 3.72 s | 1.30 s |
| Whole app suite (sum) | **54.37 s** | — | 140.89 s | 131.82 s | 133.49 s | 179.18 s | — | — | 246.78 s | 105.73 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | **99%** |

</details>
<!-- benchmark-web:end -->

### Web benchmark on phones

Two more fields run the same flows on a phone's screen. **Pixel 7 (emulated)**: desktop Chrome
emulating a Pixel 7 (412 × 839, touch, a phone's user agent), each tool its own way: Presto
`--emulate pixel-7`, Playwright's and Puppeteer's device emulation, chromedriver's mobile
emulation for Selenium, Cypress and e2e a viewport and user agent (neither emulates touch),
Maestro's web mode a window of that size (all it has). **Chrome on Android**: the latest stable
Chrome milestone on a Pixel 7 emulator (API 36, no on-screen keyboard as in the other fields) on
GitHub's Linux runners (`.github/workflows/web-android-bench.yml`): Chromium's own x86_64 build
of it (159.0.8154.0, from Chromium's snapshots; the image's Chrome is 133, and Google publishes
no x86_64 Chrome), every tool driving it: Presto `--device android`, Playwright's Android
support, Puppeteer over adb, Selenium and Appium through chromedriver's Android mode. Cypress
drives no device, and e2e's engine needs browser contexts Chrome on Android cannot make.
**Maestro is not measured there**: it reads a page on Android through the accessibility tree
(through Chrome the app; its web mode drives a desktop Chrome only), and from Chrome 158 an
ordinary tab builds that tree only while an accessibility service runs, while Maestro's driver
(its UiAutomation) suppresses every accessibility service for as long as it is connected. It
sees no page, with or without a service enabled (Maestro 2.12.1, the latest; checked on the
emulator). Until Chrome 157 it ran there, through Chrome the app. The emulator crashes every few minutes on those runners, whatever its image or renderer,
so each flow runs a round at a time (every tool once, in turn) and a round the emulator did not
live through is run again, whole, on the emulator started afresh (up to five times; a round it
never lived through is left out). Android's "isn't responding" dialogs are off: on the slow
emulator they covered the page for Maestro, which reads the screen. A flow whose swipes go
between screen points has a phone copy (`bench/web-flows/pixel-7/`), and the Android field has
copies of its own (`bench/web-flows/android/`), each saying what it changes: Chrome on Android
shows a tool that reads its accessibility tree (Maestro) no `data-testid`, splits a text like
"$54.00" in two, names a glyph button only by its `aria-label`, and its prompt's field takes
typing once tapped; there an element is found by its text, its name or its row instead.

On Chrome 133, what Maestro missed through Chrome the app was its own result, each for a reason
the page or Chrome gave it: content hidden from the accessibility tree (`aria_hidden_flow`), labels in
place of what a cell shows (`control_inventory`), accessible names made wrong on purpose
(`gift_card_purchase`, `lying_labels`), fields with no name or label at all (`otp_auto_advance`,
`onboarding_wizard`, which a phone fills with no Tab key; `date_picker`'s read-only field), a
menu that answers a mouse and not a touch (`playbook_cleanup`), swipe points that are device
pixels there (`kanban_board`), the page leaving Chrome's tree once a field is typed into or
tapped (`new_tab_flow`, `saved_addresses`), a toast gone before it reads it (`async_states`), a
list rebuilt faster than it taps (`stale_dom`), and elements in a scroll box that Chrome gives no
height, never wholly visible (`infinite_scroll`, `virtualized_table`, `sticky_chrome`). On a
phone Presto taps as a finger when a typed field has the focus (a mouse press there shifted the
page and its click fell beside the target), as the Puppeteer port does. Playwright's misses there
are its own too: on the emulator each of its wheel steps takes some 450 ms (its Android
connection), so `virtualized_table`'s 140 s take it two thirds down the table, and its checks
before a click (the button stable, in view) outlast `stale_dom`'s button, rebuilt every second.

<!-- benchmark-web-phone:start -->
Each of the 164 performance events is a medal event. A performance metric is an event of its own on each platform and host (Chrome as a Pixel 7 (Linux runner), Chrome as a Pixel 7 (Windows runner), Chrome as a Pixel 7 (macOS runner), Chrome on a Pixel 7 emulator (Linux runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 164 | 0 | 0 | 164 |
| [playwright](https://github.com/microsoft/playwright) | 9 | 58 | 23 | 90 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 0 | 3 | 9 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 4 | 28 | 73 | 105 |
| [chromedp](https://github.com/chromedp/chromedp) | 1 | 70 | 11 | 82 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 6 | 41 | 47 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 2 | 3 |
| [appium](https://github.com/appium/appium) | 0 | 0 | 5 | 5 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 3 | 3 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome as a Pixel 7 (Linux runner)

![Chrome as a Pixel 7 (Linux runner)](docs/bench/chrome-as-a-pixel-7-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 0 | 4 | 7 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 3 | 31 | 36 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 0 | 2 |
| [chromedp](https://github.com/chromedp/chromedp) | 0 | 35 | 0 | 35 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 2 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 0 | 1 | 1 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Linux runner): every scenario](docs/bench/chrome-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 54.3 MB | 18.3 MB | 73.6 MB | 6.6 MB |
| CLI start (--version) | **1 ms** | 1187 ms | 257 ms | 108 ms | 76 ms | 204 ms | 28 ms | 24 ms | 25 ms | 2 ms |
| Peak host memory | **223.6 MB** | 303.3 MB | **227.4 MB** | 240.7 MB | 234.5 MB | 239.6 MB | 232.8 MB | 469.1 MB | 257.5 MB | 242.2 MB |
| Host CPU time, whole suite | **25.32 s** | 636.59 s | 40.00 s | 33.85 s | 48.34 s | 90.37 s | 44.65 s | 414.84 s | 140.46 s | 138.38 s |
| Runs passed | **100%** | 56% | **100%** | **100%** | 96% | 97% | 97% | 98% | **100%** | 97% |
| aria_hidden_flow | **0.33 s** | 9.88 s | 0.90 s | 0.73 s | 0.95 s | 1.52 s | 3.10 s | 4.47 s | 2.43 s | 0.66 s |
| async_states | **2.30 s** | — | 3.02 s | 2.63 s | 2.94 s | 3.34 s | 5.01 s | 5.94 s | 4.09 s | 2.58 s |
| cart_totals | **0.34 s** | 10.95 s | 0.90 s | 0.81 s | 1.07 s | 1.69 s | 3.12 s | 4.48 s | 2.33 s | 0.61 s |
| checkout_review | **0.41 s** | 10.16 s | 1.03 s | 0.87 s | 1.06 s | 1.83 s | 3.23 s | 5.47 s | 2.68 s | 0.70 s |
| context_menu_trap | **0.47 s** | 18.83 s | 1.17 s | 1.04 s | 1.38 s | 2.07 s | 3.40 s | 5.84 s | 3.07 s | 0.76 s |
| control_inventory | **1.01 s** | — | 2.16 s | 1.79 s | — | — | 4.62 s | 6.59 s | 3.70 s | 1.53 s |
| date_picker | **0.40 s** | 18.95 s | 1.03 s | 0.88 s | 1.39 s | 2.00 s | 3.44 s | 4.92 s | 4.11 s | 0.63 s |
| debounced_search | **1.56 s** | 11.57 s | 2.00 s | 1.88 s | 2.02 s | 2.50 s | 4.20 s | 5.08 s | 3.34 s | 1.80 s |
| deferred_dialog | **1.23 s** | — | 2.10 s | 1.61 s | 1.88 s | 2.45 s | 3.99 s | — | 3.16 s | 1.48 s |
| div_soup | **0.44 s** | 20.46 s | 1.25 s | 1.16 s | 1.64 s | 2.30 s | 3.63 s | 5.93 s | 2.98 s | 0.71 s |
| filter_deep_link | **0.43 s** | 9.58 s | 0.98 s | 0.89 s | 0.95 s | 1.61 s | 3.12 s | 5.47 s | 2.79 s | 0.73 s |
| gift_card_purchase | **0.44 s** | — | 1.09 s | 1.01 s | 1.26 s | 1.88 s | 3.29 s | 5.45 s | 2.72 s | 0.75 s |
| iframe_form | **0.38 s** | — | 0.97 s | 0.85 s | 1.25 s | 1.59 s | 3.18 s | 4.67 s | 2.72 s | 0.67 s |
| infinite_scroll | **2.40 s** | — | 3.06 s | 2.99 s | 2.91 s | 3.59 s | 5.35 s | 6.54 s | 4.92 s | 2.64 s |
| kanban_board | **0.65 s** | — | 1.08 s | 0.98 s | 2.34 s | 2.93 s | 3.53 s | 4.99 s | 2.54 s | 0.99 s |
| login_form | **0.50 s** | 19.38 s | 1.12 s | 1.03 s | 1.33 s | 2.03 s | 3.41 s | 5.92 s | 2.92 s | 0.82 s |
| lying_labels | **0.46 s** | 13.89 s | 1.08 s | 0.95 s | 1.22 s | 1.90 s | 3.37 s | 5.72 s | 2.95 s | 0.76 s |
| native_dialogs | **0.41 s** | — | 0.93 s | 0.76 s | 0.87 s | 1.46 s | 3.13 s | 4.90 s | 2.76 s | 0.66 s |
| new_tab_flow | **0.40 s** | — | 0.93 s | 0.84 s | 1.09 s | 1.66 s | 3.22 s | 4.61 s | 2.62 s | 0.71 s |
| newsletter_signup | **0.36 s** | 13.58 s | 0.77 s | 0.74 s | 0.84 s | 1.33 s | 3.06 s | 4.01 s | 2.12 s | 0.61 s |
| onboarding_wizard | **0.87 s** | — | 2.09 s | 1.66 s | 4.80 s | 5.63 s | 5.74 s | 8.11 s | 4.20 s | 1.00 s |
| order_history | **0.44 s** | 13.56 s | 1.15 s | 0.93 s | 1.29 s | 1.98 s | 3.45 s | 5.80 s | 2.89 s | 0.74 s |
| otp_auto_advance | **0.75 s** | — | 1.83 s | 1.21 s | 1.46 s | 2.00 s | 3.60 s | 5.90 s | 4.64 s | 1.05 s |
| overlay_trap | **0.84 s** | 12.63 s | 1.77 s | 1.29 s | 1.48 s | 1.98 s | 3.67 s | 5.49 s | 2.93 s | 1.13 s |
| playbook_cleanup | **0.40 s** | 17.64 s | 0.99 s | 0.99 s | 1.21 s | 1.79 s | 3.31 s | 4.91 s | 2.70 s | 0.70 s |
| price_sorting | **0.29 s** | 7.17 s | 0.72 s | 0.66 s | 0.73 s | 1.23 s | 3.02 s | 3.87 s | 1.92 s | 0.57 s |
| product_reviews | **0.31 s** | 7.77 s | 0.84 s | 0.74 s | 0.82 s | 1.40 s | 3.11 s | 4.41 s | 2.13 s | 0.60 s |
| promo_storefront | **1.60 s** | 18.09 s | 2.44 s | 2.04 s | 2.24 s | 2.84 s | 4.51 s | 6.79 s | 3.84 s | 1.90 s |
| saved_addresses | **0.42 s** | 11.74 s | 1.08 s | 1.00 s | 1.17 s | 1.87 s | 3.38 s | 5.67 s | 2.97 s | 0.74 s |
| shadow_dom_form | **0.41 s** | — | 1.00 s | 0.85 s | 1.24 s | 1.75 s | — | 5.10 s | 2.58 s | 0.68 s |
| stale_dom | **0.38 s** | — | 0.92 s | 0.82 s | 1.17 s | 1.72 s | 3.35 s | 4.76 s | 2.56 s | 0.66 s |
| sticky_chrome | **0.31 s** | — | 0.72 s | 0.66 s | 0.79 s | 1.29 s | 3.09 s | 3.81 s | 2.02 s | 0.57 s |
| virtualized_table | **1.30 s** | — | 10.95 s | 10.84 s | 3.36 s | 10.17 s | 16.78 s | 58.33 s | 23.86 s | — |
| wishlist | **0.47 s** | 17.33 s | 1.22 s | 1.04 s | 1.44 s | 2.20 s | 3.61 s | 5.99 s | 2.93 s | 0.76 s |
| Whole app suite (sum) | **23.69 s** | — | 55.28 s | 49.20 s | — | — | — | — | 123.09 s | — |
| App flows passed | **100%** | 56% | **100%** | **100%** | 96% | 97% | 97% | 98% | **100%** | 97% |

</details>

### Chrome as a Pixel 7 (Windows runner)

![Chrome as a Pixel 7 (Windows runner)](docs/bench/chrome-as-a-pixel-7-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 19 | 15 | 36 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 14 | 16 | 32 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [chromedp](https://github.com/chromedp/chromedp) | 0 | 11 | 3 | 14 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 4 | 5 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Windows runner): every scenario](docs/bench/chrome-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 19.1 MB | 18.3 MB | 78.4 MB | 6.7 MB |
| CLI start (--version) | **4 ms** | 1473 ms | 334 ms | 179 ms | 132 ms | 419 ms | 50 ms | 44 ms | 44 ms | 6 ms |
| Peak host memory | **6.7 MB** | 268.1 MB | 95.7 MB | 58.7 MB | 51.3 MB | 107.5 MB | 39.7 MB | 36.4 MB | 38.2 MB | 9.1 MB |
| Host CPU time, whole suite | **41.91 s** | 750.06 s | 95.92 s | 81.41 s | 91.52 s | 150.89 s | 122.17 s | 697.30 s | 211.11 s | 208.97 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 42% |
| aria_hidden_flow | **0.65 s** | 14.71 s | 1.80 s | 1.82 s | 1.89 s | 2.66 s | 2.52 s | 9.12 s | 3.48 s | 1.48 s |
| async_states | **2.57 s** | — | 3.45 s | 3.35 s | 3.86 s | 4.49 s | 4.36 s | 9.54 s | 4.76 s | — |
| cart_totals | **0.61 s** | 14.97 s | 2.02 s | 2.09 s | 2.19 s | 3.00 s | 2.51 s | 8.30 s | 2.88 s | — |
| checkout_review | **0.69 s** | 12.99 s | 1.79 s | 2.09 s | 2.74 s | 2.59 s | 2.55 s | 9.09 s | 3.15 s | — |
| context_menu_trap | **0.89 s** | 25.82 s | 2.12 s | 2.31 s | 2.64 s | 3.56 s | 3.24 s | 11.06 s | 3.87 s | — |
| control_inventory | **1.43 s** | — | 3.09 s | 2.63 s | — | — | 4.79 s | 10.76 s | 4.13 s | — |
| date_picker | **0.71 s** | 26.87 s | 1.77 s | 1.83 s | 2.39 s | 3.22 s | 2.77 s | 9.37 s | 3.57 s | — |
| debounced_search | **1.68 s** | 13.10 s | 2.30 s | 2.31 s | 2.84 s | 3.40 s | 3.27 s | 7.88 s | 3.65 s | 2.67 s |
| deferred_dialog | **1.46 s** | — | 2.48 s | 2.10 s | 2.95 s | 3.56 s | 3.24 s | — | 3.69 s | 2.44 s |
| div_soup | **0.83 s** | 27.04 s | 1.88 s | 2.28 s | 3.05 s | 3.28 s | 2.90 s | 9.63 s | 3.50 s | — |
| filter_deep_link | **0.78 s** | 14.38 s | 2.19 s | 2.36 s | 2.14 s | 3.04 s | 2.82 s | 10.73 s | 3.69 s | 1.85 s |
| gift_card_purchase | **0.99 s** | — | 2.09 s | 2.07 s | 2.57 s | 3.06 s | 3.09 s | 8.63 s | 3.33 s | — |
| iframe_form | **0.73 s** | — | 1.82 s | 1.83 s | 2.23 s | 2.73 s | 2.49 s | 9.29 s | 3.58 s | 1.61 s |
| infinite_scroll | **2.61 s** | — | 3.36 s | 3.53 s | 3.72 s | 4.48 s | 4.47 s | 9.74 s | 5.23 s | 3.45 s |
| kanban_board | **1.00 s** | 15.13 s | 1.82 s | 1.88 s | 3.41 s | 4.20 s | 2.80 s | 8.43 s | 2.96 s | — |
| login_form | **0.72 s** | 23.45 s | 1.91 s | 2.00 s | 2.12 s | 2.78 s | 2.47 s | 8.71 s | 3.03 s | 1.51 s |
| lying_labels | **0.85 s** | 20.33 s | 2.18 s | 2.25 s | 2.41 s | 3.30 s | 3.04 s | 10.65 s | 3.69 s | — |
| native_dialogs | **0.73 s** | — | 2.61 s | 2.57 s | 2.16 s | 3.01 s | 2.73 s | 8.71 s | 3.05 s | — |
| new_tab_flow | **0.74 s** | — | 1.78 s | 1.84 s | 2.06 s | 2.84 s | 2.55 s | 9.25 s | 3.45 s | — |
| newsletter_signup | **0.62 s** | 17.45 s | 1.56 s | 1.71 s | 1.66 s | 2.23 s | 2.17 s | 6.99 s | 2.57 s | 1.48 s |
| onboarding_wizard | **1.21 s** | — | 2.38 s | 2.55 s | 5.97 s | 7.04 s | 5.03 s | 12.53 s | 4.86 s | — |
| order_history | **0.69 s** | 16.66 s | 1.72 s | 1.76 s | 2.00 s | 2.62 s | 2.49 s | 7.98 s | 3.02 s | — |
| otp_auto_advance | **1.11 s** | — | 2.56 s | 2.15 s | 2.69 s | 3.42 s | 3.20 s | 10.28 s | 3.76 s | 2.41 s |
| overlay_trap | **1.15 s** | 17.78 s | 2.55 s | 2.54 s | 2.82 s | 3.99 s | 3.24 s | 9.48 s | 3.50 s | 2.69 s |
| playbook_cleanup | **0.74 s** | 24.23 s | 1.80 s | 1.82 s | 2.23 s | 2.98 s | 2.59 s | 9.35 s | 3.43 s | 1.72 s |
| price_sorting | **0.57 s** | 9.75 s | 1.61 s | 1.70 s | 1.61 s | 2.21 s | 2.18 s | 7.21 s | 2.55 s | 1.53 s |
| product_reviews | **0.58 s** | 10.33 s | 1.71 s | 1.54 s | 1.70 s | 2.33 s | 2.26 s | 7.81 s | 2.61 s | — |
| promo_storefront | **1.78 s** | 21.96 s | 2.71 s | 2.45 s | 3.53 s | 3.57 s | 3.55 s | 9.36 s | 4.09 s | — |
| saved_addresses | **0.75 s** | 16.22 s | 2.05 s | 2.20 s | 2.34 s | 3.04 s | 2.95 s | 9.61 s | 3.33 s | 1.87 s |
| shadow_dom_form | **1.03 s** | — | 2.04 s | 2.19 s | 3.28 s | 3.77 s | — | 9.00 s | 3.40 s | — |
| stale_dom | **0.66 s** | — | 1.85 s | 1.87 s | 2.06 s | 2.90 s | 2.61 s | 9.20 s | 3.33 s | — |
| sticky_chrome | **0.58 s** | — | 1.61 s | 1.66 s | 1.70 s | 2.29 s | 2.31 s | 7.14 s | 2.60 s | — |
| virtualized_table | **3.71 s** | — | 11.31 s | 12.07 s | — | 11.93 s | 16.07 s | 68.63 s | 24.38 s | — |
| wishlist | **0.68 s** | 21.17 s | 1.92 s | 1.84 s | 2.45 s | 2.85 s | 2.57 s | 8.20 s | 3.20 s | — |
| Whole app suite (sum) | **36.52 s** | — | 81.86 s | 83.18 s | — | — | — | — | 139.31 s | — |
| App flows passed | **100%** | 59% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 42% |

</details>

### Chrome as a Pixel 7 (macOS runner)

![Chrome as a Pixel 7 (macOS runner)](docs/bench/chrome-as-a-pixel-7-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 3 | 4 | 9 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 2 | 4 |
| [chromedp](https://github.com/chromedp/chromedp) | 1 | 24 | 8 | 33 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 11 | 18 | 29 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 8 | 9 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 0 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (macOS runner): every scenario](docs/bench/chrome-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 51.6 MB | 18.3 MB | 66.6 MB | 6.4 MB |
| CLI start (--version) | **3 ms** | 1049 ms | 298 ms | 121 ms | 86 ms | 226 ms | 39 ms | 35 ms | 35 ms | 4 ms |
| Peak host memory | **176.9 MB** | 260.0 MB | 182.0 MB | 189.6 MB | 184.1 MB | 190.9 MB | 221.1 MB | 452.3 MB | 210.7 MB | 188.2 MB |
| Host CPU time, whole suite | **59.39 s** | 637.05 s | 108.86 s | 105.15 s | 222.75 s | 128.14 s | 137.63 s | 366.05 s | 214.74 s | 203.54 s |
| Runs passed | **100%** | 56% | **100%** | 97% | 96% | 97% | 97% | 97% | **100%** | 95% |
| aria_hidden_flow | **1.29 s** | 22.79 s | 3.49 s | 3.08 s | 2.28 s | 3.83 s | 5.84 s | 12.55 s | 4.52 s | 2.08 s |
| async_states | **3.49 s** | — | 4.43 s | 4.08 s | 4.41 s | 6.07 s | 7.73 s | 12.63 s | 6.08 s | 3.90 s |
| cart_totals | **1.28 s** | 23.39 s | 2.84 s | 2.52 s | 3.45 s | 4.01 s | 6.18 s | 11.63 s | 4.94 s | 1.91 s |
| checkout_review | **1.34 s** | 22.78 s | 2.91 s | 1.87 s | 2.03 s | 3.77 s | 6.23 s | 10.33 s | 4.94 s | 2.03 s |
| context_menu_trap | **1.67 s** | 47.88 s | 3.04 s | 2.36 s | 3.25 s | 5.16 s | 7.51 s | 13.34 s | 4.90 s | 2.16 s |
| control_inventory | **3.38 s** | — | 5.77 s | — | 7.24 s | 9.44 s | 8.76 s | 15.25 s | 8.26 s | — |
| date_picker | **1.05 s** | 52.33 s | 2.84 s | 2.09 s | 3.32 s | 5.30 s | 5.85 s | 11.17 s | 4.83 s | 1.71 s |
| debounced_search | **2.50 s** | 21.95 s | 4.06 s | 3.59 s | 3.77 s | 4.69 s | 6.33 s | 9.85 s | 5.24 s | 2.87 s |
| deferred_dialog | **1.62 s** | — | 3.05 s | 2.11 s | 3.18 s | 3.81 s | 4.91 s | — | 4.70 s | 2.28 s |
| div_soup | **1.01 s** | 47.35 s | 3.15 s | 3.49 s | 4.10 s | 4.67 s | 5.56 s | 10.12 s | 5.78 s | 1.95 s |
| filter_deep_link | **1.04 s** | 16.80 s | 2.12 s | 1.61 s | 1.51 s | 2.45 s | 4.08 s | 7.29 s | 3.62 s | 1.44 s |
| gift_card_purchase | **1.16 s** | — | 2.74 s | 1.97 s | 2.54 s | 3.66 s | 5.57 s | 9.35 s | 5.40 s | 2.20 s |
| iframe_form | **1.05 s** | — | 2.34 s | 2.25 s | 3.27 s | 3.90 s | 4.55 s | 8.73 s | 4.74 s | 1.90 s |
| infinite_scroll | **3.33 s** | — | 5.07 s | 5.50 s | 4.09 s | 5.38 s | 7.96 s | 10.60 s | 9.14 s | 3.83 s |
| kanban_board | **1.60 s** | — | 3.26 s | 2.36 s | 5.85 s | 7.43 s | 6.76 s | 8.93 s | 4.95 s | 3.19 s |
| login_form | **1.18 s** | 47.47 s | 3.00 s | 2.78 s | 3.11 s | 4.93 s | 4.67 s | 9.27 s | 5.00 s | 1.89 s |
| lying_labels | **1.04 s** | 26.89 s | 3.44 s | 2.62 s | 2.64 s | 4.13 s | 4.94 s | 8.89 s | 4.63 s | 1.50 s |
| native_dialogs | **1.17 s** | — | 2.86 s | 1.96 s | 2.10 s | 3.37 s | 4.73 s | 9.83 s | 5.60 s | 2.07 s |
| new_tab_flow | **1.10 s** | — | 2.94 s | 2.83 s | 3.33 s | 3.91 s | 5.36 s | 9.64 s | 4.20 s | 1.60 s |
| newsletter_signup | **0.84 s** | 25.78 s | 2.01 s | 1.41 s | 1.67 s | 3.19 s | 4.31 s | 8.10 s | 4.06 s | 1.76 s |
| onboarding_wizard | **2.27 s** | — | 6.30 s | 6.10 s | 12.67 s | 14.73 s | 8.38 s | 15.27 s | 10.36 s | **2.22 s** |
| order_history | **1.07 s** | 23.97 s | 2.28 s | 1.76 s | 2.42 s | 3.86 s | 5.01 s | 8.07 s | 4.08 s | 1.56 s |
| otp_auto_advance | **1.59 s** | — | 3.36 s | 2.60 s | 3.05 s | 4.12 s | 5.61 s | 10.89 s | 5.31 s | 2.45 s |
| overlay_trap | **2.18 s** | 28.09 s | 3.62 s | 3.44 s | 3.65 s | 5.82 s | 6.33 s | 13.50 s | 6.84 s | 2.95 s |
| playbook_cleanup | **1.19 s** | 55.74 s | 2.83 s | 2.26 s | 2.93 s | 5.19 s | 6.69 s | 12.13 s | 4.88 s | 1.96 s |
| price_sorting | **1.14 s** | 15.66 s | 2.04 s | 1.89 s | 2.04 s | 2.91 s | 5.10 s | 8.58 s | 4.06 s | 1.66 s |
| product_reviews | **1.07 s** | 16.75 s | 1.93 s | 1.52 s | 1.61 s | 2.61 s | 4.35 s | 8.20 s | 4.03 s | 1.46 s |
| promo_storefront | **2.13 s** | 50.34 s | 3.53 s | 2.54 s | 3.05 s | 3.75 s | 5.32 s | 8.34 s | 4.82 s | 2.53 s |
| saved_addresses | **0.97 s** | 20.79 s | 2.33 s | 1.65 s | 2.10 s | 3.78 s | 5.27 s | 8.29 s | 4.31 s | 1.39 s |
| shadow_dom_form | **1.59 s** | — | 2.88 s | 2.12 s | 3.00 s | 4.54 s | — | 9.89 s | 5.81 s | 2.43 s |
| stale_dom | **1.36 s** | — | 2.65 s | 1.96 s | 2.73 s | — | 5.90 s | 10.95 s | 5.14 s | 2.09 s |
| sticky_chrome | **1.07 s** | — | 2.06 s | 1.62 s | 2.10 s | 3.38 s | 4.69 s | 8.35 s | 4.07 s | 1.67 s |
| virtualized_table | **5.25 s** | — | 38.21 s | 47.51 s | — | 13.59 s | 46.38 s | 40.64 s | 74.42 s | — |
| wishlist | **0.99 s** | 47.15 s | 2.30 s | 1.98 s | 2.72 s | 3.92 s | 4.33 s | 8.67 s | 4.03 s | 1.44 s |
| Whole app suite (sum) | **56.01 s** | — | 141.70 s | — | — | — | — | — | 247.68 s | — |
| App flows passed | **100%** | 56% | **100%** | 97% | 96% | 97% | 97% | 97% | **100%** | 95% |

</details>

### Chrome on a Pixel 7 emulator (Linux runner)

![Chrome on a Pixel 7 emulator (Linux runner)](docs/bench/chrome-on-a-pixel-7-emulator-linux-runner.svg)

Chromium on a Pixel 7 emulator (API 36, Google APIs): Chromium 159.0.8154.0 (org.chromium.chrome); GitHub ubuntu-latest runner (4 vCPU, 16 GB), Android emulator on KVM.

Not measured: maestro, which reads the page through Android's accessibility tree: from Chrome 158 an ordinary tab builds that tree only while an accessibility service runs, and Maestro's driver (its UiAutomation) suppresses every accessibility service while it is connected, so it sees no page.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 36 | 0 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 3 | 27 | 30 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 0 | 8 | 8 |
| [appium](https://github.com/appium/appium) | 0 | 0 | 5 | 5 |

![Chrome on a Pixel 7 emulator (Linux runner): every scenario](docs/bench/chrome-on-a-pixel-7-emulator-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | appium |
|---|---:|---:|---:|---:|---:|
| Install size | **3.0 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 147.7 MB |
| CLI start (--version) | **1 ms** | 249 ms | 102 ms | 70 ms | 72 ms |
| Peak host memory | **4.5 MB** | 140.2 MB | 84.1 MB | 71.0 MB | 211.8 MB |
| Host CPU time, whole suite | **1.12 s** | 35.23 s | 22.02 s | 21.37 s | 124.19 s |
| Runs passed | **100%** | **100%** | 93% | 68% | 71% |
| aria_hidden_flow | **6.12 s** | 8.09 s | 16.36 s | 11.31 s | — |
| async_states | **8.95 s** | 10.81 s | 23.82 s | 13.62 s | 19.12 s |
| cart_totals | **5.35 s** | 7.43 s | 16.21 s | 9.71 s | 14.10 s |
| checkout_review | **6.07 s** | 8.55 s | 15.86 s | 11.02 s | 15.84 s |
| context_menu_trap | **5.15 s** | 7.21 s | 19.18 s | 9.66 s | 13.78 s |
| control_inventory | **8.61 s** | 11.33 s | 31.03 s | — | 22.81 s |
| date_picker | **6.79 s** | 9.45 s | 25.75 s | 14.72 s | 20.28 s |
| debounced_search | **7.18 s** | 8.82 s | 18.76 s | 12.15 s | 15.53 s |
| deferred_dialog | **5.03 s** | 7.12 s | 10.83 s | — | — |
| div_soup | **6.55 s** | 9.38 s | 28.08 s | 15.53 s | — |
| filter_deep_link | **6.54 s** | 8.94 s | 15.58 s | 10.85 s | 15.87 s |
| gift_card_purchase | **5.55 s** | 6.92 s | 18.84 s | 9.66 s | 13.64 s |
| iframe_form | **5.20 s** | 8.14 s | 20.57 s | 10.61 s | 15.61 s |
| infinite_scroll | **7.81 s** | 9.54 s | 22.08 s | 13.09 s | 16.05 s |
| kanban_board | **6.13 s** | 7.68 s | 23.69 s | — | — |
| login_form | **7.01 s** | 8.76 s | 27.28 s | 13.32 s | — |
| lying_labels | **6.62 s** | 9.08 s | 20.55 s | — | 19.41 s |
| native_dialogs | **6.85 s** | 8.85 s | 14.53 s | — | 17.09 s |
| new_tab_flow | **7.61 s** | 9.92 s | 26.48 s | — | 20.45 s |
| newsletter_signup | **5.64 s** | 7.40 s | 20.24 s | 9.29 s | 13.72 s |
| onboarding_wizard | **11.73 s** | 13.58 s | 100.83 s | 37.95 s | 45.74 s |
| order_history | **4.81 s** | 6.96 s | 14.09 s | 8.40 s | — |
| otp_auto_advance | **6.38 s** | 9.06 s | 17.80 s | 11.47 s | 16.80 s |
| overlay_trap | **6.37 s** | 8.97 s | 17.78 s | 12.23 s | 17.21 s |
| playbook_cleanup | **5.53 s** | 7.67 s | 23.41 s | 11.72 s | 14.41 s |
| price_sorting | **3.97 s** | 5.81 s | 11.54 s | 7.03 s | 11.10 s |
| product_reviews | **5.78 s** | 8.00 s | 15.67 s | 10.34 s | 16.04 s |
| promo_storefront | **7.05 s** | 9.61 s | 22.61 s | — | — |
| saved_addresses | **4.80 s** | 6.84 s | 15.51 s | — | 12.68 s |
| shadow_dom_form | **5.11 s** | 7.35 s | 15.14 s | 9.97 s | 14.83 s |
| stale_dom | **4.64 s** | 6.31 s | — | 9.21 s | 13.15 s |
| sticky_chrome | **5.86 s** | 7.45 s | 14.68 s | 9.21 s | — |
| virtualized_table | **42.90 s** | 61.29 s | — | 116.15 s | 124.53 s |
| wishlist | **6.36 s** | 9.50 s | 24.75 s | 13.86 s | — |
| Whole app suite (sum) | **252.05 s** | 341.81 s | — | — | — |
| App flows passed | **100%** | **100%** | 93% | 68% | 71% |

</details>
<!-- benchmark-web-phone:end -->

<!-- benchmark-firefox:start -->
Each of the 123 performance events is a medal event. A performance metric is an event of its own on each platform and host (Firefox (Linux runner), Firefox (Windows runner), Firefox (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 123 | 0 | 0 | 123 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 8 | 18 | 32 |
| [playwright](https://github.com/microsoft/playwright) | 1 | 101 | 10 | 112 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 7 | 9 | 16 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 6 | 69 | 75 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 5 | 51 | 56 |

### Firefox (Linux runner)

![Firefox (Linux runner)](docs/bench/firefox-linux-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub Linux runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 2 | 7 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 4 | 37 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 5 | 25 | 30 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 3 | 14 | 17 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 3 | 5 |

![Firefox (Linux runner): every scenario](docs/bench/firefox-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **1 ms** | 232 ms | 100 ms | 71 ms | 21 ms | 21 ms |
| Peak host memory | **347.9 MB** | 372.1 MB | 521.4 MB | 527.6 MB | 516.0 MB | 376.1 MB |
| Host CPU time, whole suite | **58.42 s** | 96.34 s | 235.39 s | 320.94 s | 337.60 s | 150.12 s |
| Runs passed | **100%** | 97% | 97% | 98% | 97% | **100%** |
| aria_hidden_flow | **0.93 s** | 2.24 s | 2.39 s | 2.38 s | 5.62 s | 3.58 s |
| async_states | **2.98 s** | 4.23 s | 4.45 s | 4.65 s | 8.01 s | 5.67 s |
| cart_totals | **0.78 s** | 1.79 s | 2.13 s | 2.21 s | 4.49 s | 2.84 s |
| checkout_review | **0.97 s** | 2.77 s | 2.72 s | 2.76 s | 5.86 s | 3.99 s |
| context_menu_trap | **0.87 s** | 1.94 s | 2.38 s | 2.36 s | 4.85 s | 3.06 s |
| control_inventory | **2.01 s** | 4.21 s | 4.63 s | 5.07 s | 9.06 s | 5.75 s |
| date_picker | **0.96 s** | 2.43 s | 2.78 s | 2.95 s | 5.90 s | 3.84 s |
| debounced_search | **2.21 s** | 3.45 s | 3.72 s | 3.79 s | 7.02 s | 4.95 s |
| deferred_dialog | **1.69 s** | 3.04 s | 2.88 s | 3.11 s | — | 3.71 s |
| div_soup | **1.07 s** | 2.60 s | 3.22 s | 3.17 s | 6.45 s | 4.26 s |
| filter_deep_link | **0.76 s** | 1.48 s | 1.86 s | 1.85 s | 4.43 s | 2.79 s |
| gift_card_purchase | **1.35 s** | 3.05 s | 3.75 s | 3.61 s | 7.64 s | 4.70 s |
| iframe_form | **0.93 s** | 2.29 s | 2.67 s | 2.57 s | 5.72 s | 3.80 s |
| infinite_scroll | **3.07 s** | 4.79 s | 4.82 s | 4.78 s | 8.22 s | 6.76 s |
| kanban_board | **1.61 s** | 1.94 s | 2.19 s | 2.98 s | 4.99 s | 3.07 s |
| login_form | **1.09 s** | 2.71 s | 2.93 s | 2.85 s | 6.54 s | 4.19 s |
| lying_labels | **0.77 s** | 1.74 s | 1.89 s | 2.19 s | 4.57 s | 2.91 s |
| native_dialogs | **1.43 s** | 3.13 s | 3.70 s | 3.85 s | 7.30 s | 4.73 s |
| new_tab_flow | **0.99 s** | 2.31 s | 2.42 s | 2.64 s | 5.78 s | 3.69 s |
| newsletter_signup | **1.03 s** | 2.29 s | 2.76 s | 2.66 s | 5.95 s | 3.91 s |
| onboarding_wizard | **1.33 s** | 3.54 s | 3.24 s | 4.32 s | 7.84 s | 4.91 s |
| order_history | **1.00 s** | 2.68 s | 2.79 s | 2.95 s | 6.19 s | 4.27 s |
| otp_auto_advance | **1.12 s** | 2.61 s | 2.42 s | 2.47 s | 5.02 s | 3.33 s |
| overlay_trap | **1.79 s** | 3.14 s | 3.60 s | 3.87 s | 7.95 s | 4.69 s |
| playbook_cleanup | **0.97 s** | 2.31 s | 2.94 s | 2.85 s | 5.85 s | 3.66 s |
| price_sorting | **0.91 s** | 2.63 s | 2.74 s | 2.81 s | 5.84 s | 3.91 s |
| product_reviews | **0.76 s** | 1.63 s | 2.07 s | 2.12 s | 4.50 s | 2.71 s |
| promo_storefront | **2.15 s** | 3.56 s | 3.70 s | 3.74 s | 7.21 s | 4.77 s |
| saved_addresses | **0.81 s** | 1.85 s | 2.06 s | 2.27 s | 4.75 s | 3.07 s |
| shadow_dom_form | **1.30 s** | 2.97 s | 3.49 s | 3.49 s | 7.47 s | 4.60 s |
| stale_dom | **0.90 s** | 2.28 s | 2.40 s | 2.50 s | 5.71 s | 3.65 s |
| sticky_chrome | **0.96 s** | 2.30 s | 2.68 s | 2.77 s | 5.70 s | 3.86 s |
| virtualized_table | **3.85 s** | — | — | — | 15.53 s | 23.70 s |
| wishlist | **1.03 s** | 2.60 s | 2.85 s | 3.01 s | 6.16 s | 4.12 s |
| Whole app suite (sum) | **46.38 s** | — | — | — | — | 157.43 s |
| App flows passed | **100%** | 97% | 97% | 98% | 97% | **100%** |

</details>

### Firefox (Windows runner)

![Firefox (Windows runner)](docs/bench/firefox-windows-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub Windows runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 2 | 14 | 18 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 35 | 2 | 37 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 3 | 3 | 6 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 0 | 23 | 23 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 0 | 21 | 21 |

![Firefox (Windows runner): every scenario](docs/bench/firefox-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **4 ms** | 312 ms | 158 ms | 115 ms | 39 ms | 42 ms |
| Peak host memory | **7.1 MB** | 96.9 MB | 68.4 MB | 52.2 MB | 36.6 MB | 36.7 MB |
| Host CPU time, whole suite | **98.69 s** | 177.27 s | 355.73 s | 191.42 s | 563.59 s | 272.41 s |
| Runs passed | **100%** | 97% | 98% | 97% | 96% | **100%** |
| aria_hidden_flow | **1.33 s** | 4.15 s | 6.26 s | 6.02 s | 25.21 s | 5.91 s |
| async_states | **3.20 s** | 5.93 s | 7.45 s | 7.64 s | 14.96 s | 6.99 s |
| cart_totals | **1.23 s** | 4.72 s | 6.12 s | 6.37 s | 13.33 s | 5.84 s |
| checkout_review | **1.12 s** | 3.22 s | 3.73 s | 3.68 s | 8.29 s | 4.69 s |
| context_menu_trap | **1.35 s** | 3.52 s | 4.61 s | 4.29 s | 8.86 s | 5.22 s |
| control_inventory | **2.00 s** | 4.74 s | 6.63 s | 7.11 s | 13.98 s | 6.58 s |
| date_picker | **1.47 s** | 4.26 s | 5.68 s | 6.37 s | 25.42 s | 5.98 s |
| debounced_search | **2.43 s** | 6.17 s | 8.38 s | 8.21 s | 13.24 s | 7.37 s |
| deferred_dialog | **2.24 s** | 4.54 s | 6.46 s | 7.19 s | — | 6.35 s |
| div_soup | **1.14 s** | 3.27 s | 3.89 s | 3.91 s | 8.36 s | 4.85 s |
| filter_deep_link | **1.10 s** | 2.89 s | 3.92 s | 3.87 s | 8.49 s | 4.53 s |
| gift_card_purchase | **1.41 s** | 3.78 s | 5.47 s | 5.63 s | 11.72 s | 5.60 s |
| iframe_form | **1.40 s** | 4.36 s | 6.06 s | 6.05 s | 24.82 s | 6.12 s |
| infinite_scroll | **3.41 s** | 6.06 s | 8.53 s | 8.08 s | 13.81 s | 8.65 s |
| kanban_board | **2.14 s** | 4.26 s | 6.51 s | 6.27 s | 12.21 s | 6.17 s |
| login_form | **1.04 s** | 3.03 s | 3.41 s | 3.54 s | 7.62 s | 4.49 s |
| lying_labels | **1.07 s** | 3.37 s | 3.89 s | 3.94 s | 8.52 s | 4.81 s |
| native_dialogs | **1.43 s** | 3.65 s | 5.22 s | 5.38 s | 11.31 s | 5.50 s |
| new_tab_flow | **1.45 s** | 4.11 s | 5.68 s | 5.71 s | 24.69 s | 5.80 s |
| newsletter_signup | **1.35 s** | 3.71 s | 5.25 s | 5.49 s | 11.11 s | 5.40 s |
| onboarding_wizard | **2.23 s** | 5.74 s | 7.53 s | 7.99 s | 14.50 s | 8.15 s |
| order_history | **0.97 s** | 3.13 s | 3.48 s | 3.72 s | 7.65 s | 4.63 s |
| otp_auto_advance | **1.40 s** | 3.88 s | 4.17 s | 4.43 s | 8.73 s | 4.93 s |
| overlay_trap | **1.76 s** | 3.75 s | 5.73 s | 5.86 s | 11.72 s | 5.48 s |
| playbook_cleanup | **1.64 s** | 4.01 s | 7.88 s | 7.51 s | 25.03 s | 6.10 s |
| price_sorting | **1.26 s** | 3.38 s | 4.76 s | 4.75 s | 10.56 s | 5.36 s |
| product_reviews | **1.21 s** | 3.10 s | 5.16 s | 4.96 s | 10.62 s | 5.14 s |
| promo_storefront | **2.11 s** | 4.32 s | 4.78 s | 4.78 s | 8.56 s | 5.22 s |
| saved_addresses | **1.16 s** | 3.40 s | 3.96 s | 3.86 s | 8.25 s | 4.69 s |
| shadow_dom_form | **1.32 s** | 3.63 s | 5.03 s | 5.11 s | 11.30 s | 5.39 s |
| stale_dom | **1.45 s** | 3.93 s | 5.70 s | 5.61 s | 25.13 s | 5.75 s |
| sticky_chrome | **1.28 s** | 3.62 s | 5.88 s | 5.31 s | 10.85 s | 5.58 s |
| virtualized_table | **4.79 s** | — | — | — | 24.56 s | 34.00 s |
| wishlist | **1.02 s** | 3.09 s | 3.56 s | 3.60 s | 7.62 s | 4.55 s |
| Whole app suite (sum) | **56.90 s** | — | — | — | — | 221.82 s |
| App flows passed | **100%** | 97% | 98% | 97% | 96% | **100%** |

</details>

### Firefox (macOS runner)

![Firefox (macOS runner)](docs/bench/firefox-macos-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub macOS runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 2 | 7 |
| [playwright](https://github.com/microsoft/playwright) | 1 | 33 | 4 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 2 | 16 | 18 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 3 | 5 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 1 | 21 | 22 |

![Firefox (macOS runner): every scenario](docs/bench/firefox-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **3 ms** | 270 ms | 116 ms | 83 ms | 35 ms | 35 ms |
| Peak host memory | **450.9 MB** | 465.4 MB | 672.3 MB | 648.5 MB | 511.3 MB | 468.5 MB |
| Host CPU time, whole suite | **99.59 s** | 198.24 s | 428.64 s | 407.89 s | 470.88 s | 286.36 s |
| Runs passed | **100%** | 98% | 97% | 97% | 96% | **100%** |
| aria_hidden_flow | **2.92 s** | 4.77 s | 5.97 s | 4.28 s | 10.16 s | 6.44 s |
| async_states | **5.32 s** | 6.23 s | 7.44 s | 8.02 s | 16.75 s | 8.87 s |
| cart_totals | **1.57 s** | 2.49 s | 3.44 s | 3.22 s | 7.42 s | 4.08 s |
| checkout_review | **4.49 s** | 5.83 s | 6.69 s | 6.02 s | 16.00 s | 10.37 s |
| context_menu_trap | **3.58 s** | 4.95 s | 6.37 s | 6.66 s | 14.16 s | 8.57 s |
| control_inventory | **3.75 s** | 5.69 s | 6.18 s | 7.71 s | 16.97 s | 9.66 s |
| date_picker | **3.36 s** | 4.62 s | 5.99 s | 5.28 s | 13.01 s | 7.71 s |
| debounced_search | **5.34 s** | 6.49 s | 7.66 s | 7.83 s | 18.76 s | 9.87 s |
| deferred_dialog | **2.70 s** | 3.77 s | 3.97 s | 4.33 s | — | 5.85 s |
| div_soup | **3.50 s** | 5.17 s | 6.31 s | 5.73 s | 14.22 s | 7.82 s |
| filter_deep_link | **3.55 s** | 4.12 s | 5.28 s | 5.20 s | 13.64 s | 7.03 s |
| gift_card_purchase | **2.99 s** | 4.20 s | 5.85 s | 5.60 s | 13.15 s | 6.71 s |
| iframe_form | **3.10 s** | 3.65 s | 4.70 s | 5.17 s | 11.49 s | 7.09 s |
| infinite_scroll | **5.34 s** | 6.64 s | 7.46 s | 7.96 s | 17.03 s | 10.87 s |
| kanban_board | **2.64 s** | **2.67 s** | 3.05 s | 3.89 s | 7.78 s | 4.17 s |
| login_form | **3.31 s** | 5.42 s | 5.64 s | 5.41 s | 15.06 s | 7.59 s |
| lying_labels | **3.60 s** | 4.65 s | 5.98 s | 6.45 s | 14.89 s | 8.10 s |
| native_dialogs | **2.72 s** | 4.04 s | 4.91 s | 5.16 s | 11.76 s | 7.22 s |
| new_tab_flow | **3.11 s** | 3.76 s | 4.90 s | 4.60 s | 12.25 s | 6.32 s |
| newsletter_signup | **2.60 s** | 3.86 s | 4.95 s | 4.81 s | 10.33 s | 5.80 s |
| onboarding_wizard | **2.29 s** | 4.07 s | 3.79 s | 5.66 s | 10.10 s | 5.83 s |
| order_history | **3.21 s** | 4.51 s | 6.74 s | 6.54 s | 16.94 s | 7.21 s |
| otp_auto_advance | **3.81 s** | 4.81 s | 6.01 s | 5.99 s | 16.31 s | 8.13 s |
| overlay_trap | **3.06 s** | 3.88 s | 4.54 s | 4.38 s | 11.08 s | 6.05 s |
| playbook_cleanup | **2.35 s** | 4.02 s | 5.35 s | 4.37 s | 12.35 s | 6.48 s |
| price_sorting | **2.52 s** | 3.16 s | 4.42 s | 4.46 s | 9.24 s | 5.23 s |
| product_reviews | **1.47 s** | 2.20 s | 2.79 s | 2.96 s | 6.39 s | 3.56 s |
| promo_storefront | **3.84 s** | 5.21 s | 5.85 s | 6.26 s | 12.67 s | 6.87 s |
| saved_addresses | **2.90 s** | 4.83 s | 5.22 s | 5.88 s | 13.38 s | 6.80 s |
| shadow_dom_form | **2.67 s** | 4.24 s | 4.91 s | 5.15 s | 11.56 s | 5.88 s |
| stale_dom | **2.97 s** | 3.64 s | 4.40 s | 5.11 s | 12.12 s | 6.04 s |
| sticky_chrome | **2.43 s** | 3.66 s | 5.34 s | 4.83 s | 10.74 s | 6.23 s |
| virtualized_table | **4.68 s** | — | — | — | 22.96 s | 26.03 s |
| wishlist | **2.42 s** | 3.67 s | 4.81 s | 5.66 s | 10.95 s | 6.11 s |
| Whole app suite (sum) | **110.10 s** | — | — | — | — | 256.56 s |
| App flows passed | **100%** | 98% | 97% | 97% | 96% | **100%** |

</details>
<!-- benchmark-firefox:end -->

<!-- benchmark-firefox-phone:start -->
Each of the 123 performance events is a medal event. A performance metric is an event of its own on each platform and host (Firefox as a Pixel 7 (Linux runner), Firefox as a Pixel 7 (Windows runner), Firefox as a Pixel 7 (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 123 | 0 | 0 | 123 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 9 | 13 | 28 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 4 | 8 | 60 | 72 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 4 | 6 | 63 | 73 |
| [cypress](https://github.com/cypress-io/cypress) | 4 | 5 | 7 | 16 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 99 | 2 | 101 |

### Firefox as a Pixel 7 (Linux runner)

![Firefox as a Pixel 7 (Linux runner)](docs/bench/firefox-as-a-pixel-7-linux-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub Linux runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 2 | 7 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 1 | 34 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 3 | 21 | 24 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 2 | 29 | 31 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 3 | 5 |

![Firefox as a Pixel 7 (Linux runner): every scenario](docs/bench/firefox-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **1 ms** | 294 ms | 111 ms | 79 ms | 23 ms | 24 ms |
| Peak host memory | **346.1 MB** | 367.9 MB | 528.9 MB | 507.6 MB | 516.2 MB | 370.7 MB |
| Host CPU time, whole suite | **67.86 s** | 114.22 s | 264.05 s | 344.68 s | 400.35 s | 180.48 s |
| Runs passed | **100%** | 91% | 97% | 97% | 97% | **100%** |
| aria_hidden_flow | **1.19 s** | 2.82 s | 3.33 s | 3.35 s | 7.03 s | 4.35 s |
| async_states | **2.86 s** | 3.76 s | 4.13 s | 4.20 s | 7.25 s | 5.05 s |
| cart_totals | **1.08 s** | 2.70 s | 3.20 s | 3.20 s | 6.65 s | 4.16 s |
| checkout_review | **1.04 s** | 2.50 s | 2.63 s | 2.73 s | 6.44 s | 4.05 s |
| context_menu_trap | **1.20 s** | 2.81 s | 3.30 s | 3.22 s | 7.24 s | 4.59 s |
| control_inventory | **1.89 s** | — | 4.26 s | 4.64 s | 8.63 s | 5.64 s |
| date_picker | **1.25 s** | 3.01 s | 3.55 s | 3.49 s | 7.30 s | 4.65 s |
| debounced_search | **2.07 s** | 3.16 s | 3.46 s | 3.44 s | 6.25 s | 4.33 s |
| deferred_dialog | **2.06 s** | 3.41 s | 3.93 s | 3.94 s | — | 5.08 s |
| div_soup | **1.15 s** | 2.77 s | 3.44 s | 3.25 s | 6.94 s | 4.44 s |
| filter_deep_link | **1.17 s** | 2.39 s | 3.18 s | 2.81 s | 7.04 s | 4.43 s |
| gift_card_purchase | **1.22 s** | 2.88 s | 3.36 s | 3.27 s | 7.34 s | 4.47 s |
| iframe_form | **1.19 s** | 2.89 s | 3.35 s | 3.10 s | 7.07 s | 4.53 s |
| infinite_scroll | **2.91 s** | 4.25 s | 4.36 s | 4.16 s | 7.38 s | 5.94 s |
| kanban_board | **1.95 s** | — | 3.25 s | 3.81 s | 7.16 s | 4.27 s |
| login_form | **1.14 s** | 2.60 s | 3.06 s | 3.05 s | 6.89 s | 4.20 s |
| lying_labels | **1.19 s** | 2.80 s | 3.23 s | 2.98 s | 7.22 s | 4.59 s |
| native_dialogs | **1.31 s** | 2.88 s | 3.35 s | 3.31 s | 7.04 s | 4.45 s |
| new_tab_flow | **1.26 s** | 2.88 s | 3.40 s | 3.39 s | 7.08 s | 4.39 s |
| newsletter_signup | **0.84 s** | 1.93 s | 2.41 s | 2.41 s | 5.10 s | 3.23 s |
| onboarding_wizard | **1.83 s** | 4.50 s | 4.58 s | 5.49 s | 10.25 s | 6.56 s |
| order_history | **1.09 s** | 2.59 s | 3.10 s | 3.10 s | 6.70 s | 4.22 s |
| otp_auto_advance | **1.46 s** | 3.54 s | 3.49 s | 3.36 s | 7.41 s | 4.80 s |
| overlay_trap | **1.68 s** | 2.99 s | 3.67 s | 3.52 s | 7.78 s | 4.61 s |
| playbook_cleanup | **1.21 s** | 2.83 s | 3.38 s | 3.34 s | 7.08 s | 4.36 s |
| price_sorting | **0.77 s** | 1.87 s | 2.26 s | 2.11 s | 4.89 s | 3.08 s |
| product_reviews | **1.04 s** | 2.60 s | 3.04 s | 2.81 s | 6.59 s | 3.95 s |
| promo_storefront | **2.22 s** | 3.47 s | 3.81 s | 4.03 s | 7.73 s | 4.95 s |
| saved_addresses | **1.13 s** | 2.72 s | 3.14 s | 3.20 s | 6.94 s | 4.44 s |
| shadow_dom_form | **1.30 s** | 2.94 s | 3.41 s | 3.44 s | 7.55 s | 4.64 s |
| stale_dom | **1.17 s** | 2.83 s | 3.29 s | 3.30 s | 7.01 s | 4.31 s |
| sticky_chrome | **0.82 s** | 1.90 s | 2.14 s | 2.14 s | 4.89 s | 3.21 s |
| virtualized_table | **4.19 s** | — | — | — | 20.02 s | 27.55 s |
| wishlist | **1.14 s** | 2.70 s | 3.34 s | 3.18 s | 6.81 s | 4.35 s |
| Whole app suite (sum) | **51.04 s** | — | — | — | — | 175.89 s |
| App flows passed | **100%** | 91% | 97% | 97% | 97% | **100%** |

</details>

### Firefox as a Pixel 7 (Windows runner)

![Firefox as a Pixel 7 (Windows runner)](docs/bench/firefox-as-a-pixel-7-windows-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub Windows runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 10 | 15 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 3 | 1 | 6 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 2 | 20 | 24 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 0 | 16 | 18 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 0 | 33 |

![Firefox as a Pixel 7 (Windows runner): every scenario](docs/bench/firefox-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **5 ms** | 393 ms | 224 ms | 152 ms | 48 ms | 48 ms |
| Peak host memory | **7.1 MB** | 95.4 MB | 67.4 MB | 51.2 MB | 36.4 MB | 36.5 MB |
| Host CPU time, whole suite | **123.16 s** | 206.38 s | 397.94 s | 241.09 s | 677.95 s | 325.30 s |
| Runs passed | **100%** | 91% | **97%** | **98%** | **97%** | **99%** |
| aria_hidden_flow | **1.65 s** | 6.38 s | 8.31 s | 7.87 s | 13.10 s | 7.36 s |
| async_states | **3.55 s** | 5.48 s | 7.59 s | 7.44 s | 14.47 s | 7.41 s |
| cart_totals | **1.66 s** | 4.05 s | 5.10 s | 5.25 s | 12.45 s | 6.02 s |
| checkout_review | **1.40 s** | 3.88 s | 5.45 s | 5.41 s | 13.52 s | 5.41 s |
| context_menu_trap | **1.90 s** | 4.59 s | 7.52 s | 7.26 s | 13.23 s | 6.84 s |
| control_inventory | **2.18 s** | — | 6.21 s | 6.53 s | 13.48 s | 7.09 s |
| date_picker | **1.54 s** | 4.51 s | 6.42 s | 6.43 s | 11.65 s | 6.25 s |
| debounced_search | **2.71 s** | 4.94 s | 6.52 s | 6.82 s | 13.48 s | 6.80 s |
| deferred_dialog | **2.50 s** | 4.44 s | 6.33 s | 6.03 s | — | 6.52 s |
| div_soup | **1.58 s** | 3.87 s | 5.24 s | 6.29 s | 11.20 s | 5.59 s |
| filter_deep_link | **1.56 s** | 3.45 s | 5.71 s | 5.65 s | 12.90 s | 6.19 s |
| gift_card_purchase | **1.59 s** | 3.82 s | 5.05 s | 5.04 s | 12.08 s | 6.06 s |
| iframe_form | **1.60 s** | 5.63 s | 7.01 s | 7.98 s | 12.51 s | 7.93 s |
| infinite_scroll | **3.58 s** | 5.87 s | 7.75 s | 7.50 s | 14.51 s | 8.66 s |
| kanban_board | **2.45 s** | — | 5.22 s | 6.03 s | 12.52 s | 6.13 s |
| login_form | **1.43 s** | 4.46 s | 5.62 s | 5.98 s | 11.81 s | 6.02 s |
| lying_labels | **1.59 s** | 4.18 s | 5.70 s | 5.72 s | 13.06 s | 6.37 s |
| native_dialogs | **1.68 s** | 3.58 s | 4.99 s | 5.13 s | 11.70 s | 6.03 s |
| new_tab_flow | **1.57 s** | 4.81 s | 8.39 s | 5.99 s | 13.38 s | 6.79 s |
| newsletter_signup | **1.65 s** | 3.63 s | 5.53 s | 5.35 s | 12.37 s | 5.86 s |
| onboarding_wizard | **2.46 s** | 5.80 s | 7.22 s | 7.62 s | 15.74 s | 8.95 s |
| order_history | **1.39 s** | 3.63 s | 5.16 s | 5.24 s | 10.84 s | 5.65 s |
| otp_auto_advance | **1.87 s** | 4.41 s | 6.06 s | 6.33 s | 13.36 s | 6.55 s |
| overlay_trap | **2.01 s** | 3.90 s | 5.58 s | 5.64 s | 12.34 s | 5.93 s |
| playbook_cleanup | **1.47 s** | 4.07 s | 7.35 s | 6.97 s | 11.60 s | 6.06 s |
| price_sorting | **1.44 s** | 3.39 s | 5.20 s | 5.28 s | 12.37 s | 5.59 s |
| product_reviews | **1.55 s** | 3.42 s | 5.05 s | 5.26 s | 12.10 s | 5.74 s |
| promo_storefront | **2.45 s** | 4.64 s | 7.64 s | 6.90 s | 12.12 s | 6.13 s |
| saved_addresses | **1.51 s** | 4.15 s | 5.96 s | 5.84 s | 13.04 s | 6.44 s |
| shadow_dom_form | **1.69 s** | 3.93 s | 4.98 s | 5.21 s | 12.43 s | 6.14 s |
| stale_dom | **1.31 s** | 4.65 s | 6.70 s | 6.02 s | 12.23 s | 5.64 s |
| sticky_chrome | **1.50 s** | 3.59 s | 5.42 s | 5.65 s | 12.42 s | 5.80 s |
| virtualized_table | **5.15 s** | — | — | — | 27.74 s | 36.01 s |
| wishlist | **1.54 s** | 4.25 s | 5.94 s | 7.15 s | 12.84 s | 6.31 s |
| Whole app suite (sum) | **66.71 s** | — | — | — | — | 248.26 s |
| App flows passed | **100%** | 91% | **97%** | **98%** | **97%** | **99%** |

</details>

### Firefox as a Pixel 7 (macOS runner)

![Firefox as a Pixel 7 (macOS runner)](docs/bench/firefox-as-a-pixel-7-macos-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub macOS runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 4 | 18 | 24 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 3 | 19 | 24 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 1 | 6 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 0 | 3 | 5 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 1 | 34 |

![Firefox as a Pixel 7 (macOS runner): every scenario](docs/bench/firefox-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **3 ms** | 318 ms | 140 ms | 79 ms | 36 ms | 34 ms |
| Peak host memory | **450.8 MB** | 461.7 MB | 675.2 MB | 613.7 MB | 511.9 MB | 465.3 MB |
| Host CPU time, whole suite | **93.34 s** | 194.22 s | 426.34 s | 247.76 s | 454.38 s | 282.10 s |
| Runs passed | **100%** | 92% | **97%** | **99%** | **97%** | **100%** |
| aria_hidden_flow | **3.98 s** | 5.05 s | 6.38 s | 6.36 s | 17.79 s | 8.27 s |
| async_states | **5.12 s** | 6.34 s | 7.72 s | 8.14 s | 19.39 s | 9.15 s |
| cart_totals | **2.88 s** | 4.46 s | 5.33 s | 5.87 s | 12.26 s | 6.75 s |
| checkout_review | **2.85 s** | 3.79 s | 5.20 s | 4.43 s | 11.37 s | 6.38 s |
| context_menu_trap | **1.71 s** | 2.62 s | 3.28 s | 3.34 s | 7.32 s | 4.51 s |
| control_inventory | **3.47 s** | — | 7.36 s | 8.04 s | 16.92 s | 7.43 s |
| date_picker | **3.19 s** | 4.57 s | 4.81 s | 5.56 s | 12.87 s | 7.24 s |
| debounced_search | **4.32 s** | 5.62 s | 6.35 s | 6.77 s | 16.20 s | 8.29 s |
| deferred_dialog | **3.91 s** | 4.99 s | 6.11 s | 6.21 s | — | 7.90 s |
| div_soup | **2.72 s** | 4.16 s | 4.92 s | 4.90 s | 11.77 s | 6.76 s |
| filter_deep_link | **1.62 s** | 2.33 s | 2.83 s | 2.74 s | 7.00 s | 3.80 s |
| gift_card_purchase | **2.92 s** | 5.18 s | 5.80 s | 4.75 s | 15.70 s | 7.10 s |
| iframe_form | **2.59 s** | 3.86 s | 5.41 s | 4.61 s | 11.82 s | 6.93 s |
| infinite_scroll | **4.92 s** | 6.47 s | 6.98 s | 7.11 s | 15.48 s | 9.69 s |
| kanban_board | **3.15 s** | — | 4.71 s | 5.68 s | 12.39 s | 6.10 s |
| login_form | **2.89 s** | 4.18 s | 5.15 s | 4.75 s | 9.32 s | 7.06 s |
| lying_labels | **1.60 s** | 2.29 s | 2.66 s | 2.75 s | 6.35 s | 3.67 s |
| native_dialogs | **2.30 s** | 3.03 s | 3.24 s | 3.55 s | 8.57 s | 4.32 s |
| new_tab_flow | **3.46 s** | 4.39 s | 5.59 s | 5.58 s | 14.53 s | 7.65 s |
| newsletter_signup | **2.85 s** | 3.58 s | 5.15 s | 5.41 s | 13.23 s | 7.74 s |
| onboarding_wizard | **3.96 s** | 6.06 s | 6.60 s | 7.86 s | 15.35 s | 8.82 s |
| order_history | **3.14 s** | 4.13 s | 5.10 s | 4.71 s | 12.07 s | 6.39 s |
| otp_auto_advance | **1.73 s** | 3.02 s | 2.95 s | 3.00 s | 6.19 s | 3.61 s |
| overlay_trap | **2.20 s** | 2.89 s | 3.49 s | 3.58 s | 7.71 s | 4.45 s |
| playbook_cleanup | **3.32 s** | 4.24 s | 7.38 s | 5.73 s | 14.20 s | 7.91 s |
| price_sorting | **2.15 s** | 2.70 s | 3.83 s | 3.51 s | 9.51 s | 4.73 s |
| product_reviews | **2.24 s** | 3.62 s | 4.59 s | 4.14 s | 10.77 s | 5.96 s |
| promo_storefront | **3.53 s** | 4.87 s | 5.21 s | 5.65 s | 11.50 s | 6.39 s |
| saved_addresses | **1.48 s** | 2.17 s | 2.71 s | 2.95 s | 5.78 s | 3.41 s |
| shadow_dom_form | **1.61 s** | 2.40 s | 3.14 s | 3.34 s | 7.33 s | 4.12 s |
| stale_dom | **3.07 s** | 5.02 s | 5.57 s | 5.44 s | 13.28 s | 7.26 s |
| sticky_chrome | **2.40 s** | 3.15 s | 4.18 s | 4.44 s | 11.24 s | 6.52 s |
| virtualized_table | **6.13 s** | — | — | 6.95 s | 31.54 s | 33.17 s |
| wishlist | **2.17 s** | 3.27 s | 4.89 s | 4.63 s | 9.56 s | 5.36 s |
| Whole app suite (sum) | **101.60 s** | — | — | 172.49 s | — | 244.82 s |
| App flows passed | **100%** | 92% | **97%** | **99%** | **97%** | **100%** |

</details>
<!-- benchmark-firefox-phone:end -->

### Web benchmark in Safari

Safari runs on the macOS runner only, on the desktop, and only two tools can drive it: presto and Selenium, both through safaridriver, which allows one session at a time. Playwright's WebKit build is not Safari, and Puppeteer, Cypress and e2e have no Safari mode.

Between runs the harness idles for 12 seconds, outside any run's timer, for every tool. A Safari session started within about 10 seconds of the last one ending waits for Safari to finish closing it, whichever tool starts it (9.1 s with no idle, 0.9 s after 10 s, from a probe that is not kept in the repository); without the idle, both tools paid that on every flow and a flow's own time (0.5 to 2.3 s for presto) was hidden under it.

<!-- benchmark-safari:start -->
Each of the 41 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 36 | 5 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 10 | 27 | 0 | 37 |

### Safari (macOS runner)

![Safari (macOS runner)](docs/bench/safari-macos-runner.svg)

Safari 27.2 on macOS 26.7.3, 1280 x 800; GitHub macOS runner.

Not measured: playwright, puppeteer, cypress, e2e and maestro: none drives Safari (Playwright's WebKit build is not Safari; Puppeteer, Cypress and e2e have no Safari mode; Maestro's web mode is Chrome only).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 36 | 5 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 10 | 27 | 0 | 37 |

![Safari (macOS runner): every scenario](docs/bench/safari-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | selenium |
|---|---:|---:|
| Install size | **2.5 MB** | 25.7 MB |
| CLI start (--version) | **2 ms** | 103 ms |
| Peak host memory | **54.3 MB** | 66.8 MB |
| Host CPU time, whole suite | **8.43 s** | 18.49 s |
| Runs passed | **100%** | 92% |
| aria_hidden_flow | **2.94 s** | 4.07 s |
| async_states | **5.14 s** | 5.74 s |
| cart_totals | **1.58 s** | 1.85 s |
| checkout_review | **2.87 s** | 3.89 s |
| context_menu_trap | **3.84 s** | 4.27 s |
| control_inventory | **3.65 s** | 6.12 s |
| date_picker | **2.40 s** | 2.67 s |
| debounced_search | **4.08 s** | 4.33 s |
| deferred_dialog | **2.83 s** | **2.81 s** |
| div_soup | **2.88 s** | 3.00 s |
| filter_deep_link | **3.16 s** | 3.77 s |
| gift_card_purchase | **2.64 s** | 2.89 s |
| iframe_form | 2.76 s | **2.47 s** |
| infinite_scroll | **4.77 s** | **4.81 s** |
| kanban_board | **2.43 s** | 2.92 s |
| login_form | **2.88 s** | **2.93 s** |
| lying_labels | 2.88 s | **2.76 s** |
| native_dialogs | 2.94 s | **2.60 s** |
| new_tab_flow | **2.76 s** | 3.13 s |
| newsletter_signup | **2.65 s** | 2.83 s |
| onboarding_wizard | **3.59 s** | — |
| order_history | 2.28 s | **2.13 s** |
| otp_auto_advance | **3.06 s** | **3.00 s** |
| overlay_trap | **2.54 s** | 2.67 s |
| playbook_cleanup | **2.84 s** | 2.98 s |
| price_sorting | **1.67 s** | 1.89 s |
| product_reviews | **1.39 s** | 1.51 s |
| promo_storefront | **3.50 s** | 3.82 s |
| saved_addresses | **2.52 s** | 2.61 s |
| shadow_dom_form | **2.33 s** | — |
| stale_dom | **2.29 s** | **2.27 s** |
| sticky_chrome | **1.43 s** | 1.69 s |
| virtualized_table | **4.51 s** | — |
| wishlist | 2.47 s | **2.35 s** |
| Whole app suite (sum) | **98.48 s** | — |
| App flows passed | **100%** | 92% |

</details>
<!-- benchmark-safari:end -->





### Web benchmark in Safari on iOS

Safari on the iOS simulator, on the macOS runner, with two tools that can drive it: presto, which launches Safari and drives it through the simulator, and Maestro, which drives the same Safari through the accessibility tree. The flows are all 34 web flows of `bench/web-flows`, translated by `bench/ci/safari-ios-flows.py` into steps the simulator's Safari can run, and run in six groups, each on its own simulator. None is left out for failing: a flow a tool does not pass in at least most of its five runs shows as a dash and is no medal for it (5 of the 34 do that for both tools: `infinite_scroll`, `kanban_board`, `native_dialogs`, `onboarding_wizard` and `otp_auto_advance`). Selenium's safaridriver does not run on iOS, and Playwright, Puppeteer, Cypress and e2e have no Safari mode.

<!-- benchmark-safari-ios:start -->
Each of the 41 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (iOS simulator)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 34 | 0 | 0 | 34 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 22 | 0 | 23 |

### Safari (iOS simulator)

![Safari (iOS simulator)](docs/bench/safari-ios-simulator.svg)

Safari on bench (iOS 26.2 simulator); GitHub macos-26 runner (Apple Silicon, 3 vCPU, 7 GB).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 34 | 0 | 0 | 34 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 22 | 0 | 23 |

![Safari (iOS simulator): every scenario](docs/bench/safari-ios-simulator-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro |
|---|---:|---:|
| Install size | **2.5 MB** | 396.3 MB |
| CLI start (--version) | **4 ms** | 1329 ms |
| Peak host memory | **182.8 MB** | 232.1 MB |
| Host CPU time, whole suite | **190.77 s** | 852.50 s |
| Runs passed | **79%** | 46% |
| aria_hidden_flow | **124.01 s** | — |
| async_states | **26.92 s** | — |
| cart_totals | **31.37 s** | 59.20 s |
| checkout_review | **27.95 s** | 46.35 s |
| context_menu_trap | **29.94 s** | — |
| control_inventory | **38.86 s** | 80.20 s |
| date_picker | **41.43 s** | — |
| debounced_search | **31.77 s** | — |
| deferred_dialog | **20.77 s** | 42.64 s |
| div_soup | **27.65 s** | — |
| filter_deep_link | **27.39 s** | 64.02 s |
| gift_card_purchase | **47.84 s** | — |
| iframe_form | **25.16 s** | 52.13 s |
| infinite_scroll | — | — |
| kanban_board | — | — |
| login_form | **38.50 s** | 71.77 s |
| lying_labels | **22.91 s** | 40.95 s |
| native_dialogs | — | — |
| new_tab_flow | **31.22 s** | 71.49 s |
| newsletter_signup | **21.81 s** | 74.91 s |
| onboarding_wizard | — | — |
| order_history | **20.38 s** | 42.58 s |
| otp_auto_advance | — | — |
| overlay_trap | **25.28 s** | 42.06 s |
| playbook_cleanup | **65.62 s** | — |
| price_sorting | **22.13 s** | — |
| product_reviews | **22.30 s** | 43.61 s |
| promo_storefront | **20.74 s** | — |
| saved_addresses | **18.39 s** | 32.79 s |
| shadow_dom_form | **20.14 s** | 46.23 s |
| stale_dom | **23.77 s** | — |
| sticky_chrome | — | **59.32 s** |
| virtualized_table | **272.62 s** | — |
| wishlist | **26.58 s** | 45.21 s |
| Whole app suite (sum) | — | — |
| App flows passed | **79%** | 46% |

</details>
<!-- benchmark-safari-ios:end -->

## License

MIT, see [LICENSE](LICENSE). The faker word lists in `crates/presto/src/datafaker` come from
Datafaker and keep its Apache 2.0 license.
