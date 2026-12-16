#!/bin/bash
# TEMPORARY: where the agent's start time goes, instrumentation against app_process, on one emulator.
APK=$(ls -t target/release/build/presto-*/out/presto-agent.apk | head -1)
adb push "$APK" /data/local/tmp/presto-agent-x.apk >/dev/null
adb shell pm uninstall dev.presto.agent >/dev/null 2>&1
adb shell pm install -t -g /data/local/tmp/presto-agent-x.apk
adb shell 'pm list packages --show-versioncode dev.presto.agent'
for i in 1 2 3 4 5 6 7 8; do
  echo "--- run $i"
  adb shell '
    now() { date +%s%3N; }
    am force-stop dev.presto.agent; sleep 1
    a=$(now); pidof presto-agent >/dev/null; pidof dev.presto.agent >/dev/null; b=$(now)
    v=$(pm list packages --show-versioncode dev.presto.agent); c=$(now)
    s=$(getprop ro.build.version.sdk); d=$(now)
    echo "instrumentation: pidof $((b-a)) ms, pm list $((c-b)) ms, getprop $((d-c)) ms"
    am instrument -w -e port 7999 -e token t --no-hidden-api-checks dev.presto.agent/.Instr | while read l; do
      case "$l" in *listening*) e=$(now); echo "instrumentation: am instrument to listening $((e-d)) ms"; break;; esac
    done
    am force-stop dev.presto.agent; sleep 1
    d=$(now)
    CLASSPATH=/data/local/tmp/presto-agent-x.apk app_process / --nice-name=presto-agent dev.presto.agent.Main 7999 t | while read l; do
      case "$l" in *listening*) e=$(now); echo "app_process: start to listening $((e-d)) ms"; break;; esac
    done
    p=$(pidof presto-agent) && kill $p; sleep 1
  '
done
