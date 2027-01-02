# Exit codes

`presto` exits with one of three codes. They are the same on every platform.

| Code | Meaning |
|---|---|
| `0` | Success: what was asked for was done (every flow passed, the check passed, the command ran). |
| `1` | The command ran, and its answer is "no": a flow failed, a lint problem was found, or a check of `doctor` failed. |
| `2` | presto could not do what was asked: a usage error or an error that stopped the command (the message is printed on standard error as `presto: <message>`). |

## By command

| Command | `0` | `1` | `2` |
|---|---|---|---|
| `test` | every flow passed | at least one flow failed (`<n>/<total> Flows Failed` is printed, with the folder of the debug output) | nothing was run: no paths, a path that does not exist, no flows after the tags are applied, an unsupported option, no device, or another error before or around the run. Or, with several devices, one could not run its flows (the others' results are printed and reported first) |
| `lint` | every flow is valid (`<n> flows OK`) | at least one problem found (each is printed with `✗`) | no paths given, or a path that does not exist |
| `doctor` | every required tool was found (adb or Chrome, or the iOS agent) | one was not found (a `✗` line says which) | the command could not run |
| `devices`, `hierarchy`, `screenshot`, `latency`, `skills`, `mcp` | the command finished | not used | an error (no device, a device that did not answer, a file that could not be written) |
| `update` | already up to date, an update is available (`--check`), or updated | not used | the release could not be fetched, has no download for this machine, or the download does not match its checksum (nothing is installed) |
| `session start`, `session stop`, `session clear`, `session log`, `session save`, `session serve` | done | not used | no session is running, the session did not answer, or another error |
| `look` | the screen was read | the screen could not be read (the error is printed) | no session is running or it did not answer |
| `do` | every command passed | at least one command failed (each is printed with `✓` or `✗`) | no session is running or it did not answer |

Notes:

- `test --continuous` runs the flows again whenever a flow or script changes and does not exit
  on its own: stop it with Ctrl-C. A run that fails in that mode prints its error and keeps
  watching.
- An unknown command, an unknown option or a missing argument prints the problem and exits
  with `2`. `--help` and `--version` print and exit with `0`. A `--platform` other than
  `android`, `ios` or `web` exits with `2`.
- A run ended by SIGINT (Ctrl-C) or SIGTERM exits with the signal's status, `130` or `143` (128
  plus the signal's number), not `0`, `1` or `2`. On Unix presto first kills the browser,
  `safaridriver`, adb shell and screen recording it started; it leaves profile folders (the
  next start removes them), `adb forward` ports and pushed files. On Windows a job object ends
  the processes it started.
- With several devices, `test` runs shards in parallel and gives `1` if any flow in any shard
  failed.
