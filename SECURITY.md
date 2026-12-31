# Security policy

## Reporting a vulnerability

Please report a vulnerability privately, not in a public issue or pull request.

Use GitHub's private vulnerability reporting: open the repository's **Security** tab and choose
**Report a vulnerability** (<https://github.com/marksmayo/presto/security/advisories/new>).
Include the presto version (`presto --version`), your platform, and the steps or flow that show
the problem.

We aim to acknowledge a report within a few days and to say what we plan to do about it soon
after. This is a small project, so these are goals, not guarantees.

## Supported versions

Only the latest release receives security fixes. `presto update` installs it.

## What is in scope

- The `presto` command-line tool and the code it embeds (the Android and iOS agents, the web
  scripts it runs in pages, the JavaScript prelude).
- `install.sh` and the release workflow that builds the archives `install.sh` and
  `presto update` download.

Out of scope: the benchmark harness under `bench/` and the third-party tools it measures, and
vulnerabilities in a browser, Android, iOS or adb themselves.

## What presto trusts, and what it exposes

This describes what the code does today. It is not a promise that nothing else can go wrong.

**Flow files are code you run.** A flow can run JavaScript (`runScript`, `evalScript`,
`${...}` expressions, `assertTrue`, `when:`) on an embedded QuickJS engine, can `require()`
script files by path, and can use `http`, which sends requests by running `curl` on your
machine to whatever address the script gives. The `output`, environment variables and
`maestro` globals are visible to scripts. Treat a flow from someone else as you would a shell
script: read it before you run it. The JavaScript engine is not a security sandbox.

**MCP and `presto do` run host code for whoever can call them.** `presto mcp --allow-control`
(the MCP `run` tool, which is off unless that flag is given) and `presto do` (through a session) take flow commands as YAML text and run them with the
same runner as a flow file. That includes `runShell` (a shell command on your machine),
`runScript` and `evalScript` (JavaScript that can `require()` files and call `http`), `runFlow`
paths, and `http`. There is no allow-list and no confirmation. Whoever can send a request to
the MCP server, or run `presto do` against your session, can run commands as you.

The threat model is prompt injection, a prompt-injected agent: an AI agent connected to `presto mcp` reads text
from a screen it drives (a web page, an app, a message), that text contains instructions, and
the agent passes a `runShell` or `http` command to `run`. presto cannot tell that command from
one you meant. The MCP server speaks over stdin and stdout only and opens no network port, so
the MCP client you connect is the trust boundary: connect only clients you trust, and treat the
agent as able to run anything you could run in a terminal.

To reduce the risk:

- Run `presto mcp` and the agent inside a sandbox: a container or a virtual machine, as a
  user with no access to your keys, tokens or home folder, and with only the device or browser
  it needs.
- Restrict the client: turn off or require approval for the tool calls that reach `run`, and
  do not let it drive apps that show untrusted text with no one watching. The `open`, `tap` and
  `type` tools run no host code; `save` writes a file wherever it is told to.
- Review the flows the agent writes (`presto session log`, `presto session save`) before you
  run them again outside the sandbox.
- Keep the session file (`presto-session.json`) private, and do not run `presto session start`
  on a machine shared with users you do not trust.

**The Android agent.** `presto` pushes a small agent to the device and starts it with `adb`.
The agent listens on the device's loopback address (`127.0.0.1`) only, and `presto` reaches it
through an `adb forward` port on your machine's loopback. The agent requires a token in the
first frame it receives (within 60 seconds of a connection) and compares it in constant time. The token is
128 bits from the operating system's random source (`/dev/urandom` on Unix, `BCryptGenRandom`
on Windows), new for each start, and only if that source fails is it mixed from the standard
library's per-process hash seed, the clock and the process id. The Android agent makes its own (from `SecureRandom`) and tells `presto` on its ready line, so the
token is never in a command line that `ps` could show. The iOS agent and the session
server get their tokens the same way as `presto` makes them. The token stops a program that merely finds the port; it is
not a defence against a hostile program running as you on the same machine or on the device. Anyone who can use your `adb` can already do more than this agent
allows.

**The web backends.** For web flows, presto starts a browser (Chrome or Firefox with a remote
debugging port the system picks, `--remote-debugging-port=0`) or `safaridriver`, and connects
to it on `127.0.0.1` (Chrome DevTools, WebDriver BiDi, WebDriver classic). Those ports accept
connections from other programs on the same machine for as long as the browser runs. Do not
run presto on a shared machine with users you do not trust.

**Sessions.** `presto session start` keeps a device connected and listens on `127.0.0.1`;
the other session commands authenticate with a token kept in a session file in the system
temporary folder (`presto-session.json`, or the path in `PRESTO_SESSION_FILE`). On Linux and
macOS the file is made for its owner only (mode 0600), and an older file or link at that path
is removed first, so nothing is written through a link someone else planted. Browser profile
folders and the update folder in the temporary folder are made owner-only (0700) the same way.

**Updates.** `presto update` and `install.sh` download the release archive over HTTPS from
GitHub and check it against the SHA-256 checksum published beside it in the same release, then
replace or install the binary. `install.sh` reaches the release server over HTTPS with TLS 1.2
or later only. That detects a corrupted or truncated download. It does not
protect against a compromised release, because the archive and its checksum come from the same
place, and neither tool checks a signature. The release files are not signed with a platform
certificate. They do carry GitHub build-provenance attestations and a CycloneDX SBOM; to check
them yourself see "Verifying a release" in `docs/release.md` (`gh attestation verify`).

## What we do not do

presto sends no telemetry. The only network requests presto itself makes are `presto update`'s
(the GitHub releases API and the release download) and a script's `http`, both by running `curl`.
