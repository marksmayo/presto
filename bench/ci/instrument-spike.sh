#!/usr/bin/env bash
# SPIKE: builds the agent twice from the same sources (a dex jar for app_process, as now, and a
# minimal APK holding an Instrumentation that runs the same Server) and measures both on the
# running emulator: start time, resident memory idle and while it serves, PSS.
set -euo pipefail
cd "$(dirname "$0")/../.."
SDK="${ANDROID_HOME:-$ANDROID_SDK_ROOT}"
PLATFORM=$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
ANDROID_JAR="$PLATFORM/android.jar"
OUT=target/spike; rm -rf "$OUT"; mkdir -p "$OUT/classes"
javac -g:none -source 8 -target 8 -cp "$ANDROID_JAR" -d "$OUT/classes" agent/android/src/dev/presto/agent/*.java agent/android/spike/Instr.java 2>&1 | grep -v "^warning\|^Note" || true
(cd "$OUT/classes" && jar cf ../classes.jar .)
"$BT/d8" --release --min-api 26 --lib "$ANDROID_JAR" --output "$OUT/jar.zip" "$OUT/classes.jar"
mkdir -p "$OUT/dex"; "$BT/d8" --release --min-api 26 --lib "$ANDROID_JAR" --output "$OUT/dex" "$OUT/classes.jar"
cp "$OUT/jar.zip" "$OUT/agent.jar"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$ANDROID_JAR" --manifest agent/android/spike/AndroidManifest.xml
cp "$OUT/base.apk" "$OUT/spike-unsigned.apk"
(cd "$OUT/dex" && zip -q -j ../spike-unsigned.apk classes.dex)
"$BT/zipalign" -f 4 "$OUT/spike-unsigned.apk" "$OUT/spike-aligned.apk"
keytool -genkeypair -keystore "$OUT/k.jks" -storepass password -keypass password -alias k -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=spike" >/dev/null 2>&1
"$BT/apksigner" sign --ks "$OUT/k.jks" --ks-pass pass:password --out "$OUT/spike.apk" "$OUT/spike-aligned.apk"
ls -l "$OUT/agent.jar" "$OUT/spike.apk"
adb install -r "$OUT/spike.apk"
adb push "$OUT/agent.jar" /data/local/tmp/spike-agent.jar
python3 bench/ci/instrument-spike.py
