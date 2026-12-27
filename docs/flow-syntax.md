# Flow syntax

A flow is a YAML file in two parts, split by a line with `---`: a header, then a list of commands.
Parsing is strict, as Maestro's: an unknown command or field is an error that names it, and
`presto lint` finds them without a device.

```yaml
appId: com.example.app
name: Sign in          # optional
tags: [smoke]          # optional
env:
  USER: alice
---
- launchApp
- tapOn: Sign in
- inputText: ${USER}
- assertVisible: Welcome
```

## Header

| Field | Meaning |
|---|---|
| `appId` | The app's id (Android package, iOS bundle id). |
| `url` | On the web, the page the flow names where a phone flow has `appId`. |
| `name` | The flow's name in reports. |
| `tags` | A list of tags, for `--include-tags` and `--exclude-tags`. |
| `env` | Variables, in file order: a later one may use an earlier one. |
| `onFlowStart` | Commands that run before the flow's own. |
| `onFlowComplete` | Commands that run after it. |
| `properties` | A map of text values. |

`jsEngine`, `androidWebViewHierarchy` and `extendedWaitUntil` are accepted for Maestro's sake and
do nothing.

## Commands

A command is a bare name (`- back`) or a one-key map (`- tapOn: Sign in`). Every command that
takes a map also takes `label:` (a name shown in the run and in reports) and `optional: true`
(the flow does not fail if the command does). `action: <name>` runs the named command with no
arguments.

### Taps and typing

| Command | Example |
|---|---|
| `launchApp` | `- launchApp` or `- launchApp: { appId: com.x, clearState: true, stopApp: false, clearKeychain: true, permissions: { all: allow }, arguments: { k: v } }` |
| `tapOn` | `- tapOn: Sign in`, or a [selector](#selectors) map plus `point`, `repeat`, `delay`, `retryTapIfNoChange`, `waitUntilVisible`, `waitToSettleTimeoutMs`, `longPress` |
| `doubleTapOn` | like `tapOn`, with `repeat` defaulting to 2 |
| `longPressOn` | like `tapOn`, held |
| `tapOnPoint` | `- tapOnPoint: 50%,90%` (also `x,y` in pixels) |
| `inputText` | `- inputText: hello` |
| `eraseText` | `- eraseText` or `- eraseText: 5` |
| `inputRandomEmail`, `inputRandomNumber`, `inputRandomPersonName`, `inputRandomText`, `inputRandomCityName`, `inputRandomCountryName`, `inputRandomColorName` | `- inputRandomNumber: { length: 6 }` |
| `pressKey` | `- pressKey: Enter` (see [keys](#keys)) |
| `hideKeyboard` | `- hideKeyboard` |
| `back` | `- back` |
| `copyTextFrom` | `- copyTextFrom: { id: price }`, then `maestro.copiedText` in scripts |
| `setClipboard` | `- setClipboard: some text` |
| `pasteText` | `- pasteText` |

### Looking and waiting

| Command | Example |
|---|---|
| `assertVisible` | `- assertVisible: Welcome` or a selector map |
| `assertNotVisible` | `- assertNotVisible: { id: spinner }` |
| `assertTrue` | `- assertTrue: ${output.count > 3}` (the condition is JavaScript) |
| `extendedWaitUntil` | `- extendedWaitUntil: { visible: Done, timeout: 10000 }` (or `notVisible:`) |
| `waitForAnimationToEnd` | `- waitForAnimationToEnd: { timeout: 3000 }` |
| `wait` | `- wait: { duration: 500 }` (milliseconds; maestro-runner's command) |
| `takeScreenshot` | `- takeScreenshot: { path: home, cropOn: { id: card } }` |
| `assertScreenshot` | `- assertScreenshot: { path: home, thresholdPercentage: 95, cropOn: ... }` |
| `startRecording` / `stopRecording` | `- startRecording: demo` ... `- stopRecording` |

A text selector that the accessibility tree does not show is also looked for in the text drawn
on the screen, unless `PRESTO_TEXT_RECOGNITION` is `0`. Absence checks read the tree only.

### Moving

| Command | Example |
|---|---|
| `scroll` | `- scroll` |
| `scrollUntilVisible` | `- scrollUntilVisible: { element: Claim, direction: DOWN, timeout: 20000, visibilityPercentage: 100, centerElement: false, speed: 40, waitToSettleTimeoutMs: 500 }` |
| `swipe` | `- swipe: { direction: LEFT }`, or `start: 90%,50%` and `end: 10%,50%`, or `from: <selector>` with `direction`, plus `duration` in ms |
| `dragAndDrop` | `- dragAndDrop: { from: Item, to: { point: 50%,20% }, holdDuration: 500, duration: 800 }` |

Directions are `UP`, `DOWN`, `LEFT` and `RIGHT`; `UP` moves the content up (a finger going up).

### App and device

| Command | Example |
|---|---|
| `stopApp`, `killApp`, `clearState` | `- stopApp` or `- stopApp: com.example.app` |
| `clearKeychain` | `- clearKeychain` |
| `openLink` | `- openLink: https://example.com` or `{ link: ..., browser: true, autoVerify: true }` |
| `setLocation` | `- setLocation: { latitude: 52.5, longitude: 13.4 }` |
| `travel` | `- travel: { points: ["52.5,13.4", "52.6,13.5"], speed: 20 }` |
| `setOrientation` | `- setOrientation: LANDSCAPE_LEFT` (`PORTRAIT`, `LANDSCAPE_LEFT` or `LANDSCAPE`, `LANDSCAPE_RIGHT`, `UPSIDE_DOWN`) |
| `setPermissions` | `- setPermissions: { appId: com.x, permissions: { camera: allow } }` (`allow`, `deny`, `unset` on Android) |
| `addMedia` | `- addMedia: [photo.jpg]` |
| `setAirplaneMode`, `toggleAirplaneMode` | `- setAirplaneMode: enabled` |
| `setDarkMode`, `toggleDarkMode`, `assertDarkMode`, `assertLightMode` | `- setDarkMode: enabled` |
| `openNotifications` | `- openNotifications` |
| `acceptAlert`, `dismissAlert` | taps a system dialog's accepting or refusing button |

`setAirplaneMode` and `setDarkMode` take `true`, `enabled`, `enable` or `on` for on, and `false`,
`disabled`, `disable` or `off` for off. Not every device supports every command here: what a
platform lacks is refused with an error naming the command (see
[maestro-compatibility.md](maestro-compatibility.md#platform-limits)).

### Control flow and scripts

| Command | Example |
|---|---|
| `runFlow` | `- runFlow: login.yaml`, or `{ file: login.yaml, env: { USER: bob }, when: { visible: Login } }`, or inline `{ commands: [...] }`; `else` / `elseCommands` run when `when` is false |
| `repeat` | `- repeat: { times: 3, commands: [...] }` or `{ while: { notVisible: Done }, commands: [...] }` |
| `retry` | `- retry: { maxRetries: 3, commands: [...] }` or `{ file: step.yaml }` |
| `runScript` | `- runScript: { file: setup.js, env: { K: v }, when: { platform: Android } }` |
| `evalScript` | `- evalScript: ${output.token = 'abc'}` |
| `runShell` | `- runShell: { command: echo hi, output: greeting, timeout: 5000, env: {...} }` (maestro-runner's; `sh -c`, or `cmd /C` on Windows; the command's stdout becomes the variable named by `output`, here `${greeting}`; `MAESTRO_PLATFORM` and `MAESTRO_DEVICE_UDID` are set for it; at most 1 MiB of its output is kept; on Unix a timeout kills the command's whole process group) |

A `when:` (and the `while:` of `repeat`) holds when every part it names holds: `visible:`,
`notVisible:`, `true:` (JavaScript) and `platform:` (`Android`, `iOS` or `Web`, in any case).

### Keys

`pressKey` takes a key name in any case and spacing, with an optional `Remote` prefix: `Enter`,
`Backspace` (or `Delete`), `Back`, `Home`, `Lock`, `Tab`, `Escape`, `Space`, `Menu`, `Search`,
`Power`, `Volume Up`, `Volume Down`, `Camera`, `Dpad Up`/`Down`/`Left`/`Right`/`Center`, and
`Media Play Pause`, `Media Stop`, `Media Next`, `Media Previous`, `Media Rewind`, `Media Fast
Forward`.

## Selectors

A selector is a text (`- tapOn: Sign in`) or a map. A map can combine these fields:

| Field | Meaning |
|---|---|
| `text` | A regular expression over the whole text, content description or hint of a node. Case-insensitive. Text that is not a valid regex, or equals the value literally, matches too. Of nested matches (a button and its label) the deepest is kept. On the web, text is the element's own text, a field's value or its placeholder. |
| `id` | A regular expression over the whole resource id, or the part after `/`. On the web: the element's `id`, else its `data-testid`. |
| `index` | Picks from the final list of matches; negative counts from the end. |
| `enabled`, `checked`, `focused`, `selected` | `true` or `false`. |
| `below`, `above`, `leftOf`, `rightOf` | A selector: keeps nodes on that side of its first match, in screen order. |
| `childOf` | A selector: keeps descendants of any of its matches. |
| `containsChild` | A selector: keeps nodes with a direct child matching it. |
| `containsDescendants` | A list of selectors: keeps nodes containing all of them. |
| `width`, `height`, `tolerance` | The node's size in pixels, within `tolerance`. |
| `traits` | A list; every one must hold. Known traits: `text` (the node has text), `long-text` (200 characters or more) and `square` (width and height within 3%). |

Only nodes visible to the user and at least 10% on screen match. The full regex syntax works,
lookarounds and backreferences included.

`tapOn` (and `doubleTapOn`, `longPressOn`) also takes `point`: `x,y` in pixels or `x%,y%`; with a
selector, the point is relative to the element.

## Variables and JavaScript

`${NAME}` in a text field is replaced with the variable's value. The text inside `${...}` is a
JavaScript expression on QuickJS, so `${USER.toUpperCase()}` and `${1 + 2}` work. Variables come
from the header's `env`, `runFlow`/`runScript`/`retry` `env`, `-e KEY=VALUE`, `--env-file`, and
`MAESTRO_*` variables in the shell.

Scripts (`runScript`, `evalScript`, `assertTrue`, `when: true:`) see:

| Name | Meaning |
|---|---|
| env variables | as globals |
| `output` | an object that persists across the flow's scripts |
| `maestro.platform` | the platform |
| `maestro.copiedText` | the text `copyTextFrom` last copied |
| `console.log` (also `info`, `warn`, `error`, `debug`) | logs a line |
| `json(text)` | `JSON.parse` |
| `http.get/post/put/delete/request(url, opts)` | HTTP through `curl`: `opts.headers`, `opts.body` (an object is sent as JSON), `opts.multipartForm`; the result is the parsed response |
| `faker` | Datafaker's common providers, for example `faker.name().firstName()` |
| `require(path)` | CommonJS modules from script files, relative to the running script, then the flow |

JavaScript cannot write files or start processes. It can read script files through `require()`, and `http` (which needs `curl` on the `PATH`) can send requests anywhere, including files named in a multipart form: treat flows as trusted code.

## Workspaces

`presto test <folder>` runs the flows of a folder. Its `config.yaml` can set:

```yaml
flows:                     # globs relative to the folder; '!' leaves flows out; default: *
  - "*"
  - "!wip/*"
includeTags: [smoke]
excludeTags: [slow]
executionOrder:
  continueOnFailure: true  # keep running after a failure
  flowsOrder:              # these first, in this order, one after another
    - login
    - checkout
testOutputDir: out/
```

A file named on the command line runs as it is, whatever its tags. `config.yaml` itself is never
run as a flow.
