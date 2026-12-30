# Maestro compatibility

Presto reads Maestro flows. This page says what runs, what runs with a difference, and what does
not.

How the table was made: the "Presto" column comes from the code (`crates/presto/src/flow.rs`
parses every command named here, and any other command is rejected with "`name` is not a command
presto knows"). The command names in the first column are Maestro's as documented; they were not
checked against a current Maestro release. `bench/features.json` in the repository lists the
features against maestro-runner and speedrun with the reasons for each partial or missing one;
this page does not repeat it.

## Commands

| Maestro command | Presto | Notes |
|---|---|---|
| `launchApp` | supported | `appId`, `clearState`, `clearKeychain`, `stopApp`, `permissions`, `arguments`. On the web it opens the flow's `url` in a fresh tab. |
| `tapOn`, `doubleTapOn`, `longPressOn` | supported | A selector, `point`, `repeat`, `delay`, `retryTapIfNoChange`, `waitUntilVisible`, `waitToSettleTimeoutMs`, `longPress`. |
| `tapOnPoint` | supported | `x,y` or `x%,y%`. |
| `inputText`, `eraseText` | supported | |
| `inputRandomEmail`, `inputRandomNumber`, `inputRandomPersonName`, `inputRandomText`, `inputRandomCityName`, `inputRandomCountryName`, `inputRandomColorName` | supported | `length:` where it applies. |
| `pressKey` | supported | The keys listed in [flow-syntax.md](flow-syntax.md#keys). What a platform has no key for is refused. |
| `hideKeyboard`, `back` | supported | Not on every platform: see [platform limits](#platform-limits). |
| `copyTextFrom`, `pasteText`, `setClipboard` | supported | `maestro.copiedText` in scripts. |
| `assertVisible`, `assertNotVisible` | supported | Text not shown in the accessibility tree is also looked for in the text drawn on screen (turn off with `PRESTO_TEXT_RECOGNITION=0`); absence checks read the tree only. |
| `assertTrue` | supported | JavaScript condition. |
| `extendedWaitUntil` | supported | `visible`, `notVisible`, `timeout`. |
| `waitForAnimationToEnd` | supported | |
| `scroll`, `scrollUntilVisible` | supported | `direction`, `timeout`, `visibilityPercentage`, `centerElement`, `speed`, `waitToSettleTimeoutMs`. |
| `swipe` | supported | A direction, or `start` and `end`, or `from` an element; `duration`. On the web a swipe is the mouse wheel. |
| `takeScreenshot`, `assertScreenshot` | supported | `cropOn`; `thresholdPercentage` for the assertion. |
| `startRecording`, `stopRecording` | supported | On the web a recording needs `ffmpeg` on the `PATH`. |
| `openLink` | supported | `browser`, `autoVerify`. |
| `stopApp`, `killApp`, `clearState`, `clearKeychain` | supported | |
| `setLocation`, `travel` | supported | |
| `setOrientation` | supported | On the web the viewport is turned. |
| `setPermissions` | supported | On iOS the camera and notification permissions are the app's to ask for (simctl cannot set them). |
| `addMedia` | supported | |
| `setAirplaneMode`, `toggleAirplaneMode` | partial | Android. On the web it means offline. Not supported on an iOS simulator. |
| `setDarkMode`, `toggleDarkMode`, `assertDarkMode`, `assertLightMode` | supported | |
| `openNotifications` | partial | Implemented for Android and the iOS agent; the web has no implementation and refuses it. |
| `runFlow` | supported | A file or inline `commands`, `env`, `when`. `else` / `elseCommands` are maestro-runner's addition. |
| `repeat` | supported | `times` or `while`. |
| `retry` | supported | `maxRetries`, a `file` or `commands`, `env`. |
| `runScript`, `evalScript` | supported | QuickJS: see [flow-syntax.md](flow-syntax.md#variables-and-javascript). |
| `onFlowStart`, `onFlowComplete` hooks | supported | |
| `config.yaml`: `flows` globs, `includeTags`, `excludeTags`, `executionOrder` | supported | And `testOutputDir`. |
| `action:` | supported | Runs the named command. |
| AI commands (`assertWithAI`, `extractTextWithAI`, `assertNoDefectsWithAI`) | not supported | Rejected as unknown commands. `test --analyze` exits 2. |
| Maestro Cloud (`maestro cloud`, uploads) | not supported | Presto runs locally; there is no such command. Not verified against Maestro's current CLI. |
| Maestro Studio | not supported | There is no equivalent. `presto session` / `presto look` / `presto do` are the nearest thing. |

Commands maestro-runner adds that presto also takes: `wait`, `runShell`, `dragAndDrop`,
`openNotifications`, `acceptAlert`, `dismissAlert`, and `else` on `runFlow`.

## Selectors

All of Maestro's selector fields are accepted: `text` and `id` (regular expressions over the whole
value), `index`, `enabled`, `checked`, `focused`, `selected`, `below`, `above`, `leftOf`,
`rightOf`, `childOf`, `containsChild`, `containsDescendants`, `width`, `height`, `tolerance`,
`traits`. See [flow-syntax.md](flow-syntax.md#selectors). Differences worth knowing:

- Only nodes visible to the user and at least 10% on screen match.
- `traits` knows `text`, `long-text` and `square`; any other trait never matches.
- On the web, `id` is the element's `id` else its `data-testid`.

## Command line

`presto test` takes `maestro test`'s arguments: `-e`, `--env-file`, `--include-tags`,
`--exclude-tags`, `--format`, `--output`, `--test-suite-name`, `--config`, `--debug-output` (or
`--test-output-dir`), `--shard-split` (or `--shards`), `--shard-all`, `--continuous`, `--device`
(or `--udid`), `--platform`. `--headless`, `--flatten-debug-output` and the like are accepted and
change nothing on a local run. Reports: JUnit, HTML, JSON and Allure. See [cli.md](cli.md).

## Platform limits

From the README (not checked again for this page): on iOS, what a simulator does not have is not
supported, as in Maestro: airplane mode, the Back key and the volume keys; real iPhones are not
supported yet. On the web, what a page has no use for (the volume keys, notifications, media) is
not supported. The commands that apply to a platform are refused with an error naming the
command: `<command> is not supported yet`, or the device's own "unsupported" message.

What presto runs on: Android devices and emulators (Android 11 or later); iOS simulators (`--platform ios`, on a Mac
with Xcode); web pages in Chrome (`--platform web`, headless unless `--headed`), and Firefox and
Safari through `--device firefox` and `--device safari`. Hosts: Windows, Linux and macOS (the
iOS and Safari paths need macOS).
