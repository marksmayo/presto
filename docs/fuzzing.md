# Fuzzing

The code that reads bytes it does not control is fuzzed with [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html)
(libFuzzer). The goal is that malformed input gives an error, never a panic, an out-of-memory
abort or a hang. A crash the fuzzer finds is a bug to fix.

| Target | Reads |
|---|---|
| `flow_yaml` | a flow file (`flow::parse_flow`) |
| `js_expressions` | `${...}`, conditions and scripts on QuickJS (memory and time bounded; `http` and `require` skipped) |
| `websocket_frames` | frames from a browser's DevTools socket |
| `http_response` | safaridriver's HTTP replies |
| `adb_wire_reply` | the adb server's status word and counted replies |
| `agent_frames` | frames from the Android agent (a length, then JSON) |
| `agent_ready_line` | the agent's ready line: its token and display |
| `mcp_requests` | JSON-RPC messages to `presto mcp` (`run` is only asked of a server that refuses it) |

The targets are in `fuzz/`, a crate of its own: it is excluded from the repo's workspace, so
`cargo build --workspace`, coverage and the install-size budget never build it. The harness of
a target that needs no private code is in `fuzz/harness/` and is also run on the seeds by
`crates/presto/tests/fuzz_seeds.rs`. A few entry points
that are private are exposed to it in `fuzzing` modules that exist only under `--cfg fuzzing`,
which cargo-fuzz sets.

## Run it

It needs a nightly Rust and `cargo install cargo-fuzz`.

```sh
cargo +nightly fuzz run flow_yaml fuzz/corpus/flow_yaml fuzz/seeds/flow_yaml -- -max_total_time=60 -timeout=20
```

`fuzz/seeds/<target>` holds the checked-in seed inputs (valid and tricky ones); the fuzzer writes
what it finds to `fuzz/corpus/<target>`, which is not committed. A crash is saved under
`fuzz/artifacts/<target>/`: rerun it with `cargo +nightly fuzz run <target> <that file>`, fix the
bug test-first, and add a small input that triggered it to `fuzz/seeds/<target>`.

## In CI

`.github/workflows/fuzz.yml` runs each target for five minutes every Sunday, and by hand
(`workflow_dispatch`, with the seconds per target as an input). It also runs for a minute a target on
a pull request that touches a parser or `fuzz/`. It is not a required check. A crashing input is uploaded as the `fuzz-crash-<target>` artifact.
