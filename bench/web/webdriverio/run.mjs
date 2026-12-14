// Tester Army's web benchmark with WebdriverIO, written the way a WebdriverIO user writes it:
// the installed Chrome (headless, a 1280 x 800 window, as every tool here runs) through
// chromedriver (WebdriverIO downloads the one for that Chrome), an explicit wait on each element.
//
//   node run.mjs <flow>.yaml    scenarios.mjs's port of bench/web-flows/<flow>.yaml
//   node run.mjs --version
import { remote } from 'webdriverio';
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { SCENARIOS } from './scenarios.mjs';
import { phone } from '../phone.mjs';

const arg = process.argv[2] ?? '';
if (arg === '--version') {
  const v = JSON.parse(readFileSync(new URL('./node_modules/webdriverio/package.json', import.meta.url), 'utf8')).version;
  console.log(`webdriverio ${v}`);
  process.exit(0);
}
const name = basename(arg).replace(/\.ya?ml$/, '');
const scenario = SCENARIOS[name];
if (!scenario) {
  console.error(`no WebdriverIO test of ${name}`);
  process.exit(2);
}
const BASE = process.env.PRESTO_BENCH_WEB_URL ?? 'http://127.0.0.1:4280';
const chromeOptions = { args: ['--headless=new', '--window-size=1280,800'] };
if (process.env.PRESTO_CHROME) chromeOptions.binary = process.env.PRESTO_CHROME;
// A phone (PRESTO_BENCH_EMULATE): chromedriver's mobileEmulation, with the shared values.
const p = phone();
if (p) chromeOptions.mobileEmulation = { deviceMetrics: { width: p.width, height: p.height, pixelRatio: p.scale, touch: true }, userAgent: p.userAgent };
// A new session's profile is a fresh one: clearState. A page's dialogs are left for the test's
// alert waits to answer, as every tool here does.
const browser = await remote({
  logLevel: 'error',
  capabilities: { browserName: 'chrome', unhandledPromptBehavior: 'ignore', 'goog:chromeOptions': chromeOptions },
});
let failed = false;
try {
  // On GitHub's Windows runners the first navigation of a new session now and then never starts
  // (the page stays Chrome's data:, start page): it is asked for again. Its time is WebdriverIO's.
  // (The page it opens is the top-level browsing context `browser.url` answers with: where a
  // flow reaches into frames.)
  const open = async (slug) => {
    const url = `${BASE}/e/${slug}`;
    const page = await browser.url(url);
    if (!(await browser.getUrl()).startsWith(BASE)) return browser.url(url);
    return page;
  };
  await scenario(browser, open);
  console.log(`${name}: passed`);
} catch (e) {
  failed = true;
  console.error(`${name}: FAILED\n${e?.message ?? e}`);
  // Where it was: the page's address, title and opening text.
  try {
    const url = await browser.getUrl();
    const title = await browser.getTitle();
    const body = await browser.execute(() => (document.body ? document.body.innerText.slice(0, 300) : '(no body)'));
    console.error(`at ${url} (${title}): ${JSON.stringify(body)}`);
  } catch (e2) {
    console.error(`page not readable: ${e2?.message ?? e2}`);
  }
} finally {
  await browser.deleteSession();
}
process.exit(failed ? 1 : 0);
