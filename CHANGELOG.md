# Changelog

All notable changes to presto are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/) (while the major version is 0, any release may
change behaviour).

## [Unreleased]

## [0.2.0] - 2027-01-02

Everything since 0.1.0. A version 0.1.1 was prepared on 21 December 2026 and never released: what it
held is here.

### Added

- `presto mcp`: `save` keeps the commands that passed as a flow file; `open`, `tap` and `type` act
  without flow YAML (all with `--allow-control`); `console` and `network` tell what a web page
  logged and asked for.
- Contributor and project documents: security policy, contributing guide, code of conduct,
  issue and pull request templates, and a page of the command line's exit codes.
- Every release archive holds `LICENSE` and `THIRD-PARTY-NOTICES` (the licence of each crate the
  binary is built from, QuickJS and the Datafaker word lists) next to the binary; the release
  workflow and `verify-release.sh` fail when either is missing.
- A supply-chain check (cargo-deny and cargo-audit) and Dependabot updates for the Rust
  workspace and the GitHub Actions workflows.
- The Windows arm64 release archive embeds the Android agent (the signed APK, as the x86_64
  build does); the release workflow builds it once on a runner with the Android SDK (#408).
- Fuzz targets for the MCP requests, the Android agent's frames and its ready line, with seed
  inputs and a fuzz workflow; developer-facing, see `docs/fuzzing.md` (#402).
- Release archives for Linux arm64 (musl), macOS Intel and Windows arm64, besides the three
  of 0.1.0 (#351).
- Release provenance: a CycloneDX SBOM, a `SHA256SUMS` file over every release file, and a
  build-provenance attestation for each (#352).

### Changed

- **Breaking:** Android 11 (API 30) is the oldest Android presto runs on: every device test passes
  from it to the Android 18 beta (`docs/supported-versions.md`). `setDarkMode` on Android 10, which
  does not let the shell change it, is an error, where it passed with nothing changed.
- **Breaking:** `presto mcp` offers only `look` and `screenshot` by default. The `run` tool (taps,
  typing, launching apps, flows that can run host code) is listed and callable only with
  `presto mcp --allow-control`; without the flag a call to it is refused with an error naming
  the flag. Add the flag to an MCP client's configuration to keep the old behaviour.
- **Breaking:** steps that checked nothing are errors when the flow is read, where they passed: a
  selector with nothing in it (`assertVisible: {}`), a list given to a command that takes none
  (`assertVisible: [Home]`), and `extendedWaitUntil` with neither `visible:` nor `notVisible:`.
- **Breaking:** `--shard-split 0`, `--shard-all 0` and the two together are usage errors, as is an
  unknown `--format`, which was said only once every flow had run.
- With several devices, one that cannot start no longer ends the run: the others' flows finish and
  the report is written, then presto says which could not and exits with `2`.
- `console.log` in a flow's scripts is printed, with the values of variables masked.
- On SIGINT (Ctrl-C) and SIGTERM, presto now kills the processes it started and still holds
  (Chrome, Firefox, safaridriver, the adb shell that starts the Android agent, the `simctl`
  screen recording; up to 64 at a time) and then exits with the signal's status (130 for
  SIGINT, 143 for SIGTERM). Before, a signal left them running. The handler does not remove
  profile folders (the next start's sweep does), does not walk a process's children, and does
  not remove `adb forward` ports or pushed files. On Windows the job object ends the processes
  (#400).
- Every `adb` call presto makes is bounded to 10 minutes. One still running then is killed, and
  the error names the command and the limit, so a hung `adb` no longer hangs the run (#399).
- The Linux release binary embeds the Android agent as the signed APK of an installed app's
  instrumentation (the `instrument` feature, as the Windows build), not as an `app_process`
  jar: the agent uses less memory on the device (peak 128 to 78 MB and 138 to 91 MB in the
  benchmark) and its assertions are slightly slower. A device that refuses `pm install` still
  falls back to `app_process` (#391).
- Benchmark: Appium, the competitor tool, is pinned to 3.9.0 again, so the Linux Android setup
  works (#395).
- The session commands (`session log`, `session save`, `look`, `do` and the rest) read the
  running session's answer up to 16 MiB; a longer one is an error (`the session's answer is
  over 16777216 bytes`, exit 2) instead of being buffered without limit (#385).
- A sideways `scrollUntilVisible` drag (`LEFT`, `RIGHT`) takes 120 ms instead of 50 ms, so with
  the Android agent's 80 ms hold it spans about 200 ms and a pager follows it; up and down drags
  stay at 50 ms (#405).
- The embedded QuickJS engine is built with `-DNDEBUG`, which cuts the size of the Linux
  binary (#350).
- The release workflow's smoke test checks the real `presto doctor` output, publishing waits
  for the verify job, and the release gate requires the Windows check (#416).
- Scripts in flows have `BigInt`: it can no longer be left out of the embedded QuickJS engine.
- Flow files are read by a YAML reader of presto's own, 55 KB smaller than the library it replaces,
  which is no longer maintained. They read as before, except that a number too long for 64 bits
  (`inputText: 99999999999999999999`) is typed as written, where it was an error.
- Android: a `clearState` launch reads the app's permission list from a copy kept on the device for
  that APK, instead of asking for it at every launch.
- Safari on a Mac: safaridriver is asked whether it is ready every 10 ms as it starts, not every 50.

### Fixed

- A Chrome that crashes as it starts is started once more; the run used to fail.
- iOS: a link could be taken as opened while the app before it was still on the screen.
- iOS: while a web link brings Safari forward, the screen is no longer read over and over for an "Open in"
  prompt, which a web link does not raise.
- Safari: a launch waits up to 10 s for Safari to let go of the last session, where a run started right
  after another failed with "already paired with another WebDriver session".
- iOS: a swipe back from the screen's edge is waited for as the page change it is, and a screen that
  has stopped is no longer taken for one still changing. A swipe back in Settings is about a second
  quicker.
- iOS: `scrollUntilVisible` no longer flings a native list that stopped with a row ending right at the
  screen's edge, which carried it past the row it was looking for.
- Web: a swipe in a Chrome presto starts scrolls as far as the finger went. On a busy Mac, and in
  Chrome on an Android emulator, about one in fifty ended up to 67 px short or long.
- Web: a swipe Chrome is late to take (a machine with no time for it) is no longer taken for a flick
  that runs on down the page: its touches are sent with their times.
- Android: `scrollUntilVisible` sideways waits for a pager to snap to its page before it drags again.
  On a slow emulator the next drag could come first, and left a React Native pager between pages.
- Android: a tap on a row under a sticky header went to the header. The row is now dragged clear of
  it first, as on iOS.
- Android 14: a launch no longer waits without end when `am start -W` never returns; after 30 s it
  goes on to wait for the app's window.
- Android: launching a stopped app shows the app, and not a screen another app had left in its task.
- Android 11 to 14: rotation, mocked locations, a field that opens focused, and a keyboard that
  stayed up after the first Back.
- Safari: a launch or a navigation over an open page is waited for until the new page is there; it
  could end on the page being left. Back is waited for in the same way, and a safaridriver that stops
  just after it started is started once more.
- Web: a page too busy to run a timer that is due is no longer taken for one at rest.
- Chrome: the first tap on a page just loaded is no longer sent while the page still drops input
  (about one run in a hundred).
- Scripts: setting a read-only global such as `undefined` no longer crashes presto.
- A session (`presto session`) is no longer held up by a client that connects and sends nothing, or
  half a request: that request ends after 5 s with an error.
- The Windows build no longer needs the Visual C++ runtime: the C runtime is linked into
  `presto.exe`, so it starts on a Windows machine without the redistributable (#344).
- `presto doctor` no longer hangs on Windows: adb's server daemon can no longer hold the
  caller's pipe open (#362).
- A subflow's `onFlowComplete` runs when the subflow fails, as a flow's own does. A recording a flow
  left running is stopped at its end, where the next flow could start none; one started in a session
  goes on until the session stops it.
- `runShell` no longer waits for a program its command left running in the background.
- A screenshot or recording named with a dot (`home-1.2`) gets its `.png` or `.mp4`.
- `scrollUntilVisible` no longer crashes presto in a list of which only a line shows.
- `test --continuous` no longer runs again because of its own report.
- `presto lint` checks the flows and scripts under a `runFlow`'s `else`.
- A closed output (`presto lint | head`), or an argument or a variable that is not UTF-8, no longer
  crashes presto.
- `--env-file`: `\"` between double quotes is a quote, and `KEY= # comment` is empty.
- The Allure report shows a flow run on several devices (`--shard-all`) once for each, where a
  failure on one was hidden by a pass on another.
- Scripts: a POST that is redirected gets the page it is sent to with GET, as in a browser (a login
  answered 405), and a HEAD request no longer waits for a body.
- Scripts: `require('./login.page')` finds `login.page.js`, a module that threw as it loaded is loaded
  again by the next `require`, and a file sent in a form may have `;` or `,` in its name.
- Web: every step failed on a page with a form that has a field named `type` or `children`.
- Web: a newline in `inputText` is the Enter key to the page, `launchApp` with `clearState: true` and
  `stopApp: false` clears the state, and two frames from one address no longer swap places.
- Chrome on Android: `longPressOn`, `doubleTapOn` and drags land where they should on a page the
  keyboard has pushed up.
- Android: a character no key types (an emoji) no longer drops the keys typed just before it.
- Android: a device that freezes in a shell command is an error after 10 minutes, not a hang; an agent
  lost in the middle of its reply to a read, or to typing, is started again and asked once more; and
  junk sent to the agent's port no longer ends it.
- iOS: an element with no finite frame no longer ends the agent as it reads the screen.
- iOS: `openLink` with a web link no longer waits 8 s when Safari is already in front.
- iOS: a second `startRecording` is an error, as on Android and the web, where it lost the first.
- iOS: `presto session start` waits for the agent's first start, which builds it; it gave up at 60 s.
- `presto update` on Windows puts the old `presto.exe` back when the new one cannot take its place.

### Security

- Web: what is typed into a password field is shown as bullets in a failed step's message,
  `screen.txt`, `look`, `hierarchy` and the MCP server's answers, as phones show it. What a selector
  matches is unchanged.
- The values of a subflow's `env`, and of `runScript`'s and `runShell`'s, are masked in what a run
  prints and reports, as those of the flow's own `env` are.
- Firefox's starting profile, kept in the shared temp folder, is used only when it is the user's own
  and no one else may write in it.
- The embedded QuickJS engine is updated (rquickjs 0.9 to 0.15) for the memory-safety fixes of
  RUSTSEC-2026-0709, on Windows on arm64 too.
- `presto update` on Windows runs the system's own `tar.exe`, not one found on the `PATH`.
- The session log is created exclusively and readable by its owner alone, never through a file or
  link planted at its path.
- The Android agent's token is no longer in the agent's command line (where `ps` on the device
  showed it): the agent makes it and says it on its ready line, which only the host reads.
- The Android agent's temporary files (the copy presto pushes to a device, and the files that
  bound an `adb` command's output) are created with an unpredictable name, exclusively and
  owner-only (mode 0600 on Unix), so a file or symlink planted at a guessable path can no longer
  become the agent that runs on a phone (#414).
- `runShell`: on Unix a timeout now kills the shell's whole process group, so a background
  child no longer outlives it, and stdout and stderr are each capped at 1 MiB (the rest is read
  and dropped); Windows is unchanged (#415).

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
