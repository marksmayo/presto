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
See [docs/benchmark.md](docs/benchmark.md) for the metrics and how to run it.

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

<!-- benchmark:start -->
Each of the 182 performance events and 55 features is a medal event. A performance metric is an event of its own on each platform and host (Android (Linux runner), Android (Windows runner), iOS (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Overall**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 211 | 13 | 1 | 225 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 38 | 29 | 38 | 105 |
| [speedrun](https://github.com/hubastard/speedrun) | 35 | 78 | 13 | 126 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 27 | 4 | 8 | 39 |
| uiautomator | 6 | 6 | 32 | 44 |
| [argent](https://github.com/software-mansion/argent) | 5 | 30 | 28 | 63 |
| [e2e](https://github.com/tester-army/e2e) | 3 | 5 | 36 | 44 |
| [appium](https://github.com/appium/appium) | 3 | 3 | 14 | 20 |

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 166 | 13 | 1 | 180 |
| [speedrun](https://github.com/hubastard/speedrun) | 13 | 77 | 11 | 101 |
| uiautomator | 6 | 6 | 32 | 44 |
| [argent](https://github.com/software-mansion/argent) | 5 | 30 | 28 | 63 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 4 | 1 | 4 | 9 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 3 | 28 | 35 | 66 |
| [e2e](https://github.com/tester-army/e2e) | 3 | 5 | 36 | 44 |
| [appium](https://github.com/appium/appium) | 3 | 3 | 14 | 20 |

### Android (Linux runner)

![Android (Linux runner)](docs/bench/android-linux-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub ubuntu-latest runner (4 vCPU, 16 GB), Android emulator on KVM.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 57 | 3 | 1 | 61 |
| uiautomator | 6 | 6 | 32 | 44 |
| [speedrun](https://github.com/hubastard/speedrun) | 3 | 47 | 7 | 57 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 11 | 13 |
| [argent](https://github.com/software-mansion/argent) | 2 | 0 | 2 | 4 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 2 | 0 | 0 | 2 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 0 | 5 | 6 |
| [appium](https://github.com/appium/appium) | 1 | 0 | 2 | 3 |

![Android (Linux runner): every scenario](docs/bench/android-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | speedrun | presto | maestro | appium | uiautomator | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | 49.5 MB | 3.7 MB | 2.6 MB | 396.3 MB | 147.7 MB | **2.0 MB** | 42.8 MB | 244.2 MB |
| CLI start (--version) | 4 ms | 1 ms | **1 ms** | 1148 ms | 383 ms | 22 ms | 21 ms | 22 ms |
| Invalid flow reported | 9 ms | 2 ms | **1 ms** | 2086 ms | — | — | — | 755 ms |
| One-command flow (connect + run) | 2.57 s | 1.13 s | **0.53 s** | 12.59 s | 9.87 s | 1.80 s | 6.91 s | 1.60 s |
| App launch | 5.14 s | 1.81 s | **1.42 s** | 14.20 s | 9.08 s | 4.11 s | 10.05 s | 5.68 s |
| Navigation | 18.82 s | 5.24 s | **4.96 s** | 33.12 s | 21.70 s | 15.74 s | 21.51 s | 19.88 s |
| Scroll to element | 17.61 s | 3.74 s | **3.14 s** | 24.56 s | 25.91 s | 12.50 s | 16.67 s | 14.77 s |
| Text input | 12.79 s | 5.96 s | **4.77 s** | 38.41 s | 30.62 s | 10.60 s | 16.41 s | 13.87 s |
| Assertion burst | 6.05 s | 2.37 s | **1.47 s** | 16.69 s | 9.84 s | 4.09 s | 10.67 s | 6.81 s |
| Repeated taps | 24.29 s | 6.99 s | **6.79 s** | 43.85 s | 27.01 s | 21.95 s | 28.78 s | 26.82 s |
| Whole suite (sum of medians) | 84.68 s | 26.10 s | **22.55 s** | 170.83 s | 124.15 s | 68.99 s | 104.08 s | 87.83 s |
| Peak host memory | 26.1 MB | 5.4 MB | **2.3 MB** | 643.2 MB | 175.6 MB | 46.3 MB | 153.2 MB | 130.2 MB |
| Host CPU time, whole suite | 1.45 s | 1.08 s | **0.03 s** | 99.72 s | 10.76 s | 0.20 s | 15.73 s | 7.23 s |
| Peak device agent memory | 134.6 MB | 147.9 MB | 133.0 MB | 160.5 MB | 285.0 MB | 116.1 MB | — | **90.1 MB** |
| Runs passed | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** |
| app/animations | 148.10 s | 77.99 s | **33.94 s** | 830.11 s | 77.26 s | 51.03 s | 76.33 s | 197.41 s |
| app/appearance | 54.74 s | 12.75 s | **10.32 s** | 240.69 s | 63.63 s | 31.75 s | 38.44 s | 57.21 s |
| app/cart | 66.24 s | 21.28 s | **16.05 s** | — | — | 51.67 s | 47.75 s | — |
| app/chat | 45.97 s | 20.75 s | **18.51 s** | 183.71 s | 45.08 s | 27.14 s | 34.71 s | 58.53 s |
| app/deep_links | 39.52 s | 26.78 s | **5.60 s** | 95.12 s | 21.59 s | 8.91 s | 18.69 s | 19.73 s |
| app/device | — | 36.30 s | **32.76 s** | 373.64 s | 101.77 s | 55.61 s | — | — |
| app/drag | — | 25.91 s | **21.96 s** | — | 118.72 s | 179.18 s | 82.70 s | 153.94 s |
| app/feed | — | 34.49 s | **20.93 s** | — | — | 262.16 s | 95.16 s | 302.88 s |
| app/gestures | 28.23 s | 8.75 s | **7.48 s** | 127.61 s | 31.07 s | 27.53 s | 22.70 s | 38.88 s |
| app/inputs | — | — | **30.91 s** | — | — | 56.50 s | — | — |
| app/native | — | **16.54 s** | **16.59 s** | — | — | — | 70.88 s | — |
| app/onboarding | — | 6.71 s | **5.59 s** | — | 28.49 s | 27.58 s | 35.51 s | 68.31 s |
| app/popups | — | 31.92 s | **29.81 s** | 166.29 s | 69.51 s | 48.01 s | 57.14 s | 61.73 s |
| app/profile | 88.49 s | 29.12 s | **26.06 s** | 349.57 s | 103.57 s | 62.68 s | 54.05 s | 124.77 s |
| app/remember_me | — | 14.34 s | **12.96 s** | 180.63 s | 78.75 s | 33.77 s | 34.91 s | 73.75 s |
| app/scripting | — | 15.27 s | **13.59 s** | 189.98 s | 45.75 s | 17.90 s | 29.58 s | 48.62 s |
| app/selectors | — | 25.86 s | **17.37 s** | 218.52 s | 51.60 s | 28.34 s | 37.99 s | 58.60 s |
| app/shop_checkout | — | 65.58 s | **60.43 s** | — | 158.05 s | — | — | — |
| app/sign_in | 37.70 s | 11.25 s | **10.49 s** | 212.15 s | 52.89 s | 26.64 s | 31.16 s | 71.96 s |
| app/timing | 48.91 s | 15.60 s | **13.94 s** | 179.36 s | 50.83 s | 25.31 s | 58.98 s | 63.45 s |
| app/Whole app suite (sum) | — | — | **405.30 s** | — | — | — | — | — |
| app/App flows passed | 40% | 95% | **99%** | 65% | 78% | 88% | 86% | 73% |
| tam/async_states | 25.99 s | 17.51 s | 16.21 s | 38.01 s | 20.87 s | **12.12 s** | 21.04 s | 19.59 s |
| tam/bottom_tabs | 9.12 s | 3.16 s | **2.68 s** | 24.47 s | 13.72 s | 5.55 s | 12.89 s | 9.47 s |
| tam/broken_accessibility | 9.89 s | 3.69 s | **3.29 s** | 25.62 s | 14.55 s | 5.87 s | 12.68 s | 13.07 s |
| tam/choice_controls | 15.57 s | 4.60 s | **4.17 s** | 30.94 s | 15.32 s | 6.98 s | 15.29 s | 12.38 s |
| tam/control_inventory | 19.88 s | 11.14 s | **9.42 s** | 56.82 s | — | 10.36 s | 18.05 s | 24.32 s |
| tam/debounced_search | 10.80 s | 4.96 s | **4.65 s** | 28.22 s | 15.66 s | 6.33 s | 12.37 s | 13.90 s |
| tam/error_recovery | 15.91 s | 6.44 s | **5.64 s** | 30.91 s | 17.63 s | 9.47 s | 17.66 s | 13.82 s |
| tam/flattened_login | 11.85 s | 6.39 s | **5.98 s** | 35.94 s | 18.10 s | 7.08 s | 14.53 s | 17.34 s |
| tam/flattened_registration_form | 15.75 s | 8.07 s | **7.42 s** | 43.54 s | 21.72 s | 8.67 s | 15.39 s | 22.50 s |
| tam/gestures | 9.01 s | 4.38 s | **3.81 s** | 23.94 s | 12.25 s | 12.65 s | 12.64 s | — |
| tam/huge_virtualized_list | — | 16.92 s | **11.66 s** | 196.23 s | 160.32 s | 243.04 s | 76.50 s | 138.36 s |
| tam/infinite_scroll_list | 43.68 s | 8.36 s | **6.96 s** | 60.37 s | 42.37 s | 58.73 s | 25.23 s | 37.40 s |
| tam/login_form | 10.92 s | 5.47 s | **5.02 s** | 35.64 s | 16.74 s | 6.35 s | 12.35 s | 16.78 s |
| tam/modal_flow | 10.69 s | 3.69 s | **3.47 s** | 24.52 s | 13.10 s | 9.18 s | 13.62 s | — |
| tam/permission_prompt | 15.00 s | 10.04 s | 9.64 s | 26.83 s | 12.44 s | **5.19 s** | 12.76 s | — |
| tam/photo_picker | 12.10 s | 5.33 s | **4.74 s** | 26.35 s | 15.90 s | 8.02 s | 16.28 s | 12.75 s |
| tam/product_catalog | 9.65 s | 2.70 s | **2.47 s** | 24.40 s | 12.62 s | 5.25 s | 12.21 s | 9.77 s |
| tam/sequential_onboarding | 22.07 s | 10.00 s | **8.18 s** | 56.36 s | 32.53 s | 12.69 s | 16.80 s | 27.75 s |
| tam/sticky_chrome_target | 17.70 s | 4.78 s | **3.51 s** | 31.02 s | 18.03 s | 18.13 s | 17.86 s | 14.93 s |
| tam/text_input_variations | 15.95 s | 8.22 s | **7.47 s** | 41.37 s | 18.75 s | **7.45 s** | 14.35 s | 21.34 s |
| tam/vision_only | 10.53 s | 3.43 s | **2.84 s** | 22.52 s | 12.73 s | 5.63 s | 12.05 s | 8.08 s |
| tam/webview_accessibility | 18.86 s | 7.10 s | **6.08 s** | 34.46 s | 19.87 s | 9.12 s | 16.24 s | 15.19 s |
| tam/Whole app suite (sum) | — | 156.37 s | **135.32 s** | 918.47 s | — | 473.88 s | 398.79 s | — |
| tam/App flows passed | 95% | **100%** | **100%** | **98%** | 95% | **99%** | **100%** | 85% |

</details>

### Android (Windows runner)

![Android (Windows runner)](docs/bench/android-windows-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub windows-latest runner (4 vCPU, 16 GB), Android emulator on WHPX.

Not measured: speedrun, which runs on Linux and macOS only, so here in WSL: under WSL 1 it finds no flows, and WSL 2 cannot reach the emulator's adb-forwarded ports on GitHub's Windows runners (mirrored networking is unsupported there).

presto here is its native Windows build, as every other tool here runs natively; its Linux build, run in WSL, is not scored.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 60 | 1 | 0 | 61 |
| [argent](https://github.com/software-mansion/argent) | 2 | 28 | 13 | 43 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 2 | 1 | 2 | 5 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 22 | 18 | 41 |
| [appium](https://github.com/appium/appium) | 1 | 3 | 7 | 11 |
| [e2e](https://github.com/tester-army/e2e) | 0 | 4 | 10 | 14 |

![Android (Windows runner): every scenario](docs/bench/android-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | presto | maestro | appium | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|
| Install size | 59.0 MB | **2.6 MB** | 396.3 MB | 129.8 MB | 41.5 MB | 239.1 MB |
| CLI start (--version) | 12 ms | **5 ms** | 1848 ms | 612 ms | 48 ms | 51 ms |
| Invalid flow reported | 44 ms | **7 ms** | 3808 ms | — | — | 274 ms |
| One-command flow (connect + run) | 7.57 s | **1.03 s** | 25.79 s | 24.84 s | — | 4.28 s |
| App launch | 13.18 s | **3.75 s** | 27.20 s | 19.12 s | — | 10.61 s |
| Navigation | 40.52 s | **18.49 s** | 61.68 s | 47.96 s | — | 36.32 s |
| Scroll to element | 33.69 s | **10.08 s** | 46.29 s | 45.67 s | — | 25.97 s |
| Text input | 27.63 s | **14.64 s** | 78.45 s | 62.47 s | — | 28.22 s |
| Assertion burst | 20.60 s | **5.36 s** | 36.69 s | 24.68 s | — | 15.97 s |
| Repeated taps | 54.36 s | **26.88 s** | 83.46 s | 66.46 s | — | 52.17 s |
| Whole suite (sum of medians) | 189.98 s | **79.19 s** | 333.78 s | 266.36 s | — | 169.25 s |
| Peak host memory | 30.1 MB | **6.0 MB** | 626.9 MB | 145.1 MB | 35.8 MB | 70.7 MB |
| Host CPU time, whole suite | 11.45 s | **0.05 s** | 145.14 s | 23.91 s | 8.36 s | 1.92 s |
| Peak device agent memory | 132.9 MB | 134.8 MB | 163.4 MB | 301.9 MB | — | **96.5 MB** |
| Runs passed | **100%** | **100%** | **100%** | **100%** | 0% | **100%** |
| app/animations | 316.15 s | **84.94 s** | — | — | 234.64 s | 261.38 s |
| app/appearance | 79.71 s | **33.45 s** | 398.81 s | 126.10 s | 102.94 s | 79.86 s |
| app/cart | — | **42.81 s** | — | — | — | — |
| app/chat | 57.14 s | **28.29 s** | 267.84 s | 78.24 s | 68.74 s | 68.98 s |
| app/deep_links | 67.55 s | **14.92 s** | 201.24 s | 62.58 s | 61.09 s | 31.43 s |
| app/device | — | **78.33 s** | 773.38 s | — | — | — |
| app/drag | — | **74.69 s** | — | 297.87 s | — | 294.85 s |
| app/feed | — | **65.06 s** | — | — | — | — |
| app/gestures | 63.37 s | **19.01 s** | 310.05 s | 99.99 s | 77.42 s | 64.08 s |
| app/inputs | — | **81.85 s** | — | — | — | — |
| app/native | — | **45.51 s** | — | — | — | — |
| app/onboarding | — | **15.77 s** | — | 75.93 s | — | 91.04 s |
| app/popups | — | **33.19 s** | 212.64 s | 86.29 s | 78.40 s | 59.72 s |
| app/profile | 140.25 s | **53.80 s** | 509.41 s | 204.80 s | 137.17 s | 154.13 s |
| app/remember_me | — | **32.35 s** | 405.83 s | 183.93 s | 92.25 s | 116.44 s |
| app/scripting | — | **18.67 s** | 267.31 s | 71.13 s | — | 49.29 s |
| app/selectors | — | **22.04 s** | 238.16 s | 72.12 s | 70.72 s | 55.49 s |
| app/shop_checkout | — | **152.05 s** | — | — | — | — |
| app/sign_in | 69.12 s | **19.80 s** | 273.29 s | 96.22 s | 71.33 s | 84.83 s |
| app/timing | 77.10 s | **28.12 s** | 331.51 s | 112.09 s | 88.01 s | 88.45 s |
| app/Whole app suite (sum) | — | **944.65 s** | — | — | — | — |
| app/App flows passed | 37% | **93%** | 57% | 67% | 56% | 62% |
| tam/async_states | 27.21 s | **17.96 s** | 43.50 s | 27.61 s | 29.34 s | 21.13 s |
| tam/bottom_tabs | 26.88 s | **10.09 s** | 52.30 s | 33.21 s | 40.88 s | 20.29 s |
| tam/broken_accessibility | 22.96 s | **9.56 s** | 45.37 s | 30.20 s | — | 22.99 s |
| tam/choice_controls | 31.94 s | **12.16 s** | 60.94 s | 37.50 s | — | 24.30 s |
| tam/control_inventory | 37.90 s | **21.14 s** | 95.50 s | 42.48 s | — | 37.26 s |
| tam/debounced_search | 32.46 s | **15.36 s** | 69.24 s | — | — | 28.88 s |
| tam/error_recovery | 35.52 s | **16.40 s** | 65.39 s | 41.48 s | 48.97 s | 28.16 s |
| tam/flattened_login | 31.41 s | **17.56 s** | 70.21 s | — | 41.57 s | 34.86 s |
| tam/flattened_registration_form | 29.01 s | **18.93 s** | 75.51 s | — | — | 40.62 s |
| tam/gestures | 28.24 s | **11.26 s** | 58.09 s | 36.58 s | 45.44 s | — |
| tam/huge_virtualized_list | — | **45.40 s** | 273.27 s | 359.59 s | — | 174.02 s |
| tam/infinite_scroll_list | — | **15.39 s** | 80.96 s | 87.89 s | — | 47.77 s |
| tam/login_form | 30.81 s | **18.56 s** | 76.24 s | — | 44.96 s | 37.03 s |
| tam/modal_flow | 26.80 s | **10.32 s** | 52.81 s | 31.54 s | 39.26 s | — |
| tam/permission_prompt | 23.33 s | **13.89 s** | 43.04 s | 27.25 s | 28.48 s | — |
| tam/photo_picker | 41.19 s | **19.93 s** | 67.82 s | 47.50 s | 53.69 s | 31.77 s |
| tam/product_catalog | 29.87 s | **10.00 s** | 60.87 s | 36.03 s | 43.66 s | 24.74 s |
| tam/sequential_onboarding | 36.14 s | **19.05 s** | 81.45 s | 51.02 s | 41.24 s | 40.70 s |
| tam/sticky_chrome_target | 19.29 s | **6.12 s** | — | 28.18 s | 28.50 s | 18.11 s |
| tam/text_input_variations | 27.15 s | **16.44 s** | 67.85 s | 37.93 s | — | 32.96 s |
| tam/vision_only | 26.22 s | **9.93 s** | 51.00 s | 33.77 s | 40.02 s | — |
| tam/webview_accessibility | 23.81 s | **11.73 s** | 45.63 s | 31.58 s | 29.61 s | 23.98 s |
| tam/Whole app suite (sum) | — | **347.20 s** | — | — | — | — |
| tam/App flows passed | 90% | **99%** | **97%** | 79% | 65% | 84% |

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
Each of the 246 performance events is a medal event. A performance metric is an event of its own on each platform and host (Chrome (Linux runner), Chrome (Windows runner), Chrome (macOS runner), Chrome as a Pixel 7 (Linux runner), Chrome as a Pixel 7 (Windows runner), Chrome as a Pixel 7 (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 246 | 0 | 0 | 246 |
| [playwright](https://github.com/microsoft/playwright) | 15 | 57 | 91 | 163 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 12 | 154 | 45 | 211 |
| [e2e](https://github.com/tester-army/e2e) | 12 | 5 | 5 | 22 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 9 | 47 | 76 | 132 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 8 | 3 | 2 | 13 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 5 | 9 | 16 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome (Linux runner)

![Chrome (Linux runner)](docs/bench/chrome-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 4 | 19 | 26 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 34 | 2 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 2 | 22 | 26 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 1 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Linux runner): every scenario](docs/bench/chrome-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **2 ms** | 982 ms | 233 ms | 95 ms | 67 ms | 188 ms | 20 ms | 21 ms |
| Peak host memory | **227.1 MB** | 302.6 MB | **227.8 MB** | 240.7 MB | 233.9 MB | 239.1 MB | 468.9 MB | 258.1 MB |
| Host CPU time, whole suite | **22.86 s** | 664.95 s | 41.34 s | 34.20 s | 52.54 s | 94.55 s | 413.57 s | 148.07 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 98% | **100%** |
| aria_hidden_flow | **0.41 s** | 11.25 s | 1.06 s | 0.85 s | 1.00 s | 1.70 s | 5.48 s | 2.75 s |
| async_states | **2.40 s** | — | 3.33 s | 2.86 s | 3.06 s | 3.76 s | 7.57 s | 4.88 s |
| cart_totals | **0.37 s** | 11.54 s | 1.01 s | 0.86 s | 0.93 s | 1.57 s | 4.94 s | 2.55 s |
| checkout_review | **0.28 s** | 7.60 s | 0.64 s | 0.57 s | 0.64 s | 1.09 s | 3.32 s | 1.73 s |
| context_menu_trap | **0.46 s** | 18.68 s | 1.11 s | 0.99 s | 1.17 s | 1.89 s | 5.73 s | 2.85 s |
| control_inventory | **1.04 s** | — | 2.12 s | 1.77 s | 2.38 s | 3.17 s | 6.85 s | 5.11 s |
| date_picker | **0.45 s** | 20.11 s | 1.20 s | 0.99 s | 1.24 s | 2.02 s | 5.80 s | 2.93 s |
| debounced_search | **1.63 s** | 13.20 s | 2.26 s | 2.06 s | 2.21 s | 2.85 s | 6.58 s | 4.01 s |
| deferred_dialog | **1.27 s** | — | 2.23 s | 1.68 s | 1.93 s | 2.43 s | — | 3.50 s |
| div_soup | **0.30 s** | 17.37 s | 0.84 s | 0.86 s | 0.80 s | 1.21 s | 3.77 s | 2.01 s |
| filter_deep_link | **0.43 s** | 9.70 s | 0.99 s | 0.85 s | 0.95 s | 1.62 s | 5.52 s | 2.65 s |
| gift_card_purchase | **0.44 s** | — | 1.08 s | 0.98 s | 1.16 s | 1.81 s | 5.59 s | 2.71 s |
| iframe_form | **0.46 s** | — | 1.14 s | 0.93 s | 1.17 s | 1.88 s | 5.58 s | 2.99 s |
| infinite_scroll | **2.47 s** | — | 3.33 s | 3.24 s | 3.30 s | 4.15 s | 8.29 s | 5.91 s |
| kanban_board | **0.70 s** | 11.73 s | 1.16 s | 1.00 s | 1.74 s | 2.34 s | 5.46 s | 2.73 s |
| login_form | **0.33 s** | 15.88 s | 0.70 s | 0.64 s | 0.79 s | 1.18 s | 3.67 s | 1.83 s |
| lying_labels | **0.43 s** | 13.83 s | 1.07 s | 0.92 s | 1.06 s | 1.78 s | 5.67 s | 2.73 s |
| native_dialogs | **0.44 s** | — | 1.00 s | 0.82 s | 0.90 s | 1.54 s | 5.31 s | 2.63 s |
| new_tab_flow | **0.47 s** | — | 1.15 s | 0.98 s | 1.21 s | 1.92 s | 5.66 s | 2.87 s |
| newsletter_signup | **0.44 s** | 15.37 s | 1.02 s | 0.92 s | 1.02 s | 1.68 s | 5.49 s | 2.78 s |
| onboarding_wizard | **0.89 s** | — | 2.18 s | 1.73 s | 2.86 s | 3.91 s | 8.61 s | 4.47 s |
| order_history | **0.28 s** | 10.69 s | 0.71 s | 0.58 s | 0.70 s | 1.12 s | 3.47 s | 1.90 s |
| otp_auto_advance | **0.74 s** | — | 1.81 s | 1.18 s | 1.39 s | 1.94 s | 5.89 s | 3.10 s |
| overlay_trap | **0.88 s** | 12.89 s | 1.81 s | 1.33 s | 1.39 s | 1.96 s | 5.89 s | 3.02 s |
| playbook_cleanup | **0.48 s** | 18.66 s | 1.12 s | 0.99 s | 1.23 s | 1.91 s | 5.79 s | 2.94 s |
| price_sorting | **0.37 s** | 8.82 s | 0.97 s | 0.81 s | 0.95 s | 1.62 s | 5.34 s | 2.60 s |
| product_reviews | **0.34 s** | 8.31 s | 0.93 s | 0.75 s | 0.85 s | 1.48 s | 4.96 s | 2.35 s |
| promo_storefront | **1.45 s** | 14.93 s | 2.01 s | 1.74 s | 1.98 s | 2.23 s | 4.59 s | 2.93 s |
| saved_addresses | **0.43 s** | 11.80 s | 1.05 s | 0.94 s | 1.01 s | 1.72 s | 5.59 s | 4.20 s |
| shadow_dom_form | **0.44 s** | — | 1.02 s | 0.88 s | 1.07 s | 1.81 s | 5.51 s | 2.68 s |
| stale_dom | **0.42 s** | — | 1.10 s | 0.87 s | 1.07 s | 1.82 s | 5.60 s | 2.85 s |
| sticky_chrome | **0.42 s** | — | 0.99 s | 0.84 s | 0.91 s | 1.66 s | 5.38 s | 2.77 s |
| virtualized_table | **1.30 s** | — | 7.73 s | 14.27 s | 14.47 s | 22.01 s | 52.88 s | 24.08 s |
| wishlist | **0.30 s** | 13.54 s | 0.78 s | 0.69 s | 0.77 s | 1.23 s | 3.65 s | 1.91 s |
| Whole app suite (sum) | **23.96 s** | — | 52.65 s | 52.36 s | 59.32 s | 88.00 s | — | 123.91 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 98% | **100%** |

</details>

### Chrome (Windows runner)

![Chrome (Windows runner)](docs/bench/chrome-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 20 | 12 | 34 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 19 | 11 | 32 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 10 | 10 | 22 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 1 | 4 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 2 | 3 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Windows runner): every scenario](docs/bench/chrome-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **6 ms** | 1482 ms | 400 ms | 228 ms | 155 ms | 450 ms | 51 ms | 49 ms |
| Peak host memory | **6.5 MB** | 266.4 MB | 97.0 MB | 58.7 MB | 51.3 MB | 107.9 MB | 36.5 MB | 38.2 MB |
| Host CPU time, whole suite | **49.39 s** | 827.66 s | 107.47 s | 84.92 s | 98.45 s | 157.12 s | 722.53 s | 224.73 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |
| aria_hidden_flow | **0.80 s** | 15.51 s | 2.04 s | 1.94 s | 2.37 s | 2.98 s | 9.91 s | 3.50 s |
| async_states | **2.76 s** | — | 4.16 s | 3.70 s | 4.23 s | 5.04 s | 12.13 s | 5.64 s |
| cart_totals | **0.70 s** | 13.99 s | 1.74 s | 1.82 s | 1.76 s | 2.37 s | 6.86 s | 2.48 s |
| checkout_review | **0.73 s** | 13.26 s | 2.13 s | 2.20 s | 2.04 s | 2.87 s | 10.05 s | 3.35 s |
| context_menu_trap | **0.81 s** | 24.20 s | 2.01 s | 1.90 s | 1.98 s | 2.82 s | 9.98 s | 3.68 s |
| control_inventory | **1.40 s** | — | 2.36 s | 2.36 s | 3.36 s | 4.01 s | 9.71 s | 4.05 s |
| date_picker | **0.84 s** | 27.78 s | 2.07 s | 1.99 s | 2.19 s | 3.08 s | 10.31 s | 3.85 s |
| debounced_search | **1.94 s** | 16.45 s | 2.83 s | 2.67 s | 3.33 s | 4.15 s | 11.29 s | 4.73 s |
| deferred_dialog | **1.56 s** | — | 2.66 s | 1.99 s | 2.89 s | 3.36 s | — | 3.63 s |
| div_soup | **0.73 s** | 27.71 s | 2.04 s | 2.25 s | 2.26 s | 3.13 s | 9.34 s | 3.54 s |
| filter_deep_link | **0.76 s** | 13.03 s | 1.88 s | 1.79 s | 1.83 s | 2.58 s | 9.55 s | 3.31 s |
| gift_card_purchase | **0.95 s** | — | 2.05 s | 2.20 s | 2.07 s | 2.91 s | 8.52 s | 3.19 s |
| iframe_form | **0.75 s** | — | 1.99 s | 1.99 s | 1.98 s | 3.00 s | 10.13 s | 3.84 s |
| infinite_scroll | **2.85 s** | — | 3.86 s | 3.88 s | 4.44 s | 5.59 s | 13.08 s | 6.41 s |
| kanban_board | **0.94 s** | 14.53 s | 1.73 s | 1.89 s | 2.69 s | 3.32 s | 7.80 s | 2.92 s |
| login_form | **0.83 s** | 24.15 s | 2.22 s | 2.09 s | 2.15 s | 2.90 s | 8.84 s | 3.27 s |
| lying_labels | **0.76 s** | 19.58 s | 1.80 s | 1.83 s | 1.92 s | 2.69 s | 9.67 s | 3.42 s |
| native_dialogs | **0.70 s** | — | 1.86 s | 2.14 s | 1.82 s | 2.78 s | 8.40 s | 2.99 s |
| new_tab_flow | **0.84 s** | — | 2.02 s | 2.04 s | 2.18 s | 3.01 s | 10.31 s | 3.72 s |
| newsletter_signup | **0.78 s** | 20.20 s | 2.01 s | 2.06 s | 2.08 s | 2.93 s | 10.15 s | 3.54 s |
| onboarding_wizard | **1.15 s** | — | 2.42 s | 2.55 s | 3.54 s | 4.66 s | 11.51 s | 4.78 s |
| order_history | **0.73 s** | 17.35 s | 2.04 s | 1.90 s | 2.02 s | 3.01 s | 8.55 s | 3.17 s |
| otp_auto_advance | **1.03 s** | — | 2.37 s | 1.96 s | 2.24 s | 2.95 s | 9.90 s | 3.69 s |
| overlay_trap | **1.24 s** | 15.90 s | 2.57 s | 2.34 s | 2.59 s | 3.30 s | 8.69 s | 3.46 s |
| playbook_cleanup | **0.82 s** | 25.09 s | 1.91 s | 2.00 s | 2.12 s | 3.07 s | 10.58 s | 3.76 s |
| price_sorting | **0.69 s** | 12.26 s | 2.02 s | 2.02 s | 1.92 s | 2.90 s | 10.02 s | 3.42 s |
| product_reviews | **0.63 s** | 9.98 s | 1.78 s | 1.94 s | 1.81 s | 2.40 s | 7.43 s | 2.57 s |
| promo_storefront | **1.86 s** | 22.75 s | 2.86 s | 2.47 s | 3.11 s | 3.82 s | 9.43 s | 4.19 s |
| saved_addresses | **0.70 s** | 15.94 s | 1.88 s | 2.02 s | 1.79 s | 2.58 s | 9.59 s | 3.40 s |
| shadow_dom_form | **0.66 s** | — | 2.18 s | 2.34 s | 2.64 s | 2.94 s | 8.69 s | 2.98 s |
| stale_dom | **0.76 s** | — | 1.98 s | 1.96 s | 1.95 s | 2.83 s | 10.28 s | 3.68 s |
| sticky_chrome | **0.76 s** | — | 2.09 s | 2.05 s | 1.99 s | 2.81 s | 10.05 s | 3.55 s |
| virtualized_table | **3.66 s** | — | 7.87 s | 14.60 s | 15.38 s | 22.84 s | 58.26 s | 24.08 s |
| wishlist | **0.84 s** | 20.89 s | 1.90 s | 2.07 s | 2.31 s | 2.94 s | 8.53 s | 3.23 s |
| Whole app suite (sum) | **37.97 s** | — | 81.34 s | 86.95 s | 94.97 s | 128.57 s | — | 145.00 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |

</details>

### Chrome (macOS runner)

![Chrome (macOS runner)](docs/bench/chrome-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 3 | 21 | 13 | 37 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 3 | 5 | 11 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 18 | 15 | 35 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 0 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 1 | 3 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (macOS runner): every scenario](docs/bench/chrome-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **5 ms** | 1233 ms | 309 ms | 139 ms | 94 ms | 222 ms | 37 ms | 34 ms |
| Peak host memory | **180.0 MB** | 259.7 MB | **181.4 MB** | 188.5 MB | **182.3 MB** | 189.5 MB | 452.4 MB | 210.0 MB |
| Host CPU time, whole suite | **60.04 s** | 670.69 s | 118.63 s | 115.48 s | 63.67 s | 110.43 s | 352.15 s | 202.60 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |
| aria_hidden_flow | **0.94 s** | 18.44 s | 2.60 s | 1.43 s | 1.37 s | 2.62 s | 7.36 s | 3.77 s |
| async_states | **3.86 s** | — | 5.68 s | 4.84 s | 5.16 s | 6.20 s | 17.80 s | 8.32 s |
| cart_totals | **1.44 s** | 26.40 s | 3.89 s | 2.62 s | 2.45 s | 4.46 s | 13.00 s | 5.70 s |
| checkout_review | **1.29 s** | 19.95 s | 2.91 s | 2.32 s | 2.04 s | 3.36 s | 10.10 s | 4.84 s |
| context_menu_trap | **1.34 s** | 55.45 s | 4.54 s | 3.22 s | 3.01 s | 4.51 s | 11.24 s | 4.85 s |
| control_inventory | **2.60 s** | — | 4.87 s | 3.91 s | 4.15 s | 6.00 s | 14.29 s | 7.13 s |
| date_picker | **0.98 s** | 48.45 s | 2.46 s | 1.64 s | 1.38 s | 2.19 s | 7.28 s | 3.89 s |
| debounced_search | **2.35 s** | 22.93 s | 3.75 s | 3.09 s | 3.55 s | 4.29 s | 10.52 s | 4.98 s |
| deferred_dialog | **2.46 s** | — | 4.49 s | 3.32 s | 3.29 s | 4.89 s | — | 6.87 s |
| div_soup | **1.17 s** | 47.20 s | 3.51 s | 3.08 s | 2.21 s | 3.23 s | 11.44 s | 5.70 s |
| filter_deep_link | **1.40 s** | 17.39 s | 2.25 s | 1.71 s | 1.82 s | 3.09 s | 11.30 s | 4.26 s |
| gift_card_purchase | **1.26 s** | — | 3.01 s | 2.54 s | 2.59 s | 3.51 s | 11.50 s | 5.39 s |
| iframe_form | **1.03 s** | — | 2.03 s | 1.70 s | 1.84 s | 3.03 s | 7.76 s | 4.07 s |
| infinite_scroll | **3.59 s** | — | 6.06 s | 6.11 s | 6.25 s | 7.15 s | 11.49 s | 9.27 s |
| kanban_board | **2.02 s** | 24.11 s | 3.42 s | 3.27 s | 3.74 s | 5.72 s | 11.79 s | 6.57 s |
| login_form | **1.08 s** | 45.72 s | 2.31 s | 1.79 s | 2.09 s | 3.42 s | 9.25 s | 4.76 s |
| lying_labels | **1.25 s** | 26.70 s | 2.89 s | 2.53 s | 2.86 s | 4.48 s | 11.11 s | 5.34 s |
| native_dialogs | **1.29 s** | — | 2.64 s | 1.93 s | 1.87 s | 2.96 s | 9.43 s | 4.43 s |
| new_tab_flow | **1.01 s** | — | 2.37 s | 1.64 s | 1.81 s | 2.71 s | 7.20 s | 4.42 s |
| newsletter_signup | **0.99 s** | 44.78 s | 2.15 s | 1.79 s | 1.82 s | 2.90 s | 7.85 s | 4.42 s |
| onboarding_wizard | **2.45 s** | — | 6.56 s | 6.55 s | 5.02 s | 7.66 s | 17.27 s | 12.04 s |
| order_history | **1.06 s** | 23.54 s | 2.58 s | 2.24 s | 1.93 s | 2.93 s | 8.73 s | 4.92 s |
| otp_auto_advance | **1.45 s** | — | 3.75 s | 2.98 s | 2.89 s | 4.48 s | 9.63 s | 4.54 s |
| overlay_trap | **1.57 s** | 21.25 s | 2.65 s | 2.25 s | 2.12 s | 3.15 s | 8.42 s | 4.46 s |
| playbook_cleanup | **1.07 s** | 46.21 s | 3.31 s | 2.79 s | 2.66 s | 3.82 s | 10.92 s | 4.83 s |
| price_sorting | **0.86 s** | 15.34 s | 1.69 s | 1.84 s | 1.55 s | 2.67 s | 7.35 s | 3.54 s |
| product_reviews | **1.24 s** | 20.18 s | 2.77 s | 2.26 s | 2.23 s | 4.08 s | 11.42 s | 5.50 s |
| promo_storefront | **2.43 s** | 45.35 s | 3.49 s | 3.20 s | 3.42 s | 4.22 s | 9.63 s | 6.02 s |
| saved_addresses | **0.93 s** | 20.77 s | 2.13 s | 1.85 s | 1.73 s | 2.73 s | 8.11 s | 3.91 s |
| shadow_dom_form | **1.57 s** | — | 2.89 s | 2.59 s | 2.76 s | 4.48 s | 11.47 s | 5.83 s |
| stale_dom | **1.09 s** | — | 2.09 s | 1.75 s | 1.87 s | 2.90 s | 7.74 s | 3.95 s |
| sticky_chrome | **0.98 s** | — | 2.28 s | 1.61 s | 1.75 s | 2.89 s | 7.42 s | 3.94 s |
| virtualized_table | **5.25 s** | — | 36.62 s | 46.49 s | 45.24 s | 46.72 s | 56.07 s | 79.99 s |
| wishlist | **1.20 s** | 46.44 s | 3.02 s | 2.73 s | 2.13 s | 3.25 s | 9.36 s | 5.16 s |
| Whole app suite (sum) | **56.48 s** | — | 143.67 s | 135.62 s | 132.62 s | 176.67 s | — | 257.63 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |

</details>

### Chrome as a Pixel 7 (Linux runner)

![Chrome as a Pixel 7 (Linux runner)](docs/bench/chrome-as-a-pixel-7-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 2 | 27 | 32 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 35 | 1 | 38 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 0 | 3 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 12 | 13 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 1 | 2 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 0 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Linux runner): every scenario](docs/bench/chrome-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **2 ms** | 972 ms | 230 ms | 94 ms | 67 ms | 185 ms | 20 ms | 20 ms |
| Peak host memory | **223.6 MB** | 300.2 MB | **227.5 MB** | 240.9 MB | 234.7 MB | 239.5 MB | 468.9 MB | 258.4 MB |
| Host CPU time, whole suite | **24.22 s** | 600.07 s | 37.84 s | 32.05 s | 44.74 s | 85.89 s | 379.19 s | 129.43 s |
| Runs passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 98% | **100%** |
| aria_hidden_flow | **0.27 s** | 8.73 s | 0.65 s | 0.56 s | 0.75 s | 1.18 s | 3.33 s | 1.83 s |
| async_states | **2.40 s** | — | 3.36 s | 2.90 s | 3.26 s | 3.89 s | 7.84 s | 4.82 s |
| cart_totals | **0.32 s** | 10.20 s | 0.74 s | 0.70 s | 0.86 s | 1.34 s | 3.61 s | 1.98 s |
| checkout_review | **0.35 s** | 8.76 s | 0.83 s | 0.72 s | 0.87 s | 1.45 s | 4.39 s | 3.78 s |
| context_menu_trap | **0.49 s** | 18.64 s | 1.15 s | 1.00 s | 1.35 s | 2.07 s | 5.72 s | 2.89 s |
| control_inventory | **1.04 s** | — | 2.16 s | 1.79 s | — | — | 6.88 s | 3.90 s |
| date_picker | **0.29 s** | 17.16 s | 0.83 s | 0.67 s | 1.13 s | 1.57 s | 3.66 s | 2.06 s |
| debounced_search | **1.65 s** | 13.20 s | 2.29 s | 2.09 s | 2.30 s | 2.97 s | 6.81 s | 4.05 s |
| deferred_dialog | **1.19 s** | — | 1.94 s | 1.48 s | 1.75 s | 2.14 s | — | 2.90 s |
| div_soup | **0.36 s** | 18.79 s | 1.02 s | 1.02 s | 1.40 s | 1.97 s | 4.81 s | 2.56 s |
| filter_deep_link | **0.44 s** | 10.00 s | 0.98 s | 0.90 s | 0.95 s | 1.61 s | 5.53 s | 4.14 s |
| gift_card_purchase | **0.45 s** | — | 1.06 s | 0.99 s | 1.24 s | 1.95 s | 5.67 s | 3.05 s |
| iframe_form | **0.30 s** | — | 0.72 s | 0.64 s | 1.00 s | 1.18 s | 3.47 s | 2.00 s |
| infinite_scroll | **2.49 s** | — | 3.36 s | 3.19 s | 3.18 s | 4.09 s | 8.48 s | 6.90 s |
| kanban_board | **0.62 s** | — | 0.88 s | 0.78 s | 2.15 s | 2.54 s | 4.01 s | 2.12 s |
| login_form | **0.40 s** | 17.51 s | 0.89 s | 0.81 s | 1.09 s | 1.70 s | 4.69 s | 2.43 s |
| lying_labels | **0.43 s** | 13.71 s | 1.06 s | 0.95 s | 1.18 s | 1.87 s | 5.63 s | 2.76 s |
| native_dialogs | **0.47 s** | — | 1.07 s | 0.91 s | 1.04 s | 1.70 s | 5.70 s | 2.96 s |
| new_tab_flow | **0.33 s** | — | 0.72 s | 0.65 s | 0.89 s | 1.28 s | 3.52 s | 1.95 s |
| newsletter_signup | **0.45 s** | 15.41 s | 1.02 s | 0.93 s | 1.13 s | 1.80 s | 5.66 s | 2.74 s |
| onboarding_wizard | **0.72 s** | — | 1.84 s | 1.48 s | 4.10 s | 4.98 s | 6.99 s | 3.76 s |
| order_history | **0.36 s** | 11.87 s | 0.88 s | 0.74 s | 1.02 s | 1.60 s | 4.52 s | 2.43 s |
| otp_auto_advance | **0.75 s** | — | 1.85 s | 1.24 s | 1.45 s | 2.09 s | 5.97 s | 3.15 s |
| overlay_trap | **0.91 s** | 13.47 s | 1.88 s | 1.40 s | 1.61 s | 2.22 s | 6.30 s | 3.36 s |
| playbook_cleanup | **0.32 s** | 15.75 s | 0.72 s | 0.68 s | 0.93 s | 1.34 s | 3.61 s | 1.93 s |
| price_sorting | **0.37 s** | 8.74 s | 0.99 s | 0.83 s | 0.95 s | 1.63 s | 5.43 s | 2.55 s |
| product_reviews | **0.27 s** | 6.83 s | 0.65 s | 0.60 s | 0.66 s | 1.12 s | 3.56 s | 1.94 s |
| promo_storefront | **1.50 s** | 16.35 s | 2.20 s | 1.86 s | 2.16 s | 2.51 s | 5.59 s | 3.40 s |
| saved_addresses | **0.43 s** | 11.94 s | 1.07 s | 0.99 s | 1.16 s | 1.88 s | 5.69 s | 2.86 s |
| shadow_dom_form | **0.46 s** | — | 1.07 s | 0.98 s | 1.41 s | 2.00 s | 5.96 s | 2.98 s |
| stale_dom | **0.27 s** | — | 0.70 s | 0.58 s | 0.87 s | 1.29 s | 3.46 s | 1.96 s |
| sticky_chrome | **0.42 s** | — | 1.00 s | 0.88 s | 1.00 s | 1.74 s | 5.55 s | 2.69 s |
| virtualized_table | **0.99 s** | — | 10.80 s | 10.72 s | — | 7.85 s | 45.73 s | 18.78 s |
| wishlist | **0.35 s** | 14.79 s | 0.92 s | 0.81 s | 1.15 s | 1.75 s | 4.59 s | 3.89 s |
| Whole app suite (sum) | **22.86 s** | — | 53.30 s | 47.50 s | — | — | — | 117.50 s |
| App flows passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 98% | **100%** |

</details>

### Chrome as a Pixel 7 (Windows runner)

![Chrome as a Pixel 7 (Windows runner)](docs/bench/chrome-as-a-pixel-7-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 24 | 12 | 38 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 19 | 13 | 34 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 1 | 4 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 7 | 5 | 12 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 1 | 3 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Windows runner): every scenario](docs/bench/chrome-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **5 ms** | 1635 ms | 358 ms | 191 ms | 140 ms | 383 ms | 44 ms | 45 ms |
| Peak host memory | **6.5 MB** | 268.0 MB | 97.3 MB | 58.9 MB | 51.6 MB | 108.0 MB | 36.5 MB | 38.3 MB |
| Host CPU time, whole suite | **47.36 s** | 778.41 s | 105.25 s | 83.42 s | 95.66 s | 156.91 s | 715.52 s | 219.45 s |
| Runs passed | **100%** | 59% | **100%** | **99%** | 96% | 96% | 97% | **100%** |
| aria_hidden_flow | **0.58 s** | 13.19 s | 1.55 s | 1.55 s | 1.63 s | 2.24 s | 7.01 s | 2.50 s |
| async_states | **2.77 s** | — | 3.91 s | 3.66 s | 4.10 s | 4.96 s | 12.32 s | 5.70 s |
| cart_totals | **0.74 s** | 16.89 s | 2.16 s | 2.16 s | 2.31 s | 3.41 s | 9.55 s | 3.38 s |
| checkout_review | **0.71 s** | 13.82 s | 1.98 s | 1.96 s | 2.01 s | 2.84 s | 9.99 s | 3.55 s |
| context_menu_trap | **0.62 s** | 21.93 s | 1.68 s | 1.70 s | 2.00 s | 2.60 s | 7.33 s | 2.75 s |
| control_inventory | **1.20 s** | — | 2.28 s | 2.19 s | — | — | 9.32 s | 3.78 s |
| date_picker | **0.59 s** | 24.00 s | 1.55 s | 1.59 s | 2.04 s | 2.54 s | 6.65 s | 2.46 s |
| debounced_search | **1.93 s** | 16.56 s | 2.95 s | 2.76 s | 3.18 s | 3.96 s | 11.30 s | 4.82 s |
| deferred_dialog | **1.58 s** | — | 2.87 s | 2.34 s | 3.15 s | 3.88 s | — | 4.22 s |
| div_soup | **0.73 s** | 28.02 s | 2.07 s | 2.05 s | 2.64 s | 3.50 s | 10.39 s | 3.78 s |
| filter_deep_link | **0.62 s** | 10.69 s | 1.61 s | 1.74 s | 1.70 s | 2.16 s | 7.11 s | 2.53 s |
| gift_card_purchase | **0.69 s** | — | 1.79 s | 1.90 s | 1.99 s | 2.72 s | 7.87 s | 2.84 s |
| iframe_form | **0.58 s** | — | 1.61 s | 1.60 s | 1.84 s | 2.25 s | 6.63 s | 2.53 s |
| infinite_scroll | **2.84 s** | — | 3.88 s | 3.92 s | 3.97 s | 5.17 s | 12.98 s | 6.45 s |
| kanban_board | **1.07 s** | 16.32 s | 2.10 s | 2.21 s | 3.70 s | 4.57 s | 10.10 s | 3.63 s |
| login_form | **0.79 s** | 25.29 s | 1.98 s | 2.16 s | 2.19 s | 3.11 s | 10.26 s | 3.62 s |
| lying_labels | **0.62 s** | 16.41 s | 1.61 s | 1.73 s | 1.79 s | 2.39 s | 7.00 s | 2.57 s |
| native_dialogs | **0.67 s** | — | 1.83 s | 1.95 s | 1.89 s | 2.49 s | 7.76 s | 2.76 s |
| new_tab_flow | **0.62 s** | — | 1.49 s | 1.56 s | 1.72 s | 2.33 s | 6.67 s | 2.40 s |
| newsletter_signup | **0.77 s** | 20.39 s | 1.89 s | 1.93 s | 1.84 s | 2.80 s | 10.24 s | 3.63 s |
| onboarding_wizard | **1.26 s** | — | 2.74 s | 2.35 s | 6.66 s | 7.94 s | 13.30 s | 5.33 s |
| order_history | **0.76 s** | 18.89 s | 1.96 s | 2.10 s | 2.17 s | 3.06 s | 10.09 s | 3.59 s |
| otp_auto_advance | **0.93 s** | — | 1.85 s | 1.76 s | 2.02 s | 2.61 s | 7.33 s | 2.88 s |
| overlay_trap | **1.12 s** | 15.17 s | 2.03 s | 1.98 s | 2.29 s | 3.08 s | 8.22 s | 3.34 s |
| playbook_cleanup | **0.61 s** | 21.53 s | 1.46 s | 1.60 s | 1.78 s | 2.41 s | 6.59 s | 2.34 s |
| price_sorting | **0.70 s** | 12.34 s | 1.87 s | 1.84 s | 1.70 s | 2.67 s | 10.07 s | 3.43 s |
| product_reviews | **0.68 s** | 11.92 s | 2.03 s | 2.04 s | 2.03 s | 2.79 s | 9.57 s | 3.18 s |
| promo_storefront | **1.88 s** | 23.57 s | 2.99 s | 2.60 s | 3.28 s | 4.03 s | 11.13 s | 4.58 s |
| saved_addresses | **0.50 s** | 13.10 s | 1.57 s | 1.75 s | 1.63 s | 2.27 s | 6.86 s | 2.52 s |
| shadow_dom_form | **0.61 s** | — | 1.85 s | 1.93 s | 2.11 s | 2.63 s | 7.77 s | 2.75 s |
| stale_dom | **0.52 s** | — | 1.53 s | 1.61 s | 1.72 s | 2.33 s | 6.48 s | 2.26 s |
| sticky_chrome | **0.72 s** | — | 1.83 s | 1.95 s | 1.80 s | 2.67 s | 10.15 s | 3.59 s |
| virtualized_table | **3.80 s** | — | 11.51 s | 11.59 s | 5.94 s | 13.64 s | 61.47 s | 24.84 s |
| wishlist | **0.77 s** | 22.18 s | 2.06 s | 2.01 s | 2.40 s | 3.30 s | 10.20 s | 3.66 s |
| Whole app suite (sum) | **35.60 s** | — | 80.04 s | 79.79 s | — | — | — | 138.19 s |
| App flows passed | **100%** | 59% | **100%** | **99%** | 96% | 96% | 97% | **100%** |

</details>

### Chrome as a Pixel 7 (macOS runner)

![Chrome as a Pixel 7 (macOS runner)](docs/bench/chrome-as-a-pixel-7-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 29 | 3 | 34 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 6 | 14 | 22 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 4 | 16 | 22 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 2 | 1 | 5 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 2 | 5 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 0 | 2 | 4 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (macOS runner): every scenario](docs/bench/chrome-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **2 ms** | 853 ms | 253 ms | 95 ms | 71 ms | 176 ms | 30 ms | 27 ms |
| Peak host memory | **176.9 MB** | 271.0 MB | 182.0 MB | 189.6 MB | 184.0 MB | 191.1 MB | 452.2 MB | 210.1 MB |
| Host CPU time, whole suite | **60.33 s** | 648.83 s | 102.93 s | 102.34 s | 161.55 s | 99.83 s | 309.98 s | 180.42 s |
| Runs passed | **99%** | 56% | **100%** | **97%** | **96%** | **98%** | **97%** | **100%** |
| aria_hidden_flow | **1.31 s** | 21.31 s | 2.21 s | 1.46 s | 2.08 s | 3.11 s | 9.59 s | 5.13 s |
| async_states | **2.67 s** | — | 3.29 s | 3.08 s | 3.52 s | 3.76 s | 6.14 s | 4.09 s |
| cart_totals | **1.38 s** | 24.94 s | 3.49 s | 2.81 s | 3.12 s | 4.59 s | 11.58 s | 5.31 s |
| checkout_review | **1.51 s** | 20.53 s | 3.13 s | 1.76 s | 2.34 s | 3.27 s | 10.54 s | 5.04 s |
| context_menu_trap | **1.64 s** | 50.32 s | 4.21 s | 3.09 s | 3.14 s | 5.00 s | 14.59 s | 6.18 s |
| control_inventory | **1.52 s** | — | 3.41 s | — | 5.66 s | 6.24 s | 5.86 s | 4.10 s |
| date_picker | **1.71 s** | 48.95 s | 4.23 s | 2.87 s | 3.92 s | 6.36 s | 14.75 s | 6.45 s |
| debounced_search | **1.84 s** | 15.92 s | 2.71 s | 2.12 s | 2.60 s | 2.90 s | 5.05 s | 3.45 s |
| deferred_dialog | **1.88 s** | — | 3.54 s | 2.42 s | 3.07 s | 3.98 s | — | 4.99 s |
| div_soup | **1.47 s** | 46.20 s | 3.35 s | 2.87 s | 3.71 s | 5.82 s | 14.13 s | 5.78 s |
| filter_deep_link | **1.64 s** | 22.18 s | 2.57 s | 1.92 s | 2.06 s | 3.25 s | 12.45 s | 5.33 s |
| gift_card_purchase | **0.60 s** | — | 1.16 s | 1.05 s | 1.40 s | 1.91 s | 3.54 s | 2.10 s |
| iframe_form | **1.65 s** | — | 3.00 s | 2.69 s | 3.49 s | 5.12 s | 12.30 s | 6.41 s |
| infinite_scroll | **3.14 s** | — | 4.50 s | 4.43 s | 3.78 s | 4.16 s | 7.03 s | 6.70 s |
| kanban_board | **1.23 s** | — | 2.58 s | 2.31 s | 5.67 s | 6.88 s | 8.34 s | 5.12 s |
| login_form | **1.09 s** | 48.38 s | 2.16 s | 1.57 s | 2.34 s | 3.61 s | 8.17 s | 3.91 s |
| lying_labels | **1.41 s** | 25.93 s | 2.46 s | 2.17 s | 2.95 s | 4.31 s | 10.14 s | 5.59 s |
| native_dialogs | **0.63 s** | — | 1.34 s | 0.97 s | 1.08 s | 1.58 s | 3.79 s | 2.28 s |
| new_tab_flow | **1.54 s** | — | 3.36 s | 3.33 s | 3.14 s | 5.36 s | 13.22 s | 5.74 s |
| newsletter_signup | **0.69 s** | 21.31 s | 1.32 s | 0.97 s | 1.27 s | 1.83 s | 4.04 s | 2.23 s |
| onboarding_wizard | **1.70 s** | — | 6.10 s | 5.41 s | 11.46 s | 13.64 s | 12.79 s | 9.33 s |
| order_history | **1.04 s** | 22.27 s | 2.23 s | 1.66 s | 2.45 s | 3.40 s | 7.53 s | 4.05 s |
| otp_auto_advance | **1.62 s** | — | 3.06 s | 2.81 s | 2.56 s | 4.12 s | 10.95 s | 5.40 s |
| overlay_trap | **1.11 s** | 16.90 s | 1.81 s | 1.54 s | 2.23 s | 2.56 s | 4.97 s | 2.95 s |
| playbook_cleanup | **1.38 s** | 51.22 s | 3.50 s | 2.54 s | 3.40 s | 5.39 s | 11.17 s | 5.95 s |
| price_sorting | **0.56 s** | 10.72 s | 1.20 s | 1.01 s | 1.04 s | 1.53 s | 3.69 s | 2.09 s |
| product_reviews | **0.89 s** | 15.16 s | 1.78 s | 1.27 s | 1.54 s | 2.73 s | 5.77 s | 3.27 s |
| promo_storefront | **2.53 s** | 46.31 s | 3.80 s | 3.26 s | 3.63 s | 5.05 s | 12.10 s | 6.14 s |
| saved_addresses | **1.07 s** | 22.71 s | 2.23 s | 1.84 s | 2.49 s | 3.40 s | 8.38 s | 4.09 s |
| shadow_dom_form | **0.65 s** | — | 1.30 s | 0.99 s | 1.47 s | 1.93 s | 4.04 s | 2.28 s |
| stale_dom | **1.21 s** | — | 2.88 s | 2.58 s | — | — | 11.55 s | 6.07 s |
| sticky_chrome | **0.69 s** | — | 1.23 s | 0.97 s | 1.13 s | 1.59 s | 3.79 s | 2.18 s |
| virtualized_table | **4.55 s** | — | 38.73 s | 42.29 s | — | 15.60 s | 45.09 s | 77.33 s |
| wishlist | **1.15 s** | 45.90 s | 2.70 s | 2.45 s | 2.43 s | 3.95 s | 8.37 s | 4.48 s |
| Whole app suite (sum) | **50.71 s** | — | 130.55 s | — | — | — | — | 231.57 s |
| App flows passed | **99%** | 56% | **100%** | **97%** | **96%** | **98%** | **97%** | **100%** |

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
Each of the 246 performance events is a medal event. A performance metric is an event of its own on each platform and host (Chrome (Linux runner), Chrome (Windows runner), Chrome (macOS runner), Chrome as a Pixel 7 (Linux runner), Chrome as a Pixel 7 (Windows runner), Chrome as a Pixel 7 (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 246 | 0 | 0 | 246 |
| [playwright](https://github.com/microsoft/playwright) | 15 | 57 | 91 | 163 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 12 | 154 | 45 | 211 |
| [e2e](https://github.com/tester-army/e2e) | 12 | 5 | 5 | 22 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 9 | 47 | 76 | 132 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 8 | 3 | 2 | 13 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 5 | 9 | 16 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome (Linux runner)

![Chrome (Linux runner)](docs/bench/chrome-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 4 | 19 | 26 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 34 | 2 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 2 | 22 | 26 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 1 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Linux runner): every scenario](docs/bench/chrome-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **2 ms** | 982 ms | 233 ms | 95 ms | 67 ms | 188 ms | 20 ms | 21 ms |
| Peak host memory | **227.1 MB** | 302.6 MB | **227.8 MB** | 240.7 MB | 233.9 MB | 239.1 MB | 468.9 MB | 258.1 MB |
| Host CPU time, whole suite | **22.86 s** | 664.95 s | 41.34 s | 34.20 s | 52.54 s | 94.55 s | 413.57 s | 148.07 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 98% | **100%** |
| aria_hidden_flow | **0.41 s** | 11.25 s | 1.06 s | 0.85 s | 1.00 s | 1.70 s | 5.48 s | 2.75 s |
| async_states | **2.40 s** | — | 3.33 s | 2.86 s | 3.06 s | 3.76 s | 7.57 s | 4.88 s |
| cart_totals | **0.37 s** | 11.54 s | 1.01 s | 0.86 s | 0.93 s | 1.57 s | 4.94 s | 2.55 s |
| checkout_review | **0.28 s** | 7.60 s | 0.64 s | 0.57 s | 0.64 s | 1.09 s | 3.32 s | 1.73 s |
| context_menu_trap | **0.46 s** | 18.68 s | 1.11 s | 0.99 s | 1.17 s | 1.89 s | 5.73 s | 2.85 s |
| control_inventory | **1.04 s** | — | 2.12 s | 1.77 s | 2.38 s | 3.17 s | 6.85 s | 5.11 s |
| date_picker | **0.45 s** | 20.11 s | 1.20 s | 0.99 s | 1.24 s | 2.02 s | 5.80 s | 2.93 s |
| debounced_search | **1.63 s** | 13.20 s | 2.26 s | 2.06 s | 2.21 s | 2.85 s | 6.58 s | 4.01 s |
| deferred_dialog | **1.27 s** | — | 2.23 s | 1.68 s | 1.93 s | 2.43 s | — | 3.50 s |
| div_soup | **0.30 s** | 17.37 s | 0.84 s | 0.86 s | 0.80 s | 1.21 s | 3.77 s | 2.01 s |
| filter_deep_link | **0.43 s** | 9.70 s | 0.99 s | 0.85 s | 0.95 s | 1.62 s | 5.52 s | 2.65 s |
| gift_card_purchase | **0.44 s** | — | 1.08 s | 0.98 s | 1.16 s | 1.81 s | 5.59 s | 2.71 s |
| iframe_form | **0.46 s** | — | 1.14 s | 0.93 s | 1.17 s | 1.88 s | 5.58 s | 2.99 s |
| infinite_scroll | **2.47 s** | — | 3.33 s | 3.24 s | 3.30 s | 4.15 s | 8.29 s | 5.91 s |
| kanban_board | **0.70 s** | 11.73 s | 1.16 s | 1.00 s | 1.74 s | 2.34 s | 5.46 s | 2.73 s |
| login_form | **0.33 s** | 15.88 s | 0.70 s | 0.64 s | 0.79 s | 1.18 s | 3.67 s | 1.83 s |
| lying_labels | **0.43 s** | 13.83 s | 1.07 s | 0.92 s | 1.06 s | 1.78 s | 5.67 s | 2.73 s |
| native_dialogs | **0.44 s** | — | 1.00 s | 0.82 s | 0.90 s | 1.54 s | 5.31 s | 2.63 s |
| new_tab_flow | **0.47 s** | — | 1.15 s | 0.98 s | 1.21 s | 1.92 s | 5.66 s | 2.87 s |
| newsletter_signup | **0.44 s** | 15.37 s | 1.02 s | 0.92 s | 1.02 s | 1.68 s | 5.49 s | 2.78 s |
| onboarding_wizard | **0.89 s** | — | 2.18 s | 1.73 s | 2.86 s | 3.91 s | 8.61 s | 4.47 s |
| order_history | **0.28 s** | 10.69 s | 0.71 s | 0.58 s | 0.70 s | 1.12 s | 3.47 s | 1.90 s |
| otp_auto_advance | **0.74 s** | — | 1.81 s | 1.18 s | 1.39 s | 1.94 s | 5.89 s | 3.10 s |
| overlay_trap | **0.88 s** | 12.89 s | 1.81 s | 1.33 s | 1.39 s | 1.96 s | 5.89 s | 3.02 s |
| playbook_cleanup | **0.48 s** | 18.66 s | 1.12 s | 0.99 s | 1.23 s | 1.91 s | 5.79 s | 2.94 s |
| price_sorting | **0.37 s** | 8.82 s | 0.97 s | 0.81 s | 0.95 s | 1.62 s | 5.34 s | 2.60 s |
| product_reviews | **0.34 s** | 8.31 s | 0.93 s | 0.75 s | 0.85 s | 1.48 s | 4.96 s | 2.35 s |
| promo_storefront | **1.45 s** | 14.93 s | 2.01 s | 1.74 s | 1.98 s | 2.23 s | 4.59 s | 2.93 s |
| saved_addresses | **0.43 s** | 11.80 s | 1.05 s | 0.94 s | 1.01 s | 1.72 s | 5.59 s | 4.20 s |
| shadow_dom_form | **0.44 s** | — | 1.02 s | 0.88 s | 1.07 s | 1.81 s | 5.51 s | 2.68 s |
| stale_dom | **0.42 s** | — | 1.10 s | 0.87 s | 1.07 s | 1.82 s | 5.60 s | 2.85 s |
| sticky_chrome | **0.42 s** | — | 0.99 s | 0.84 s | 0.91 s | 1.66 s | 5.38 s | 2.77 s |
| virtualized_table | **1.30 s** | — | 7.73 s | 14.27 s | 14.47 s | 22.01 s | 52.88 s | 24.08 s |
| wishlist | **0.30 s** | 13.54 s | 0.78 s | 0.69 s | 0.77 s | 1.23 s | 3.65 s | 1.91 s |
| Whole app suite (sum) | **23.96 s** | — | 52.65 s | 52.36 s | 59.32 s | 88.00 s | — | 123.91 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 98% | **100%** |

</details>

### Chrome (Windows runner)

![Chrome (Windows runner)](docs/bench/chrome-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 20 | 12 | 34 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 19 | 11 | 32 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 10 | 10 | 22 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 1 | 4 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 2 | 3 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Windows runner): every scenario](docs/bench/chrome-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **6 ms** | 1482 ms | 400 ms | 228 ms | 155 ms | 450 ms | 51 ms | 49 ms |
| Peak host memory | **6.5 MB** | 266.4 MB | 97.0 MB | 58.7 MB | 51.3 MB | 107.9 MB | 36.5 MB | 38.2 MB |
| Host CPU time, whole suite | **49.39 s** | 827.66 s | 107.47 s | 84.92 s | 98.45 s | 157.12 s | 722.53 s | 224.73 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |
| aria_hidden_flow | **0.80 s** | 15.51 s | 2.04 s | 1.94 s | 2.37 s | 2.98 s | 9.91 s | 3.50 s |
| async_states | **2.76 s** | — | 4.16 s | 3.70 s | 4.23 s | 5.04 s | 12.13 s | 5.64 s |
| cart_totals | **0.70 s** | 13.99 s | 1.74 s | 1.82 s | 1.76 s | 2.37 s | 6.86 s | 2.48 s |
| checkout_review | **0.73 s** | 13.26 s | 2.13 s | 2.20 s | 2.04 s | 2.87 s | 10.05 s | 3.35 s |
| context_menu_trap | **0.81 s** | 24.20 s | 2.01 s | 1.90 s | 1.98 s | 2.82 s | 9.98 s | 3.68 s |
| control_inventory | **1.40 s** | — | 2.36 s | 2.36 s | 3.36 s | 4.01 s | 9.71 s | 4.05 s |
| date_picker | **0.84 s** | 27.78 s | 2.07 s | 1.99 s | 2.19 s | 3.08 s | 10.31 s | 3.85 s |
| debounced_search | **1.94 s** | 16.45 s | 2.83 s | 2.67 s | 3.33 s | 4.15 s | 11.29 s | 4.73 s |
| deferred_dialog | **1.56 s** | — | 2.66 s | 1.99 s | 2.89 s | 3.36 s | — | 3.63 s |
| div_soup | **0.73 s** | 27.71 s | 2.04 s | 2.25 s | 2.26 s | 3.13 s | 9.34 s | 3.54 s |
| filter_deep_link | **0.76 s** | 13.03 s | 1.88 s | 1.79 s | 1.83 s | 2.58 s | 9.55 s | 3.31 s |
| gift_card_purchase | **0.95 s** | — | 2.05 s | 2.20 s | 2.07 s | 2.91 s | 8.52 s | 3.19 s |
| iframe_form | **0.75 s** | — | 1.99 s | 1.99 s | 1.98 s | 3.00 s | 10.13 s | 3.84 s |
| infinite_scroll | **2.85 s** | — | 3.86 s | 3.88 s | 4.44 s | 5.59 s | 13.08 s | 6.41 s |
| kanban_board | **0.94 s** | 14.53 s | 1.73 s | 1.89 s | 2.69 s | 3.32 s | 7.80 s | 2.92 s |
| login_form | **0.83 s** | 24.15 s | 2.22 s | 2.09 s | 2.15 s | 2.90 s | 8.84 s | 3.27 s |
| lying_labels | **0.76 s** | 19.58 s | 1.80 s | 1.83 s | 1.92 s | 2.69 s | 9.67 s | 3.42 s |
| native_dialogs | **0.70 s** | — | 1.86 s | 2.14 s | 1.82 s | 2.78 s | 8.40 s | 2.99 s |
| new_tab_flow | **0.84 s** | — | 2.02 s | 2.04 s | 2.18 s | 3.01 s | 10.31 s | 3.72 s |
| newsletter_signup | **0.78 s** | 20.20 s | 2.01 s | 2.06 s | 2.08 s | 2.93 s | 10.15 s | 3.54 s |
| onboarding_wizard | **1.15 s** | — | 2.42 s | 2.55 s | 3.54 s | 4.66 s | 11.51 s | 4.78 s |
| order_history | **0.73 s** | 17.35 s | 2.04 s | 1.90 s | 2.02 s | 3.01 s | 8.55 s | 3.17 s |
| otp_auto_advance | **1.03 s** | — | 2.37 s | 1.96 s | 2.24 s | 2.95 s | 9.90 s | 3.69 s |
| overlay_trap | **1.24 s** | 15.90 s | 2.57 s | 2.34 s | 2.59 s | 3.30 s | 8.69 s | 3.46 s |
| playbook_cleanup | **0.82 s** | 25.09 s | 1.91 s | 2.00 s | 2.12 s | 3.07 s | 10.58 s | 3.76 s |
| price_sorting | **0.69 s** | 12.26 s | 2.02 s | 2.02 s | 1.92 s | 2.90 s | 10.02 s | 3.42 s |
| product_reviews | **0.63 s** | 9.98 s | 1.78 s | 1.94 s | 1.81 s | 2.40 s | 7.43 s | 2.57 s |
| promo_storefront | **1.86 s** | 22.75 s | 2.86 s | 2.47 s | 3.11 s | 3.82 s | 9.43 s | 4.19 s |
| saved_addresses | **0.70 s** | 15.94 s | 1.88 s | 2.02 s | 1.79 s | 2.58 s | 9.59 s | 3.40 s |
| shadow_dom_form | **0.66 s** | — | 2.18 s | 2.34 s | 2.64 s | 2.94 s | 8.69 s | 2.98 s |
| stale_dom | **0.76 s** | — | 1.98 s | 1.96 s | 1.95 s | 2.83 s | 10.28 s | 3.68 s |
| sticky_chrome | **0.76 s** | — | 2.09 s | 2.05 s | 1.99 s | 2.81 s | 10.05 s | 3.55 s |
| virtualized_table | **3.66 s** | — | 7.87 s | 14.60 s | 15.38 s | 22.84 s | 58.26 s | 24.08 s |
| wishlist | **0.84 s** | 20.89 s | 1.90 s | 2.07 s | 2.31 s | 2.94 s | 8.53 s | 3.23 s |
| Whole app suite (sum) | **37.97 s** | — | 81.34 s | 86.95 s | 94.97 s | 128.57 s | — | 145.00 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |

</details>

### Chrome (macOS runner)

![Chrome (macOS runner)](docs/bench/chrome-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 3 | 21 | 13 | 37 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 3 | 5 | 11 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 18 | 15 | 35 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 0 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 1 | 3 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (macOS runner): every scenario](docs/bench/chrome-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **5 ms** | 1233 ms | 309 ms | 139 ms | 94 ms | 222 ms | 37 ms | 34 ms |
| Peak host memory | **180.0 MB** | 259.7 MB | **181.4 MB** | 188.5 MB | **182.3 MB** | 189.5 MB | 452.4 MB | 210.0 MB |
| Host CPU time, whole suite | **60.04 s** | 670.69 s | 118.63 s | 115.48 s | 63.67 s | 110.43 s | 352.15 s | 202.60 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |
| aria_hidden_flow | **0.94 s** | 18.44 s | 2.60 s | 1.43 s | 1.37 s | 2.62 s | 7.36 s | 3.77 s |
| async_states | **3.86 s** | — | 5.68 s | 4.84 s | 5.16 s | 6.20 s | 17.80 s | 8.32 s |
| cart_totals | **1.44 s** | 26.40 s | 3.89 s | 2.62 s | 2.45 s | 4.46 s | 13.00 s | 5.70 s |
| checkout_review | **1.29 s** | 19.95 s | 2.91 s | 2.32 s | 2.04 s | 3.36 s | 10.10 s | 4.84 s |
| context_menu_trap | **1.34 s** | 55.45 s | 4.54 s | 3.22 s | 3.01 s | 4.51 s | 11.24 s | 4.85 s |
| control_inventory | **2.60 s** | — | 4.87 s | 3.91 s | 4.15 s | 6.00 s | 14.29 s | 7.13 s |
| date_picker | **0.98 s** | 48.45 s | 2.46 s | 1.64 s | 1.38 s | 2.19 s | 7.28 s | 3.89 s |
| debounced_search | **2.35 s** | 22.93 s | 3.75 s | 3.09 s | 3.55 s | 4.29 s | 10.52 s | 4.98 s |
| deferred_dialog | **2.46 s** | — | 4.49 s | 3.32 s | 3.29 s | 4.89 s | — | 6.87 s |
| div_soup | **1.17 s** | 47.20 s | 3.51 s | 3.08 s | 2.21 s | 3.23 s | 11.44 s | 5.70 s |
| filter_deep_link | **1.40 s** | 17.39 s | 2.25 s | 1.71 s | 1.82 s | 3.09 s | 11.30 s | 4.26 s |
| gift_card_purchase | **1.26 s** | — | 3.01 s | 2.54 s | 2.59 s | 3.51 s | 11.50 s | 5.39 s |
| iframe_form | **1.03 s** | — | 2.03 s | 1.70 s | 1.84 s | 3.03 s | 7.76 s | 4.07 s |
| infinite_scroll | **3.59 s** | — | 6.06 s | 6.11 s | 6.25 s | 7.15 s | 11.49 s | 9.27 s |
| kanban_board | **2.02 s** | 24.11 s | 3.42 s | 3.27 s | 3.74 s | 5.72 s | 11.79 s | 6.57 s |
| login_form | **1.08 s** | 45.72 s | 2.31 s | 1.79 s | 2.09 s | 3.42 s | 9.25 s | 4.76 s |
| lying_labels | **1.25 s** | 26.70 s | 2.89 s | 2.53 s | 2.86 s | 4.48 s | 11.11 s | 5.34 s |
| native_dialogs | **1.29 s** | — | 2.64 s | 1.93 s | 1.87 s | 2.96 s | 9.43 s | 4.43 s |
| new_tab_flow | **1.01 s** | — | 2.37 s | 1.64 s | 1.81 s | 2.71 s | 7.20 s | 4.42 s |
| newsletter_signup | **0.99 s** | 44.78 s | 2.15 s | 1.79 s | 1.82 s | 2.90 s | 7.85 s | 4.42 s |
| onboarding_wizard | **2.45 s** | — | 6.56 s | 6.55 s | 5.02 s | 7.66 s | 17.27 s | 12.04 s |
| order_history | **1.06 s** | 23.54 s | 2.58 s | 2.24 s | 1.93 s | 2.93 s | 8.73 s | 4.92 s |
| otp_auto_advance | **1.45 s** | — | 3.75 s | 2.98 s | 2.89 s | 4.48 s | 9.63 s | 4.54 s |
| overlay_trap | **1.57 s** | 21.25 s | 2.65 s | 2.25 s | 2.12 s | 3.15 s | 8.42 s | 4.46 s |
| playbook_cleanup | **1.07 s** | 46.21 s | 3.31 s | 2.79 s | 2.66 s | 3.82 s | 10.92 s | 4.83 s |
| price_sorting | **0.86 s** | 15.34 s | 1.69 s | 1.84 s | 1.55 s | 2.67 s | 7.35 s | 3.54 s |
| product_reviews | **1.24 s** | 20.18 s | 2.77 s | 2.26 s | 2.23 s | 4.08 s | 11.42 s | 5.50 s |
| promo_storefront | **2.43 s** | 45.35 s | 3.49 s | 3.20 s | 3.42 s | 4.22 s | 9.63 s | 6.02 s |
| saved_addresses | **0.93 s** | 20.77 s | 2.13 s | 1.85 s | 1.73 s | 2.73 s | 8.11 s | 3.91 s |
| shadow_dom_form | **1.57 s** | — | 2.89 s | 2.59 s | 2.76 s | 4.48 s | 11.47 s | 5.83 s |
| stale_dom | **1.09 s** | — | 2.09 s | 1.75 s | 1.87 s | 2.90 s | 7.74 s | 3.95 s |
| sticky_chrome | **0.98 s** | — | 2.28 s | 1.61 s | 1.75 s | 2.89 s | 7.42 s | 3.94 s |
| virtualized_table | **5.25 s** | — | 36.62 s | 46.49 s | 45.24 s | 46.72 s | 56.07 s | 79.99 s |
| wishlist | **1.20 s** | 46.44 s | 3.02 s | 2.73 s | 2.13 s | 3.25 s | 9.36 s | 5.16 s |
| Whole app suite (sum) | **56.48 s** | — | 143.67 s | 135.62 s | 132.62 s | 176.67 s | — | 257.63 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | **100%** |

</details>

### Chrome as a Pixel 7 (Linux runner)

![Chrome as a Pixel 7 (Linux runner)](docs/bench/chrome-as-a-pixel-7-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 2 | 27 | 32 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 35 | 1 | 38 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 0 | 3 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 12 | 13 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 1 | 2 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 0 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Linux runner): every scenario](docs/bench/chrome-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.1 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **2 ms** | 972 ms | 230 ms | 94 ms | 67 ms | 185 ms | 20 ms | 20 ms |
| Peak host memory | **223.6 MB** | 300.2 MB | **227.5 MB** | 240.9 MB | 234.7 MB | 239.5 MB | 468.9 MB | 258.4 MB |
| Host CPU time, whole suite | **24.22 s** | 600.07 s | 37.84 s | 32.05 s | 44.74 s | 85.89 s | 379.19 s | 129.43 s |
| Runs passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 98% | **100%** |
| aria_hidden_flow | **0.27 s** | 8.73 s | 0.65 s | 0.56 s | 0.75 s | 1.18 s | 3.33 s | 1.83 s |
| async_states | **2.40 s** | — | 3.36 s | 2.90 s | 3.26 s | 3.89 s | 7.84 s | 4.82 s |
| cart_totals | **0.32 s** | 10.20 s | 0.74 s | 0.70 s | 0.86 s | 1.34 s | 3.61 s | 1.98 s |
| checkout_review | **0.35 s** | 8.76 s | 0.83 s | 0.72 s | 0.87 s | 1.45 s | 4.39 s | 3.78 s |
| context_menu_trap | **0.49 s** | 18.64 s | 1.15 s | 1.00 s | 1.35 s | 2.07 s | 5.72 s | 2.89 s |
| control_inventory | **1.04 s** | — | 2.16 s | 1.79 s | — | — | 6.88 s | 3.90 s |
| date_picker | **0.29 s** | 17.16 s | 0.83 s | 0.67 s | 1.13 s | 1.57 s | 3.66 s | 2.06 s |
| debounced_search | **1.65 s** | 13.20 s | 2.29 s | 2.09 s | 2.30 s | 2.97 s | 6.81 s | 4.05 s |
| deferred_dialog | **1.19 s** | — | 1.94 s | 1.48 s | 1.75 s | 2.14 s | — | 2.90 s |
| div_soup | **0.36 s** | 18.79 s | 1.02 s | 1.02 s | 1.40 s | 1.97 s | 4.81 s | 2.56 s |
| filter_deep_link | **0.44 s** | 10.00 s | 0.98 s | 0.90 s | 0.95 s | 1.61 s | 5.53 s | 4.14 s |
| gift_card_purchase | **0.45 s** | — | 1.06 s | 0.99 s | 1.24 s | 1.95 s | 5.67 s | 3.05 s |
| iframe_form | **0.30 s** | — | 0.72 s | 0.64 s | 1.00 s | 1.18 s | 3.47 s | 2.00 s |
| infinite_scroll | **2.49 s** | — | 3.36 s | 3.19 s | 3.18 s | 4.09 s | 8.48 s | 6.90 s |
| kanban_board | **0.62 s** | — | 0.88 s | 0.78 s | 2.15 s | 2.54 s | 4.01 s | 2.12 s |
| login_form | **0.40 s** | 17.51 s | 0.89 s | 0.81 s | 1.09 s | 1.70 s | 4.69 s | 2.43 s |
| lying_labels | **0.43 s** | 13.71 s | 1.06 s | 0.95 s | 1.18 s | 1.87 s | 5.63 s | 2.76 s |
| native_dialogs | **0.47 s** | — | 1.07 s | 0.91 s | 1.04 s | 1.70 s | 5.70 s | 2.96 s |
| new_tab_flow | **0.33 s** | — | 0.72 s | 0.65 s | 0.89 s | 1.28 s | 3.52 s | 1.95 s |
| newsletter_signup | **0.45 s** | 15.41 s | 1.02 s | 0.93 s | 1.13 s | 1.80 s | 5.66 s | 2.74 s |
| onboarding_wizard | **0.72 s** | — | 1.84 s | 1.48 s | 4.10 s | 4.98 s | 6.99 s | 3.76 s |
| order_history | **0.36 s** | 11.87 s | 0.88 s | 0.74 s | 1.02 s | 1.60 s | 4.52 s | 2.43 s |
| otp_auto_advance | **0.75 s** | — | 1.85 s | 1.24 s | 1.45 s | 2.09 s | 5.97 s | 3.15 s |
| overlay_trap | **0.91 s** | 13.47 s | 1.88 s | 1.40 s | 1.61 s | 2.22 s | 6.30 s | 3.36 s |
| playbook_cleanup | **0.32 s** | 15.75 s | 0.72 s | 0.68 s | 0.93 s | 1.34 s | 3.61 s | 1.93 s |
| price_sorting | **0.37 s** | 8.74 s | 0.99 s | 0.83 s | 0.95 s | 1.63 s | 5.43 s | 2.55 s |
| product_reviews | **0.27 s** | 6.83 s | 0.65 s | 0.60 s | 0.66 s | 1.12 s | 3.56 s | 1.94 s |
| promo_storefront | **1.50 s** | 16.35 s | 2.20 s | 1.86 s | 2.16 s | 2.51 s | 5.59 s | 3.40 s |
| saved_addresses | **0.43 s** | 11.94 s | 1.07 s | 0.99 s | 1.16 s | 1.88 s | 5.69 s | 2.86 s |
| shadow_dom_form | **0.46 s** | — | 1.07 s | 0.98 s | 1.41 s | 2.00 s | 5.96 s | 2.98 s |
| stale_dom | **0.27 s** | — | 0.70 s | 0.58 s | 0.87 s | 1.29 s | 3.46 s | 1.96 s |
| sticky_chrome | **0.42 s** | — | 1.00 s | 0.88 s | 1.00 s | 1.74 s | 5.55 s | 2.69 s |
| virtualized_table | **0.99 s** | — | 10.80 s | 10.72 s | — | 7.85 s | 45.73 s | 18.78 s |
| wishlist | **0.35 s** | 14.79 s | 0.92 s | 0.81 s | 1.15 s | 1.75 s | 4.59 s | 3.89 s |
| Whole app suite (sum) | **22.86 s** | — | 53.30 s | 47.50 s | — | — | — | 117.50 s |
| App flows passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 98% | **100%** |

</details>

### Chrome as a Pixel 7 (Windows runner)

![Chrome as a Pixel 7 (Windows runner)](docs/bench/chrome-as-a-pixel-7-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 24 | 12 | 38 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 19 | 13 | 34 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 1 | 4 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 7 | 5 | 12 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 1 | 3 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Windows runner): every scenario](docs/bench/chrome-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **5 ms** | 1635 ms | 358 ms | 191 ms | 140 ms | 383 ms | 44 ms | 45 ms |
| Peak host memory | **6.5 MB** | 268.0 MB | 97.3 MB | 58.9 MB | 51.6 MB | 108.0 MB | 36.5 MB | 38.3 MB |
| Host CPU time, whole suite | **47.36 s** | 778.41 s | 105.25 s | 83.42 s | 95.66 s | 156.91 s | 715.52 s | 219.45 s |
| Runs passed | **100%** | 59% | **100%** | **99%** | 96% | 96% | 97% | **100%** |
| aria_hidden_flow | **0.58 s** | 13.19 s | 1.55 s | 1.55 s | 1.63 s | 2.24 s | 7.01 s | 2.50 s |
| async_states | **2.77 s** | — | 3.91 s | 3.66 s | 4.10 s | 4.96 s | 12.32 s | 5.70 s |
| cart_totals | **0.74 s** | 16.89 s | 2.16 s | 2.16 s | 2.31 s | 3.41 s | 9.55 s | 3.38 s |
| checkout_review | **0.71 s** | 13.82 s | 1.98 s | 1.96 s | 2.01 s | 2.84 s | 9.99 s | 3.55 s |
| context_menu_trap | **0.62 s** | 21.93 s | 1.68 s | 1.70 s | 2.00 s | 2.60 s | 7.33 s | 2.75 s |
| control_inventory | **1.20 s** | — | 2.28 s | 2.19 s | — | — | 9.32 s | 3.78 s |
| date_picker | **0.59 s** | 24.00 s | 1.55 s | 1.59 s | 2.04 s | 2.54 s | 6.65 s | 2.46 s |
| debounced_search | **1.93 s** | 16.56 s | 2.95 s | 2.76 s | 3.18 s | 3.96 s | 11.30 s | 4.82 s |
| deferred_dialog | **1.58 s** | — | 2.87 s | 2.34 s | 3.15 s | 3.88 s | — | 4.22 s |
| div_soup | **0.73 s** | 28.02 s | 2.07 s | 2.05 s | 2.64 s | 3.50 s | 10.39 s | 3.78 s |
| filter_deep_link | **0.62 s** | 10.69 s | 1.61 s | 1.74 s | 1.70 s | 2.16 s | 7.11 s | 2.53 s |
| gift_card_purchase | **0.69 s** | — | 1.79 s | 1.90 s | 1.99 s | 2.72 s | 7.87 s | 2.84 s |
| iframe_form | **0.58 s** | — | 1.61 s | 1.60 s | 1.84 s | 2.25 s | 6.63 s | 2.53 s |
| infinite_scroll | **2.84 s** | — | 3.88 s | 3.92 s | 3.97 s | 5.17 s | 12.98 s | 6.45 s |
| kanban_board | **1.07 s** | 16.32 s | 2.10 s | 2.21 s | 3.70 s | 4.57 s | 10.10 s | 3.63 s |
| login_form | **0.79 s** | 25.29 s | 1.98 s | 2.16 s | 2.19 s | 3.11 s | 10.26 s | 3.62 s |
| lying_labels | **0.62 s** | 16.41 s | 1.61 s | 1.73 s | 1.79 s | 2.39 s | 7.00 s | 2.57 s |
| native_dialogs | **0.67 s** | — | 1.83 s | 1.95 s | 1.89 s | 2.49 s | 7.76 s | 2.76 s |
| new_tab_flow | **0.62 s** | — | 1.49 s | 1.56 s | 1.72 s | 2.33 s | 6.67 s | 2.40 s |
| newsletter_signup | **0.77 s** | 20.39 s | 1.89 s | 1.93 s | 1.84 s | 2.80 s | 10.24 s | 3.63 s |
| onboarding_wizard | **1.26 s** | — | 2.74 s | 2.35 s | 6.66 s | 7.94 s | 13.30 s | 5.33 s |
| order_history | **0.76 s** | 18.89 s | 1.96 s | 2.10 s | 2.17 s | 3.06 s | 10.09 s | 3.59 s |
| otp_auto_advance | **0.93 s** | — | 1.85 s | 1.76 s | 2.02 s | 2.61 s | 7.33 s | 2.88 s |
| overlay_trap | **1.12 s** | 15.17 s | 2.03 s | 1.98 s | 2.29 s | 3.08 s | 8.22 s | 3.34 s |
| playbook_cleanup | **0.61 s** | 21.53 s | 1.46 s | 1.60 s | 1.78 s | 2.41 s | 6.59 s | 2.34 s |
| price_sorting | **0.70 s** | 12.34 s | 1.87 s | 1.84 s | 1.70 s | 2.67 s | 10.07 s | 3.43 s |
| product_reviews | **0.68 s** | 11.92 s | 2.03 s | 2.04 s | 2.03 s | 2.79 s | 9.57 s | 3.18 s |
| promo_storefront | **1.88 s** | 23.57 s | 2.99 s | 2.60 s | 3.28 s | 4.03 s | 11.13 s | 4.58 s |
| saved_addresses | **0.50 s** | 13.10 s | 1.57 s | 1.75 s | 1.63 s | 2.27 s | 6.86 s | 2.52 s |
| shadow_dom_form | **0.61 s** | — | 1.85 s | 1.93 s | 2.11 s | 2.63 s | 7.77 s | 2.75 s |
| stale_dom | **0.52 s** | — | 1.53 s | 1.61 s | 1.72 s | 2.33 s | 6.48 s | 2.26 s |
| sticky_chrome | **0.72 s** | — | 1.83 s | 1.95 s | 1.80 s | 2.67 s | 10.15 s | 3.59 s |
| virtualized_table | **3.80 s** | — | 11.51 s | 11.59 s | 5.94 s | 13.64 s | 61.47 s | 24.84 s |
| wishlist | **0.77 s** | 22.18 s | 2.06 s | 2.01 s | 2.40 s | 3.30 s | 10.20 s | 3.66 s |
| Whole app suite (sum) | **35.60 s** | — | 80.04 s | 79.79 s | — | — | — | 138.19 s |
| App flows passed | **100%** | 59% | **100%** | **99%** | 96% | 96% | 97% | **100%** |

</details>

### Chrome as a Pixel 7 (macOS runner)

![Chrome as a Pixel 7 (macOS runner)](docs/bench/chrome-as-a-pixel-7-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 29 | 3 | 34 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 6 | 14 | 22 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 4 | 16 | 22 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 2 | 1 | 5 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 1 | 2 | 5 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 0 | 2 | 4 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (macOS runner): every scenario](docs/bench/chrome-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.5 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **2 ms** | 853 ms | 253 ms | 95 ms | 71 ms | 176 ms | 30 ms | 27 ms |
| Peak host memory | **176.9 MB** | 271.0 MB | 182.0 MB | 189.6 MB | 184.0 MB | 191.1 MB | 452.2 MB | 210.1 MB |
| Host CPU time, whole suite | **60.33 s** | 648.83 s | 102.93 s | 102.34 s | 161.55 s | 99.83 s | 309.98 s | 180.42 s |
| Runs passed | **99%** | 56% | **100%** | **97%** | **96%** | **98%** | **97%** | **100%** |
| aria_hidden_flow | **1.31 s** | 21.31 s | 2.21 s | 1.46 s | 2.08 s | 3.11 s | 9.59 s | 5.13 s |
| async_states | **2.67 s** | — | 3.29 s | 3.08 s | 3.52 s | 3.76 s | 6.14 s | 4.09 s |
| cart_totals | **1.38 s** | 24.94 s | 3.49 s | 2.81 s | 3.12 s | 4.59 s | 11.58 s | 5.31 s |
| checkout_review | **1.51 s** | 20.53 s | 3.13 s | 1.76 s | 2.34 s | 3.27 s | 10.54 s | 5.04 s |
| context_menu_trap | **1.64 s** | 50.32 s | 4.21 s | 3.09 s | 3.14 s | 5.00 s | 14.59 s | 6.18 s |
| control_inventory | **1.52 s** | — | 3.41 s | — | 5.66 s | 6.24 s | 5.86 s | 4.10 s |
| date_picker | **1.71 s** | 48.95 s | 4.23 s | 2.87 s | 3.92 s | 6.36 s | 14.75 s | 6.45 s |
| debounced_search | **1.84 s** | 15.92 s | 2.71 s | 2.12 s | 2.60 s | 2.90 s | 5.05 s | 3.45 s |
| deferred_dialog | **1.88 s** | — | 3.54 s | 2.42 s | 3.07 s | 3.98 s | — | 4.99 s |
| div_soup | **1.47 s** | 46.20 s | 3.35 s | 2.87 s | 3.71 s | 5.82 s | 14.13 s | 5.78 s |
| filter_deep_link | **1.64 s** | 22.18 s | 2.57 s | 1.92 s | 2.06 s | 3.25 s | 12.45 s | 5.33 s |
| gift_card_purchase | **0.60 s** | — | 1.16 s | 1.05 s | 1.40 s | 1.91 s | 3.54 s | 2.10 s |
| iframe_form | **1.65 s** | — | 3.00 s | 2.69 s | 3.49 s | 5.12 s | 12.30 s | 6.41 s |
| infinite_scroll | **3.14 s** | — | 4.50 s | 4.43 s | 3.78 s | 4.16 s | 7.03 s | 6.70 s |
| kanban_board | **1.23 s** | — | 2.58 s | 2.31 s | 5.67 s | 6.88 s | 8.34 s | 5.12 s |
| login_form | **1.09 s** | 48.38 s | 2.16 s | 1.57 s | 2.34 s | 3.61 s | 8.17 s | 3.91 s |
| lying_labels | **1.41 s** | 25.93 s | 2.46 s | 2.17 s | 2.95 s | 4.31 s | 10.14 s | 5.59 s |
| native_dialogs | **0.63 s** | — | 1.34 s | 0.97 s | 1.08 s | 1.58 s | 3.79 s | 2.28 s |
| new_tab_flow | **1.54 s** | — | 3.36 s | 3.33 s | 3.14 s | 5.36 s | 13.22 s | 5.74 s |
| newsletter_signup | **0.69 s** | 21.31 s | 1.32 s | 0.97 s | 1.27 s | 1.83 s | 4.04 s | 2.23 s |
| onboarding_wizard | **1.70 s** | — | 6.10 s | 5.41 s | 11.46 s | 13.64 s | 12.79 s | 9.33 s |
| order_history | **1.04 s** | 22.27 s | 2.23 s | 1.66 s | 2.45 s | 3.40 s | 7.53 s | 4.05 s |
| otp_auto_advance | **1.62 s** | — | 3.06 s | 2.81 s | 2.56 s | 4.12 s | 10.95 s | 5.40 s |
| overlay_trap | **1.11 s** | 16.90 s | 1.81 s | 1.54 s | 2.23 s | 2.56 s | 4.97 s | 2.95 s |
| playbook_cleanup | **1.38 s** | 51.22 s | 3.50 s | 2.54 s | 3.40 s | 5.39 s | 11.17 s | 5.95 s |
| price_sorting | **0.56 s** | 10.72 s | 1.20 s | 1.01 s | 1.04 s | 1.53 s | 3.69 s | 2.09 s |
| product_reviews | **0.89 s** | 15.16 s | 1.78 s | 1.27 s | 1.54 s | 2.73 s | 5.77 s | 3.27 s |
| promo_storefront | **2.53 s** | 46.31 s | 3.80 s | 3.26 s | 3.63 s | 5.05 s | 12.10 s | 6.14 s |
| saved_addresses | **1.07 s** | 22.71 s | 2.23 s | 1.84 s | 2.49 s | 3.40 s | 8.38 s | 4.09 s |
| shadow_dom_form | **0.65 s** | — | 1.30 s | 0.99 s | 1.47 s | 1.93 s | 4.04 s | 2.28 s |
| stale_dom | **1.21 s** | — | 2.88 s | 2.58 s | — | — | 11.55 s | 6.07 s |
| sticky_chrome | **0.69 s** | — | 1.23 s | 0.97 s | 1.13 s | 1.59 s | 3.79 s | 2.18 s |
| virtualized_table | **4.55 s** | — | 38.73 s | 42.29 s | — | 15.60 s | 45.09 s | 77.33 s |
| wishlist | **1.15 s** | 45.90 s | 2.70 s | 2.45 s | 2.43 s | 3.95 s | 8.37 s | 4.48 s |
| Whole app suite (sum) | **50.71 s** | — | 130.55 s | — | — | — | — | 231.57 s |
| App flows passed | **99%** | 56% | **100%** | **97%** | **96%** | **98%** | **97%** | **100%** |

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
| CLI start (--version) | **5 ms** | 312 ms | 158 ms | 115 ms | 39 ms | 42 ms |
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
| CLI start (--version) | **5 ms** | 270 ms | 116 ms | 83 ms | 35 ms | 35 ms |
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
| CLI start (--version) | **2 ms** | 294 ms | 111 ms | 79 ms | 23 ms | 24 ms |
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
| CLI start (--version) | **6 ms** | 393 ms | 224 ms | 152 ms | 48 ms | 48 ms |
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
| CLI start (--version) | **5 ms** | 318 ms | 140 ms | 79 ms | 36 ms | 34 ms |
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

Between runs the harness idles for 12 seconds, outside any run's timer, for every tool. A Safari session started within about 10 seconds of the last one ending waits for Safari to finish closing it, whichever tool starts it (9.1 s with no idle, 0.9 s after 10 s: `bench/ci/safari-startup-probe.py`); without the idle, both tools paid that on every flow and a flow's own time (0.5 to 2.3 s for presto) was hidden under it.

<!-- benchmark-safari:start -->
Each of the 41 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 31 | 10 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 15 | 23 | 0 | 38 |

### Safari (macOS runner)

![Safari (macOS runner)](docs/bench/safari-macos-runner.svg)

Safari 27.2 on macOS 26.7.3, 1280 x 800; GitHub macOS runner.

Not measured: playwright, puppeteer, cypress, e2e and maestro: none drives Safari (Playwright's WebKit build is not Safari; Puppeteer, Cypress and e2e have no Safari mode; Maestro's web mode is Chrome only).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 31 | 10 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 15 | 23 | 0 | 38 |

![Safari (macOS runner): every scenario](docs/bench/safari-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | selenium |
|---|---:|---:|
| Install size | **2.5 MB** | 25.7 MB |
| CLI start (--version) | **3 ms** | 105 ms |
| Peak host memory | **54.3 MB** | 66.6 MB |
| Host CPU time, whole suite | **8.76 s** | 18.36 s |
| Runs passed | **100%** | 94% |
| aria_hidden_flow | **2.79 s** | 3.37 s |
| async_states | **4.17 s** | 4.30 s |
| cart_totals | **2.56 s** | 3.03 s |
| checkout_review | **2.01 s** | 2.32 s |
| context_menu_trap | **4.09 s** | 4.23 s |
| control_inventory | **3.66 s** | 5.54 s |
| date_picker | **3.06 s** | 3.14 s |
| debounced_search | 3.98 s | **3.81 s** |
| deferred_dialog | **3.55 s** | **3.56 s** |
| div_soup | 2.39 s | **2.06 s** |
| filter_deep_link | 3.06 s | **2.82 s** |
| gift_card_purchase | **2.84 s** | 2.96 s |
| iframe_form | **3.01 s** | 3.37 s |
| infinite_scroll | 4.63 s | **4.49 s** |
| kanban_board | **2.79 s** | 3.17 s |
| login_form | 2.15 s | **2.01 s** |
| lying_labels | **2.75 s** | 2.96 s |
| native_dialogs | **2.70 s** | **2.67 s** |
| new_tab_flow | 2.91 s | **2.77 s** |
| newsletter_signup | 3.02 s | **2.69 s** |
| onboarding_wizard | 5.06 s | **4.31 s** |
| order_history | **2.42 s** | **2.40 s** |
| otp_auto_advance | **3.02 s** | **3.07 s** |
| overlay_trap | **2.77 s** | **2.77 s** |
| playbook_cleanup | **2.57 s** | 2.70 s |
| price_sorting | **2.27 s** | 2.49 s |
| product_reviews | **2.45 s** | 2.53 s |
| promo_storefront | **3.46 s** | 3.77 s |
| saved_addresses | 2.34 s | **2.07 s** |
| shadow_dom_form | **2.62 s** | — |
| stale_dom | **2.46 s** | 2.60 s |
| sticky_chrome | **1.74 s** | 2.04 s |
| virtualized_table | **5.39 s** | — |
| wishlist | 2.43 s | **2.35 s** |
| Whole app suite (sum) | **103.12 s** | — |
| App flows passed | **100%** | 94% |

</details>
<!-- benchmark-safari:end -->





### Web benchmark in Safari on iOS

Safari on the iOS simulator, on the macOS runner, with two tools that can drive it: presto, which launches Safari and drives it through the simulator, and Maestro, which drives the same Safari through the accessibility tree. The flows are the nine web flows at least one tool passes there, translated by `bench/ci/safari-ios-flows.py` into text-only steps (the first run tried 15; six, among them `date_picker`, `native_dialogs` and `new_tab_flow`, failed for both tools because their steps need a button with no text of its own, a system alert or a second tab). Selenium's safaridriver does not run on iOS, and Playwright, Puppeteer, Cypress and e2e have no Safari mode.

<!-- benchmark-safari-ios:start -->
Each of the 16 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (iOS simulator)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 15 | 0 | 0 | 15 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 11 | 0 | 11 |

### Safari (iOS simulator)

![Safari (iOS simulator)](docs/bench/safari-ios-simulator.svg)

Safari on bench (iOS 26.2 simulator); GitHub macos-26 runner (Apple Silicon, 3 vCPU, 7 GB).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 15 | 0 | 0 | 15 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 11 | 0 | 11 |

![Safari (iOS simulator): every scenario](docs/bench/safari-ios-simulator-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro |
|---|---:|---:|
| Install size | **2.5 MB** | 396.3 MB |
| CLI start (--version) | — | — |
| Peak host memory | **20.8 MB** | 228.9 MB |
| Host CPU time, whole suite | **2.19 s** | 221.42 s |
| Runs passed | **100%** | 67% |
| aria_hidden_flow | **108.33 s** | — |
| deferred_dialog | **11.32 s** | 42.59 s |
| div_soup | **12.20 s** | — |
| filter_deep_link | **10.78 s** | 44.53 s |
| iframe_form | **12.03 s** | 53.29 s |
| overlay_trap | **11.03 s** | 40.43 s |
| price_sorting | **47.43 s** | — |
| product_reviews | **9.20 s** | 42.30 s |
| shadow_dom_form | **11.52 s** | 51.58 s |
| Whole app suite (sum) | **233.83 s** | — |
| App flows passed | **100%** | 67% |

</details>
<!-- benchmark-safari-ios:end -->

## License

MIT, see [LICENSE](LICENSE). The faker word lists in `crates/presto/src/datafaker` come from
Datafaker and keep its Apache 2.0 license.
