# Presto

[![Latest release](https://img.shields.io/github/v/release/marksmayo/presto)](https://github.com/marksmayo/presto/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/marksmayo/presto/total)](https://github.com/marksmayo/presto/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Maestro compatible](https://img.shields.io/badge/flows-Maestro%20compatible-6f42c1.svg)](https://github.com/mobile-dev-inc/maestro)
[![MCP server](https://img.shields.io/badge/MCP-server%20built%20in-6f42c1.svg)](#for-ai-agents-presto-mcp)

[![Runs on Windows, macOS and Linux](https://img.shields.io/badge/runs%20on-Windows%20%7C%20macOS%20%7C%20Linux-2ea44f.svg)](#where-it-runs-and-what-it-tests)
[![Android 11 and later](https://img.shields.io/badge/Android-11%2B-3ddc84.svg?logo=android&logoColor=white)](docs/supported-versions.md)
[![iOS 16 and later](https://img.shields.io/badge/iOS-16%2B-000000.svg?logo=apple&logoColor=white)](docs/supported-versions.md)
[![Chrome, Firefox and Safari](https://img.shields.io/badge/web-Chrome%20%7C%20Firefox%20%7C%20Safari-4285f4.svg)](docs/supported-versions.md)

[![CI](https://github.com/marksmayo/presto/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/marksmayo/presto/actions/workflows/ci.yml)
[![Web tests](https://github.com/marksmayo/presto/actions/workflows/web.yml/badge.svg?branch=main)](https://github.com/marksmayo/presto/actions/workflows/web.yml)
[![iOS tests](https://github.com/marksmayo/presto/actions/workflows/ios.yml/badge.svg?branch=main)](https://github.com/marksmayo/presto/actions/workflows/ios.yml)
[![Supply chain](https://github.com/marksmayo/presto/actions/workflows/supply-chain.yml/badge.svg?branch=main)](https://github.com/marksmayo/presto/actions/workflows/supply-chain.yml)
[![Line coverage](https://img.shields.io/badge/coverage-%E2%89%A5%2097.5%25-brightgreen.svg)](.github/coverage-floor)
[![Tests](https://img.shields.io/badge/tests-2%2C200%20tests-brightgreen.svg)](#tests)
[![CodSpeed](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://app.codspeed.io/marksmayo/presto?utm_source=badge)

[![Rust: lines of code](https://img.shields.io/badge/Rust-62.5k%20lines-b7410e.svg?logo=rust&logoColor=white)](crates)
[![JavaScript: lines of code](https://img.shields.io/badge/JavaScript-6.4k%20lines-b59b00.svg?logo=javascript&logoColor=white)](bench/web)
[![Swift: lines of code](https://img.shields.io/badge/Swift-3.1k%20lines-f05138.svg?logo=swift&logoColor=white)](agent/ios)
[![Java: lines of code](https://img.shields.io/badge/Java-2.9k%20lines-e76f00.svg?logo=openjdk&logoColor=white)](agent/android)
[![TypeScript: lines of code](https://img.shields.io/badge/TypeScript-1.9k%20lines-3178c6.svg?logo=typescript&logoColor=white)](bench/e2e)
[![Kotlin: lines of code](https://img.shields.io/badge/Kotlin-1.4k%20lines-7f52ff.svg?logo=kotlin&logoColor=white)](bench/uiautomator)
[![Shell: lines of code](https://img.shields.io/badge/Shell-950%20lines-4eaa25.svg?logo=gnubash&logoColor=white)](bench/ci)
[![Python: lines of code](https://img.shields.io/badge/Python-600%20lines-3776ab.svg?logo=python&logoColor=white)](bench/ci)
[![PowerShell: lines of code](https://img.shields.io/badge/PowerShell-240%20lines-5391fe.svg)](bench/ci)

A 2.0 MB, Maestro-compatible end-to-end test runner, written in Rust. **It runs on Windows, macOS and
Linux, and tests apps on Android and iOS and web pages in Chrome, Firefox and Safari.**
One binary with its device agents built in—waiting for the app to settle instead of sleeping on the
clock, and reading the accessibility/DOM tree without screenshots.

### Where it runs, and what it tests

| Your computer | Android | Chrome | Firefox | iOS simulator | Safari |
|---|:---:|:---:|:---:|:---:|:---:|
| **Windows** | ✅ | ✅ | ✅ | — | — |
| **macOS** | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Linux** | ✅ | ✅ | ✅ | — | — |

There is a native build for x86_64 and arm64 of each. Apple's simulator and Safari exist only on a Mac,
so those need one (with Xcode, for iOS); real iPhones are not supported yet. Which versions are tested:
[supported versions](docs/supported-versions.md).

### At a glance (Android on Linux CI, median of 5 runs)

| Metric | Maestro (JVM) | maestro-runner (Go) | speedrun | **Presto (Rust)** |
|---|---:|---:|---:|---:|
| **Install size** | 396.3 MB | 49.5 MB | 3.7 MB | **2.0 MB** |
| **One-command flow (connect + run)** | 15.70 s | 2.82 s | 1.20 s | **0.63 s** |
| **Core suite (sum of medians)** | 201.02 s | 101.49 s | 31.32 s | **27.47 s** |
| **Peak host memory** | 650.5 MB | 26.6 MB | 5.4 MB | **2.3 MB** |
| **App flows passed** | 65% | 45% | 94% | **98%** |

*(Full methodology, Windows/macOS runners, and all 182 mobile performance metrics in [Benchmark](#benchmark).)*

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

## For AI agents: `presto mcp`

presto is a [Model Context Protocol](https://modelcontextprotocol.io) server, so an AI agent can
drive an Android device, an iOS simulator or a web page, and keep what worked as a test. In Claude
Code:

```sh
claude mcp add presto -- presto mcp --allow-control                      # an Android device
claude mcp add presto -- presto --platform ios mcp --allow-control       # an iOS simulator
claude mcp add presto -- presto --platform web mcp --allow-control       # a web page, in Chrome
```

Any other client starts the same command and speaks to it over stdin and stdout.

| Tool | What it does |
|---|---|
| `look` | What is on screen: each element's text, id, place and whether it is clickable |
| `screenshot` | A PNG of the screen |
| `console`, `network` | Web only: what the page logged and its uncaught errors; its requests and their statuses |
| `open`, `tap`, `type` | Start an app or open a page, tap an element, type text: each answers with the screen after |
| `run` | Any other flow commands, as YAML |
| `save` | What passed so far, as a flow file `presto test` runs |

Without `--allow-control` only `look`, `screenshot`, `console` and `network` are offered: the
agent can look, and change nothing. With it, `run` can also run code on your computer, so connect
only agents you trust. See [the command line](docs/cli.md#presto-mcp---allow-control) and
[SECURITY.md](SECURITY.md).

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

From Windows (natively), macOS or Linux: Android devices and emulators (Android 11 or later), and web
pages in Chrome or Firefox (`--platform web`, headless unless `--headed`). From a Mac, also iOS
simulators (`--platform ios`, with Xcode; not real iPhones yet) and Safari. On iOS, what a simulator does not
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

On the Windows runner, two Android flows, `drag` and `remember_me`, were measured again for every tool on 30 December 2026, and only the new runs count. In the first runs, Presto failed `drag` through a bug since fixed (#456), and the emulator was broken for `remember_me`. Their Presto is a newer build than the one the rest of that table measures.

<!-- benchmark:start -->
Each of the 182 performance events and 53 features is a medal event. A performance metric is an event of its own on each platform and host (Android (Linux runner), Android (Windows runner), iOS (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Overall**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 217 | 11 | 0 | 228 |
| [speedrun](https://github.com/hubastard/speedrun) | 35 | 76 | 14 | 125 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 35 | 25 | 47 | 107 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 23 | 5 | 8 | 36 |
| [e2e](https://github.com/tester-army/e2e) | 4 | 7 | 28 | 39 |
| [argent](https://github.com/software-mansion/argent) | 3 | 28 | 27 | 58 |
| uiautomator | 3 | 8 | 32 | 43 |
| [appium](https://github.com/appium/appium) | 2 | 4 | 12 | 18 |

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 171 | 11 | 0 | 182 |
| [speedrun](https://github.com/hubastard/speedrun) | 15 | 75 | 12 | 102 |
| [e2e](https://github.com/tester-army/e2e) | 4 | 7 | 28 | 39 |
| [argent](https://github.com/software-mansion/argent) | 3 | 28 | 27 | 58 |
| uiautomator | 3 | 8 | 32 | 43 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 2 | 24 | 44 | 70 |
| [appium](https://github.com/appium/appium) | 2 | 4 | 12 | 18 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 2 | 2 | 4 | 8 |

### Android (Linux runner)

![Android (Linux runner)](docs/bench/android-linux-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub ubuntu-latest runner (4 vCPU, 16 GB), Android emulator on KVM.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 59 | 2 | 0 | 61 |
| [speedrun](https://github.com/hubastard/speedrun) | 5 | 44 | 8 | 57 |
| uiautomator | 3 | 8 | 32 | 43 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 11 | 13 |
| [argent](https://github.com/software-mansion/argent) | 1 | 1 | 1 | 3 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 0 | 5 | 6 |
| [appium](https://github.com/appium/appium) | 1 | 0 | 1 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 0 | 0 | 1 |

![Android (Linux runner): every scenario](docs/bench/android-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | speedrun | presto | maestro | appium | uiautomator | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | 49.5 MB | 3.7 MB | 2.0 MB | 396.3 MB | 147.7 MB | **2.0 MB** | 42.8 MB | 243.1 MB |
| CLI start (--version) | 6 ms | 2 ms | **1 ms** | 1663 ms | 489 ms | 32 ms | 29 ms | 36 ms |
| Invalid flow reported | 12 ms | 2 ms | **2 ms** | 2965 ms | — | — | — | 1192 ms |
| One-command flow (connect + run) | 2.82 s | 1.20 s | **0.63 s** | 15.70 s | 12.41 s | 1.97 s | 9.32 s | 2.12 s |
| App launch | 6.69 s | 2.15 s | **1.95 s** | 17.05 s | 10.69 s | 4.68 s | 12.56 s | 6.23 s |
| Navigation | 23.74 s | 6.37 s | **5.92 s** | 39.61 s | 25.61 s | 18.51 s | 27.21 s | 22.69 s |
| Scroll to element | 19.83 s | 4.31 s | **3.68 s** | 28.15 s | 26.42 s | 13.84 s | 19.34 s | 16.60 s |
| Text input | 14.39 s | 7.53 s | **5.89 s** | 45.57 s | 34.78 s | 12.21 s | 20.72 s | 16.26 s |
| Assertion burst | 8.02 s | 2.65 s | **1.90 s** | 20.22 s | 12.29 s | 4.83 s | 13.55 s | 7.44 s |
| Repeated taps | 28.83 s | 8.32 s | **8.13 s** | 50.41 s | 31.09 s | 25.63 s | 35.12 s | 32.89 s |
| Whole suite (sum of medians) | 101.49 s | 31.32 s | **27.47 s** | 201.02 s | 140.88 s | 79.70 s | 128.50 s | 102.10 s |
| Peak host memory | 26.6 MB | 5.4 MB | **2.3 MB** | 650.5 MB | 176.5 MB | 46.5 MB | 155.6 MB | 138.5 MB |
| Host CPU time, whole suite | 2.20 s | 1.15 s | **0.04 s** | 127.52 s | 14.91 s | 0.24 s | 22.86 s | 9.68 s |
| Peak device agent memory | 133.5 MB | 148.3 MB | **85.5 MB** | 158.9 MB | 285.1 MB | 117.3 MB | — | 90.2 MB |
| Runs passed | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** | **100%** |
| app/animations | 163.10 s | 75.09 s | **35.15 s** | 844.13 s | 81.40 s | 51.83 s | 78.14 s | 202.50 s |
| app/appearance | 50.71 s | 10.07 s | **8.48 s** | 197.42 s | 49.96 s | 27.14 s | 30.82 s | — |
| app/cart | 60.77 s | 19.41 s | **14.18 s** | — | 56.67 s | 46.34 s | 43.70 s | — |
| app/chat | 52.00 s | 22.35 s | **20.11 s** | 221.34 s | 52.76 s | 32.44 s | 38.32 s | 64.06 s |
| app/deep_links | 42.50 s | 27.11 s | **5.66 s** | 91.54 s | 23.66 s | 10.08 s | 21.51 s | 25.71 s |
| app/device | — | 32.00 s | **28.13 s** | 273.41 s | 79.15 s | 45.45 s | — | — |
| app/drag | — | 22.54 s | **19.65 s** | — | 110.05 s | 161.70 s | 76.99 s | 140.80 s |
| app/feed | — | 33.11 s | **20.56 s** | — | 213.78 s | 246.04 s | 86.88 s | 271.94 s |
| app/gestures | 26.51 s | 10.17 s | **8.86 s** | 153.75 s | 40.19 s | 28.98 s | 27.65 s | 49.66 s |
| app/inputs | — | — | **34.99 s** | — | — | — | — | — |
| app/native | — | **19.38 s** | **19.38 s** | — | — | — | 50.81 s | — |
| app/onboarding | — | 8.02 s | **6.69 s** | — | 34.20 s | 33.43 s | 40.93 s | 71.33 s |
| app/popups | — | 32.51 s | **30.22 s** | 200.13 s | 74.42 s | 48.31 s | 57.76 s | 65.53 s |
| app/profile | 95.70 s | 32.67 s | **31.97 s** | 443.51 s | 146.15 s | 80.26 s | 65.89 s | 165.76 s |
| app/remember_me | — | 18.68 s | **17.28 s** | 263.53 s | 115.90 s | 48.82 s | 44.31 s | 111.43 s |
| app/scripting | — | 13.75 s | **6.15 s** | 117.10 s | 28.42 s | 13.40 s | 21.54 s | 35.09 s |
| app/selectors | — | 23.58 s | **15.38 s** | 159.83 s | 40.51 s | 21.75 s | 29.41 s | 44.82 s |
| app/shop_checkout | — | 67.22 s | **60.36 s** | — | 177.61 s | — | — | — |
| app/sign_in | 48.10 s | 12.99 s | **11.69 s** | 232.29 s | 72.47 s | 35.42 s | 39.31 s | 98.59 s |
| app/timing | 44.26 s | 13.98 s | **12.64 s** | 146.11 s | 40.18 s | 20.55 s | 29.55 s | 56.00 s |
| app/Whole app suite (sum) | — | — | **407.54 s** | — | — | — | — | — |
| app/App flows passed | 45% | 94% | **98%** | 65% | 85% | 88% | 87% | 69% |
| tam/async_states | 24.40 s | 17.05 s | **9.95 s** | 35.06 s | 19.58 s | 11.43 s | 18.32 s | 19.07 s |
| tam/bottom_tabs | 9.44 s | 3.29 s | **2.76 s** | 24.56 s | 13.56 s | 5.83 s | 13.42 s | 9.13 s |
| tam/broken_accessibility | 9.79 s | 3.74 s | **3.52 s** | 25.67 s | 15.07 s | 5.82 s | 12.52 s | 13.08 s |
| tam/choice_controls | 17.14 s | 4.51 s | **4.11 s** | 34.12 s | 17.37 s | 7.66 s | 15.92 s | 13.18 s |
| tam/control_inventory | 19.80 s | 10.97 s | **9.12 s** | 54.32 s | — | 9.86 s | 17.82 s | 23.27 s |
| tam/debounced_search | 11.73 s | 5.91 s | **5.71 s** | 33.55 s | 18.48 s | 7.70 s | 15.14 s | 15.94 s |
| tam/error_recovery | 16.82 s | 6.63 s | **5.81 s** | 29.57 s | 17.18 s | 9.41 s | 17.39 s | 13.94 s |
| tam/flattened_login | 11.75 s | 6.41 s | **5.69 s** | 33.73 s | 17.44 s | 7.23 s | 13.71 s | 17.40 s |
| tam/flattened_registration_form | 15.11 s | **7.65 s** | **7.51 s** | 40.51 s | 19.90 s | 8.02 s | 13.69 s | 22.54 s |
| tam/gestures | 8.26 s | 4.92 s | **4.13 s** | 27.52 s | 14.41 s | 13.33 s | 14.37 s | — |
| tam/huge_virtualized_list | — | 16.85 s | **11.48 s** | 192.60 s | 157.01 s | 242.99 s | 76.15 s | 138.45 s |
| tam/infinite_scroll_list | 46.28 s | 8.30 s | **6.88 s** | 61.55 s | 45.22 s | 58.54 s | 26.61 s | 37.30 s |
| tam/login_form | 13.41 s | 6.88 s | **6.09 s** | 41.56 s | 20.51 s | 7.49 s | 15.26 s | 19.22 s |
| tam/modal_flow | 9.74 s | 4.30 s | **3.65 s** | 26.44 s | 14.24 s | 7.18 s | 15.10 s | — |
| tam/permission_prompt | 16.67 s | 10.53 s | **3.12 s** | 31.29 s | — | 6.02 s | 15.26 s | — |
| tam/photo_picker | 11.87 s | **5.01 s** | 5.19 s | 26.30 s | 15.50 s | 8.13 s | 15.49 s | 12.78 s |
| tam/product_catalog | 8.73 s | 3.32 s | **3.03 s** | 28.88 s | 15.07 s | 6.01 s | 14.78 s | 11.01 s |
| tam/sequential_onboarding | 20.78 s | 8.70 s | **7.12 s** | 51.42 s | 29.83 s | 10.65 s | 14.55 s | 25.20 s |
| tam/sticky_chrome_target | — | 4.92 s | **3.66 s** | — | 20.32 s | 18.74 s | 18.33 s | 15.59 s |
| tam/text_input_variations | 16.27 s | 7.66 s | **7.22 s** | 44.38 s | 20.48 s | 7.99 s | 15.34 s | 21.34 s |
| tam/vision_only | 9.23 s | 3.25 s | **2.82 s** | 22.91 s | 12.75 s | 5.50 s | 13.46 s | 8.08 s |
| tam/webview_accessibility | 18.55 s | 6.73 s | **6.38 s** | 32.75 s | 20.25 s | 8.91 s | 14.90 s | 16.36 s |
| tam/Whole app suite (sum) | — | 157.52 s | **124.96 s** | — | — | 474.43 s | 407.51 s | — |
| tam/App flows passed | 92% | **100%** | **100%** | 97% | 88% | **100%** | **100%** | 85% |

</details>

### Android (Windows runner)

![Android (Windows runner)](docs/bench/android-windows-runner.svg)

emulator-5554: sdk_gphone64_x86_64 Android 16 (API 36), x86_64 emulator, software GPU (SwiftShader); GitHub windows-latest runner (4 vCPU, 16 GB), Android emulator on WHPX.

Not measured: speedrun, which runs on Linux and macOS only, so here in WSL: under WSL 1 it finds no flows, and WSL 2 cannot reach the emulator's adb-forwarded ports on GitHub's Windows runners (mirrored networking is unsupported there).

presto here is its native Windows build, as every other tool here runs natively; its Linux build, run in WSL, is not scored.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 61 | 0 | 0 | 61 |
| [argent](https://github.com/software-mansion/argent) | 2 | 25 | 13 | 40 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 1 | 18 | 23 | 42 |
| [e2e](https://github.com/tester-army/e2e) | 1 | 5 | 8 | 14 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 2 | 2 | 5 |
| [appium](https://github.com/appium/appium) | 0 | 4 | 6 | 10 |

![Android (Windows runner): every scenario](docs/bench/android-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | presto | maestro | appium | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|
| Install size | 59.0 MB | **2.9 MB** | 396.3 MB | 129.8 MB | 41.5 MB | 237.9 MB |
| CLI start (--version) | 15 ms | **5 ms** | 2020 ms | 712 ms | 55 ms | 59 ms |
| Invalid flow reported | 45 ms | **6 ms** | 3728 ms | — | — | 447 ms |
| One-command flow (connect + run) | 7.27 s | **1.24 s** | 24.15 s | 23.96 s | 18.06 s | 4.44 s |
| App launch | 14.65 s | **4.11 s** | 27.84 s | 20.51 s | 21.71 s | 11.69 s |
| Navigation | 43.06 s | **18.76 s** | 63.66 s | 47.82 s | 56.88 s | 38.63 s |
| Scroll to element | 33.00 s | **10.72 s** | 47.60 s | 47.40 s | 40.73 s | 27.02 s |
| Text input | 28.90 s | **14.96 s** | 79.71 s | 62.48 s | 49.89 s | 30.25 s |
| Assertion burst | 19.35 s | **5.35 s** | 32.78 s | 24.02 s | 31.28 s | 16.04 s |
| Repeated taps | 57.14 s | **26.78 s** | 81.10 s | 61.12 s | 71.62 s | 51.00 s |
| Whole suite (sum of medians) | 196.10 s | **80.67 s** | 332.70 s | 263.33 s | 272.11 s | 174.62 s |
| Peak host memory | 30.3 MB | **6.1 MB** | 598.9 MB | 143.7 MB | 33.4 MB | 72.4 MB |
| Host CPU time, whole suite | 11.84 s | **0.11 s** | 159.41 s | 26.91 s | 79.08 s | 1.97 s |
| Peak device agent memory | 131.9 MB | **94.3 MB** | 163.3 MB | 300.6 MB | — | **95.0 MB** |
| Runs passed | **100%** | **100%** | **100%** | 93% | **100%** | **100%** |
| app/animations | 182.94 s | **45.90 s** | — | 113.02 s | 157.20 s | 189.71 s |
| app/appearance | 79.14 s | **26.75 s** | 397.04 s | 127.61 s | 100.13 s | 81.30 s |
| app/cart | — | **47.99 s** | — | — | — | — |
| app/chat | 63.31 s | **31.86 s** | 301.25 s | — | 78.85 s | 74.02 s |
| app/deep_links | 56.19 s | **11.46 s** | 175.39 s | 48.15 s | — | 26.89 s |
| app/device | — | **82.92 s** | 721.13 s | 230.99 s | — | — |
| app/drag | — | **76.46 s** | — | 296.58 s | — | 291.30 s |
| app/feed | — | **47.88 s** | — | — | 263.88 s | — |
| app/gestures | 66.31 s | **20.99 s** | 378.84 s | 109.35 s | 80.53 s | 75.56 s |
| app/inputs | — | **81.86 s** | — | — | — | — |
| app/native | — | **29.19 s** | — | — | — | — |
| app/onboarding | — | **15.64 s** | — | 72.71 s | — | 89.74 s |
| app/popups | — | **43.80 s** | 343.79 s | 124.63 s | 113.00 s | 87.71 s |
| app/profile | 145.48 s | **51.30 s** | 552.60 s | 205.56 s | 132.89 s | 158.17 s |
| app/remember_me | — | **47.90 s** | 512.57 s | — | 120.40 s | — |
| app/scripting | — | **18.49 s** | 353.03 s | 100.56 s | 73.51 s | 59.96 s |
| app/selectors | — | **25.19 s** | 301.37 s | — | 85.21 s | 65.21 s |
| app/shop_checkout | — | **171.04 s** | — | — | — | — |
| app/sign_in | 121.32 s | **32.06 s** | 418.01 s | 142.41 s | 112.15 s | 152.10 s |
| app/timing | 67.70 s | **23.00 s** | 281.56 s | 91.53 s | 79.47 s | 71.52 s |
| app/Whole app suite (sum) | — | **931.70 s** | — | — | — | — |
| app/App flows passed | 40% | **97%** | 61% | 59% | 57% | 56% |
| tam/async_states | 36.63 s | **15.79 s** | 62.11 s | 38.66 s | 47.56 s | 27.15 s |
| tam/bottom_tabs | 25.53 s | **9.88 s** | 49.11 s | 32.92 s | 38.80 s | 20.27 s |
| tam/broken_accessibility | 28.51 s | **11.84 s** | 54.95 s | 35.98 s | — | 25.37 s |
| tam/choice_controls | 26.05 s | **10.21 s** | 54.33 s | 32.96 s | 36.59 s | 21.03 s |
| tam/control_inventory | 50.77 s | **27.88 s** | 119.26 s | 52.94 s | 71.80 s | 45.83 s |
| tam/debounced_search | 25.46 s | **13.47 s** | 58.98 s | — | 36.06 s | 27.59 s |
| tam/error_recovery | 27.40 s | **12.29 s** | 50.77 s | 32.94 s | 40.33 s | 23.91 s |
| tam/flattened_login | 31.80 s | **19.51 s** | 74.82 s | — | 49.05 s | 37.27 s |
| tam/flattened_registration_form | 41.19 s | **26.82 s** | 100.10 s | — | 57.91 s | 53.38 s |
| tam/gestures | 26.58 s | **10.57 s** | 54.93 s | 33.98 s | 41.31 s | — |
| tam/huge_virtualized_list | — | **40.70 s** | 254.52 s | 354.72 s | 197.01 s | 169.72 s |
| tam/infinite_scroll_list | — | **20.93 s** | 99.48 s | 105.10 s | 78.63 s | 53.67 s |
| tam/login_form | 34.23 s | **19.96 s** | 79.50 s | — | 49.51 s | 39.40 s |
| tam/modal_flow | 25.08 s | **10.29 s** | 51.67 s | 31.46 s | 37.25 s | — |
| tam/permission_prompt | 32.46 s | **11.71 s** | 59.83 s | 39.48 s | — | — |
| tam/photo_picker | 30.82 s | **15.61 s** | 50.93 s | 35.59 s | 40.87 s | 25.21 s |
| tam/product_catalog | 27.16 s | **10.08 s** | 54.56 s | 33.22 s | 41.62 s | 21.81 s |
| tam/sequential_onboarding | 35.14 s | **18.93 s** | 79.58 s | 49.99 s | 41.89 s | 40.84 s |
| tam/sticky_chrome_target | 32.21 s | **10.65 s** | — | 42.77 s | 46.26 s | 25.13 s |
| tam/text_input_variations | 36.13 s | **22.36 s** | 84.24 s | — | — | 38.53 s |
| tam/vision_only | 24.61 s | **9.33 s** | 47.49 s | 30.81 s | 37.77 s | — |
| tam/webview_accessibility | 38.74 s | **20.05 s** | 66.20 s | — | 47.04 s | 33.39 s |
| tam/Whole app suite (sum) | — | **368.87 s** | — | — | — | — |
| tam/App flows passed | 90% | **99%** | 94% | 78% | 85% | 82% |

</details>

### iOS (macOS runner)

![iOS (macOS runner)](docs/bench/ios-macos-runner.svg)

bench (iOS 26.2 simulator); GitHub macos-26 runner (Apple Silicon, 3 vCPU, 7 GB).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 51 | 9 | 0 | 60 |
| [speedrun](https://github.com/hubastard/speedrun) | 10 | 31 | 4 | 45 |
| [e2e](https://github.com/tester-army/e2e) | 1 | 2 | 9 | 12 |
| [appium](https://github.com/appium/appium) | 1 | 0 | 5 | 6 |
| [maestro-runner](https://github.com/devicelab-dev/maestro-runner) | 0 | 6 | 16 | 22 |
| [argent](https://github.com/software-mansion/argent) | 0 | 2 | 13 | 15 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 2 | 2 |

![iOS (macOS runner): every scenario](docs/bench/ios-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | maestro-runner | speedrun | presto | maestro | appium | e2e | argent |
|---|---:|---:|---:|---:|---:|---:|---:|
| Install size | 48.7 MB | 4.9 MB | **2.6 MB** | 396.3 MB | 122.1 MB | 41.7 MB | 238.2 MB |
| CLI start (--version) | 30 ms | **6 ms** | 8 ms | 3385 ms | 1149 ms | 94 ms | 117 ms |
| Invalid flow reported | 45 ms | **5 ms** | 10 ms | 2784 ms | — | — | 5132 ms |
| One-command flow (connect + run) | 6.97 s | 1.52 s | **1.10 s** | 50.71 s | 249.66 s | 20.32 s | 7.62 s |
| App launch | 13.60 s | 7.34 s | **4.51 s** | 49.71 s | 264.63 s | 19.74 s | 12.44 s |
| Navigation | 26.51 s | **17.42 s** | 19.84 s | 88.62 s | 381.74 s | 44.03 s | — |
| Scroll to element | 29.48 s | 17.21 s | **16.00 s** | 103.94 s | 320.46 s | 32.48 s | 27.72 s |
| Text input | 30.61 s | — | **15.19 s** | — | 362.41 s | 64.52 s | 49.97 s |
| Assertion burst | 15.18 s | 7.56 s | **4.56 s** | 52.60 s | 243.23 s | 21.79 s | 11.80 s |
| Repeated taps | 35.46 s | **21.06 s** | 29.63 s | 87.19 s | 304.15 s | 45.68 s | 39.88 s |
| Whole suite (sum of medians) | 150.82 s | — | **89.73 s** | — | 1876.63 s | 228.23 s | — |
| Peak host memory | 30.2 MB | **21.0 MB** | **21.0 MB** | 225.9 MB | 215.2 MB | 167.5 MB | 147.5 MB |
| Host CPU time, whole suite | 22.48 s | 5.32 s | **1.37 s** | 133.87 s | 193.01 s | 33.56 s | 17.36 s |
| Runs passed | 93% | 83% | **100%** | 83% | **100%** | **100%** | 73% |
| app/animations | — | 75.77 s | **51.46 s** | 545.87 s | — | 86.20 s | — |
| app/appearance | — | **15.68 s** | 17.33 s | 147.16 s | 303.60 s | 108.09 s | — |
| app/cart | — | 28.80 s | **27.61 s** | — | 375.62 s | 50.35 s | — |
| app/chat | — | 32.44 s | **26.61 s** | — | 380.86 s | 55.67 s | 38.41 s |
| app/deep_links | 42.04 s | 31.61 s | **10.33 s** | 91.92 s | 310.92 s | 26.39 s | — |
| app/device | — | 68.74 s | **46.49 s** | 287.16 s | — | — | — |
| app/drag | — | 50.37 s | **40.96 s** | — | 355.82 s | — | — |
| app/feed | — | 86.02 s | **69.57 s** | — | 396.41 s | — | 83.27 s |
| app/gestures | 36.27 s | 16.06 s | **14.71 s** | 104.21 s | 315.40 s | 45.01 s | — |
| app/inputs | — | — | **55.10 s** | — | — | — | — |
| app/native | — | **27.92 s** | 28.57 s | — | 345.00 s | — | — |
| app/onboarding | — | 21.88 s | **17.95 s** | — | — | — | 52.29 s |
| app/popups | — | 38.00 s | **34.06 s** | 134.62 s | 407.12 s | 61.07 s | — |
| app/profile | — | **31.95 s** | 39.96 s | — | — | — | — |
| app/remember_me | 45.00 s | 33.57 s | **27.99 s** | 173.59 s | — | — | — |
| app/scripting | 32.07 s | 19.19 s | **12.34 s** | 132.77 s | 351.23 s | 49.59 s | — |
| app/selectors | — | 34.76 s | **29.86 s** | — | — | — | — |
| app/shop_checkout | — | 96.72 s | **77.59 s** | — | — | 208.68 s | — |
| app/sign_in | 35.72 s | 28.00 s | **22.67 s** | 121.11 s | 358.71 s | — | — |
| app/timing | 39.39 s | **18.86 s** | 24.42 s | — | 352.64 s | 43.71 s | — |
| app/Whole app suite (sum) | — | — | **675.58 s** | — | — | — | — |
| app/App flows passed | 32% | 95% | **99%** | 44% | 60% | 48% | 25% |
| tam/async_states | 30.79 s | 21.42 s | **12.96 s** | 57.78 s | — | 30.54 s | 20.72 s |
| tam/bottom_tabs | 19.32 s | 7.75 s | **6.52 s** | 55.86 s | 284.23 s | 23.73 s | 13.73 s |
| tam/broken_accessibility | — | — | **8.20 s** | — | — | — | — |
| tam/choice_controls | 29.49 s | **9.44 s** | 9.96 s | 87.08 s | 318.11 s | 23.83 s | 21.00 s |
| tam/control_inventory | — | — | **16.70 s** | — | — | — | — |
| tam/debounced_search | 29.31 s | — | **11.92 s** | 85.44 s | — | 22.38 s | — |
| tam/error_recovery | 23.76 s | 12.64 s | **9.85 s** | 66.72 s | 337.09 s | 29.56 s | 26.21 s |
| tam/flattened_login | — | — | **14.96 s** | — | — | — | — |
| tam/flattened_registration_form | — | — | **15.87 s** | — | — | — | — |
| tam/gestures | — | 12.28 s | **9.00 s** | — | 300.78 s | — | — |
| tam/huge_virtualized_list | 183.19 s | 65.65 s | **50.47 s** | 327.95 s | 648.49 s | 197.17 s | 109.29 s |
| tam/infinite_scroll_list | 52.43 s | 18.54 s | **15.46 s** | 115.74 s | 293.34 s | 53.42 s | 31.16 s |
| tam/login_form | 45.53 s | — | **10.62 s** | — | — | — | — |
| tam/modal_flow | 23.45 s | 10.57 s | **9.27 s** | 74.90 s | 283.19 s | 23.93 s | — |
| tam/permission_prompt | — | 15.91 s | **13.92 s** | 77.80 s | — | — | — |
| tam/photo_picker | 31.25 s | 21.88 s | **14.48 s** | 93.36 s | — | 42.42 s | — |
| tam/product_catalog | 20.69 s | 6.98 s | **6.70 s** | 46.14 s | 260.16 s | 23.89 s | 13.75 s |
| tam/sequential_onboarding | 48.31 s | 23.55 s | **18.64 s** | — | — | 61.40 s | — |
| tam/sticky_chrome_target | 28.41 s | 12.72 s | **10.29 s** | 77.20 s | 293.42 s | 29.77 s | 18.05 s |
| tam/text_input_variations | 27.88 s | — | **12.12 s** | — | 298.31 s | 44.05 s | — |
| tam/vision_only | — | — | **27.19 s** | — | — | — | — |
| tam/webview_accessibility | 33.28 s | — | **12.02 s** | — | 261.84 s | — | — |
| tam/Whole app suite (sum) | — | — | **317.14 s** | — | — | — | — |
| tam/App flows passed | 68% | 59% | **99%** | 52% | 50% | 59% | 38% |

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
| [playwright](https://github.com/microsoft/playwright) | 8 | 15 | 23 | 46 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 7 | 10 | 31 | 48 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 6 | 15 | 66 | 87 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 0 | 2 | 8 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 6 | 0 | 0 | 6 |
| [chromedp](https://github.com/chromedp/chromedp) | 5 | 82 | 6 | 93 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 4 | 4 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome (Linux runner)

![Chrome (Linux runner)](docs/bench/chrome-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 1 | 3 | 7 |
| [chromedp](https://github.com/chromedp/chromedp) | 2 | 36 | 2 | 40 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 3 | 33 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 0 | 4 | 6 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome (Linux runner): every scenario](docs/bench/chrome-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.2 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 54.3 MB | 18.3 MB | 73.6 MB | 6.6 MB |
| CLI start (--version) | **1 ms** | 1179 ms | 269 ms | 110 ms | 77 ms | 215 ms | 30 ms | 26 ms | 26 ms | 2 ms |
| Peak host memory | **227.3 MB** | 299.0 MB | **227.8 MB** | 240.1 MB | 233.7 MB | 239.3 MB | 232.8 MB | 469.1 MB | 257.8 MB | 242.3 MB |
| Host CPU time, whole suite | **21.82 s** | 597.94 s | 38.47 s | 31.75 s | 45.92 s | 83.97 s | 43.90 s | 393.45 s | 133.10 s | 31.77 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | **100%** |
| aria_hidden_flow | **0.42 s** | 11.30 s | 1.05 s | 0.88 s | 1.00 s | 1.72 s | 3.28 s | 5.53 s | 2.69 s | 0.70 s |
| async_states | **2.34 s** | — | 3.15 s | 2.79 s | 2.98 s | 3.54 s | 5.21 s | 6.69 s | 4.57 s | 2.75 s |
| cart_totals | **0.32 s** | 10.36 s | 0.76 s | 0.73 s | 0.78 s | 1.26 s | 2.99 s | 3.86 s | 2.17 s | 0.55 s |
| checkout_review | **0.33 s** | 8.60 s | 0.80 s | 0.68 s | 0.81 s | 1.36 s | 3.02 s | 4.24 s | 2.21 s | 0.57 s |
| context_menu_trap | **0.43 s** | 18.17 s | 1.07 s | 0.92 s | 1.10 s | 1.76 s | 3.32 s | 5.31 s | 2.64 s | 0.69 s |
| control_inventory | **0.98 s** | — | 1.98 s | 1.65 s | 2.21 s | 2.90 s | 4.44 s | 6.07 s | 3.25 s | 1.45 s |
| date_picker | **0.45 s** | 20.31 s | 1.24 s | 0.99 s | 1.25 s | 2.00 s | 3.63 s | 5.91 s | 3.02 s | 0.74 s |
| debounced_search | **1.58 s** | 12.19 s | 2.11 s | 2.01 s | 2.14 s | 2.67 s | 4.32 s | 5.91 s | 3.66 s | 1.88 s |
| deferred_dialog | **1.19 s** | — | 2.00 s | 1.53 s | 1.81 s | 2.16 s | 3.94 s | — | 2.99 s | 1.44 s |
| div_soup | **0.35 s** | 18.61 s | 1.00 s | 0.98 s | 0.97 s | 1.53 s | 3.41 s | 4.67 s | 3.92 s | 0.58 s |
| filter_deep_link | **0.40 s** | 9.49 s | 0.94 s | 0.79 s | 0.89 s | 1.47 s | 3.05 s | 5.06 s | 2.48 s | 0.68 s |
| gift_card_purchase | **0.37 s** | — | 0.90 s | 0.84 s | 0.99 s | 1.52 s | 3.16 s | 4.69 s | 2.32 s | 0.68 s |
| iframe_form | **0.46 s** | — | 1.21 s | 0.95 s | 1.20 s | 1.89 s | 3.40 s | 5.77 s | 3.28 s | 0.78 s |
| infinite_scroll | **2.41 s** | — | 3.22 s | 3.11 s | 3.21 s | 3.97 s | 5.52 s | 7.36 s | 5.51 s | 2.94 s |
| kanban_board | **0.67 s** | 10.05 s | 0.90 s | 0.80 s | 1.56 s | 1.98 s | 3.38 s | 4.14 s | 2.23 s | 0.90 s |
| login_form | **0.39 s** | 17.20 s | 0.87 s | 0.78 s | 0.94 s | 1.51 s | 3.16 s | 4.60 s | 2.22 s | 0.65 s |
| lying_labels | **0.40 s** | 13.28 s | 1.00 s | 0.83 s | 0.97 s | 1.59 s | 3.24 s | 5.21 s | 2.55 s | 0.67 s |
| native_dialogs | **0.38 s** | — | 0.88 s | 0.75 s | 0.84 s | 1.39 s | 3.11 s | 4.69 s | 3.86 s | 0.62 s |
| new_tab_flow | **0.49 s** | — | 1.14 s | 0.98 s | 1.24 s | 1.89 s | 3.42 s | 5.83 s | 4.36 s | 0.84 s |
| newsletter_signup | **0.38 s** | 14.34 s | 1.00 s | 0.80 s | 0.90 s | 1.49 s | 3.14 s | 4.70 s | 2.60 s | 0.69 s |
| onboarding_wizard | **0.77 s** | — | 1.89 s | 1.52 s | 2.10 s | 2.88 s | 5.38 s | 7.07 s | 3.94 s | 0.78 s |
| order_history | **0.34 s** | 11.73 s | 0.90 s | 0.72 s | 0.85 s | 1.38 s | 3.19 s | 4.40 s | 2.23 s | 0.58 s |
| otp_auto_advance | **0.71 s** | — | 1.76 s | 1.13 s | 1.30 s | 1.84 s | 3.51 s | 5.48 s | 2.84 s | 0.99 s |
| overlay_trap | **0.85 s** | 12.20 s | 1.72 s | 1.25 s | 1.32 s | 1.88 s | 3.70 s | 5.39 s | 2.80 s | 1.12 s |
| playbook_cleanup | **0.50 s** | 19.23 s | 1.18 s | 1.04 s | 1.22 s | 1.99 s | 3.50 s | 5.88 s | 2.83 s | 0.82 s |
| price_sorting | **0.31 s** | 7.88 s | 0.98 s | 0.74 s | 1.02 s | 1.48 s | 3.12 s | 4.47 s | 2.35 s | 0.68 s |
| product_reviews | **0.30 s** | 6.96 s | 0.70 s | 0.62 s | 0.72 s | 1.17 s | 2.97 s | 3.74 s | 1.92 s | 0.55 s |
| promo_storefront | **1.52 s** | 16.18 s | 2.20 s | 1.85 s | 1.95 s | 2.40 s | 4.26 s | 5.51 s | 3.29 s | 1.78 s |
| saved_addresses | **0.38 s** | 11.28 s | 1.00 s | 0.88 s | 0.95 s | 1.57 s | 3.28 s | 5.11 s | 2.58 s | 0.69 s |
| shadow_dom_form | **0.41 s** | — | 0.95 s | 0.80 s | 0.97 s | 1.61 s | — | 4.91 s | 2.38 s | 0.66 s |
| stale_dom | **0.46 s** | — | 1.13 s | 0.90 s | 1.08 s | 1.86 s | 3.53 s | 5.74 s | 2.88 s | 0.75 s |
| sticky_chrome | **0.35 s** | — | 0.90 s | 0.79 s | 0.79 s | 1.43 s | 3.20 s | 4.51 s | 2.36 s | 0.60 s |
| virtualized_table | **0.93 s** | — | 7.48 s | 14.12 s | 14.24 s | 21.47 s | 16.62 s | 51.42 s | 21.74 s | 14.02 s |
| wishlist | **0.36 s** | 14.70 s | 0.93 s | 0.78 s | 0.92 s | 1.49 s | 3.30 s | 4.50 s | 2.27 s | 0.60 s |
| Whole app suite (sum) | **22.93 s** | — | 50.92 s | 50.90 s | 57.21 s | 84.05 s | — | — | 118.94 s | 45.42 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | **100%** |

</details>

### Chrome (Windows runner)

![Chrome (Windows runner)](docs/bench/chrome-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 13 | 18 | 33 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 11 | 10 | 23 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 8 | 9 | 19 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [chromedp](https://github.com/chromedp/chromedp) | 0 | 12 | 2 | 14 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |

![Chrome (Windows runner): every scenario](docs/bench/chrome-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.9 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 19.1 MB | 18.3 MB | 78.4 MB | 6.7 MB |
| CLI start (--version) | **3 ms** | 1416 ms | 326 ms | 170 ms | 120 ms | 356 ms | 48 ms | 44 ms | 44 ms | 6 ms |
| Peak host memory | **6.6 MB** | 264.9 MB | 97.3 MB | 58.8 MB | 51.7 MB | 107.9 MB | 39.7 MB | 36.5 MB | 38.3 MB | 9.0 MB |
| Host CPU time, whole suite | **46.19 s** | 765.88 s | 101.84 s | 82.30 s | 95.03 s | 155.28 s | 125.22 s | 740.64 s | 219.45 s | 50.11 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | 38% |
| aria_hidden_flow | **0.56 s** | 13.60 s | 1.58 s | 1.65 s | 1.61 s | 2.19 s | 2.24 s | 7.62 s | 2.87 s | — |
| async_states | **2.60 s** | — | 3.53 s | 3.36 s | 3.95 s | 4.44 s | 4.23 s | 9.67 s | 4.92 s | 3.49 s |
| cart_totals | **0.74 s** | 16.81 s | 1.85 s | 2.01 s | 1.88 s | 2.71 s | 2.61 s | 9.95 s | 3.59 s | — |
| checkout_review | **0.74 s** | 13.82 s | 1.82 s | 1.90 s | 1.79 s | 2.68 s | 2.55 s | 9.99 s | 3.48 s | — |
| context_menu_trap | **0.66 s** | 21.21 s | 1.57 s | 1.77 s | 1.77 s | 2.29 s | 2.31 s | 6.94 s | 2.57 s | 1.49 s |
| control_inventory | **1.42 s** | — | 2.40 s | 2.27 s | 3.37 s | 4.17 s | 4.13 s | 10.18 s | 4.13 s | 2.45 s |
| date_picker | **0.66 s** | 25.45 s | 1.71 s | 1.79 s | 1.80 s | 2.43 s | 2.57 s | 7.82 s | 3.08 s | 1.28 s |
| debounced_search | **1.80 s** | 14.14 s | 2.41 s | 2.37 s | 2.85 s | 3.51 s | 3.44 s | 8.85 s | 4.14 s | — |
| deferred_dialog | **1.59 s** | — | 2.82 s | 2.30 s | 2.86 s | 3.60 s | 3.44 s | — | 4.40 s | — |
| div_soup | **0.76 s** | 28.16 s | 1.86 s | 1.83 s | 2.05 s | 2.91 s | 2.96 s | 10.34 s | 3.74 s | — |
| filter_deep_link | **0.53 s** | 9.91 s | 1.54 s | 1.63 s | 1.49 s | 2.07 s | 2.02 s | 6.39 s | 2.24 s | — |
| gift_card_purchase | **0.84 s** | — | 2.39 s | 2.50 s | 2.01 s | 3.11 s | 2.91 s | 8.45 s | 3.09 s | 1.63 s |
| iframe_form | **0.67 s** | — | 1.64 s | 1.74 s | 1.69 s | 2.35 s | 2.26 s | 7.79 s | 3.14 s | — |
| infinite_scroll | **2.66 s** | — | 3.44 s | 3.60 s | 3.90 s | 4.83 s | 4.58 s | 10.42 s | 5.59 s | — |
| kanban_board | **1.06 s** | 16.45 s | 1.99 s | 1.92 s | 2.73 s | 3.63 s | 2.95 s | 10.41 s | 3.74 s | — |
| login_form | **0.80 s** | 25.35 s | 1.88 s | 2.04 s | 2.01 s | 2.89 s | 2.67 s | 10.24 s | 3.57 s | 1.62 s |
| lying_labels | **0.62 s** | 16.32 s | 1.58 s | 1.65 s | 1.66 s | 2.26 s | 2.24 s | 6.74 s | 2.47 s | — |
| native_dialogs | **0.80 s** | — | 2.53 s | 2.26 s | 2.01 s | 2.89 s | 2.47 s | 8.90 s | 3.02 s | — |
| new_tab_flow | **0.64 s** | — | 1.64 s | 1.70 s | 1.65 s | 2.37 s | 2.32 s | 7.90 s | 2.96 s | — |
| newsletter_signup | **0.61 s** | 17.78 s | 1.57 s | 1.73 s | 1.63 s | 2.31 s | 2.34 s | 7.64 s | 2.85 s | — |
| onboarding_wizard | **1.30 s** | — | 2.78 s | 2.38 s | 4.19 s | 5.49 s | 5.39 s | 13.85 s | 5.61 s | — |
| order_history | **0.75 s** | 19.83 s | 1.93 s | 2.00 s | 1.88 s | 2.66 s | 2.70 s | 10.05 s | 3.54 s | — |
| otp_auto_advance | **0.93 s** | — | 1.81 s | 1.68 s | 2.06 s | 2.42 s | 2.51 s | 6.87 s | 2.76 s | — |
| overlay_trap | **1.12 s** | 15.56 s | 2.29 s | 1.99 s | 2.70 s | 2.96 s | 2.98 s | 8.47 s | 3.60 s | — |
| playbook_cleanup | **0.68 s** | 22.77 s | 1.61 s | 1.71 s | 1.72 s | 2.39 s | 2.38 s | 7.99 s | 2.97 s | — |
| price_sorting | **0.63 s** | 10.29 s | 1.89 s | 1.81 s | 1.89 s | 2.50 s | 2.11 s | 7.57 s | 2.72 s | — |
| product_reviews | **0.70 s** | 12.17 s | 1.90 s | 1.89 s | 1.72 s | 2.65 s | 2.47 s | 9.92 s | 3.42 s | — |
| promo_storefront | **1.89 s** | 23.63 s | 2.97 s | 2.62 s | 3.02 s | 3.72 s | 3.73 s | 11.01 s | 4.61 s | 2.72 s |
| saved_addresses | **0.51 s** | 13.07 s | 1.64 s | 1.58 s | 1.57 s | 2.13 s | 2.17 s | 6.47 s | 2.43 s | 1.44 s |
| shadow_dom_form | **0.62 s** | — | 1.83 s | 1.98 s | 2.15 s | 2.91 s | — | 8.10 s | 2.99 s | 1.53 s |
| stale_dom | **0.57 s** | — | 1.53 s | 1.63 s | 1.61 s | 2.26 s | 2.34 s | 7.65 s | 2.93 s | 1.37 s |
| sticky_chrome | **0.69 s** | — | 1.58 s | 1.65 s | 1.55 s | 2.26 s | 2.29 s | 7.58 s | 2.84 s | — |
| virtualized_table | **3.81 s** | — | 8.32 s | 15.17 s | 15.62 s | 25.82 s | 16.09 s | 78.79 s | 25.24 s | — |
| wishlist | **0.73 s** | 22.03 s | 1.97 s | 1.83 s | 1.95 s | 2.80 s | 2.78 s | 10.01 s | 3.68 s | 1.58 s |
| Whole app suite (sum) | **35.68 s** | — | 75.81 s | 81.95 s | 88.33 s | 122.59 s | — | — | 138.93 s | — |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 97% | 97% | **100%** | 38% |

</details>

### Chrome (macOS runner)

![Chrome (macOS runner)](docs/bench/chrome-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, 1280 x 800; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [chromedp](https://github.com/chromedp/chromedp) | 3 | 34 | 2 | 39 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 3 | 2 | 18 | 23 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 1 | 2 | 6 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 1 | 23 | 26 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 0 | 0 | 2 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 0 | 2 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |

![Chrome (macOS runner): every scenario](docs/bench/chrome-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 51.6 MB | 18.3 MB | 66.6 MB | 6.4 MB |
| CLI start (--version) | **3 ms** | 903 ms | 257 ms | 101 ms | 73 ms | 214 ms | 36 ms | 34 ms | 35 ms | 4 ms |
| Peak host memory | **180.0 MB** | 257.7 MB | **181.4 MB** | 188.7 MB | **182.5 MB** | 189.5 MB | 222.2 MB | 452.0 MB | 210.1 MB | 187.5 MB |
| Host CPU time, whole suite | **47.37 s** | 568.57 s | 93.18 s | 89.06 s | 78.86 s | 103.11 s | 120.97 s | 329.13 s | 187.16 s | 65.19 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 96% | 97% | **100%** | **100%** |
| aria_hidden_flow | **1.20 s** | 22.74 s | 2.71 s | 1.97 s | 1.96 s | 3.10 s | 5.51 s | 9.99 s | 4.34 s | 1.65 s |
| async_states | **2.93 s** | — | 3.62 s | 3.36 s | 3.40 s | 3.88 s | 6.24 s | 7.67 s | 4.63 s | **2.97 s** |
| cart_totals | **1.86 s** | 28.42 s | 3.88 s | 2.90 s | 2.79 s | 4.31 s | 6.96 s | 14.18 s | 6.38 s | 2.66 s |
| checkout_review | **1.22 s** | 18.68 s | 2.70 s | 1.88 s | 1.80 s | 2.86 s | 5.11 s | 9.92 s | 4.15 s | 1.32 s |
| context_menu_trap | **1.54 s** | 46.57 s | 3.33 s | 2.02 s | 2.61 s | 3.76 s | 6.31 s | 12.97 s | 5.64 s | 1.95 s |
| control_inventory | **2.42 s** | — | 4.29 s | 3.02 s | 3.79 s | 4.73 s | 6.84 s | 12.79 s | 6.59 s | 2.60 s |
| date_picker | **1.21 s** | 45.72 s | 3.04 s | 2.09 s | 2.17 s | 3.28 s | 5.69 s | 9.39 s | 4.58 s | 1.47 s |
| debounced_search | **1.95 s** | 19.18 s | 2.52 s | 2.34 s | 2.59 s | 2.92 s | 4.76 s | 5.60 s | 3.73 s | 2.24 s |
| deferred_dialog | **1.99 s** | — | 3.63 s | 3.05 s | 3.07 s | 3.92 s | 5.63 s | — | 4.86 s | 2.40 s |
| div_soup | **1.00 s** | 44.79 s | 2.56 s | 2.55 s | 1.99 s | 2.57 s | 4.96 s | 9.72 s | 4.50 s | 1.21 s |
| filter_deep_link | **1.07 s** | 17.75 s | 1.91 s | 1.66 s | 1.56 s | 3.05 s | 4.58 s | 8.95 s | 3.39 s | 1.47 s |
| gift_card_purchase | **0.85 s** | — | 2.66 s | 1.76 s | 2.26 s | 3.21 s | 4.64 s | 7.88 s | 3.75 s | 1.29 s |
| iframe_form | **1.00 s** | — | 2.38 s | 1.90 s | 1.95 s | 3.54 s | 4.92 s | 9.52 s | 4.43 s | 1.61 s |
| infinite_scroll | **3.13 s** | — | 4.62 s | 4.61 s | 4.67 s | 5.08 s | 7.27 s | 7.15 s | 6.84 s | 4.38 s |
| kanban_board | **1.77 s** | 21.99 s | 2.97 s | 2.31 s | 3.36 s | 4.25 s | 5.93 s | 8.84 s | 4.66 s | 2.58 s |
| login_form | **1.07 s** | 53.54 s | 2.06 s | 1.47 s | 1.54 s | 2.67 s | 4.19 s | 7.29 s | 3.38 s | 1.26 s |
| lying_labels | **0.92 s** | 23.87 s | 1.79 s | 1.46 s | 1.48 s | 2.56 s | 4.63 s | 7.58 s | 3.76 s | 1.33 s |
| native_dialogs | **0.88 s** | — | 2.39 s | 1.84 s | 1.63 s | 2.62 s | 4.59 s | 8.57 s | 3.83 s | 1.47 s |
| new_tab_flow | **1.02 s** | — | 2.88 s | 1.99 s | 1.83 s | 3.58 s | 4.99 s | 9.26 s | 4.72 s | 1.79 s |
| newsletter_signup | **0.64 s** | 22.23 s | 1.43 s | 1.00 s | 1.21 s | 1.74 s | 3.55 s | 4.57 s | 2.50 s | 0.94 s |
| onboarding_wizard | **1.69 s** | — | 5.58 s | 5.43 s | 3.94 s | 5.57 s | 7.87 s | 12.34 s | 9.90 s | 1.85 s |
| order_history | **0.96 s** | 23.82 s | 2.24 s | 1.82 s | 1.63 s | 3.31 s | 4.88 s | 9.43 s | 6.18 s | 1.96 s |
| otp_auto_advance | **1.27 s** | — | 2.65 s | 1.91 s | 1.94 s | 2.99 s | 4.74 s | 7.32 s | 3.74 s | 1.70 s |
| overlay_trap | **1.56 s** | 25.94 s | 2.94 s | 2.49 s | 2.56 s | 3.54 s | 5.30 s | 9.45 s | 4.86 s | 2.18 s |
| playbook_cleanup | **1.10 s** | 47.53 s | 2.63 s | 2.01 s | 2.02 s | 3.24 s | 4.81 s | 8.38 s | 4.28 s | 1.63 s |
| price_sorting | **0.55 s** | 11.45 s | 1.20 s | 0.98 s | 1.03 s | 1.58 s | 3.39 s | 4.07 s | 2.17 s | 0.87 s |
| product_reviews | **0.71 s** | 14.61 s | 2.27 s | 1.52 s | 1.84 s | 3.44 s | 4.57 s | 7.89 s | 3.65 s | 1.47 s |
| promo_storefront | **2.19 s** | 48.22 s | 4.11 s | 3.29 s | 2.99 s | 4.19 s | 5.78 s | 8.80 s | 5.07 s | 2.71 s |
| saved_addresses | **0.94 s** | 20.22 s | 2.05 s | 1.74 s | 1.76 s | 3.37 s | 4.88 s | 7.87 s | 4.18 s | 1.55 s |
| shadow_dom_form | **1.03 s** | — | 2.21 s | 1.68 s | 1.84 s | 2.82 s | — | 8.59 s | 4.15 s | 1.52 s |
| stale_dom | **1.14 s** | — | 2.40 s | 1.56 s | 1.68 s | 2.84 s | 4.75 s | 8.81 s | 4.26 s | 1.38 s |
| sticky_chrome | **0.69 s** | — | 1.15 s | 1.02 s | 0.99 s | 1.64 s | 3.50 s | 4.08 s | 2.41 s | 0.86 s |
| virtualized_table | **4.42 s** | — | 34.53 s | 43.06 s | 45.46 s | 46.17 s | 48.89 s | 52.63 s | 75.73 s | 36.22 s |
| wishlist | **1.04 s** | 44.12 s | 2.30 s | 1.91 s | 1.66 s | 2.67 s | 4.38 s | 8.23 s | 4.79 s | 1.48 s |
| Whole app suite (sum) | **49.00 s** | — | 125.60 s | 115.61 s | 118.99 s | 155.01 s | — | — | 226.05 s | 95.97 s |
| App flows passed | **100%** | 59% | **100%** | **100%** | **100%** | **100%** | 96% | 97% | **100%** | **100%** |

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
| [presto](https://github.com/marksmayo/presto) | 163 | 1 | 0 | 164 |
| [playwright](https://github.com/microsoft/playwright) | 9 | 54 | 27 | 90 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 6 | 25 | 77 | 108 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 0 | 3 | 9 |
| [chromedp](https://github.com/chromedp/chromedp) | 4 | 75 | 5 | 84 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 10 | 39 | 51 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 3 | 1 | 6 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 0 | 4 | 6 |
| [vibium](https://github.com/VibiumDev/vibium) | 2 | 0 | 2 | 4 |
| [appium](https://github.com/appium/appium) | 0 | 1 | 3 | 4 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

### Chrome as a Pixel 7 (Linux runner)

![Chrome as a Pixel 7 (Linux runner)](docs/bench/chrome-as-a-pixel-7-linux-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Linux runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 3 | 0 | 4 | 7 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 3 | 34 | 39 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 1 | 3 |
| [chromedp](https://github.com/chromedp/chromedp) | 1 | 33 | 2 | 36 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 1 | 2 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 0 | 2 | 2 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 1 | 1 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 1 | 1 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Linux runner): every scenario](docs/bench/chrome-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **3.2 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 54.3 MB | 18.3 MB | 73.6 MB | 6.6 MB |
| CLI start (--version) | **1 ms** | 1103 ms | 288 ms | 110 ms | 78 ms | 216 ms | 28 ms | 22 ms | 23 ms | 2 ms |
| Peak host memory | **223.7 MB** | 304.2 MB | **227.2 MB** | 241.3 MB | 235.0 MB | 239.5 MB | 232.8 MB | 469.0 MB | 259.8 MB | 242.3 MB |
| Host CPU time, whole suite | **23.15 s** | 584.42 s | 36.49 s | 29.95 s | 41.97 s | 81.51 s | 39.38 s | 357.73 s | 127.78 s | 131.65 s |
| Runs passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 97% |
| aria_hidden_flow | **0.38 s** | 10.69 s | 0.99 s | 0.81 s | 1.05 s | 1.64 s | 3.21 s | 5.04 s | 2.60 s | 0.64 s |
| async_states | **2.35 s** | — | 3.22 s | 2.75 s | 3.07 s | 3.60 s | 5.19 s | 6.99 s | 4.41 s | 2.65 s |
| cart_totals | **0.28 s** | 10.21 s | 0.77 s | 0.65 s | 0.83 s | 1.28 s | 2.89 s | 3.76 s | 2.06 s | 0.47 s |
| checkout_review | **0.27 s** | 8.17 s | 0.71 s | 0.57 s | 0.71 s | 1.16 s | 2.85 s | 3.74 s | 2.21 s | 0.46 s |
| context_menu_trap | **0.38 s** | 17.20 s | 0.90 s | 0.81 s | 1.10 s | 1.67 s | 3.19 s | 4.49 s | 2.38 s | 0.62 s |
| control_inventory | **0.96 s** | — | 1.95 s | 1.64 s | — | — | 4.41 s | 6.00 s | 3.23 s | 1.46 s |
| date_picker | **0.40 s** | 19.72 s | 1.18 s | 0.92 s | 1.49 s | 2.15 s | 3.55 s | 5.37 s | 2.84 s | 0.67 s |
| debounced_search | **1.62 s** | 12.97 s | 2.18 s | 2.03 s | 2.21 s | 2.90 s | 4.43 s | 6.24 s | 3.76 s | 1.92 s |
| deferred_dialog | **1.18 s** | — | 1.99 s | 1.49 s | 1.75 s | 2.23 s | 3.78 s | — | 3.00 s | 1.37 s |
| div_soup | **0.32 s** | 18.27 s | 0.92 s | 0.89 s | 1.24 s | 1.73 s | 3.25 s | 4.20 s | 2.30 s | 0.48 s |
| filter_deep_link | **0.35 s** | 8.53 s | 0.78 s | 0.71 s | 0.75 s | 1.25 s | 2.97 s | 4.29 s | 2.16 s | 0.59 s |
| gift_card_purchase | **0.38 s** | — | 0.91 s | 0.87 s | 1.09 s | 1.63 s | 3.15 s | 4.79 s | 2.34 s | 0.68 s |
| iframe_form | **0.41 s** | — | 1.08 s | 0.88 s | 1.32 s | 1.74 s | 3.29 s | 5.21 s | 2.84 s | 0.71 s |
| infinite_scroll | **2.45 s** | — | 3.21 s | 3.09 s | 3.05 s | 3.90 s | 5.48 s | 7.64 s | 5.33 s | 2.74 s |
| kanban_board | **0.61 s** | — | 0.91 s | 0.78 s | 2.17 s | 2.61 s | 3.27 s | 4.20 s | 2.27 s | 0.84 s |
| login_form | **0.33 s** | 16.85 s | 0.77 s | 0.67 s | 0.93 s | 1.39 s | 2.96 s | 4.09 s | 2.10 s | 0.54 s |
| lying_labels | **0.35 s** | 12.57 s | 0.85 s | 0.73 s | 0.99 s | 1.51 s | 3.16 s | 4.45 s | 2.28 s | 0.60 s |
| native_dialogs | **0.36 s** | — | 0.86 s | 0.72 s | 0.85 s | 1.40 s | 3.10 s | 4.58 s | 2.28 s | 0.61 s |
| new_tab_flow | **0.44 s** | — | 1.07 s | 0.90 s | 1.22 s | 1.83 s | 3.31 s | 5.26 s | 2.74 s | 0.75 s |
| newsletter_signup | **0.40 s** | 14.32 s | 0.90 s | 0.83 s | 0.99 s | 1.57 s | 3.17 s | 4.90 s | 2.53 s | 0.69 s |
| onboarding_wizard | **0.73 s** | — | 1.89 s | 1.47 s | 4.48 s | 5.14 s | 5.33 s | 7.18 s | 3.87 s | **0.74 s** |
| order_history | **0.30 s** | 11.58 s | 0.82 s | 0.63 s | 0.92 s | 1.37 s | 3.03 s | 3.96 s | 2.14 s | 0.49 s |
| otp_auto_advance | **0.67 s** | — | 1.61 s | 1.04 s | 1.23 s | 1.73 s | 3.40 s | 4.72 s | 2.64 s | 0.92 s |
| overlay_trap | **0.83 s** | 11.77 s | 1.66 s | 1.23 s | 1.39 s | 1.89 s | 3.62 s | 5.07 s | 4.13 s | 1.09 s |
| playbook_cleanup | **0.43 s** | 18.40 s | 1.10 s | 0.99 s | 1.29 s | 1.96 s | 3.38 s | 5.36 s | 4.19 s | 0.73 s |
| price_sorting | **0.34 s** | 7.85 s | 0.85 s | 0.77 s | 0.85 s | 1.41 s | 3.10 s | 4.78 s | 2.29 s | 0.64 s |
| product_reviews | **0.26 s** | 7.11 s | 0.70 s | 0.59 s | 0.65 s | 1.14 s | 2.87 s | 3.78 s | 1.97 s | 0.48 s |
| promo_storefront | **1.47 s** | 15.95 s | 2.10 s | 1.77 s | 2.05 s | 2.29 s | 4.14 s | 5.02 s | 3.15 s | 1.68 s |
| saved_addresses | **0.34 s** | 10.59 s | 0.86 s | 0.81 s | 0.95 s | 1.48 s | 3.17 s | 4.48 s | 3.68 s | 0.61 s |
| shadow_dom_form | **0.40 s** | — | 0.91 s | 0.79 s | 1.21 s | 1.65 s | — | 4.86 s | 2.34 s | 0.69 s |
| stale_dom | **0.39 s** | — | 1.07 s | 0.82 s | 1.17 s | 1.84 s | 3.38 s | 5.19 s | 2.65 s | 0.68 s |
| sticky_chrome | **0.39 s** | — | 0.91 s | 0.80 s | 0.89 s | 1.60 s | 3.37 s | 5.11 s | 2.40 s | 0.67 s |
| virtualized_table | **1.12 s** | — | 10.86 s | 10.71 s | — | 8.50 s | 16.54 s | 40.95 s | 23.61 s | — |
| wishlist | **0.31 s** | 14.31 s | 0.82 s | 0.70 s | 1.01 s | 1.47 s | 3.09 s | 3.95 s | 2.13 s | 0.49 s |
| Whole app suite (sum) | **22.17 s** | — | 52.32 s | 45.87 s | — | — | — | — | 116.85 s | — |
| App flows passed | **100%** | 56% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 97% |

</details>

### Chrome as a Pixel 7 (Windows runner)

![Chrome as a Pixel 7 (Windows runner)](docs/bench/chrome-as-a-pixel-7-windows-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub Windows runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 15 | 19 | 36 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 15 | 11 | 28 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 0 | 2 |
| [chromedp](https://github.com/chromedp/chromedp) | 0 | 12 | 0 | 12 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 6 | 4 | 10 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 0 | 1 | 0 | 1 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 0 | 2 | 2 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |
| [vibium](https://github.com/VibiumDev/vibium) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (Windows runner): every scenario](docs/bench/chrome-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.9 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 19.1 MB | 18.3 MB | 78.4 MB | 6.7 MB |
| CLI start (--version) | **3 ms** | 1354 ms | 303 ms | 151 ms | 114 ms | 318 ms | 45 ms | 40 ms | 43 ms | 6 ms |
| Peak host memory | **6.6 MB** | 265.7 MB | 97.0 MB | 58.6 MB | 51.6 MB | 107.1 MB | 39.4 MB | 36.2 MB | 37.8 MB | 9.1 MB |
| Host CPU time, whole suite | **44.33 s** | 765.47 s | 98.89 s | 80.44 s | 247.52 s | 146.61 s | 119.83 s | 673.80 s | 207.02 s | 48.91 s |
| Runs passed | **100%** | 59% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 39% |
| aria_hidden_flow | **0.72 s** | 15.62 s | 1.88 s | 1.89 s | 1.96 s | 2.80 s | 2.60 s | 10.12 s | 3.60 s | — |
| async_states | **2.78 s** | — | 3.93 s | 4.65 s | 5.21 s | 5.52 s | 5.99 s | 11.43 s | 5.49 s | — |
| cart_totals | **0.59 s** | 13.47 s | 1.80 s | 1.82 s | 1.89 s | 2.49 s | 2.37 s | 6.61 s | 2.37 s | — |
| checkout_review | **0.64 s** | 12.47 s | 2.63 s | 2.65 s | 2.16 s | 3.27 s | 4.32 s | 8.43 s | 3.10 s | — |
| context_menu_trap | **0.81 s** | 24.95 s | 1.93 s | 2.05 s | 2.25 s | 3.24 s | 2.83 s | 10.63 s | 3.96 s | 1.71 s |
| control_inventory | **1.17 s** | — | 2.12 s | 2.01 s | — | — | 3.44 s | 8.07 s | 3.41 s | — |
| date_picker | **0.77 s** | 27.66 s | 1.90 s | 1.83 s | 2.44 s | 3.37 s | 2.90 s | 10.32 s | 3.88 s | — |
| debounced_search | **2.17 s** | 17.23 s | 2.92 s | 3.01 s | 4.06 s | 5.39 s | 4.56 s | 11.07 s | 5.03 s | 3.78 s |
| deferred_dialog | **1.47 s** | — | 2.32 s | 1.97 s | 2.83 s | 3.47 s | 3.21 s | — | 3.31 s | — |
| div_soup | **0.77 s** | 26.92 s | 2.31 s | 2.38 s | 2.51 s | 3.57 s | 3.14 s | 8.45 s | 3.42 s | 1.78 s |
| filter_deep_link | **0.76 s** | 13.22 s | 1.85 s | 1.92 s | 1.78 s | 2.66 s | 2.41 s | 10.01 s | 3.62 s | — |
| gift_card_purchase | **0.66 s** | — | 1.46 s | 1.51 s | 1.65 s | 2.16 s | 2.08 s | 6.43 s | 2.60 s | — |
| iframe_form | **0.78 s** | — | 1.89 s | 1.94 s | 2.23 s | 2.80 s | 2.48 s | 10.16 s | 3.86 s | 1.56 s |
| infinite_scroll | **2.80 s** | — | 3.74 s | 3.97 s | 4.23 s | 5.18 s | 5.03 s | 12.69 s | 6.20 s | — |
| kanban_board | **0.92 s** | 13.56 s | 1.72 s | 1.86 s | 3.30 s | 3.90 s | 2.70 s | 7.00 s | 2.53 s | — |
| login_form | **0.71 s** | 23.81 s | 1.76 s | 2.41 s | 2.13 s | 3.04 s | 2.97 s | 8.27 s | 3.20 s | 1.73 s |
| lying_labels | **0.75 s** | 19.63 s | 1.91 s | 1.95 s | 1.97 s | 2.92 s | 2.64 s | 10.10 s | 3.62 s | — |
| native_dialogs | **0.54 s** | — | 1.48 s | 1.57 s | 1.46 s | 2.01 s | 2.01 s | 6.43 s | 2.41 s | 1.25 s |
| new_tab_flow | **0.78 s** | — | 1.91 s | 1.91 s | 2.09 s | 2.99 s | 2.65 s | 10.22 s | 3.72 s | — |
| newsletter_signup | **0.76 s** | 19.60 s | 2.01 s | 2.44 s | 2.31 s | 3.59 s | 2.71 s | 10.32 s | 3.69 s | — |
| onboarding_wizard | **1.16 s** | — | 2.17 s | 1.98 s | 5.42 s | 6.21 s | 4.72 s | 10.13 s | 4.22 s | — |
| order_history | **0.68 s** | 17.26 s | 1.81 s | 1.97 s | 2.13 s | 2.92 s | 2.66 s | 8.16 s | 3.06 s | 2.24 s |
| otp_auto_advance | **1.00 s** | — | 2.37 s | 1.80 s | 2.21 s | 2.98 s | 2.77 s | 10.20 s | 3.85 s | — |
| overlay_trap | **0.98 s** | 13.96 s | 1.84 s | 1.51 s | 2.05 s | 2.65 s | 2.61 s | 6.96 s | 2.89 s | — |
| playbook_cleanup | **0.78 s** | 25.19 s | 1.96 s | 1.84 s | 2.19 s | 3.12 s | 2.73 s | 10.25 s | 3.68 s | — |
| price_sorting | **0.81 s** | 11.98 s | 2.11 s | 2.25 s | 1.89 s | 2.60 s | 2.69 s | 9.43 s | 3.34 s | — |
| product_reviews | **0.58 s** | 9.29 s | 1.76 s | 1.76 s | 1.78 s | 2.30 s | 2.27 s | 6.64 s | 2.22 s | — |
| promo_storefront | **1.75 s** | 21.73 s | 2.71 s | 2.42 s | 3.16 s | 3.61 s | 3.77 s | 9.56 s | 4.12 s | — |
| saved_addresses | **0.72 s** | 16.65 s | 1.88 s | 1.92 s | 1.95 s | 2.91 s | 2.64 s | 10.00 s | 3.68 s | 1.59 s |
| shadow_dom_form | **0.56 s** | — | 1.45 s | 1.51 s | 1.80 s | 2.16 s | — | 6.50 s | 2.43 s | 1.34 s |
| stale_dom | **0.74 s** | — | 1.98 s | 1.88 s | 2.09 s | 3.05 s | 2.64 s | 10.19 s | 3.61 s | 1.51 s |
| sticky_chrome | **1.03 s** | — | 2.18 s | 2.27 s | 2.11 s | 3.01 s | 2.75 s | 9.41 s | 3.46 s | — |
| virtualized_table | **3.68 s** | — | 11.44 s | 11.31 s | — | 9.21 s | 15.92 s | 51.19 s | 22.98 s | — |
| wishlist | **1.20 s** | 23.13 s | 2.22 s | 2.24 s | 2.41 s | 2.93 s | 3.23 s | 9.38 s | 3.62 s | 2.72 s |
| Whole app suite (sum) | **37.01 s** | — | 81.38 s | 82.37 s | — | — | — | — | 140.17 s | — |
| App flows passed | **100%** | 59% | **100%** | **100%** | 95% | 97% | 97% | 97% | **100%** | 39% |

</details>

### Chrome as a Pixel 7 (macOS runner)

![Chrome as a Pixel 7 (macOS runner)](docs/bench/chrome-as-a-pixel-7-macos-runner.svg)

Chrome for Testing 159.0.8154.59, headless, emulating a pixel-7; GitHub macOS runner.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 40 | 1 | 0 | 41 |
| [chromedp](https://github.com/chromedp/chromedp) | 3 | 30 | 3 | 36 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 7 | 24 | 33 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 3 | 4 | 9 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 2 | 4 | 8 |
| [webdriverio](https://github.com/webdriverio/webdriverio) | 2 | 1 | 0 | 3 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 0 | 2 | 4 |
| [vibium](https://github.com/VibiumDev/vibium) | 2 | 0 | 1 | 3 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 0 | 1 | 3 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 0 | 0 | 0 | 0 |

![Chrome as a Pixel 7 (macOS runner): every scenario](docs/bench/chrome-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro | playwright | puppeteer | selenium | webdriverio | vibium | cypress | e2e | chromedp |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 396.3 MB | 14.0 MB | 27.2 MB | 25.7 MB | 54.9 MB | 51.6 MB | 18.3 MB | 66.6 MB | 6.4 MB |
| CLI start (--version) | **3 ms** | 1080 ms | 266 ms | 123 ms | 82 ms | 214 ms | 39 ms | 33 ms | 36 ms | 4 ms |
| Peak host memory | **176.6 MB** | 259.8 MB | 181.8 MB | 189.5 MB | 183.8 MB | 190.6 MB | 221.0 MB | 452.1 MB | 210.3 MB | 188.1 MB |
| Host CPU time, whole suite | **56.94 s** | 611.38 s | 101.40 s | 98.87 s | 214.01 s | 120.84 s | 130.48 s | 360.35 s | 211.09 s | 196.47 s |
| Runs passed | **100%** | 56% | **100%** | **97%** | **98%** | **96%** | **97%** | **97%** | **100%** | **94%** |
| aria_hidden_flow | **1.18 s** | 20.14 s | 3.20 s | 1.77 s | 2.66 s | 3.74 s | 6.75 s | 13.22 s | 4.86 s | 1.79 s |
| async_states | **3.19 s** | — | 4.73 s | 4.29 s | 4.83 s | 5.65 s | 7.88 s | 14.00 s | 7.11 s | 3.82 s |
| cart_totals | **1.57 s** | 23.71 s | 3.18 s | 2.08 s | 2.45 s | 3.87 s | 6.07 s | 10.69 s | 4.45 s | 1.70 s |
| checkout_review | **1.17 s** | 20.92 s | 2.74 s | 2.08 s | 2.20 s | 3.77 s | 6.01 s | 13.85 s | 4.85 s | 2.01 s |
| context_menu_trap | **1.11 s** | 49.88 s | 2.81 s | 2.80 s | 2.98 s | 3.93 s | 5.74 s | 10.98 s | 4.94 s | 2.11 s |
| control_inventory | **2.15 s** | — | 4.23 s | — | 6.54 s | 7.88 s | 6.41 s | 10.61 s | 6.67 s | — |
| date_picker | **1.14 s** | 46.70 s | 3.29 s | 2.24 s | 3.40 s | 5.52 s | 5.80 s | 10.50 s | 5.44 s | 2.04 s |
| debounced_search | **2.40 s** | 24.26 s | 3.87 s | 2.93 s | 3.52 s | 4.63 s | 6.09 s | 9.68 s | 5.66 s | 3.15 s |
| deferred_dialog | **1.99 s** | — | 3.86 s | 3.68 s | 3.72 s | 5.31 s | 7.07 s | — | 5.52 s | 2.80 s |
| div_soup | **1.36 s** | 46.75 s | 4.79 s | 3.40 s | 4.32 s | 6.16 s | 6.74 s | 14.24 s | 6.81 s | 2.82 s |
| filter_deep_link | **0.93 s** | 18.00 s | 2.16 s | 1.48 s | 1.71 s | 3.25 s | 4.72 s | 9.45 s | 4.77 s | 1.72 s |
| gift_card_purchase | **1.04 s** | — | 2.49 s | 2.28 s | 2.39 s | 3.62 s | 4.63 s | 8.61 s | 4.34 s | 1.61 s |
| iframe_form | **0.99 s** | — | 2.64 s | 2.16 s | 2.58 s | 3.25 s | 5.05 s | 9.16 s | 4.73 s | 1.62 s |
| infinite_scroll | **3.57 s** | — | 5.39 s | 5.40 s | 4.92 s | 6.46 s | 9.31 s | 11.37 s | 9.11 s | 4.16 s |
| kanban_board | **1.15 s** | — | 2.56 s | 1.86 s | 5.04 s | 5.72 s | 5.20 s | 6.79 s | 3.96 s | 2.34 s |
| login_form | **1.18 s** | 48.68 s | 3.71 s | 2.51 s | 3.53 s | 4.71 s | 5.21 s | 10.98 s | 5.19 s | 1.96 s |
| lying_labels | **1.14 s** | 25.95 s | 2.09 s | 1.82 s | 2.34 s | 3.19 s | 4.56 s | 7.40 s | 3.98 s | 1.52 s |
| native_dialogs | **0.98 s** | — | 2.71 s | 1.90 s | 2.15 s | 3.18 s | 5.25 s | 8.14 s | 3.88 s | 1.49 s |
| new_tab_flow | **0.96 s** | — | 2.59 s | 1.82 s | 2.43 s | 3.52 s | 4.76 s | 9.32 s | 4.60 s | 1.63 s |
| newsletter_signup | **0.90 s** | 26.13 s | 2.21 s | 1.81 s | 2.32 s | 2.98 s | 4.23 s | 7.53 s | 3.47 s | 1.48 s |
| onboarding_wizard | 1.59 s | — | 5.14 s | 4.96 s | 10.86 s | 11.55 s | 6.65 s | 11.59 s | 8.11 s | **1.20 s** |
| order_history | **1.04 s** | 25.27 s | 3.14 s | 2.28 s | 2.71 s | 3.67 s | 4.97 s | 8.70 s | 4.71 s | 1.81 s |
| otp_auto_advance | **1.38 s** | — | 3.05 s | 2.19 s | 2.41 s | 3.90 s | 5.38 s | 8.37 s | 4.75 s | 1.99 s |
| overlay_trap | **1.20 s** | 19.19 s | 2.42 s | 1.75 s | 2.22 s | 3.09 s | 4.54 s | 6.44 s | 3.75 s | 1.68 s |
| playbook_cleanup | **1.00 s** | 44.41 s | 2.36 s | 2.04 s | 2.54 s | 3.84 s | 5.07 s | 8.78 s | 4.41 s | 1.69 s |
| price_sorting | **0.81 s** | 15.56 s | 2.03 s | 1.52 s | 1.84 s | 2.94 s | 4.51 s | 9.30 s | 3.79 s | 1.33 s |
| product_reviews | **0.83 s** | 13.97 s | 1.54 s | 1.35 s | 1.30 s | 2.31 s | 4.31 s | 8.30 s | 3.99 s | 1.28 s |
| promo_storefront | **2.47 s** | 49.97 s | 3.38 s | 2.93 s | 3.35 s | 4.49 s | 6.04 s | 9.80 s | 5.24 s | 2.93 s |
| saved_addresses | **1.00 s** | 20.84 s | 1.91 s | 1.70 s | 2.07 s | 3.32 s | 4.40 s | 9.19 s | 4.11 s | 1.72 s |
| shadow_dom_form | **0.80 s** | — | 1.50 s | 1.40 s | 2.04 s | 2.50 s | — | 5.93 s | 3.28 s | 1.20 s |
| stale_dom | **1.13 s** | — | 2.26 s | 1.67 s | 2.34 s | — | 5.16 s | 8.43 s | 4.25 s | 1.63 s |
| sticky_chrome | **0.98 s** | — | 2.17 s | 1.90 s | 1.96 s | 3.44 s | 4.42 s | 8.10 s | 4.25 s | 1.50 s |
| virtualized_table | **6.98 s** | — | 39.84 s | 43.88 s | — | 17.56 s | 46.20 s | 51.02 s | 74.81 s | — |
| wishlist | **1.16 s** | 48.46 s | 2.88 s | 2.40 s | 3.07 s | 4.98 s | 5.18 s | 10.38 s | 5.59 s | 2.01 s |
| Whole app suite (sum) | **52.48 s** | — | 138.88 s | — | — | — | — | — | 239.37 s | — |
| App flows passed | **100%** | 56% | **100%** | **97%** | **98%** | **96%** | **97%** | **97%** | **100%** | **94%** |

</details>

### Chrome on a Pixel 7 emulator (Linux runner)

![Chrome on a Pixel 7 emulator (Linux runner)](docs/bench/chrome-on-a-pixel-7-emulator-linux-runner.svg)

Chromium on a Pixel 7 emulator (API 36, Google APIs): Chromium 159.0.8154.0 (org.chromium.chrome); GitHub ubuntu-latest runner (4 vCPU, 16 GB), Android emulator on KVM.

Not measured: maestro, which reads the page through Android's accessibility tree: from Chrome 158 an ordinary tab builds that tree only while an accessibility service runs, and Maestro's driver (its UiAutomation) suppresses every accessibility service while it is connected, so it sees no page.

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [playwright](https://github.com/microsoft/playwright) | 2 | 36 | 0 | 38 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 2 | 29 | 31 |
| [appium](https://github.com/appium/appium) | 0 | 1 | 3 | 4 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 0 | 8 | 8 |

![Chrome on a Pixel 7 emulator (Linux runner): every scenario](docs/bench/chrome-on-a-pixel-7-emulator-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | appium |
|---|---:|---:|---:|---:|---:|
| Install size | **3.2 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 147.7 MB |
| CLI start (--version) | **1 ms** | 280 ms | 112 ms | 79 ms | 74 ms |
| Peak host memory | **4.6 MB** | 139.3 MB | 84.2 MB | 70.8 MB | 212.5 MB |
| Host CPU time, whole suite | **1.21 s** | 34.34 s | 21.64 s | 21.13 s | 121.63 s |
| Runs passed | **100%** | **100%** | 94% | 75% | 75% |
| aria_hidden_flow | **6.42 s** | 9.61 s | 20.48 s | 11.80 s | 16.92 s |
| async_states | **8.24 s** | 9.57 s | 19.98 s | 11.50 s | 14.87 s |
| cart_totals | **5.58 s** | 7.43 s | 17.31 s | 9.91 s | 14.60 s |
| checkout_review | **7.06 s** | 9.62 s | 19.40 s | 12.75 s | 17.97 s |
| context_menu_trap | **5.61 s** | 7.41 s | 20.50 s | — | 14.35 s |
| control_inventory | **8.74 s** | 12.06 s | 34.95 s | 17.39 s | 24.78 s |
| date_picker | **6.71 s** | 9.64 s | 25.47 s | 14.26 s | 19.83 s |
| debounced_search | **6.91 s** | 8.84 s | 17.84 s | 9.81 s | 14.38 s |
| deferred_dialog | **5.98 s** | 8.63 s | 12.66 s | — | — |
| div_soup | **6.16 s** | 8.46 s | 26.19 s | 13.06 s | 16.79 s |
| filter_deep_link | **5.57 s** | 7.69 s | 14.01 s | 9.27 s | 14.02 s |
| gift_card_purchase | **6.58 s** | 8.99 s | 27.76 s | 12.84 s | 17.35 s |
| iframe_form | **6.28 s** | 9.66 s | 21.37 s | 12.30 s | 16.96 s |
| infinite_scroll | **10.12 s** | 12.58 s | 31.26 s | 17.21 s | 23.91 s |
| kanban_board | **7.05 s** | 9.30 s | 29.82 s | — | — |
| login_form | **6.59 s** | 9.16 s | 30.50 s | 12.83 s | 17.56 s |
| lying_labels | **5.72 s** | 7.41 s | 17.86 s | 10.47 s | 14.90 s |
| native_dialogs | **6.62 s** | 10.07 s | 17.66 s | 12.10 s | 16.66 s |
| new_tab_flow | **7.01 s** | 9.01 s | 21.63 s | 11.68 s | — |
| newsletter_signup | **6.15 s** | 7.42 s | 21.00 s | 9.34 s | 13.72 s |
| onboarding_wizard | **13.11 s** | 16.69 s | 123.06 s | 42.00 s | 49.86 s |
| order_history | **5.34 s** | 7.02 s | 14.87 s | — | 13.45 s |
| otp_auto_advance | **6.95 s** | 9.97 s | 20.74 s | 11.76 s | 16.82 s |
| overlay_trap | **6.67 s** | 8.63 s | 17.78 s | — | — |
| playbook_cleanup | **6.06 s** | 7.82 s | 22.82 s | 11.07 s | 14.59 s |
| price_sorting | **5.26 s** | 7.02 s | 13.16 s | 8.07 s | 12.72 s |
| product_reviews | **5.43 s** | 7.39 s | 15.21 s | 8.81 s | 13.68 s |
| promo_storefront | **6.54 s** | 8.65 s | 19.81 s | — | — |
| saved_addresses | **6.29 s** | 8.65 s | 19.24 s | 11.44 s | 17.68 s |
| shadow_dom_form | **6.00 s** | 8.32 s | 19.33 s | 11.63 s | 16.07 s |
| stale_dom | **6.54 s** | 9.45 s | — | 12.98 s | — |
| sticky_chrome | **7.00 s** | 9.16 s | 18.55 s | — | 18.16 s |
| virtualized_table | **44.52 s** | 63.00 s | — | 116.41 s | 122.32 s |
| wishlist | **5.77 s** | 7.68 s | 17.97 s | 10.87 s | 15.33 s |
| Whole app suite (sum) | **266.55 s** | 362.05 s | — | — | — |
| App flows passed | **100%** | **100%** | 94% | 75% | 75% |

</details>
<!-- benchmark-web-phone:end -->

<!-- benchmark-firefox:start -->
Each of the 123 performance events is a medal event. A performance metric is an event of its own on each platform and host (Firefox (Linux runner), Firefox (Windows runner), Firefox (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 123 | 0 | 0 | 123 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 8 | 9 | 23 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 104 | 9 | 113 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 7 | 68 | 75 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 6 | 10 | 16 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 3 | 64 | 67 |

### Firefox (Linux runner)

![Firefox (Linux runner)](docs/bench/firefox-linux-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub Linux runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 2 | 7 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 34 | 4 | 38 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 5 | 20 | 25 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 2 | 22 | 24 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 3 | 5 |

![Firefox (Linux runner): every scenario](docs/bench/firefox-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **3.2 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **1 ms** | 233 ms | 95 ms | 68 ms | 20 ms | 20 ms |
| Peak host memory | **348.2 MB** | 372.0 MB | 516.8 MB | 549.3 MB | 516.0 MB | 376.6 MB |
| Host CPU time, whole suite | **60.72 s** | 99.40 s | 245.99 s | 327.84 s | 353.78 s | 162.30 s |
| Runs passed | **100%** | 97% | 97% | 97% | 97% | **100%** |
| aria_hidden_flow | **0.90 s** | 2.18 s | 2.51 s | 2.51 s | 5.52 s | 3.57 s |
| async_states | **2.78 s** | 4.01 s | 3.88 s | 4.00 s | 6.54 s | 4.57 s |
| cart_totals | **1.17 s** | 2.81 s | 3.38 s | 2.88 s | 7.03 s | 4.39 s |
| checkout_review | **0.77 s** | 1.89 s | 2.06 s | 2.30 s | 4.80 s | 3.15 s |
| context_menu_trap | **1.15 s** | 2.70 s | 3.44 s | 3.37 s | 6.88 s | 4.21 s |
| control_inventory | **1.68 s** | 3.52 s | 3.76 s | 4.19 s | 7.25 s | 4.73 s |
| date_picker | **0.96 s** | 2.37 s | 2.69 s | 2.91 s | 5.87 s | 3.84 s |
| debounced_search | **2.02 s** | 2.95 s | 3.22 s | 3.24 s | 5.77 s | 4.03 s |
| deferred_dialog | **2.08 s** | 3.50 s | 3.84 s | 3.96 s | — | 5.34 s |
| div_soup | **0.86 s** | 2.15 s | 2.71 s | 2.69 s | 5.24 s | 3.43 s |
| filter_deep_link | **1.09 s** | 2.25 s | 2.77 s | 2.71 s | 6.58 s | 3.97 s |
| gift_card_purchase | **1.00 s** | 2.26 s | 2.79 s | 2.60 s | 5.77 s | 3.72 s |
| iframe_form | **0.92 s** | 2.27 s | 2.68 s | 2.46 s | 5.65 s | 3.78 s |
| infinite_scroll | **2.99 s** | 4.34 s | 4.42 s | 4.44 s | 7.40 s | 5.95 s |
| kanban_board | **1.98 s** | 2.96 s | 3.29 s | 3.95 s | 7.52 s | 4.57 s |
| login_form | **0.87 s** | 1.98 s | 2.47 s | 2.35 s | 5.14 s | 3.28 s |
| lying_labels | **1.11 s** | 2.68 s | 3.14 s | 3.20 s | 6.81 s | 4.16 s |
| native_dialogs | **1.03 s** | 2.29 s | 2.37 s | 2.89 s | 5.56 s | 3.72 s |
| new_tab_flow | **0.98 s** | 2.28 s | 2.72 s | 2.79 s | 5.72 s | 3.68 s |
| newsletter_signup | **0.93 s** | 2.02 s | 2.49 s | 2.40 s | 5.20 s | 3.14 s |
| onboarding_wizard | **1.93 s** | 4.64 s | 4.72 s | 5.83 s | 10.73 s | 6.93 s |
| order_history | **0.81 s** | 1.95 s | 2.13 s | 2.51 s | 4.94 s | 3.22 s |
| otp_auto_advance | **1.40 s** | 3.43 s | 3.45 s | 3.49 s | 6.96 s | 4.39 s |
| overlay_trap | **1.45 s** | 2.48 s | 3.06 s | 3.00 s | 6.21 s | 3.85 s |
| playbook_cleanup | **0.98 s** | 2.25 s | 2.84 s | 2.79 s | 5.78 s | 3.69 s |
| price_sorting | **0.81 s** | 1.72 s | 2.21 s | 2.04 s | 4.71 s | 2.87 s |
| product_reviews | **1.11 s** | 2.50 s | 2.81 s | 2.75 s | 7.11 s | 4.31 s |
| promo_storefront | **1.98 s** | 3.29 s | 3.20 s | 3.33 s | 6.00 s | 4.05 s |
| saved_addresses | **1.07 s** | 2.64 s | 3.12 s | 3.12 s | 6.61 s | 4.13 s |
| shadow_dom_form | **0.97 s** | 2.34 s | 2.62 s | 2.58 s | 5.77 s | 3.87 s |
| stale_dom | **0.91 s** | 2.22 s | 2.28 s | 2.72 s | 5.63 s | 3.65 s |
| sticky_chrome | **0.89 s** | 1.99 s | 2.36 s | 2.37 s | 4.89 s | 3.11 s |
| virtualized_table | **4.26 s** | — | — | — | 21.84 s | 32.88 s |
| wishlist | **0.82 s** | 2.00 s | 2.35 s | 2.50 s | 5.02 s | 3.34 s |
| Whole app suite (sum) | **46.63 s** | — | — | — | — | 165.52 s |
| App flows passed | **100%** | 97% | 97% | 97% | 97% | **100%** |

</details>

### Firefox (Windows runner)

![Firefox (Windows runner)](docs/bench/firefox-windows-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub Windows runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 2 | 6 | 10 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 35 | 2 | 37 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 3 | 3 | 6 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 0 | 27 | 27 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 0 | 23 | 23 |

![Firefox (Windows runner): every scenario](docs/bench/firefox-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.9 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **3 ms** | 295 ms | 160 ms | 118 ms | 37 ms | 38 ms |
| Peak host memory | **7.2 MB** | 95.2 MB | 66.8 MB | 51.2 MB | 34.0 MB | 34.2 MB |
| Host CPU time, whole suite | **105.44 s** | 188.91 s | 373.98 s | 208.92 s | 591.22 s | 285.70 s |
| Runs passed | **100%** | 97% | 97% | 98% | 97% | **100%** |
| aria_hidden_flow | **1.52 s** | 3.89 s | 4.86 s | 4.87 s | 12.17 s | 6.20 s |
| async_states | **3.26 s** | 5.03 s | 6.61 s | 6.67 s | 12.71 s | 6.68 s |
| cart_totals | **1.11 s** | 3.68 s | 4.77 s | 4.99 s | 9.47 s | 4.99 s |
| checkout_review | **1.64 s** | 3.88 s | 5.33 s | 5.54 s | 13.54 s | 6.15 s |
| context_menu_trap | **1.33 s** | 3.54 s | 3.97 s | 4.04 s | 8.42 s | 5.17 s |
| control_inventory | **1.73 s** | 4.45 s | 5.22 s | 5.75 s | 10.38 s | 5.73 s |
| date_picker | **1.56 s** | 4.09 s | 4.87 s | 5.11 s | 12.51 s | 6.51 s |
| debounced_search | **2.41 s** | 4.39 s | 6.61 s | 5.68 s | 11.40 s | 6.24 s |
| deferred_dialog | **1.95 s** | 4.25 s | 6.20 s | 6.05 s | — | 5.79 s |
| div_soup | **1.65 s** | 4.29 s | 5.54 s | 5.81 s | 12.61 s | 6.33 s |
| filter_deep_link | **1.14 s** | 2.82 s | 3.61 s | 3.95 s | 8.67 s | 4.68 s |
| gift_card_purchase | **1.15 s** | 3.53 s | 4.46 s | 4.45 s | 9.27 s | 4.93 s |
| iframe_form | **1.56 s** | 4.07 s | 4.95 s | 4.74 s | 12.30 s | 6.47 s |
| infinite_scroll | **3.28 s** | 5.49 s | 7.61 s | 7.24 s | 12.37 s | 8.27 s |
| kanban_board | **1.97 s** | 3.63 s | 5.12 s | 5.87 s | 9.66 s | 5.02 s |
| login_form | **1.75 s** | 3.97 s | 5.26 s | 5.22 s | 12.49 s | 6.05 s |
| lying_labels | **1.24 s** | 3.44 s | 3.94 s | 3.86 s | 9.14 s | 4.95 s |
| native_dialogs | **1.13 s** | 3.56 s | 4.63 s | 4.43 s | 9.15 s | 4.94 s |
| new_tab_flow | **1.62 s** | 4.03 s | 4.85 s | 4.76 s | 12.31 s | 6.31 s |
| newsletter_signup | **1.35 s** | 3.31 s | 4.95 s | 4.70 s | 10.30 s | 5.27 s |
| onboarding_wizard | **1.85 s** | 5.48 s | 6.14 s | 7.49 s | 12.69 s | 7.52 s |
| order_history | **1.61 s** | 4.02 s | 5.18 s | 5.38 s | 12.63 s | 6.00 s |
| otp_auto_advance | **1.35 s** | 3.46 s | 4.08 s | 4.16 s | 8.57 s | 4.89 s |
| overlay_trap | **1.49 s** | 3.69 s | 4.79 s | 5.08 s | 9.56 s | 4.90 s |
| playbook_cleanup | **1.78 s** | 4.19 s | 5.68 s | 5.62 s | 12.43 s | 6.46 s |
| price_sorting | **1.29 s** | 3.04 s | 5.05 s | 5.31 s | 10.18 s | 5.44 s |
| product_reviews | **1.22 s** | 3.21 s | 4.74 s | 4.63 s | 9.09 s | 4.74 s |
| promo_storefront | **2.67 s** | 5.34 s | 6.57 s | 6.46 s | 13.33 s | 6.61 s |
| saved_addresses | **1.19 s** | 3.27 s | 3.71 s | 3.84 s | 8.59 s | 4.88 s |
| shadow_dom_form | **1.12 s** | 3.35 s | 4.50 s | 4.41 s | 8.82 s | 4.78 s |
| stale_dom | **1.52 s** | 3.94 s | 4.92 s | 4.93 s | 12.28 s | 6.20 s |
| sticky_chrome | **1.22 s** | 3.25 s | 4.70 s | 4.62 s | 10.17 s | 5.21 s |
| virtualized_table | **4.73 s** | — | — | — | 21.53 s | 28.78 s |
| wishlist | **1.81 s** | 4.03 s | 5.37 s | 5.39 s | 12.35 s | 6.10 s |
| Whole app suite (sum) | **59.19 s** | — | — | — | — | 219.20 s |
| App flows passed | **100%** | 97% | 97% | 98% | 97% | **100%** |

</details>

### Firefox (macOS runner)

![Firefox (macOS runner)](docs/bench/firefox-macos-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, 1280 x 800; GitHub macOS runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 1 | 6 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 35 | 3 | 38 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 2 | 21 | 23 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 19 | 20 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 1 | 4 | 5 |

![Firefox (macOS runner): every scenario](docs/bench/firefox-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **3 ms** | 318 ms | 136 ms | 91 ms | 35 ms | 37 ms |
| Peak host memory | **448.6 MB** | 463.2 MB | 674.1 MB | 656.4 MB | 511.3 MB | 466.6 MB |
| Host CPU time, whole suite | **119.84 s** | 192.01 s | 418.67 s | 259.55 s | 485.94 s | 290.10 s |
| Runs passed | **100%** | 97% | 96% | 98% | 97% | **100%** |
| aria_hidden_flow | **2.52 s** | 3.67 s | 5.07 s | 4.54 s | 13.51 s | 6.59 s |
| async_states | **5.03 s** | 5.77 s | 6.87 s | 7.36 s | 15.91 s | 9.21 s |
| cart_totals | **2.79 s** | 3.25 s | 4.37 s | 4.94 s | 11.60 s | 5.18 s |
| checkout_review | **2.99 s** | 4.19 s | 5.57 s | 5.48 s | 15.04 s | 8.17 s |
| context_menu_trap | **3.76 s** | 4.72 s | 6.72 s | 6.32 s | 14.55 s | 7.68 s |
| control_inventory | **3.88 s** | 5.93 s | 6.47 s | 7.42 s | 15.38 s | 8.55 s |
| date_picker | **2.27 s** | 3.40 s | 4.05 s | 4.82 s | 10.27 s | 5.48 s |
| debounced_search | **3.71 s** | 5.37 s | 6.40 s | 6.75 s | 14.56 s | 7.13 s |
| deferred_dialog | **2.90 s** | 4.18 s | 4.38 s | 4.79 s | — | 6.39 s |
| div_soup | **3.72 s** | 5.47 s | 7.72 s | 7.10 s | 15.36 s | 8.10 s |
| filter_deep_link | **3.69 s** | 4.49 s | 6.53 s | 5.19 s | 14.97 s | 7.39 s |
| gift_card_purchase | **2.91 s** | 4.07 s | 5.76 s | 5.42 s | 12.39 s | 6.12 s |
| iframe_form | **2.84 s** | 4.15 s | 5.51 s | 4.50 s | 11.61 s | 6.23 s |
| infinite_scroll | **4.97 s** | 5.87 s | 6.92 s | 7.09 s | 13.81 s | 9.04 s |
| kanban_board | **3.10 s** | 3.38 s | 3.95 s | 4.47 s | 9.50 s | 5.22 s |
| login_form | **2.32 s** | 3.42 s | 4.39 s | 4.25 s | 10.17 s | 5.29 s |
| lying_labels | **3.61 s** | 4.42 s | 5.68 s | 5.72 s | 16.44 s | 8.15 s |
| native_dialogs | **2.41 s** | 3.49 s | 4.31 s | 5.17 s | 10.67 s | 6.06 s |
| new_tab_flow | **2.61 s** | 3.72 s | 4.76 s | 4.76 s | 12.09 s | 6.11 s |
| newsletter_signup | **2.32 s** | 3.75 s | 4.94 s | 4.75 s | 12.00 s | 6.57 s |
| onboarding_wizard | **2.70 s** | 5.04 s | 5.88 s | 6.31 s | 13.99 s | 8.40 s |
| order_history | **2.09 s** | 3.13 s | 4.22 s | 4.23 s | 9.65 s | 5.19 s |
| otp_auto_advance | **3.74 s** | 5.33 s | 6.23 s | 7.43 s | 16.61 s | 9.00 s |
| overlay_trap | **2.90 s** | 3.73 s | 5.26 s | 5.58 s | 14.07 s | 6.81 s |
| playbook_cleanup | **2.80 s** | 3.43 s | 4.47 s | 4.63 s | 10.87 s | 5.73 s |
| price_sorting | **2.49 s** | 3.67 s | 5.18 s | 4.64 s | 12.75 s | 6.13 s |
| product_reviews | **2.66 s** | 3.88 s | 3.81 s | 4.56 s | 10.94 s | 5.68 s |
| promo_storefront | **3.59 s** | 4.96 s | 5.55 s | 5.35 s | 13.19 s | 6.38 s |
| saved_addresses | **3.15 s** | 4.90 s | 6.12 s | 4.87 s | 12.67 s | 6.47 s |
| shadow_dom_form | **2.41 s** | 3.65 s | 4.52 s | 4.49 s | 11.17 s | 6.07 s |
| stale_dom | **2.76 s** | 4.14 s | 3.93 s | 4.72 s | 8.60 s | 5.45 s |
| sticky_chrome | **2.48 s** | 3.94 s | 4.83 s | 4.63 s | 11.94 s | 6.57 s |
| virtualized_table | **6.02 s** | — | — | — | 35.73 s | 34.90 s |
| wishlist | **2.21 s** | 3.27 s | 4.22 s | 4.47 s | 10.44 s | 5.82 s |
| Whole app suite (sum) | **106.38 s** | — | — | — | — | 257.24 s |
| App flows passed | **100%** | 97% | 96% | 98% | 97% | **100%** |

</details>
<!-- benchmark-firefox:end -->

<!-- benchmark-firefox-phone:start -->
Each of the 123 performance events is a medal event. A performance metric is an event of its own on each platform and host (Firefox as a Pixel 7 (Linux runner), Firefox as a Pixel 7 (Windows runner), Firefox as a Pixel 7 (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 123 | 0 | 0 | 123 |
| [e2e](https://github.com/tester-army/e2e) | 6 | 7 | 12 | 25 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 11 | 54 | 67 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 9 | 62 | 73 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 6 | 8 | 16 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 98 | 2 | 100 |

### Firefox as a Pixel 7 (Linux runner)

![Firefox as a Pixel 7 (Linux runner)](docs/bench/firefox-as-a-pixel-7-linux-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub Linux runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 3 | 2 | 7 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 32 | 1 | 33 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 7 | 15 | 22 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 4 | 22 | 26 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 2 | 3 | 5 |

![Firefox as a Pixel 7 (Linux runner): every scenario](docs/bench/firefox-as-a-pixel-7-linux-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **3.2 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 73.6 MB |
| CLI start (--version) | **1 ms** | 253 ms | 105 ms | 70 ms | 22 ms | 22 ms |
| Peak host memory | **346.1 MB** | 368.2 MB | 526.2 MB | 504.8 MB | 516.4 MB | 370.3 MB |
| Host CPU time, whole suite | **63.83 s** | 105.69 s | 248.23 s | 332.33 s | 367.91 s | 165.10 s |
| Runs passed | **100%** | 91% | 97% | 97% | 97% | **100%** |
| aria_hidden_flow | **1.13 s** | 2.76 s | 2.80 s | 2.88 s | 6.99 s | 4.45 s |
| async_states | **2.87 s** | 4.10 s | 4.06 s | 4.17 s | 6.88 s | 4.90 s |
| cart_totals | **0.80 s** | 1.87 s | 2.44 s | 2.30 s | 4.60 s | 2.94 s |
| checkout_review | **1.23 s** | 2.97 s | 3.37 s | 3.10 s | 7.43 s | 4.65 s |
| context_menu_trap | **1.20 s** | 2.81 s | 3.51 s | 3.17 s | 7.11 s | 4.42 s |
| control_inventory | **1.58 s** | — | 3.61 s | 3.73 s | 6.46 s | 4.17 s |
| date_picker | **1.20 s** | 2.96 s | 3.46 s | 3.34 s | 7.30 s | 4.71 s |
| debounced_search | **2.08 s** | 3.08 s | 3.29 s | 3.37 s | 6.09 s | 4.07 s |
| deferred_dialog | **1.74 s** | 3.11 s | 3.00 s | 3.26 s | — | 4.16 s |
| div_soup | **1.23 s** | 3.05 s | 3.75 s | 3.34 s | 7.36 s | 4.73 s |
| filter_deep_link | **1.13 s** | 2.39 s | 2.80 s | 2.81 s | 6.87 s | 4.30 s |
| gift_card_purchase | **0.96 s** | 2.15 s | 2.84 s | 2.55 s | 5.48 s | 3.40 s |
| iframe_form | **1.14 s** | 2.86 s | 2.91 s | 2.85 s | 7.10 s | 4.71 s |
| infinite_scroll | **2.93 s** | 4.20 s | 4.39 s | 4.23 s | 7.23 s | 5.86 s |
| kanban_board | **1.83 s** | — | 2.85 s | 3.37 s | 6.01 s | 3.64 s |
| login_form | **1.22 s** | 2.82 s | 3.63 s | 3.31 s | 7.39 s | 4.48 s |
| lying_labels | **1.15 s** | 2.75 s | 3.18 s | 3.02 s | 7.07 s | 4.31 s |
| native_dialogs | **1.00 s** | 2.10 s | 2.35 s | 2.63 s | 5.03 s | 3.32 s |
| new_tab_flow | **1.26 s** | 2.88 s | 2.95 s | 3.20 s | 7.13 s | 4.63 s |
| newsletter_signup | **0.85 s** | 1.88 s | 2.12 s | 2.34 s | 4.89 s | 3.06 s |
| onboarding_wizard | **1.69 s** | 3.94 s | 4.06 s | 4.85 s | 9.06 s | 5.77 s |
| order_history | **1.15 s** | 2.80 s | 2.90 s | 2.92 s | 7.18 s | 4.51 s |
| otp_auto_advance | **1.44 s** | 3.53 s | 3.44 s | 3.32 s | 7.30 s | 4.55 s |
| overlay_trap | **1.37 s** | 2.27 s | 2.71 s | 2.75 s | 5.66 s | 3.41 s |
| playbook_cleanup | **1.21 s** | 2.84 s | 3.37 s | 3.27 s | 7.25 s | 4.57 s |
| price_sorting | **0.83 s** | 1.75 s | 2.04 s | 2.10 s | 4.77 s | 3.00 s |
| product_reviews | **0.94 s** | 1.97 s | 2.32 s | 2.37 s | 5.35 s | 3.33 s |
| promo_storefront | **2.33 s** | 3.76 s | 4.03 s | 4.07 s | 8.28 s | 5.22 s |
| saved_addresses | **1.14 s** | 2.75 s | 3.13 s | 2.85 s | 6.94 s | 4.34 s |
| shadow_dom_form | **0.98 s** | 2.11 s | 2.70 s | 2.60 s | 5.40 s | 3.35 s |
| stale_dom | **1.16 s** | 2.84 s | 2.87 s | 3.27 s | 7.02 s | 4.51 s |
| sticky_chrome | **0.96 s** | 2.06 s | 2.19 s | 2.23 s | 5.02 s | 3.30 s |
| virtualized_table | **4.00 s** | — | — | — | 17.64 s | 24.86 s |
| wishlist | **1.21 s** | 2.96 s | 3.50 s | 3.33 s | 7.37 s | 4.59 s |
| Whole app suite (sum) | **48.93 s** | — | — | — | — | 164.21 s |
| App flows passed | **100%** | 91% | 97% | 97% | 97% | **100%** |

</details>

### Firefox as a Pixel 7 (Windows runner)

![Firefox as a Pixel 7 (Windows runner)](docs/bench/firefox-as-a-pixel-7-windows-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub Windows runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 2 | 9 | 13 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 0 | 33 |
| [cypress](https://github.com/cypress-io/cypress) | 0 | 3 | 3 | 6 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 0 | 2 | 25 | 27 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 0 | 1 | 20 | 21 |

![Firefox as a Pixel 7 (Windows runner): every scenario](docs/bench/firefox-as-a-pixel-7-windows-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.9 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 78.4 MB |
| CLI start (--version) | **5 ms** | 498 ms | 254 ms | 183 ms | 55 ms | 57 ms |
| Peak host memory | **7.2 MB** | 95.4 MB | 67.5 MB | 51.3 MB | 36.5 MB | 36.6 MB |
| Host CPU time, whole suite | **141.92 s** | 231.95 s | 435.30 s | 433.61 s | 757.36 s | 361.78 s |
| Runs passed | **100%** | 91% | 97% | 98% | 97% | **100%** |
| aria_hidden_flow | **1.56 s** | 3.92 s | 5.02 s | 5.03 s | 13.08 s | 6.42 s |
| async_states | **3.60 s** | 5.60 s | 7.30 s | 7.28 s | 15.00 s | 7.71 s |
| cart_totals | **1.74 s** | 4.21 s | 6.22 s | 6.05 s | 13.21 s | 6.45 s |
| checkout_review | **1.66 s** | 4.05 s | 5.81 s | 5.90 s | 13.25 s | 6.31 s |
| context_menu_trap | **1.98 s** | 4.55 s | 7.02 s | 6.87 s | 13.02 s | 6.79 s |
| control_inventory | **2.29 s** | — | 6.44 s | 6.53 s | 13.66 s | 7.23 s |
| date_picker | **1.78 s** | 4.11 s | 5.11 s | 5.40 s | 12.73 s | 6.53 s |
| debounced_search | **2.87 s** | 5.35 s | 6.80 s | 7.11 s | 14.02 s | 7.25 s |
| deferred_dialog | **2.55 s** | 4.80 s | 7.10 s | 7.22 s | — | 6.98 s |
| div_soup | **1.68 s** | 4.28 s | 5.97 s | 6.16 s | 13.52 s | 6.61 s |
| filter_deep_link | **1.68 s** | 3.59 s | 5.51 s | 5.36 s | 12.74 s | 5.99 s |
| gift_card_purchase | **1.66 s** | 4.11 s | 5.10 s | 5.01 s | 12.43 s | 6.09 s |
| iframe_form | **1.66 s** | 4.13 s | 5.01 s | 5.00 s | 12.34 s | 6.54 s |
| infinite_scroll | **3.82 s** | 6.35 s | 8.17 s | 9.42 s | 15.27 s | 9.24 s |
| kanban_board | **2.39 s** | — | 6.18 s | 7.05 s | 13.47 s | 6.33 s |
| login_form | **1.90 s** | 4.96 s | 8.26 s | 8.00 s | 21.54 s | 7.57 s |
| lying_labels | **1.72 s** | 4.13 s | 5.63 s | 5.28 s | 12.90 s | 6.27 s |
| native_dialogs | **1.68 s** | 3.69 s | 5.13 s | 5.51 s | 12.17 s | 6.08 s |
| new_tab_flow | **1.67 s** | 4.08 s | 4.97 s | 5.14 s | 12.34 s | 6.28 s |
| newsletter_signup | **1.68 s** | 3.92 s | 5.19 s | 5.08 s | 12.85 s | 6.26 s |
| onboarding_wizard | **2.48 s** | 6.11 s | 8.14 s | 8.47 s | 16.74 s | 9.32 s |
| order_history | **1.64 s** | 4.21 s | 5.68 s | 5.98 s | 12.96 s | 6.28 s |
| otp_auto_advance | **1.90 s** | 4.31 s | 5.78 s | 5.95 s | 13.09 s | 6.49 s |
| overlay_trap | **2.02 s** | 3.96 s | 5.71 s | 5.43 s | 12.85 s | 6.16 s |
| playbook_cleanup | **1.84 s** | 4.14 s | 6.00 s | 5.94 s | 12.67 s | 6.56 s |
| price_sorting | **1.56 s** | 3.59 s | 5.10 s | 5.06 s | 12.73 s | 6.07 s |
| product_reviews | **1.55 s** | 3.69 s | 5.89 s | 5.82 s | 12.91 s | 5.96 s |
| promo_storefront | **2.76 s** | 5.12 s | 7.61 s | 7.52 s | 14.09 s | 6.88 s |
| saved_addresses | **1.65 s** | 4.05 s | 5.49 s | 5.57 s | 12.81 s | 6.15 s |
| shadow_dom_form | **1.66 s** | 3.93 s | 5.14 s | 5.29 s | 12.67 s | 6.18 s |
| stale_dom | **1.64 s** | 3.90 s | 5.02 s | 4.94 s | 12.29 s | 6.17 s |
| sticky_chrome | **1.67 s** | 3.73 s | 5.11 s | 5.22 s | 12.86 s | 6.27 s |
| virtualized_table | **5.16 s** | — | — | — | 26.90 s | 35.91 s |
| wishlist | **1.61 s** | 4.25 s | 5.80 s | 5.84 s | 13.05 s | 6.43 s |
| Whole app suite (sum) | **70.72 s** | — | — | — | — | 255.75 s |
| App flows passed | **100%** | 91% | 97% | 98% | 97% | **100%** |

</details>

### Firefox as a Pixel 7 (macOS runner)

![Firefox as a Pixel 7 (macOS runner)](docs/bench/firefox-as-a-pixel-7-macos-runner.svg)

Firefox 162.0 (Playwright and e2e on Playwright's own Firefox build), headless, emulating a pixel-7; GitHub macOS runner.

Not measured: maestro: its web mode drives Chrome only (chromedriver and the Chrome DevTools Protocol).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 41 | 0 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 2 | 4 | 20 | 26 |
| [puppeteer](https://github.com/puppeteer/puppeteer) | 2 | 2 | 14 | 18 |
| [e2e](https://github.com/tester-army/e2e) | 2 | 2 | 1 | 5 |
| [cypress](https://github.com/cypress-io/cypress) | 2 | 1 | 2 | 5 |
| [playwright](https://github.com/microsoft/playwright) | 0 | 33 | 1 | 34 |

![Firefox as a Pixel 7 (macOS runner): every scenario](docs/bench/firefox-as-a-pixel-7-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | playwright | puppeteer | selenium | cypress | e2e |
|---|---:|---:|---:|---:|---:|---:|
| Install size | **2.6 MB** | 14.0 MB | 27.2 MB | 25.7 MB | 18.3 MB | 66.6 MB |
| CLI start (--version) | **3 ms** | 250 ms | 102 ms | 79 ms | 32 ms | 32 ms |
| Peak host memory | **449.8 MB** | 461.4 MB | 682.5 MB | 616.4 MB | 511.2 MB | 463.1 MB |
| Host CPU time, whole suite | **106.62 s** | 174.63 s | 397.51 s | 227.01 s | 427.20 s | 267.12 s |
| Runs passed | **100%** | 92% | **97%** | **99%** | **97%** | **100%** |
| aria_hidden_flow | **3.05 s** | 4.13 s | 5.45 s | 5.28 s | 13.42 s | 8.16 s |
| async_states | **4.71 s** | 5.28 s | 6.27 s | 6.43 s | 14.92 s | 8.77 s |
| cart_totals | **3.03 s** | 3.60 s | 5.17 s | 4.78 s | 14.19 s | 7.54 s |
| checkout_review | **4.13 s** | 5.65 s | 6.26 s | 6.63 s | 17.37 s | 8.37 s |
| context_menu_trap | **1.56 s** | 2.40 s | 3.11 s | 3.35 s | 6.39 s | 3.91 s |
| control_inventory | **3.38 s** | — | 5.66 s | 5.66 s | 12.49 s | 7.70 s |
| date_picker | **3.27 s** | 5.11 s | 6.10 s | 5.41 s | 14.13 s | 7.83 s |
| debounced_search | **3.99 s** | 5.13 s | 6.38 s | 6.28 s | 13.68 s | 7.19 s |
| deferred_dialog | **4.26 s** | 5.11 s | 5.84 s | 6.06 s | — | 7.61 s |
| div_soup | **2.86 s** | 4.41 s | 6.02 s | 4.79 s | 11.31 s | 6.47 s |
| filter_deep_link | **1.52 s** | 2.04 s | 2.86 s | 3.08 s | 6.24 s | 3.51 s |
| gift_card_purchase | **2.53 s** | 3.48 s | 4.67 s | 4.61 s | 10.35 s | 6.14 s |
| iframe_form | **2.67 s** | 4.35 s | 5.57 s | 5.19 s | 13.30 s | 8.05 s |
| infinite_scroll | **5.06 s** | 6.80 s | 7.47 s | 6.66 s | 15.47 s | 9.13 s |
| kanban_board | **3.84 s** | — | 5.51 s | 5.96 s | 14.42 s | 7.00 s |
| login_form | **2.37 s** | 3.10 s | 4.15 s | 4.00 s | 8.30 s | 4.60 s |
| lying_labels | **1.43 s** | 2.51 s | 3.10 s | 3.03 s | 6.63 s | 3.74 s |
| native_dialogs | **2.50 s** | 3.68 s | 4.91 s | 4.65 s | 11.65 s | 5.85 s |
| new_tab_flow | **3.17 s** | 4.33 s | 5.32 s | 5.58 s | 14.50 s | 7.97 s |
| newsletter_signup | **2.89 s** | 3.58 s | 5.09 s | 4.39 s | 10.99 s | 5.62 s |
| onboarding_wizard | **3.67 s** | 5.86 s | 6.45 s | 7.31 s | 17.23 s | 8.49 s |
| order_history | **1.85 s** | 2.92 s | 3.82 s | 3.95 s | 9.71 s | 5.33 s |
| otp_auto_advance | **1.74 s** | 3.05 s | 3.33 s | 3.24 s | 6.60 s | 3.94 s |
| overlay_trap | **2.87 s** | 3.58 s | 4.46 s | 4.18 s | 10.17 s | 6.00 s |
| playbook_cleanup | **2.78 s** | 4.59 s | 6.10 s | 4.96 s | 13.02 s | 7.95 s |
| price_sorting | **1.96 s** | 3.78 s | 4.54 s | 3.98 s | 9.19 s | 5.37 s |
| product_reviews | **2.11 s** | 2.84 s | 3.81 s | 3.68 s | 8.82 s | 4.99 s |
| promo_storefront | **3.03 s** | 3.79 s | 4.40 s | 5.32 s | 10.37 s | 5.74 s |
| saved_addresses | **1.37 s** | 2.26 s | 2.76 s | 2.83 s | 6.14 s | 3.41 s |
| shadow_dom_form | **1.99 s** | 2.82 s | 3.47 s | 3.83 s | 8.12 s | 4.89 s |
| stale_dom | **2.49 s** | 3.71 s | 5.37 s | 4.78 s | 11.42 s | 5.78 s |
| sticky_chrome | **2.06 s** | 2.97 s | 3.82 s | 3.58 s | 9.43 s | 5.46 s |
| virtualized_table | **5.85 s** | — | — | 7.59 s | 29.72 s | 33.61 s |
| wishlist | **1.66 s** | 2.49 s | 3.57 s | 3.93 s | 8.25 s | 4.25 s |
| Whole app suite (sum) | **97.65 s** | — | — | 164.97 s | — | 240.37 s |
| App flows passed | **100%** | 92% | **97%** | **99%** | **97%** | **100%** |

</details>
<!-- benchmark-firefox-phone:end -->

### Web benchmark in Safari

Safari runs on the macOS runner only, on the desktop, and only two tools can drive it: presto and Selenium, both through safaridriver, which allows one session at a time. Playwright's WebKit build is not Safari, and Puppeteer, Cypress and e2e have no Safari mode.

Between runs the harness idles for 12 seconds, outside any run's timer, for every tool, so that Safari has finished closing the last session.

These times cannot be compared with the ones published here before 30 December 2026. Since 17 December the harness counts the Safari a run leaves open as part of that run, and stops it afterwards. So Safari's own memory and CPU time are now in both tools' figures, and each flow takes about 5 to 7 seconds longer than it did, for presto and Selenium alike (`wishlist` took presto 2.5 s before that change and 8.0 s after it, on the same macOS image, and an older presto build was as slow). The likely reason is that every run now has to start Safari afresh. That shared time varies from run to run by more than most flows differ between the two tools, so read a narrow win here, either way, with care.

<!-- benchmark-safari:start -->
Each of the 41 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (macOS runner)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 34 | 7 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 14 | 24 | 0 | 38 |

### Safari (macOS runner)

![Safari (macOS runner)](docs/bench/safari-macos-runner.svg)

Safari 27.2 on macOS 26.7.3, 1280 x 800; GitHub macOS runner.

Not measured: playwright, puppeteer, cypress, e2e and maestro: none drives Safari (Playwright's WebKit build is not Safari; Puppeteer, Cypress and e2e have no Safari mode; Maestro's web mode is Chrome only).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 34 | 7 | 0 | 41 |
| [selenium](https://github.com/SeleniumHQ/selenium) | 14 | 24 | 0 | 38 |

![Safari (macOS runner): every scenario](docs/bench/safari-macos-runner-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | selenium |
|---|---:|---:|
| Install size | **2.6 MB** | 25.7 MB |
| CLI start (--version) | **4 ms** | 107 ms |
| Peak host memory | **187.8 MB** | **187.4 MB** |
| Host CPU time, whole suite | **171.33 s** | 182.53 s |
| Runs passed | **100%** | 94% |
| aria_hidden_flow | **10.37 s** | 11.06 s |
| async_states | **10.54 s** | **10.41 s** |
| cart_totals | **8.58 s** | 9.05 s |
| checkout_review | **7.30 s** | 9.59 s |
| context_menu_trap | 9.58 s | **8.97 s** |
| control_inventory | **9.38 s** | 11.87 s |
| date_picker | **10.32 s** | 10.54 s |
| debounced_search | **9.33 s** | 9.67 s |
| deferred_dialog | 9.33 s | **8.81 s** |
| div_soup | **8.60 s** | **8.44 s** |
| filter_deep_link | **7.69 s** | 9.81 s |
| gift_card_purchase | **9.39 s** | **9.39 s** |
| iframe_form | 9.56 s | **9.34 s** |
| infinite_scroll | **10.42 s** | **10.32 s** |
| kanban_board | **7.50 s** | 8.31 s |
| login_form | **7.75 s** | 8.16 s |
| lying_labels | **6.96 s** | 8.02 s |
| native_dialogs | **8.09 s** | 8.35 s |
| new_tab_flow | **6.90 s** | 7.31 s |
| newsletter_signup | 9.83 s | **9.37 s** |
| onboarding_wizard | **9.91 s** | — |
| order_history | **7.66 s** | **7.75 s** |
| otp_auto_advance | **7.89 s** | 8.38 s |
| overlay_trap | **8.40 s** | 8.87 s |
| playbook_cleanup | **6.58 s** | 6.80 s |
| price_sorting | **8.21 s** | 8.79 s |
| product_reviews | **8.78 s** | 9.21 s |
| promo_storefront | 9.43 s | **9.09 s** |
| saved_addresses | 9.47 s | **8.85 s** |
| shadow_dom_form | **11.34 s** | — |
| stale_dom | **6.39 s** | 6.66 s |
| sticky_chrome | **9.37 s** | **9.54 s** |
| virtualized_table | 14.24 s | **13.37 s** |
| wishlist | **7.79 s** | 8.38 s |
| Whole app suite (sum) | **302.87 s** | — |
| App flows passed | **100%** | 94% |

</details>
<!-- benchmark-safari:end -->





### Web benchmark in Safari on iOS

Safari on the iOS simulator, on the macOS runner, with two tools that can drive it: presto, which launches Safari and drives it through the simulator, and Maestro, which drives the same Safari through the accessibility tree. The flows are all 34 web flows of `bench/web-flows`, translated by `bench/ci/safari-ios-flows.py` into steps the simulator's Safari can run, and run in six groups, each on its own simulator. None is left out for failing: a flow a tool does not pass in at least most of its five runs shows as a dash and is no medal for it (1 of the 34 does that for both tools: `sticky_chrome`). Selenium's safaridriver does not run on iOS, and Playwright, Puppeteer, Cypress and e2e have no Safari mode.

Presto's peak memory and CPU time here leave out its agent on the simulator. The harness keeps that agent up between runs (since 21 December 2026), and counts for a run only the processes the run started, while Maestro starts its own each time and has them counted. With presto's agent counted, as in the results published here before, they were 183 MB and 191 s: still below Maestro's, but by far less than the table shows.

<!-- benchmark-safari-ios:start -->
Each of the 41 performance events is a medal event. A performance metric is an event of its own on each platform and host (Safari (iOS simulator)), so a tool that wins on one and not another shows it. Written by `presto-bench readme`, from GitHub Actions runs.

**Performance**

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 38 | 1 | 0 | 39 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 25 | 0 | 26 |

### Safari (iOS simulator)

![Safari (iOS simulator)](docs/bench/safari-ios-simulator.svg)

Safari on bench (iOS 26.2 simulator); GitHub macos-26 runner (Apple Silicon, 3 vCPU, 7 GB).

| Tool | 🥇 | 🥈 | 🥉 | Total |
|---|---:|---:|---:|---:|
| [presto](https://github.com/marksmayo/presto) | 38 | 1 | 0 | 39 |
| [maestro](https://github.com/mobile-dev-inc/maestro) | 1 | 25 | 0 | 26 |

![Safari (iOS simulator): every scenario](docs/bench/safari-ios-simulator-scenarios.svg)

<details><summary>Every metric's scores</summary>

| Metric | presto | maestro |
|---|---:|---:|
| Install size | **2.6 MB** | 396.3 MB |
| CLI start (--version) | **6 ms** | 1485 ms |
| Peak host memory | **20.8 MB** | 231.3 MB |
| Host CPU time, whole suite | **8.04 s** | 825.36 s |
| Runs passed | **96%** | 57% |
| aria_hidden_flow | **107.03 s** | — |
| async_states | **11.48 s** | — |
| cart_totals | **10.10 s** | 46.05 s |
| checkout_review | **9.74 s** | 42.24 s |
| context_menu_trap | **15.38 s** | — |
| control_inventory | **22.49 s** | 119.49 s |
| date_picker | **31.77 s** | — |
| debounced_search | **13.46 s** | — |
| deferred_dialog | **11.79 s** | 49.56 s |
| div_soup | **12.88 s** | — |
| filter_deep_link | **11.04 s** | 53.20 s |
| gift_card_purchase | **32.57 s** | — |
| iframe_form | **11.40 s** | 45.05 s |
| infinite_scroll | 78.65 s | **63.95 s** |
| kanban_board | **12.84 s** | 44.97 s |
| login_form | **24.08 s** | 74.77 s |
| lying_labels | **11.96 s** | 43.44 s |
| native_dialogs | **13.93 s** | 34.48 s |
| new_tab_flow | **25.47 s** | 70.20 s |
| newsletter_signup | **11.96 s** | 44.29 s |
| onboarding_wizard | **97.24 s** | — |
| order_history | **10.83 s** | 37.89 s |
| otp_auto_advance | **13.16 s** | 51.27 s |
| overlay_trap | **10.62 s** | 24.60 s |
| playbook_cleanup | **56.36 s** | — |
| price_sorting | **8.98 s** | — |
| product_reviews | **9.55 s** | 52.26 s |
| promo_storefront | **11.77 s** | — |
| saved_addresses | **10.51 s** | 47.19 s |
| shadow_dom_form | **11.26 s** | 42.63 s |
| stale_dom | **11.26 s** | — |
| sticky_chrome | — | — |
| virtualized_table | **266.38 s** | — |
| wishlist | **12.03 s** | 45.16 s |
| Whole app suite (sum) | — | — |
| App flows passed | **96%** | 57% |

</details>
<!-- benchmark-safari-ios:end -->

## License

MIT, see [LICENSE](LICENSE). The faker word lists in `crates/presto/src/datafaker` come from
Datafaker and keep its Apache 2.0 license.
