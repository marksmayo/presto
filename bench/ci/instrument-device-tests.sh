#!/bin/bash
# The agent's device tests against the booted emulator; the exit code is the tests'.
export PRESTO_DEVICE=emulator-5554
adb devices
cargo test -p presto --test device_agent --no-fail-fast -- --test-threads=1 dropping_the_agent an_agent_starts 2>&1 | tee device-tests.log
exit "${PIPESTATUS[0]}"
