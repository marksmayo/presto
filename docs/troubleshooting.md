# Troubleshooting

Start with `presto doctor` (add `--platform web` or `--platform ios`): it checks what presto needs
and says what it found. For more detail on a failing run, set `PRESTO_DEBUG=1` (every agent call
with its time) or `PRESTO_TIMINGS=1` (connect and close times and each step's own time).

The messages below are the ones in the code, quoted.

## Android

**`no Android device is connected (adb devices lists none)`**
No device or emulator is attached. Start an emulator or plug in a phone with USB debugging, then
`presto devices`. Or let presto start one: `--auto-start-emulator` (the first AVD) or
`--start-emulator <AVD>`; it waits up to 300 s for the boot.

**`device X is not connected (adb devices: ...)`**
`--device` names a serial that adb does not list. Copy one from `presto devices`.

**`✗ adb: not found (install Android platform-tools, or set ANDROID_HOME)`**
Presto looks for adb in `$ANDROID_HOME/platform-tools` (or `ANDROID_SDK_ROOT`), then on the
`PATH`. Install Android platform-tools or set one of those.

**`this build of presto has no Android agent (built without a JDK or Android SDK)`**
A presto built from source without a JDK (17+) and the Android SDK has no Android agent inside it
and refuses Android devices. The build prints
`Android agent not built (...); Android devices will be refused`. Install both and rebuild, or
use `PRESTO_AGENT_JAR=<path>` to embed an agent built elsewhere. iOS and the web are not affected.

**`adb <args> failed: ...`**
adb itself failed; the message carries its output. Try `adb kill-server` and `adb devices`.

**The agent dies mid-run**
Presto restarts the device agent if it dies during a run. If it keeps dying, run with
`PRESTO_DEBUG=1` and look at the last calls.

## iOS

**`iOS simulators need macOS (xcrun)`**
iOS simulators run only on a Mac with Xcode. Presto on Linux or Windows has no iOS support.

**`no iOS simulator is booted (xcrun simctl list devices booted lists none)`**
Boot a simulator first (`xcrun simctl boot <udid>` or from Xcode). Real iPhones are not supported.

**`running xcodebuild (is Xcode installed?)` / `starting xcodebuild (is Xcode installed?)`**
The first iOS run builds the agent for the simulator (about a minute) and keeps it in
`~/Library/Caches/presto`. It needs Xcode and its command line tools installed and selected
(`xcode-select`). `presto doctor --platform ios` builds it ahead of time, for example in a CI job
before the flows run. `PRESTO_IOS_AGENT=<path>` uses an agent built elsewhere.

**`simctl addmedia did not finish within N s: is macOS asking whether the simulator may read a
folder?`**
macOS is probably showing a permission dialog. Accept it on the Mac and run again.

## Web

**`Chrome is not installed where presto looks for it: set PRESTO_CHROME to its path`**
Install Chrome (or Chromium), or set `PRESTO_CHROME`. `presto devices --platform web` shows the one
it found. Firefox needs `PRESTO_FIREFOX` the same way.

**`no browser at <path> (--device is chrome, firefox, safari, a browser's path, or ws://... to
attach)`**
The `--device` value is not a browser presto can start. Use one of those forms.

**`Chrome did not open its debugging port within 30 s` / `Chrome exited before it listened`**
Chrome started and then stopped, or hung. Try `--headed` to watch it start, and run the Chrome
that `presto devices --platform web` names by hand to see its own error.

**`could not start safaridriver at <path> (macOS only; sudo safaridriver --enable once)`**
Safari is driven through `safaridriver`, which exists on macOS only and must be enabled once:

```sh
sudo safaridriver --enable
```

`PRESTO_SAFARIDRIVER` names another `safaridriver`. safaridriver drives one session at a time.

**`a recording on the web needs ffmpeg on the PATH`**
Install ffmpeg to use `startRecording` or `--video` on the web.

**`--app-file installs an app on a phone; on the web a flow's url: is its app`**
`--app-file` does not apply to `--platform web`.

## Flows and runs

**`` `name` is not a command presto knows ``**
The flow uses a command presto does not have (for example Maestro's AI commands), or has a typo.
`presto lint` finds these without a device. See
[maestro-compatibility.md](maestro-compatibility.md).

**`give flow files or folders to run`, `<path> does not exist`, `no flows to run (check the paths and tags)`**
`presto test` needs at least one path, every path must exist, and the tags and `config.yaml` must
leave at least one flow.

**`the flow needs a header (appId: ...) and --- before its commands`**
A flow file is a header, a line `---`, then the commands. On the web the header is `url:`.

**`-e takes KEY=VALUE, not ...`** and `--env-file <file>: ...`
Fix the option's value or the file's lines.

**Elements are not found**
A command waits up to 17 s for its element (`--find-timeout MS` changes it). Run
`presto hierarchy` (or `presto look` in a session) to see what presto sees: the text, ids and
bounds it can match. A text selector is a regular expression over the whole text, so `Total`
does not match `Total: $5`; use `Total.*`.

**The run printed `Debug output: <folder>`**
Failure details and screenshots are there (default `~/.presto/tests/<time>`; `--debug-output`
changes it).

## Sessions

**`no session is running: presto session start --app <appId> first`**
There is no session, or its state file in the system temp folder is gone.

**`a session is already running: presto session stop first`**
Stop it, or remove the file named by `PRESTO_SESSION_FILE` (default `presto-session.json` in the
temp folder) if the session process is gone.

**`the session did not start (...)` / `the session did not start within 60 s`**
The session process printed its error to `presto-session.log` beside the state file; the message
quotes it.

## Stuck adb calls

Every `adb` call `presto` makes is bounded to 10 minutes. A call that has not finished by then
is killed, and the error names the `adb` command and the limit. If you see it, restart the adb
server (`adb kill-server`) and check the device is still connected.

## Updating

**`the download does not match its checksum ...: not installed`**
The archive and its `.sha256` do not agree; presto installed nothing. Try again, or install from
the releases page.

**`release X has no download for <target>` / `no release is made for <os> on <arch>`**
Releases exist for Linux x86_64, macOS arm64 and Windows x86_64 only.
