# Command line

```
presto [GLOBAL OPTIONS] <command> [OPTIONS] [ARGS]
```

Options take `--name value` or `--name=value` (`-e value` or `-evalue` for the short ones).
Global options go before or after the command. `--` ends the options. `-h` and `--help` print
the help of the command; `help <command>` does the same; `-V` and `--version` print the version
(`presto <version> (agent <hash>)`).

## Global options

| Option | Meaning |
|---|---|
| `--device DEVICE` (alias `--udid`) | Device serial(s), comma-separated. Default: the first device (an adb device; a booted simulator on iOS). On the web: `chrome` (the default), `firefox`, `safari`, a browser's path, or `ws://...` to attach to one already running. |
| `-p`, `--platform PLATFORM` | `android` (default), `ios` or `web`. Anything else exits 2. |
| `--auto-start-emulator` | With no Android device connected, start the first emulator (AVD) and wait for it to boot (up to 300 s). |
| `--start-emulator AVD` | With no device connected, start this AVD. |
| `--headed` | On the web: a visible browser window, not a headless one. |
| `--emulate PHONE` | On the web: emulate a phone (its size, touch and user agent) in Chrome or Firefox. The help names `pixel-7`. |

## Commands

### `presto test [PATHS]...`

Runs flows: files or folders. A folder runs the flows its `config.yaml` names (see
[flow-syntax.md](flow-syntax.md#workspaces)). It fails with an error if no path is given, a path
does not exist, or the paths and tags leave no flow to run.

| Option | Meaning |
|---|---|
| `-e`, `--env KEY=VALUE` | A variable flows see as `${KEY}`. Repeatable. Beats `--env-file`. Variables named `MAESTRO_*` in the shell reach flows too. |
| `--env-file FILE` | A file of `KEY=VALUE` lines. |
| `--include-tags TAGS` | Run only flows with one of these tags (comma-separated). |
| `--exclude-tags TAGS` | Leave out flows with one of these tags. |
| `--format FORMAT` | `junit`, `html`, `json`, `allure` (a results folder) or `noop` (default). `html-detailed` is accepted as `html`. Any other value is an error. |
| `--output PATH` | Where the report goes. Defaults: `report.xml` (junit), `report.html` (html), `report.json` (json), `allure-results/` (allure). |
| `--test-suite-name NAME` | The suite's name in reports (default `Test Suite`). |
| `--config FILE` | The workspace config (default `config.yaml` in the folder). |
| `--debug-output DIR` (alias `--test-output-dir`) | Where screenshots, recordings and failure details go. Default `~/.presto/tests/<yyyy-MM-dd_HHmmss>` (UTC), or the config's `testOutputDir`. |
| `--find-timeout MS` | How long a command waits for its element (default 17000, as Maestro). |
| `--retries N` | Run a failing flow up to N more times; it passes if any attempt passes (default 0). |
| `--shard-split N` (alias `--shards`) | Split the flows across N devices (they share one queue). |
| `--shard-all N` | Run every flow on each of N devices. |
| `--app-file APK` | Install (or update) this app on each device before the run. Repeatable. Android uses `adb install -r -t`; iOS uses `simctl`. Not allowed with `--platform web`. |
| `-c`, `--continuous` | Run the flows again whenever a flow or script changes, until interrupted. |
| `--video` (alias `--record`) | Record a video of every flow into the debug output folder. |
| `--keep-animations` | Leave the device's animations on (presto turns them off by default). |
| `--no-ansi` (alias `--plain`) | Plain output, no colours. Colours are also off when `NO_COLOR` or `CI` is set. |
| `--headless`, `--flatten-debug-output` | Accepted for Maestro's sake; they change nothing. |
| `--analyze` | Maestro's AI analysis: not supported, so presto exits 2 with an error. |

### `presto lint [PATHS]...`

Checks flows without a device: that they parse, and that the files they refer to
(`runFlow`, `runScript`) exist and parse, following `runFlow` without looping. A file name
containing `${` is not checked. Prints `N flows OK`, or one `✗` line per problem.

### `presto devices`

Lists the devices presto can use, one per line (Android serials, booted simulators). On the web
it prints the Chrome it found.

### `presto hierarchy [--all]`

Prints what is on the device's screen: class, bounds, text, id, whether it is clickable. `--all`
also prints nodes a selector would not match.

### `presto screenshot [PATH]`

Saves a screenshot (default `screenshot.png`) and prints its path.

### `presto doctor`

Checks what presto needs for the platform: adb and a device (Android), Chrome (web) or the iOS
agent (iOS), and `curl` (used by scripts' `http`). Exit 1 when the platform's main requirement is
missing.

### `presto update [--check]`

Replaces this presto with the latest release, after checking the download against its checksum.
`--check` only says whether a newer release exists. Exit 0 whether or not there is one.

### `presto latency [--count N]`

Measures the Android agent's round trips (ping, screen read, screenshot), N each (default 20),
and prints p50, p95 and max. Android only: other platforms exit 2.

### `presto skills [--dir DIR] [--print]`

Installs the presto skill for AI coding agents as `SKILL.md` in `DIR` (default
`~/.claude/skills/presto`). `--print` prints it instead.

### `presto mcp [--allow-control]`

Serves the Model Context Protocol (JSON-RPC, one message per line) on stdin and stdout, for AI
agents. The device is connected when a tool first needs it: `--device`, or the first one found.

By default the server only looks. The tools that change something are not listed, and a call to
one is refused with an error that names `--allow-control`. Start `presto mcp --allow-control` to
offer them as well.

| Tool | Arguments | Needs `--allow-control` | What it does |
|---|---|---|---|
| `look` | | no | What is on screen, a line per element. |
| `screenshot` | | no | A PNG of the screen. |
| `console` | | no | Web only: what the page logged since it loaded (its last 200 messages), its uncaught errors, and what it could not load. In Safari, only from the end of the page's load. |
| `network` | | no | Web only: the page's requests since it loaded (the last 200), each with its status, what asked for it, its time and its URL. The status is `?` when the browser does not tell it: the request failed, or was to another site that does not share it. |
| `open` | `app` | yes | Starts the app; on the web, opens the page at this URL. |
| `tap` | `text` or `id` (or both), `index`, `timeoutMs` | yes | Taps an element, waiting for it to show. `text` and `id` match as in a flow. |
| `type` | `text`, `enter` | yes | Types into the field that has the focus, and presses Enter after if asked. |
| `run` | `commands`, `appId`, `timeoutMs` | yes | Runs a YAML list of flow commands. |
| `save` | `path`, `overwrite` | yes | The commands that passed since the last save, as a flow. With `path`, written there, and the next flow starts empty. A file already there is replaced only with `overwrite`. |

`open`, `tap`, `type` and `run` answer with each step's result and the screen after. What `open`,
`tap` and `type` are given is used as it is: a `${...}` in it is text, not JavaScript. A saved flow
holds the text that was typed, passwords included: put a variable in its place (`${PASSWORD}`)
before you commit it.

**Breaking change:** earlier releases offered `run` always. An MCP client that drives the device
through `run` must now add `--allow-control` to the arguments it starts `presto mcp` with.

**Security:** the text on a page, in its console and in its URLs is whatever the page puts there,
and the agent reads it. The MCP `run` tool takes flow YAML, and a flow can run host code (`runShell`,
`runScript`, `http`). Connect only MCP clients you trust, and run an agent in a sandbox. See
[SECURITY.md](../SECURITY.md) for the threat model (a prompt-injected agent) and how to reduce
the risk. The same applies to `presto do`.

### Sessions: `presto session`, `look`, `do`

A session keeps one device connected so you can drive an app a command at a time.

| Command | Meaning |
|---|---|
| `presto session start --app APP` | Starts the session on the app's id (`--app` is required; the command waits up to 60 s for the session to be ready). Fails if one is already running. |
| `presto look [--all]` | What is on screen now, as text. `--all` lists every node with its bounds. |
| `presto do COMMAND...` | Runs Maestro commands in order, each one a word: `presto do launchApp 'tapOn: Sign in'`. Prints `✓` or `✗` per command; exit 1 if any failed. |
| `presto session log` | The commands that passed so far. |
| `presto session save PATH` | Writes them as a flow file. |
| `presto session clear` | Forgets them. |
| `presto session stop` | Ends the session. |

The session's port and token are in `presto-session.json` in the system temp folder (override
with `PRESTO_SESSION_FILE`); its errors go to a `.log` file beside it.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success: every flow passed; `lint` found nothing; `doctor` is satisfied; help or version printed. |
| 1 | A flow failed (`test`), `lint` found problems, a `doctor` check failed, or a command given to `presto do` failed. |
| 2 | An error: a bad command line, a missing file, no device, a device that cannot be reached, a flow that does not parse, an unsupported option (`--analyze`). The message goes to stderr as `presto: ...`. |

## Environment variables

| Variable | Meaning |
|---|---|
| `PRESTO_DEBUG=1` | Traces every agent call with its time. |
| `PRESTO_TIMINGS` | When set, prints how long the device took to connect and close and each step's own time. |
| `PRESTO_CHROME` | The path of Chrome, when it is not where presto looks. |
| `PRESTO_FIREFOX` | The path of Firefox. |
| `PRESTO_SAFARIDRIVER` | The path of `safaridriver`, when not the system's. |
| `PRESTO_IOS_AGENT` | An iOS agent built elsewhere (its `.xctestrun`). |
| `PRESTO_SESSION_FILE` | Where the session's state file goes. |
| `PRESTO_TEXT_RECOGNITION=0` | Turns off looking for a text selector in the text drawn on screen when the tree does not show it (on by default; `0`, `off`, `false` or `no` turn it off). |
| `PRESTO_AGENT_JAR` | At build time: embed an Android agent built elsewhere. |

`PRESTO_CHROME_SHELL`, `PRESTO_ANDROID_BROWSER`, `PRESTO_HEADED`, `PRESTO_EMULATE` and the
`PRESTO_RELEASE_*` variables are read by the code but not described here: not verified as a
supported interface.
