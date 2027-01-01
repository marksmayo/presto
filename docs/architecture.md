# Architecture

Presto is one Rust binary. A flow is parsed by the host, run by a runner against a `Device`, and
each device talks to its platform in the way that platform allows.

```
flow YAML ──► flow (parser) ──► runner ──► Device (trait)
                                   │          ├── AndroidDevice ──► adb ──► Android agent (Java, on the device)
                                   │          ├── IosDevice ──────► xcrun simctl + XCUITest agent (Swift, on the simulator)
                                   │          └── WebDevice ──────► Chrome (CDP) | Firefox (BiDi) | Safari (WebDriver classic)
                                   ├── select  (selector matching on the screen tree)
                                   └── js      (QuickJS: ${...}, runScript, http, faker)
```

## Platforms

- **Android.** A small Java agent (no Gradle: built with `javac` and `d8` by `build.rs`, and embedded
  in the binary) runs on the device as the shell user through `app_process`. It reads every
  window's accessibility tree through a hidden `UiAutomation`, injects input into the input
  manager, runs device commands without an adb round trip, and tells when the UI has settled.
  The host talks to it with length-prefixed JSON over one TCP connection through `adb forward`,
  after a per-run token. Where possible adb requests go straight to the adb server over its own
  protocol (`adb_wire`), without starting an `adb` process.
- **iOS.** An XCUITest bundle (Swift, `agent/ios`) that the binary carries as source and builds
  for the simulator on first use. It serves the same protocol as the Android agent on the
  simulator's network and sends the screen in the same node format. The host does the rest with
  `xcrun simctl` (links, location, permissions, media, dark mode, video, clipboard, keychain).
  macOS only.
- **Web.** There is no agent. Chrome is driven over the DevTools Protocol on a WebSocket client
  of presto's own. Firefox is driven over WebDriver BiDi, and Safari over `safaridriver`
  (WebDriver classic); both are put under the same CDP-shaped client, so the web device's
  behaviour is the same on all three. The screen is one script run in the page (`web_screen.js`).
  A settle waits on a second script installed before each page's own (`web_tracker.js`), which
  knows the last DOM change, the requests in flight, short timers and running animations.

## Crates and modules

| Where | What |
|---|---|
| `crates/presto` | The host library and the `presto` binary. |
| `crates/presto-bench` | The benchmark harness (`presto-bench`) and its medal report. Not part of what ships to users. |
| `crates/presto-benches` | Micro-benchmarks of the host's hot paths. |
| `agent/android` | The Android agent (Java). |
| `agent/ios` | The iOS agent (Swift, an XCUITest bundle), its fixture app and host helpers. |
| `bench/` | Benchmark flows, scenarios and CI scripts. |

Modules in `crates/presto/src`:

| Module | Role |
|---|---|
| `main`, `args` | The command line: hand-written parsing from a table of commands (it replaced clap to save binary size); `test`, `lint`, `doctor`, sessions and the rest. |
| `flow` | The flow parser: header, commands, selectors, conditions. Strict: unknown commands and fields are errors. |
| `workspace` | Which flows a folder run picks (`config.yaml`, tags, execution order). |
| `yaml` | Reads the YAML of flows and `config.yaml`. |
| `runner` | Runs commands against a `Device`: lookups with waits, retries, scripts, hooks, screenshots. |
| `select` | Selector matching over the screen tree. |
| `screen` | The screen: accessibility nodes flattened in pre-order. |
| `device` | The trait the runner needs from a device; `testing` is a scripted fake used by tests. |
| `android`, `android_device`, `agent`, `adb_wire` | Android: adb, the agent's lifecycle, the device, the wire format. |
| `ios` | iOS simulators: `simctl`, building and driving the XCUITest agent. |
| `web`, `chrome`, `firefox`, `safari`, `bidi`, `classic`, `websocket` | The web device and its browsers and protocol layers. |
| `js` (and `prelude.js`, `datafaker/`) | QuickJS scripting. |
| `session`, `mcp` | The interactive session and the Model Context Protocol server. |
| `report` | JUnit, JSON, Allure and HTML reports. |
| `recognize`, `glyph`, `image_util` | Text drawn on screen (a fallback for text selectors), and PNG helpers. |
| `update`, `envfile`, `latency`, `phases`, `ports`, `sort` | `presto update`, `--env-file`, `presto latency`, timing lines, local ports, a small sort. |

## Design choices worth knowing

- **Wait for the app to settle, not for the clock.** The agents report when the UI is quiet
  (accessibility events, an idle probe, a stable-tree check on Android; the DOM, requests, timers
  and animations on the web) so commands do not sleep.
- **Read the tree, not screenshots.** Selectors match accessibility or DOM nodes; text drawn on
  screen is only a late fallback.
- **Small on purpose.** The binary is small by design (no clap, a hand-written WebSocket client,
  a small sort), and a size test guards it.
- **Tests first.** Most tests need no device: the runner runs against a scripted `FakeDevice`.
  Tests that need a device pass trivially unless `PRESTO_DEVICE` (or `PRESTO_IOS_DEVICE`,
  `PRESTO_WEB=1`) says to run them.
