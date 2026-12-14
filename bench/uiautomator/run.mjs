// The Android benchmark's scenarios as raw UiAutomator tests: Google's own UI-automation library,
// written as the Kotlin instrumentation tests Android's documentation shows (apk/), one test per
// scenario, run the way a developer runs one from a shell: `adb shell am instrument -w -e class
// <class>#<test> <test package>/<runner>`. The APKs are installed once, on the device, before the
// runs; a run is the instrumentation's own process, which starts the app, drives it and ends.
//
//   node run.mjs <scenario>.yaml    the scenario, on PRESTO_BENCH_DEVICE (emulator-5554); run
//                                   from app/, the Speedrun Bench app's, from tam/, Tester Army's
//                                   mobile benchmark's, else Android's Settings
//   node run.mjs --version
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';

const arg = process.argv[2] ?? '';
if (arg === '--version') {
  const build = readFileSync(new URL('./apk/build.gradle.kts', import.meta.url), 'utf8');
  const v = build.match(/androidx\.test\.uiautomator:uiautomator:([\d.]+)/)?.[1] ?? 'unknown';
  console.log(`uiautomator ${v}`);
  process.exit(0);
}

const name = basename(arg).replace(/\.ya?ml$/, '');
const suite = ['app', 'tam'].includes(basename(process.cwd())) ? basename(process.cwd()) : '';
// A suite's tests are in a class of its own, named by the scenario.
const klass = { app: 'AppScenarios', tam: 'TamScenarios' }[suite] ?? 'Scenarios';
const test = name;
const device = process.env.PRESTO_BENCH_DEVICE ?? 'emulator-5554';
const PACKAGE = 'dev.presto.uia';

// photo_picker's receipt, newest in the gallery: pushed to the device and shown to its media scanner
// (the host side of that scenario, as an adb script would do it).
// The Speedrun app's device flow pushes its photo to the gallery the same way.
if (suite === 'app' && name === 'device') {
  const photo = process.env.PRESTO_BENCH_APP_FLOWS ? `${process.env.PRESTO_BENCH_APP_FLOWS}/media/photo.png` : null;
  if (photo) {
    const file = `photo-${Date.now()}.png`;
    spawnSync('adb', ['-s', device, 'push', photo, `/sdcard/Pictures/${file}`]);
    spawnSync('adb', ['-s', device, 'shell', 'am', 'broadcast', '-a', 'android.intent.action.MEDIA_SCANNER_SCAN_FILE', '-d', `file:///sdcard/Pictures/${file}`]);
  }
}
if (suite === 'tam' && name === 'photo_picker') {
  const photo = fileURLToPath(new URL('../tam-flows/media/receipt.png', import.meta.url));
  const file = `receipt-${Date.now()}.png`;
  spawnSync('adb', ['-s', device, 'push', photo, `/sdcard/Pictures/${file}`]);
  spawnSync('adb', ['-s', device, 'shell', 'am', 'broadcast', '-a', 'android.intent.action.MEDIA_SCANNER_SCAN_FILE', '-d', `file:///sdcard/Pictures/${file}`]);
}

const run = spawnSync(
  'adb',
  ['-s', device, 'shell', 'am', 'instrument', '-w', '-r', '-e', 'class', `${PACKAGE}.${klass}#${test}`, `${PACKAGE}.test/androidx.test.runner.AndroidJUnitRunner`],
  { encoding: 'utf8' },
);
const out = `${run.stdout ?? ''}${run.stderr ?? ''}`;
// A passing run ends "OK (1 test)"; a failing one has the assertion's message in the stream.
if (run.status === 0 && /^OK \(1 test\)/m.test(out)) {
  console.log(`${name}: passed`);
  process.exit(0);
}
console.error(`${name}: FAILED`);
console.error(out.split('\n').filter((l) => /INSTRUMENTATION_|Error|error|Exception|not found|did not|^\s+at /.test(l)).slice(0, 20).join('\n') || out.slice(0, 1500));
process.exit(1);
