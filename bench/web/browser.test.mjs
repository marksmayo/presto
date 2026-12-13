// browser.mjs's launches, without a browser: node --test bench/web/browser.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { browserName, cypressBrowser, e2eAttaches, isSafari, scrollsByScript, playwrightLaunch, puppeteerLaunch, safariWindowFor, seleniumFirefox } from './browser.mjs';

const chrome = { PRESTO_CHROME: '/cft/chrome' };
const firefox = { PRESTO_BENCH_WEB_BROWSER: 'firefox', PRESTO_FIREFOX: '/ff/firefox', PRESTO_GECKODRIVER: '/gd/geckodriver' };
const pixel7 = { width: 412, height: 839, scale: 2.625, userAgent: 'UA' };

test('Chrome unless Firefox is named, and nothing else', () => {
  assert.equal(browserName({}), 'chrome');
  assert.equal(browserName({ PRESTO_BENCH_WEB_BROWSER: 'Firefox' }), 'firefox');
  assert.equal(browserName({ PRESTO_BENCH_WEB_BROWSER: 'Safari' }), 'safari');
  assert.throws(() => browserName({ PRESTO_BENCH_WEB_BROWSER: 'opera' }), /chrome, firefox or safari/);
});

test("Chrome's launches are the ones there were", () => {
  assert.deepEqual(playwrightLaunch(chrome), { type: 'chromium', options: { channel: undefined, executablePath: '/cft/chrome', headless: true } });
  assert.deepEqual(playwrightLaunch({}), { type: 'chromium', options: { channel: 'chrome', executablePath: undefined, headless: true } });
  assert.deepEqual(puppeteerLaunch(chrome), { executablePath: '/cft/chrome', headless: true, defaultViewport: { width: 1280, height: 800 }, args: ['--window-size=1280,800'] });
  assert.deepEqual(puppeteerLaunch({}).channel, 'chrome');
  assert.equal(cypressBrowser(chrome), '/cft/chrome');
  assert.equal(cypressBrowser({}), 'chrome');
  assert.equal(e2eAttaches(chrome), true);
});

test("Firefox's: the pinned release for every tool that can drive it; Playwright its own build", () => {
  // Playwright on its own Firefox build (`playwright install firefox`), the way its users run
  // Firefox; the pinned release over WebDriver BiDi (its moz-firefox channel) only when asked for.
  assert.deepEqual(playwrightLaunch(firefox), { type: 'firefox', options: { headless: true } });
  assert.deepEqual(playwrightLaunch({ ...firefox, PRESTO_BENCH_PLAYWRIGHT_FIREFOX: 'stock' }), {
    type: 'firefox',
    options: { channel: 'moz-firefox', executablePath: '/ff/firefox', headless: true },
  });
  assert.deepEqual(puppeteerLaunch(firefox), {
    browser: 'firefox',
    executablePath: '/ff/firefox',
    headless: true,
    defaultViewport: { width: 1280, height: 800 },
    args: ['--width=1280', '--height=800'],
  });
  assert.equal(cypressBrowser(firefox), '/ff/firefox');
  assert.equal(cypressBrowser({ PRESTO_BENCH_WEB_BROWSER: 'firefox' }), 'firefox');
  assert.equal(e2eAttaches(firefox), false);
});

test("Selenium's Firefox: a desktop window, or a phone's viewport, scale and user agent", () => {
  assert.deepEqual(seleniumFirefox(null, firefox), {
    args: ['-headless', '--width=1280', '--height=800'],
    prefs: {},
    binary: '/ff/firefox',
    geckodriver: '/gd/geckodriver',
    viewport: { width: 1280, height: 800, devicePixelRatio: undefined },
  });
  const p = seleniumFirefox(pixel7, { PRESTO_BENCH_WEB_BROWSER: 'firefox' });
  assert.deepEqual(p.prefs, { 'general.useragent.override': 'UA' });
  assert.deepEqual(p.viewport, { width: 412, height: 839, devicePixelRatio: 2.625 });
  assert.equal(p.binary, null);
  assert.equal(p.geckodriver, null);
});

test("Safari: its window is made as tall as it takes for the page to be 1280 x 800", () => {
  assert.equal(isSafari({ PRESTO_BENCH_WEB_BROWSER: 'safari' }), true);
  assert.equal(isSafari({}), false);
  // The window as it opens, and the page inside it (the toolbar takes the difference).
  assert.deepEqual(safariWindowFor({ width: 1100, height: 700 }, { width: 1100, height: 610 }), { width: 1280, height: 890, x: 0, y: 0 });
  // A page already the size wanted leaves the window as it is.
  assert.deepEqual(safariWindowFor({ width: 1280, height: 800 }, { width: 1280, height: 800 }), { width: 1280, height: 800, x: 0, y: 0 });
});

test("Selenium scrolls a box by script where its wheel action does nothing or is refused", () => {
  // chromedriver's phone emulation refuses the wheel action; safaridriver accepts it and scrolls
  // nothing (infinite_scroll and virtualized_table timed out on every run).
  assert.equal(scrollsByScript({}), false);
  assert.equal(scrollsByScript({ PRESTO_BENCH_EMULATE: 'pixel-7' }), true);
  assert.equal(scrollsByScript({ PRESTO_BENCH_WEB_BROWSER: 'safari' }), true);
  assert.equal(scrollsByScript({ PRESTO_BENCH_WEB_BROWSER: 'firefox' }), false);
});
