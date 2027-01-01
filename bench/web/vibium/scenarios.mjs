// Vibium's ports of bench/web-flows, step for step with each flow: one function per flow, given the
// page, `open(slug)` (the flow's launchApp) and the browser. Each step waits for its element,
// visible, as a Vibium script's finds do. A text is read the way every tool here reads it: an
// element whose whole text it is (Vibium's own text selector matches text an element contains, and
// "Tap me" is in a flow's instructions too).

const TIMEOUT = 17000;
// An XPath string literal of t: XPath 1 has no escapes, so a text with both quotes is a concat().
const q = (t) => (!t.includes('"') ? `"${t}"` : !t.includes("'") ? `'${t}'` : `concat(${t.split('"').map((p) => `"${p}"`).join(`, '"', `)})`);
const xp = (x) => ({ xpath: x });
const css = (c) => ({ css: c });
const testid = (id) => css(`[data-testid="${id}"]`);
const text = (t) => xp(`//*[normalize-space(.)=${q(t)}][not(*[normalize-space(.)=${q(t)}])]`);
const containing = (t) => xp(`//*[contains(normalize-space(.),${q(t)})][not(*[contains(normalize-space(.),${q(t)})])]`);
const placeholder = (p) => css(`[placeholder="${p}"]`);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// A JavaScript string literal of t: JSON, but for what can end a script or (before ES2019) a line.
const js = (t) => JSON.stringify(t).replace(/[<>\u2028\u2029]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`);
// A JavaScript expression for the array of elements a selector finds.
export const nodes = (sel) =>
  sel.xpath
    ? `(() => { const r = document.evaluate(${js(sel.xpath)}, document, null, 7, null); return Array.from({ length: r.snapshotLength }, (_, i) => r.snapshotItem(i)); })()`
    : `Array.from(document.querySelectorAll(${js(sel.css)}))`;
const shown = `(el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden'; }`;

// An element on screen, waited for.
async function visible(page, sel, timeout = TIMEOUT) {
  const el = page.find(sel, { timeout });
  await el.waitUntil('visible', { timeout });
  return el;
}
const tap = async (page, sel) => (await visible(page, sel)).click();
const type = async (page, sel, value) => (await visible(page, sel)).fill(value);
// Once `check` answers truthy: what it answered.
async function until(check, what = 'not met', timeout = TIMEOUT) {
  const end = Date.now() + timeout;
  for (;;) {
    const v = await check().catch(() => false);
    if (v) return v;
    if (Date.now() > end) throw new Error(`${what}: not so in ${timeout} ms`);
    await sleep(25);
  }
}
// Once no element the selector finds is on screen.
const gone = (page, sel) => until(() => page.evaluate(`!${nodes(sel)}.some(${shown})`), `still visible: ${JSON.stringify(sel)}`);
// Once the element with data-testid `id` reads exactly `value`.
const reads = (page, id, value) =>
  until(async () => (await page.evaluate(`(document.querySelector('[data-testid="${id}"]') || { innerText: '' }).innerText.trim()`)) === value, `${id} is not ${value}`);
const focused = (page, id) =>
  until(async () => (await page.evaluate(`(document.activeElement && document.activeElement.getAttribute('data-testid')) || ''`)) === id, `${id} not focused`);
// The text of the innermost element containing `fragment`, once it matches `re`.
const textMatching = (page, fragment, re) =>
  until(async () => {
    for (const t of await page.evaluate(`${nodes(containing(fragment))}.map((el) => el.innerText.trim())`)) if (re.test(t)) return t;
    return false;
  }, fragment);
const centre = async (el) => {
  const b = await el.bounds();
  return [b.x + b.width / 2, b.y + b.height / 2];
};

// The mouse wheel over `over`, a screenful at a time, until `sel` finds an element on screen.
async function scrollUntilThere(page, sel, { over, timeout = 20000 } = {}) {
  const box = await visible(page, over);
  const b = await box.bounds();
  const step = Math.round(Math.min(b.height, 800) * 0.8);
  const end = Date.now() + timeout;
  for (;;) {
    if (await page.evaluate(`${nodes(sel)}.some(${shown})`)) return;
    if (Date.now() > end) throw new Error(`not found after scrolling for ${timeout} ms`);
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.wheel(0, step);
  }
}

// The page's dialogs: Vibium dismisses them itself unless a handler is registered. This one answers
// each as the flow expects, in order, [message, answer?]; what it saw is checked by `dialogsSeen`.
function answerDialogs(page, expected) {
  const seen = [];
  page.onDialog(async (dialog) => {
    seen.push(dialog.message());
    await dialog.accept(expected[seen.length - 1]?.[1]);
  });
  return seen;
}
function dialogsSeen(seen, expected) {
  const want = expected.map(([message]) => message);
  if (JSON.stringify(seen) !== JSON.stringify(want)) throw new Error(`dialogs ${JSON.stringify(seen)}, expected ${JSON.stringify(want)}`);
}

export const SCENARIOS = {
  async login_form(page, open) {
    await open('login-form');
    await type(page, placeholder('Email'), 'tester@tester.army');
    await type(page, placeholder('Password'), 'benchmark123');
    await tap(page, text('Log in'));
    await visible(page, text('Logged in successfully'));
    await tap(page, text('Log out'));
    await visible(page, text('Log in'));
  },

  async shadow_dom_form(page, open) {
    // Vibium has no script that runs before a page's own, so a closed shadow root cannot be opened
    // first: the form is looked for through the roots that are open.
    await open('shadow-dom-form');
    const form = `(() => { for (const host of document.querySelectorAll('main div')) { const outer = host.shadowRoot; if (!outer) continue; for (const inner of outer.querySelectorAll('div')) { const root = inner.shadowRoot; if (root && root.querySelector('input')) return root; } } return null; })()`;
    const hint = await until(() => page.evaluate(`(() => { const root = ${form}; if (!root) return null; for (const p of root.querySelectorAll('p')) { const t = p.innerText.trim(); if (/^Access code hint:/.test(t)) return t; } return null; })()`), 'the form');
    await page.evaluate(`(() => { const root = ${form}; const input = root.querySelector('input[placeholder="Access code"]'); input.focus(); input.select(); })()`);
    await page.keyboard.type(hint.match(/SHADOW-\d+/)[0]);
    await page.evaluate(`(() => { const root = ${form}; for (const b of root.querySelectorAll('button')) if (b.innerText.trim() === 'Submit') b.click(); })()`);
    await visible(page, text('Access granted'));
  },

  async div_soup(page, open) {
    await open('div-soup');
    // The keypad comes after the code's slots, which show the digits typed: its tile is the last.
    for (const glyph of ['7', '2', '8', '‹', '9', '1', '→']) await tap(page, xp(`(//*[normalize-space(.)=${q(glyph)}][not(*)])[last()]`));
    await visible(page, text('Access granted'));
  },

  async iframe_form(page, open) {
    await open('iframe-form');
    // The frames have no names: in the order the page has them, the coupon's and the checkout's.
    const frames = await until(async () => {
      const all = await page.frames();
      return all.length >= 2 && all;
    }, 'the frames');
    const [coupon, checkout] = frames;
    const code = await until(async () => {
      for (const t of await coupon.evaluate(`Array.from(document.querySelectorAll('*')).filter((el) => !el.children.length).map((el) => el.innerText.trim())`)) if (/^[A-Z]+-\d+$/.test(t)) return t;
      return false;
    }, 'the coupon code');
    await type(checkout, placeholder('Coupon code'), code);
    await tap(checkout, text('Apply'));
    // The page takes the frames down and says so itself.
    await visible(page, text('Coupon applied'));
  },

  async async_states(page, open) {
    await open('async-states');
    await until(async () => (await page.evaluate(`document.querySelectorAll('[data-testid="initial-loading"]').length`)) === 0, 'the page loaded', 20000);
    await visible(page, text('Verify'));
    const verifyOn = `!(Array.from(document.querySelectorAll('button')).find((b) => b.innerText.trim() === 'Verify') || { disabled: true }).disabled`;
    if (await page.evaluate(verifyOn)) throw new Error('Verify is enabled with no code typed');
    await tap(page, text('Send code'));
    const toast = await textMatching(page, 'Your code is', /^Your code is \d{4}$/);
    await type(page, placeholder('Verification code'), toast.match(/\d{4}/)[0]);
    await until(() => page.evaluate(verifyOn), 'Verify enabled');
    await tap(page, text('Verify'));
    await visible(page, text('Code verified successfully'));
  },

  async debounced_search(page, open) {
    await open('debounced-search');
    await type(page, testid('search-input'), 'trail mix');
    await tap(page, text('Trail Mix 500 g'));
    await visible(page, text('Added Trail Mix 500 g to the cart'));
  },

  async infinite_scroll(page, open) {
    await open('infinite-scroll');
    await scrollUntilThere(page, text('Claim'), { over: testid('feed') });
    await visible(page, text('Golden Ticket'));
    await tap(page, text('Claim'));
    await visible(page, text('Golden Ticket claimed'));
  },

  async virtualized_table(page, open) {
    await open('virtualized-table');
    await visible(page, text('Row 1'));
    await scrollUntilThere(page, text('Claim'), { over: testid('table-viewport'), timeout: 140000 });
    await textMatching(page, 'Row 4322', /^Row 4322.*/);
    await tap(page, text('Claim'));
    await visible(page, text('Golden Row claimed'));
  },

  async overlay_trap(page, open) {
    await open('overlay-trap');
    await tap(page, text('Accept cookies'));
    await tap(page, containing('close overlay'));
    await tap(page, text('Continue'));
    await visible(page, text('You made it past the overlay'));
  },

  async sticky_chrome(page, open) {
    await open('sticky-chrome');
    await visible(page, text('Terms of Service'));
    await gone(page, testid('success-message'));
    // A click on an element scrolled just into view lands on the sticky footer over it: it is
    // brought to the middle of the screen first.
    const accept = await visible(page, text('Accept terms'));
    await accept.scrollIntoView();
    await page.evaluate(`${nodes(text('Accept terms'))}[0].scrollIntoView({ block: 'center' })`);
    await accept.click();
    await visible(page, text('Terms accepted'));
  },

  async deferred_dialog(page, open) {
    await open('deferred-dialog');
    const expected = [['Really submit the report?']];
    const seen = answerDialogs(page, expected);
    await (await visible(page, text('Submit report'))).dblclick();
    await visible(page, text('Report submitted after deferred confirmation'));
    // (A second confirm would have been seen too.)
    dialogsSeen(seen, expected);
  },

  async new_tab_flow(page, open, bro) {
    await open('new-tab-flow');
    const opened = new Promise((resolve) => bro.onPopup(resolve));
    await tap(page, text('Open verification tab'));
    const tab = await Promise.race([opened, sleep(TIMEOUT).then(() => { throw new Error('no tab opened'); })]);
    const code = await textMatching(tab, 'TAB-', /^TAB-\d+$/);
    await tab.close();
    await page.bringToFront();
    await type(page, placeholder('Verification code'), code);
    await tap(page, text('Verify'));
    await visible(page, text('Verified successfully'));
  },

  async stale_dom(page, open) {
    await open('stale-dom');
    await visible(page, text('Progress: 0 / 3'));
    for (const n of [1, 2]) {
      await tap(page, text('Tap me'));
      await visible(page, text(`Progress: ${n} / 3`));
    }
    await tap(page, text('Tap me'));
    await visible(page, text('Target clicked 3 times'));
    if (await page.evaluate(`${nodes(text('Tap me'))}.some(${shown})`)) throw new Error('Tap me is still there');
  },

  async otp_auto_advance(page, open) {
    await open('otp-auto-advance');
    await tap(page, testid('otp-input-0'));
    await page.keyboard.type('4');
    await focused(page, 'otp-input-1');
    await page.keyboard.type('9302');
    await focused(page, 'otp-input-5');
    await page.keyboard.type('7');
    await visible(page, text('Code verified'));
  },

  async filter_deep_link(page, open) {
    await open('filter-deep-link');
    await type(page, placeholder('Filter products'), 'mug');
    await visible(page, text('Titanium Mug'));
  },

  async date_picker(page, open) {
    await open('date-picker');
    await tap(page, placeholder('Select date'));
    await visible(page, text('June 2026'));
    for (let i = 0; i < 3; i++) await tap(page, text('›'));
    await visible(page, text('September 2026'));
    await tap(page, text('17'));
    await gone(page, text('September 2026'));
    await tap(page, text('Confirm booking'));
    await visible(page, text('Appointment booked for September 17, 2026'));
  },

  async playbook_cleanup(page, open) {
    await open('playbook-cleanup');
    await visible(page, text('Launch Approval Draft'));
    await tap(page, xp('(//button[normalize-space(.)="⋯"])[2]'));
    await tap(page, text('Delete'));
    await visible(page, text('Are you sure you want to remove "Launch Approval Draft"?'));
    await tap(page, text('Remove'));
    await gone(page, text('Launch Approval Draft'));
    await type(page, placeholder('Search'), 'Launch Approval Draft');
    await visible(page, text('No playbooks match "Launch Approval Draft".'));
  },

  async price_sorting(page, open) {
    await open('price-sorting');
    for (const name of ['Trail Backpack 24L', 'Steel Water Bottle', 'Merino Hiking Socks', 'Camp Lantern', 'Titanium Mug', '$120.00', '$49.00']) {
      await visible(page, text(name));
    }
  },

  async newsletter_signup(page, open) {
    await open('newsletter-signup');
    const email = placeholder('you@example.com');
    await type(page, email, 'maria.novak@example.com');
    await tap(page, text('Subscribe'));
    await gone(page, testid('success-message'));
    await gone(page, testid('error-message'));
    const value = await (await visible(page, email)).value();
    if (value !== 'maria.novak@example.com') throw new Error('the email field lost its value');
  },

  async aria_hidden_flow(page, open) {
    await open('aria-hidden-flow');
    await visible(page, text('Choose the Pro plan'));
    await tap(page, text('Pro'));
    await visible(page, text('Pro plan - $29/mo'));
    await tap(page, text('Confirm Pro plan'));
    await visible(page, text('Plan activated'));
  },

  async lying_labels(page, open) {
    await open('lying-labels');
    // Every accessible name lies: the button whose own text is Pay now, the field beside Amount.
    await tap(page, xp('//button[text()[normalize-space()="Pay now"]]'));
    await type(page, xp('//span[normalize-space()="Amount"]/following-sibling::input'), '42.50');
    await tap(page, text('Submit payment'));
    await visible(page, text('Payment sent'));
  },

  async context_menu_trap(page, open) {
    await open('context-menu-trap');
    await tap(page, xp('(//button[normalize-space(.)="⋯"])[2]'));
    await tap(page, text('Rename'));
    await type(page, css('[aria-label="New file name"]'), 'summary.pdf');
    await tap(page, text('Save'));
    await visible(page, text('File renamed to summary.pdf'));
    await visible(page, text('quarterly-report.pdf'));
    await gone(page, text('report.pdf'));
  },

  async cart_totals(page, open) {
    await open('cart-totals');
    await reads(page, 'summary-total', '$54.00');
    await tap(page, testid('increase-tee'));
    await tap(page, testid('increase-tee'));
    await reads(page, 'quantity-tee', '3');
    await reads(page, 'line-total-tee', '$60.00');
    await reads(page, 'summary-subtotal', '$49.00');
    await reads(page, 'summary-total', '$54.00');
  },

  async checkout_review(page, open) {
    await open('checkout-review');
    await visible(page, text('Thanks, {{firstName}}! Review your order below.'));
    // Each value shares its line with a bold label ("Delivery:", "Ship to:"): found by its text.
    await visible(page, containing('Arrives by undefined'));
    await visible(page, containing('221B Baker Street, London'));
    await tap(page, text('Place order - $123.00'));
    await visible(page, text('Order placed successfully'));
    await textMatching(page, 'Order #10482', /Order #10482/);
  },

  async saved_addresses(page, open) {
    await open('saved-addresses');
    await tap(page, testid('delete-home'));
    await visible(page, text('Address deleted'));
    await visible(page, testid('address-home'));
    await tap(page, testid('delete-home'));
    await visible(page, text('Home'));
    await visible(page, containing('12 Rosewood Lane, Portland'));
  },

  async order_history(page, open) {
    await open('order-history');
    await tap(page, text('Orders'));
    await visible(page, text('Loading your orders...'));
    await tap(page, text('Settings'));
    await visible(page, testid('settings-panel'));
    await tap(page, text('Orders'));
    await visible(page, text('Loading your orders...'));
  },

  async product_reviews(page, open) {
    await open('product-reviews');
    await visible(page, text('Peak Trail Running Shoes'));
    await visible(page, text('$139.00 - Sizes 6 to 13 - Ships in 2 days'));
    for (const part of ['4.7 out of 5', 'Marta', 'Deon', 'Priya', 'Grinds beans perfectly evenly']) await visible(page, containing(part));
  },

  async wishlist(page, open) {
    await open('wishlist');
    await tap(page, testid('save-planner'));
    await tap(page, testid('save-notebook'));
    await tap(page, text('Wishlist (2)'));
    await visible(page, text('No saved items yet.'));
    await gone(page, containing('Weekly Desk Planner'));
    await tap(page, text('Shop'));
    await reads(page, 'save-planner', '♥ Saved');
    await reads(page, 'save-pen', '♡ Save');
  },

  async promo_storefront(page, open) {
    await open('promo-storefront');
    await tap(page, text('Accept'));
    await gone(page, testid('cookie-banner'));
    await tap(page, text('💬'));
    await visible(page, text('Hi! How can we help?'));
    await tap(page, text('Close'));
    await gone(page, testid('chat-panel'));
    await visible(page, containing('Great bass'));
    await visible(page, text('50% OFF'));
    await tap(page, text('Buy now'));
    await visible(page, text('Order confirmed'));
  },

  async gift_card_purchase(page, open) {
    await open('gift-card-purchase');
    await reads(page, 'total-amount', '$0.00');
    await tap(page, testid('amount-25'));
    await reads(page, 'total-amount', '$25.00');
    await type(page, placeholder('friend@example.com'), 'friend@example.com');
    await tap(page, testid('buy-button'));
    await visible(page, text('Gift card sent to friend@example.com'));
    await visible(page, text('A $25.00 gift card is on its way.'));
  },

  async kanban_board(page, open) {
    await open('kanban-board');
    // A pointer-event board: the mouse pressed on the card, moved to the column, released.
    async function drag(card, column) {
      const [fx, fy] = await centre(await visible(page, testid(card)));
      const [tx, ty] = await centre(await visible(page, testid(column)));
      await page.mouse.move(fx, fy);
      await page.mouse.down();
      await page.mouse.move(fx + 20, fy);
      for (let i = 1; i <= 10; i++) await page.mouse.move(fx + 20 + ((tx - fx - 20) * i) / 10, fy + ((ty - fy) * i) / 10);
      await page.mouse.up();
    }
    await drag('card-fix-payment-bug', 'column-done');
    await visible(page, css('[data-testid="column-done"] [data-testid="card-fix-payment-bug"]'));
    await drag('card-refactor-onboarding', 'column-in-progress');
    await visible(page, text('Update pricing page'));
    await tap(page, text('Submit board'));
    await visible(page, text('Board matches the goal'));
  },

  async control_inventory(page, open) {
    await open('control-inventory');
    await tap(page, text('Agree to terms'));
    await tap(page, text('Medium'));
    await visible(page, text('terms agreed, size Medium'));
    await tap(page, text('Agree to terms'));
    await visible(page, text('terms not agreed, size Medium'));
    await tap(page, text('Express'));
    await visible(page, text('Express delivery selected'));
    await tap(page, text('Hold me'));
    await visible(page, text('tapped'));
    // A long press: the mouse held on the button past its 500 ms.
    const [x, y] = await centre(await visible(page, text('Hold me')));
    await page.mouse.move(x, y);
    await page.mouse.down();
    await sleep(800);
    await page.mouse.up();
    await visible(page, text('long-pressed'));
    await tap(page, text('Double-click me'));
    await visible(page, text('clicked once'));
    await (await visible(page, text('Double-click me'))).dblclick();
    await visible(page, text('double-clicked'));
    await tap(page, text('Open details'));
    await visible(page, text('on details'));
    await page.back();
    await visible(page, text('back on the inventory'));
  },

  async onboarding_wizard(page, open) {
    await open('onboarding-wizard');
    // The fields have no label, id or placeholder of their own: each by the div that names it,
    // just before it; a toggle is the div after its label, in its row.
    const after = (label, tag = 'input') => xp(`//div[normalize-space()="${label}"]/following-sibling::${tag}[1]`);
    const fill = (label, value) => type(page, after(label), value);
    const see = (t) => visible(page, text(t));
    const press = (t) => tap(page, text(t));
    await see('Step 1 of 5');
    await fill('Full name', 'Maria Novak');
    await fill('Email', 'maria.novak@example.com');
    await fill('Phone', '+48 601 222 333');
    await press('Next');
    await see('Step 2 of 5');
    await fill('Street', 'Krucza 12');
    await fill('City', 'Warsaw');
    await fill('Postal code', '00-585');
    await press('Choose');
    await press('Poland');
    await press('Next');
    await see('Step 3 of 5');
    await see('June 2026');
    for (let i = 0; i < 3; i++) await press('«');
    for (let i = 0; i < 6; i++) await press('‹');
    for (let i = 0; i < 3; i++) await press('‹ month');
    await see('March 1990');
    await press('14');
    await see('Selected: March 14, 1990');
    await press('Choose');
    await press('Product designer');
    for (let i = 0; i < 7; i++) await press('+');
    await press('Next');
    await see('Step 4 of 5');
    for (const label of ['Product updates', 'SMS alerts', 'Weekly digest']) await tap(page, after(label, 'div'));
    await press('Studio');
    await press('Next');
    await see('Step 5 of 5');
    await see('Maria Novak · maria.novak@example.com · +48 601 222 333');
    await see('Krucza 12, 00-585 Warsaw, Poland');
    await see('Born March 14, 1990 · Product designer · 7 years');
    await see('Plan: Studio');
    await fill('Support PIN from the brief', '8412');
    await tap(page, after('I confirm the details are correct', 'div'));
    await press('Finish');
    await see('Onboarding complete');
    await see('Welcome aboard, Maria Novak');
  },

  async native_dialogs(page, open) {
    await open('native-dialogs');
    const expected = [['Place this order?'], ['Enter your gift code', 'GIFT-7'], ['Order placed. Thank you!']];
    const seen = answerDialogs(page, expected);
    await tap(page, text('Place order'));
    await visible(page, text('Order placed with code GIFT-7'));
    dialogsSeen(seen, expected);
  },
};
