// Tester Army's web benchmark with Vibium (the JavaScript client of VibiumDev/vibium), written the
// way a Vibium user writes it: the installed Chrome (headless, a 1280 x 800 window, as every tool
// here runs) started by Vibium's own binary over WebDriver BiDi, each element found by CSS or by
// the accessible name a person reads it by.
//
//   node run.mjs <flow>.yaml    scenarios.mjs's port of bench/web-flows/<flow>.yaml
//   node run.mjs --version
import { browser as vibium } from 'vibium';
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { SCENARIOS } from './scenarios.mjs';

const arg = process.argv[2] ?? '';
if (arg === '--version') {
  const v = JSON.parse(readFileSync(new URL('./node_modules/vibium/package.json', import.meta.url), 'utf8')).version;
  console.log(`vibium ${v}`);
  process.exit(0);
}
const name = basename(arg).replace(/\.ya?ml$/, '');
const scenario = SCENARIOS[name];
if (!scenario) {
  console.error(`no Vibium test of ${name}`);
  process.exit(2);
}
const BASE = process.env.PRESTO_BENCH_WEB_URL ?? 'http://127.0.0.1:4280';
// Vibium's binary says why it fails to start on its stderr, which the client forwards on request.
process.env.VIBIUM_STDERR ??= '1';
let bro;
let failed = false;
try {
  bro = await vibium.start({
    headless: true,
    // Vibium's own Chrome for Testing and its chromedriver, installed together by `npm ci` (it
    // drives Chrome through that chromedriver, so a Chrome of ours would not pair with it).
    args: ['--window-size=1280,800'],
  });
  const page = await bro.page();
  // On GitHub's Windows runners the first navigation of a new session now and then never starts
  // (the page stays Chrome's start page): it is asked for again. Its time is Vibium's.
  const open = async (slug) => {
    const url = `${BASE}/e/${slug}`;
    await page.go(url);
    if (!(await page.url()).startsWith(BASE)) await page.go(url);
  };
  await scenario(page, open, bro);
  console.log(`${name}: passed`);
} catch (e) {
  failed = true;
  console.error(`${name}: FAILED\n${e?.message ?? e}`);
} finally {
  await bro?.stop();
}
process.exit(failed ? 1 : 0);
