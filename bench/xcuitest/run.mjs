// The iOS benchmark's scenarios as raw XCUITest tests: Apple's own UI-testing framework, written as the Swift
// UI tests Xcode's documentation shows (Tests/), one test per scenario, run the way a developer runs one from a
// shell: `xcodebuild test-without-building -only-testing:<bundle>/<class>/<test>` against a simulator. The
// project is built once, before the runs (`xcodegen generate` and `xcodebuild build-for-testing`); a run is
// xcodebuild's own process, which starts the test runner, drives the app and ends.
//
//   node run.mjs <scenario>.yaml    the scenario, on PRESTO_BENCH_DEVICE (the booted simulator's UDID); run
//                                   from app/, the Speedrun Bench app's, from tam/, Tester Army's mobile
//                                   benchmark's, else iOS's Settings
//   node run.mjs --version
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';

const arg = process.argv[2] ?? '';
if (arg === '--version') {
  const v = spawnSync('xcodebuild', ['-version'], { encoding: 'utf8' }).stdout?.split('\n')[0] ?? 'xcodebuild';
  console.log(`xcuitest (${v.trim()})`);
  process.exit(0);
}

const name = basename(arg).replace(/\.ya?ml$/, '');
const suite = ['app', 'tam'].includes(basename(process.cwd())) ? basename(process.cwd()) : '';
// A suite's tests are in a class of its own, named test_<scenario>.
const klass = { app: 'AppTests', tam: 'TamTests' }[suite] ?? 'SettingsTests';
const device = process.env.PRESTO_BENCH_DEVICE ?? 'booted';
const here = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const run = spawnSync(
  'xcodebuild',
  ['test-without-building', '-project', `${here}XCUIBench.xcodeproj`, '-scheme', 'XCUIBenchTests', '-destination', `id=${device}`,
   `-only-testing:XCUIBenchTests/${klass}/test_${name}`, '-quiet'],
  { encoding: 'utf8' },
);
const out = `${run.stdout ?? ''}${run.stderr ?? ''}`;
if (run.status === 0 && !/error:|\*\* TEST FAILED/.test(out)) {
  console.log(`${name}: passed`);
  process.exit(0);
}
console.error(`${name}: FAILED`);
console.error(out.split('\n').filter((l) => /error:|failed|not visible|not found/.test(l)).slice(0, 20).join('\n') || out.slice(0, 1500));
process.exit(1);
