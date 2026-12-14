// Vibium's ports of bench/web-flows, step for step with each flow: one function per flow, given
// the page and `open(slug)`, which opens the scenario (the flow's launchApp). Only the flows
// ported so far are here: the experiment is whether Vibium runs these flows at all (a first check
// of three), and what it costs.

const TIMEOUT = 17000;
// An XPath string literal of t: XPath 1 has no escapes, so a text with both quotes is a concat().
const q = (t) => (!t.includes('"') ? `"${t}"` : !t.includes("'") ? `'${t}'` : `concat(${t.split('"').map((p) => `"${p}"`).join(`, '"', `)})`);
// The innermost element whose whole text is t, as every tool here reads a page's text: Vibium's own
// text selector matches text it contains, and "Tap me" is in a flow's instructions too.
const named = (t) => ({ xpath: `//*[normalize-space(.)=${q(t)}][not(*[normalize-space(.)=${q(t)}])]` });
// A visible element, waited for.
const visible = async (page, selector) => {
  const el = page.find(selector, { timeout: TIMEOUT });
  await el.waitUntil('visible', { timeout: TIMEOUT });
  return el;
};

export const SCENARIOS = {
  async login_form(page, open) {
    await open('login-form');
    await (await visible(page, { placeholder: 'Email' })).fill('tester@tester.army');
    await (await visible(page, { placeholder: 'Password' })).fill('benchmark123');
    await (await visible(page, named('Log in'))).click();
    await visible(page, named('Logged in successfully'));
    await (await visible(page, named('Log out'))).click();
    await visible(page, named('Log in'));
  },

  async price_sorting(page, open) {
    await open('price-sorting');
    for (const name of ['Trail Backpack 24L', 'Steel Water Bottle', 'Merino Hiking Socks', 'Camp Lantern', 'Titanium Mug', '$120.00', '$49.00']) {
      await visible(page, named(name));
    }
  },

  async stale_dom(page, open) {
    await open('stale-dom');
    await visible(page, named('Progress: 0 / 3'));
    for (const n of [1, 2]) {
      await (await visible(page, named('Tap me'))).click();
      await visible(page, named(`Progress: ${n} / 3`));
    }
    await (await visible(page, named('Tap me'))).click();
    await visible(page, named('Target clicked 3 times'));
    if ((await page.findAll(named('Tap me'))).length) throw new Error('Tap me is still there');
  },
};
