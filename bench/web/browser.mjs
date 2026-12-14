// The browser a web field drives, and how each code tool launches it: Chrome (the default) or
// Firefox, by PRESTO_BENCH_WEB_BROWSER (the harness sets it for a Firefox field). Chrome's
// launches are the ones each run.mjs had before Firefox; FIREFOX.md says why Firefox's are these.
// Each function takes the environment, so browser.test.mjs checks them without a browser.
//
//   PRESTO_CHROME     the Chrome every tool drives (Chrome for Testing, pinned in CI)
//   PRESTO_FIREFOX    the Firefox every tool that can drives (a pinned release in CI)
//   PRESTO_GECKODRIVER  Selenium's geckodriver (pinned in CI; else Selenium Manager finds one)
//   PRESTO_BENCH_PLAYWRIGHT_FIREFOX=stock  Playwright on PRESTO_FIREFOX over WebDriver BiDi (its
//     moz-firefox channel) in place of its own Firefox build

const SIZE = { width: 1280, height: 800 };

export function browserName(env = process.env) {
  const b = (env.PRESTO_BENCH_WEB_BROWSER || 'chrome').toLowerCase();
  if (b !== 'chrome' && b !== 'firefox' && b !== 'safari') throw new Error(`PRESTO_BENCH_WEB_BROWSER is ${b}: chrome, firefox or safari`);
  return b;
}

export const isFirefox = (env = process.env) => browserName(env) === 'firefox';
export const isSafari = (env = process.env) => browserName(env) === 'safari';

// Selenium's wheel action: chromedriver's phone emulation refuses it, and safaridriver accepts it
// and scrolls nothing. There the box is scrolled by script, as Selenium users do.
export const scrollsByScript = (env = process.env) => Boolean(env.PRESTO_BENCH_EMULATE) || isSafari(env);

// Selenium in Safari (safaridriver, the runner image's Safari, desktop only): a window sized so
// that the page is 1280 x 800 as every tool's is. Safari opens a window of its own size with
// toolbars, so the page is smaller than the window: it is asked for the window that makes up
// the difference (the window's size and the page's, as they are).
export function safariWindowFor(window, page) {
  return { width: SIZE.width + (window.width - page.width), height: SIZE.height + (window.height - page.height), x: 0, y: 0 };
}

// Playwright: the BrowserType to launch (chromium or firefox) and its launch options. Firefox is
// Playwright's own build (Juggler, `playwright install firefox`), the way its users run Firefox;
// the pinned release every other tool drives (over WebDriver BiDi, its moz-firefox channel) only
// when asked for.
export function playwrightLaunch(env = process.env) {
  if (!isFirefox(env)) {
    return { type: 'chromium', options: { channel: env.PRESTO_CHROME ? undefined : 'chrome', executablePath: env.PRESTO_CHROME || undefined, headless: true } };
  }
  if (env.PRESTO_BENCH_PLAYWRIGHT_FIREFOX === 'stock') {
    return { type: 'firefox', options: { channel: 'moz-firefox', executablePath: env.PRESTO_FIREFOX || undefined, headless: true } };
  }
  return { type: 'firefox', options: { headless: true } };
}

// Puppeteer: its launch options. Firefox over WebDriver BiDi, the stock release.
export function puppeteerLaunch(env = process.env) {
  if (!isFirefox(env)) {
    return {
      ...(env.PRESTO_CHROME ? { executablePath: env.PRESTO_CHROME } : { channel: 'chrome' }),
      headless: true,
      defaultViewport: SIZE,
      args: [`--window-size=${SIZE.width},${SIZE.height}`],
    };
  }
  return {
    browser: 'firefox',
    ...(env.PRESTO_FIREFOX ? { executablePath: env.PRESTO_FIREFOX } : {}),
    headless: true,
    defaultViewport: SIZE,
    args: [`--width=${SIZE.width}`, `--height=${SIZE.height}`],
  };
}

// Selenium in Firefox (geckodriver): the browser's arguments and preferences, its binary, and the
// viewport to set over BiDi once the session is open: headless Firefox's 1280 x 800 window has a
// 1280 x 715 page, so the page is made 1280 x 800 as every tool's is, or a phone's with its
// scale (geckodriver has no mobile emulation). A phone's user agent is Firefox's own override
// preference.
export function seleniumFirefox(phone, env = process.env) {
  return {
    args: ['-headless', `--width=${SIZE.width}`, `--height=${SIZE.height}`],
    prefs: phone ? { 'general.useragent.override': phone.userAgent } : {},
    binary: env.PRESTO_FIREFOX || null,
    geckodriver: env.PRESTO_GECKODRIVER || null,
    viewport: phone ? { width: phone.width, height: phone.height, devicePixelRatio: phone.scale } : { ...SIZE, devicePixelRatio: undefined },
  };
}

// Cypress: its --browser (a name, or the path of the binary to drive).
export function cypressBrowser(env = process.env) {
  return isFirefox(env) ? env.PRESTO_FIREFOX || 'firefox' : env.PRESTO_CHROME || 'chrome';
}

// e2e's web engine: in Chrome it attaches over CDP to the Chrome run.mjs starts; in Firefox
// (which has no CDP) it launches Playwright's Firefox itself (`browser: 'firefox'`).
export function e2eAttaches(env = process.env) {
  return !isFirefox(env);
}
