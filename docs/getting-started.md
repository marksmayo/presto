# Getting started

Presto runs [Maestro](https://github.com/mobile-dev-inc/maestro)-style YAML flows against an
Android device or emulator, an iOS simulator, or a web page in Chrome, Firefox or Safari. It is
one binary: the device agents are inside it.

## Install

**Linux (x86_64 and arm64) and macOS (Apple silicon and Intel)**

```sh
curl -fsSL https://raw.githubusercontent.com/marksmayo/presto/main/install.sh | sh
```

The script downloads the release archive for this machine and its `.sha256` file, checks the
archive against it, and puts `presto` in `~/.local/bin`. Settings it reads:

| Variable | Meaning |
|---|---|
| `PRESTO_VERSION` | Install this release (for example `0.1.0`) instead of the latest. |
| `PRESTO_INSTALL_DIR` | Where the binary goes (default `~/.local/bin`). |
| `PRESTO_RELEASE_BASE` | Where releases are served (default the project's GitHub releases). |
| `PRESTO_TARGET` | The release target, when it cannot be worked out from the machine. |

**Windows (x86_64 and arm64)**: the install script does not run there. Download
`presto-x86_64-pc-windows-msvc.zip` (or `presto-aarch64-pc-windows-msvc.zip` on arm64) from the releases page, check it against the `.sha256` file
beside it, and put `presto.exe` on your `PATH`.

The release targets are `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc` and
`aarch64-pc-windows-msvc`. On any other machine, build from source (see the README's Building
section).

Later, `presto update` replaces the binary with the latest release (`presto update --check`
only says whether there is one).

## Check the machine

```sh
presto doctor                      # Android: adb, a device, curl
presto doctor --platform web       # Chrome and curl
presto doctor --platform ios       # the iOS agent (built on first use) and curl
```

Each check prints a ✓ or a ✗ with what it found. The exit status is 1 if adb (Android), Chrome
(web) or the iOS agent is missing.

## Your first flow

A flow is a YAML file: a header, a line with `---`, then commands.

**On the web** (needs Chrome; headless unless you add `--headed`):

```yaml
# example.yaml
url: https://example.com
---
- launchApp
- assertVisible: Example Domain
```

```sh
presto test example.yaml --platform web
```

**On an Android emulator or phone** (adb on your `PATH` or `ANDROID_HOME` set). A presto built
without a JDK and the Android SDK has no Android agent and refuses Android devices; see
[troubleshooting.md](troubleshooting.md):

```yaml
# settings.yaml
appId: com.android.settings
---
- launchApp
- assertVisible: Settings
```

```sh
presto devices                           # the serials presto can use
presto test settings.yaml                # the first device
presto test settings.yaml --device emulator-5554
presto test settings.yaml --auto-start-emulator    # start the first AVD when none is running
```

**On an iOS simulator** (a Mac with Xcode, a simulator already booted):

```sh
presto test settings.yaml --platform ios
```

The first iOS run builds the iOS agent for the simulator (about a minute) and keeps it in
`~/Library/Caches/presto`.

The run prints each command with its time, then a summary. The exit status is 0 when every flow
passed and 1 when one failed (see [cli.md](cli.md#exit-codes)).

## Folders, tags and reports

`presto test` takes files or folders. A folder runs the flows its `config.yaml` names, or its
top-level flows when there is none (see [flow-syntax.md](flow-syntax.md#workspaces)).

```sh
presto test flows/ --include-tags smoke --format junit --output report.xml
presto test flows/ --shard-split 2        # across two devices
presto test flows/ --continuous           # run again whenever a flow changes
```

## Poking at an app without writing a flow

```sh
presto hierarchy                   # what is on screen, with bounds and ids
presto screenshot shot.png
presto session start --app com.example.app
presto look                        # the screen, as text
presto do launchApp 'tapOn: Sign in'
presto session save flows/login.yaml     # the commands that passed, as a flow
presto session stop
```

## Next

- [cli.md](cli.md): every command and option.
- [flow-syntax.md](flow-syntax.md): the flow format.
- [maestro-compatibility.md](maestro-compatibility.md): what differs from Maestro.
- [troubleshooting.md](troubleshooting.md).
- [architecture.md](architecture.md).
