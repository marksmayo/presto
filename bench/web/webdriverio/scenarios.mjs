// WebdriverIO's ports of bench/web-flows, step for step with each flow: one function per flow,
// given the browser and `open(slug)`, which opens the scenario (the flow's launchApp). Each step
// waits explicitly for its element, displayed, as a WebdriverIO suite's page helpers do. An
// element WebdriverIO found is found again by it when the page rebuilt it (its refetch on a
// stale reference), so no step retries by hand.

const TIMEOUT = 17000;
// An XPath string literal of t: XPath 1 has no escapes, so a text with both quotes is a concat().
const q = (t) => (!t.includes('"') ? `"${t}"` : !t.includes("'") ? `'${t}'` : `concat(${t.split('"').map((p) => `"${p}"`).join(`, '"', `)})`);
// The innermost element whose whole text is t (whitespace normalized), however many text nodes
// it is made of.
const text = (t) => `//*[normalize-space(.)=${q(t)}][not(*[normalize-space(.)=${q(t)}])]`;
// The innermost element whose text contains t.
const containing = (t) => `//*[contains(normalize-space(.),${q(t)})][not(*[contains(normalize-space(.),${q(t)})])]`;
const css = (c) => c;

// (`$` is strict in WebdriverIO 10: it throws when a selector finds more than one element. A page
// with the same text twice is read as the first, as the other tools read it: strict is off.)
async function visible(browser, sel, timeout = TIMEOUT) {
  const el = await browser.$(sel, { strict: false });
  await el.waitForDisplayed({ timeout });
  return el;
}
async function tap(browser, sel) {
  const el = await visible(browser, sel);
  await el.click();
}
async function type(browser, sel, value) {
  const el = await visible(browser, sel);
  await el.setValue(value);
}
// Once `check` answers truthy: what it answered.
async function until(browser, check, timeout = TIMEOUT, message = 'not met in time') {
  let found;
  await browser.waitUntil(async () => (found = await check()), { timeout, timeoutMsg: message });
  return found;
}
// Once the element with data-testid `id` reads exactly `value`.
const testIdReads = (browser, id, value) =>
  until(browser, async () => (await (await visible(browser, css(`[data-testid="${id}"]`))).getText()).trim() === value, TIMEOUT, `${id} is not ${value}`);
// Once no element `sel` finds is on screen.
const gone = (browser, sel) =>
  until(browser, async () => {
    for (const el of await browser.$$(sel)) if (await el.isDisplayed().catch(() => false)) return false;
    return true;
  }, TIMEOUT, 'still visible');
// The element with the focus, once it is the one with data-testid `id`.
const focused = (browser, id) =>
  until(browser, async () => (await browser.execute(() => document.activeElement?.getAttribute('data-testid'))) === id, TIMEOUT, `${id} not focused`);
// The text of the innermost element containing `fragment`, once it matches `re`.
const textMatching = (browser, fragment, re) =>
  until(browser, async () => {
    for (const el of await browser.$$(containing(fragment))) {
      const t = (await el.getText()).trim();
      if (re.test(t)) return t;
    }
    return false;
  });

// The mouse wheel over `over` (a CSS selector), a screenful at a time, until `sel` finds an
// element on screen: what a user does with a feed or table that renders rows as they come.
// 20 s, as a flow's scrollUntilVisible has by default.
async function scrollUntilThere(browser, sel, { over, timeout = 20000 } = {}) {
  const box = await visible(browser, over);
  const { height } = await box.getSize();
  const step = Math.round(Math.min(height, 800) * 0.8);
  const end = Date.now() + timeout;
  for (;;) {
    for (const el of await browser.$$(sel)) if (await el.isDisplayed().catch(() => false)) return el;
    if (Date.now() > end) throw new Error(`not found after scrolling for ${timeout} ms`);
    // Under chromedriver's mobile emulation (a phone field) its wheel action is refused: the box
    // is scrolled by script there, as WebdriverIO users do.
    if (process.env.PRESTO_BENCH_EMULATE) await browser.execute((el, y) => el.scrollBy(0, y), box, step);
    else await browser.action('wheel').scroll({ deltaX: 0, deltaY: step, origin: box, duration: 0 }).perform();
  }
}

// Closed shadow roots are out of every locator's reach; the usual answer is to have the page
// open them, before it loads: WebdriverIO's init script (WebDriver BiDi's preload script).
async function openShadows(browser) {
  await browser.addInitScript(() => {
    const attach = Element.prototype.attachShadow;
    Element.prototype.attachShadow = function (init) {
      return attach.call(this, { ...init, mode: 'open' });
    };
  });
}

// The page's dialogs: WebdriverIO hands each to a `dialog` listener (without one it dismisses the
// dialog itself). This one answers each as the flow expects, in order, [message, answer?]; what
// it saw is checked once the flow has gone on, by `dialogsSeen`.
function answerDialogs(browser, expected) {
  const seen = [];
  browser.on('dialog', async (dialog) => {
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
  async login_form(browser, open) {
    await open('login-form');
    await type(browser, css('[placeholder="Email"]'), 'tester@tester.army');
    await type(browser, css('[placeholder="Password"]'), 'benchmark123');
    await tap(browser, text('Log in'));
    await visible(browser, text('Logged in successfully'));
    await tap(browser, text('Log out'));
    await visible(browser, text('Log in'));
  },

  async shadow_dom_form(browser, open) {
    await openShadows(browser);
    await open('shadow-dom-form');
    // The form is two shadow roots down; inside one, WebdriverIO's shadow$$ finds by CSS.
    const form = await until(browser, async () => {
      for (const host of await browser.$$('main div')) {
        for (const inner of await host.shadow$$('div').catch(() => [])) {
          if ((await inner.shadow$$('input').catch(() => [])).length) return inner;
        }
      }
      return false;
    });
    const inForm = (sel, wanted) =>
      until(browser, async () => {
        for (const el of await form.shadow$$(sel)) {
          const t = (await el.getText()).trim();
          if ((await el.isDisplayed()) && wanted.test(t)) return el;
        }
        return false;
      });
    const hint = await (await inForm('p', /^Access code hint:.*/)).getText();
    await (await form.shadow$('input[placeholder="Access code"]')).setValue(hint.match(/SHADOW-\d+/)[0]);
    await (await inForm('button', /^Submit$/)).click();
    // The page takes the form down and says so itself.
    await visible(browser, text('Access granted'));
  },

  async div_soup(browser, open) {
    await open('div-soup');
    // The keypad comes after the code's slots, which show the digits typed: its tile is the last.
    for (const glyph of ['7', '2', '8', '‹', '9', '1', '→']) await tap(browser, `(//*[normalize-space(.)=${q(glyph)}][not(*)])[last()]`);
    await visible(browser, text('Access granted'));
  },

  async iframe_form(browser, open) {
    const page = await open('iframe-form');
    await visible(browser, css('iframe[title="coupon-frame"]'));
    const coupon = await page.frame(css('iframe[title="coupon-frame"]'));
    const code = await until(browser, async () => {
      for (const el of await coupon.$$(containing('-'))) {
        const t = (await el.getText()).trim();
        if (/^[A-Z]+-\d+$/.test(t)) return t;
      }
      return false;
    });
    await visible(browser, css('iframe[title="checkout-frame"]'));
    const checkout = await page.frame(css('iframe[title="checkout-frame"]'));
    await (await checkout.$(css('[placeholder="Coupon code"]'))).setValue(code);
    await (await checkout.$(text('Apply'))).click();
    // The page takes the frames down and says so itself.
    await visible(browser, text('Coupon applied'));
  },

  async async_states(browser, open) {
    await open('async-states');
    await until(browser, async () => (await browser.$$(css('[data-testid="initial-loading"]'))).length === 0, 20000);
    const verify = await visible(browser, text('Verify'));
    if (await verify.isEnabled()) throw new Error('Verify is enabled with no code typed');
    await tap(browser, text('Send code'));
    const toast = await textMatching(browser, 'Your code is', /^Your code is \d{4}$/);
    await type(browser, css('[placeholder="Verification code"]'), toast.match(/\d{4}/)[0]);
    await until(browser, () => verify.isEnabled());
    await verify.click();
    await visible(browser, text('Code verified successfully'));
  },

  async debounced_search(browser, open) {
    await open('debounced-search');
    await type(browser, css('[data-testid="search-input"]'), 'trail mix');
    await tap(browser, text('Trail Mix 500 g'));
    await visible(browser, text('Added Trail Mix 500 g to the cart'));
  },

  async infinite_scroll(browser, open) {
    await open('infinite-scroll');
    const claim = await scrollUntilThere(browser, text('Claim'), { over: css('[data-testid="feed"]') });
    await visible(browser, text('Golden Ticket'));
    await claim.click();
    await visible(browser, text('Golden Ticket claimed'));
  },

  async virtualized_table(browser, open) {
    await open('virtualized-table');
    await visible(browser, text('Row 1'));
    await scrollUntilThere(browser, text('Claim'), { over: css('[data-testid="table-viewport"]'), timeout: 140000 });
    await textMatching(browser, 'Row 4322', /^Row 4322.*/);
    await tap(browser, text('Claim'));
    await visible(browser, text('Golden Row claimed'));
  },

  async overlay_trap(browser, open) {
    await open('overlay-trap');
    await tap(browser, text('Accept cookies'));
    await tap(browser, containing('close overlay'));
    await tap(browser, text('Continue'));
    await visible(browser, text('You made it past the overlay'));
  },

  async sticky_chrome(browser, open) {
    await open('sticky-chrome');
    await visible(browser, text('Terms of Service'));
    await until(browser, async () => {
      const found = await browser.$$(css('[data-testid="success-message"]'));
      return found.length === 0 || !(await found[0].isDisplayed());
    });
    // The click scrolls the button just into view, where the sticky footer covers it: it is
    // brought to the middle of the screen first.
    const accept = await browser.$(text('Accept terms'));
    await accept.waitForExist({ timeout: TIMEOUT });
    await browser.execute((el) => el.scrollIntoView({ block: 'center' }), accept);
    await accept.click();
    await visible(browser, text('Terms accepted'));
  },

  async deferred_dialog(browser, open) {
    await open('deferred-dialog');
    const expected = [['Really submit the report?']];
    const seen = answerDialogs(browser, expected);
    await (await visible(browser, text('Submit report'))).doubleClick();
    await visible(browser, text('Report submitted after deferred confirmation'));
    // (A second confirm would have been seen too.)
    dialogsSeen(seen, expected);
  },

  async new_tab_flow(browser, open) {
    await open('new-tab-flow');
    const home = await browser.getWindowHandle();
    await tap(browser, text('Open verification tab'));
    const tab = await until(browser, async () => (await browser.getWindowHandles()).find((h) => h !== home));
    await browser.switchToWindow(tab);
    const code = await textMatching(browser, 'TAB-', /^TAB-\d+$/);
    await browser.closeWindow();
    await browser.switchToWindow(home);
    await type(browser, css('[placeholder="Verification code"]'), code);
    await tap(browser, text('Verify'));
    await visible(browser, text('Verified successfully'));
  },

  async stale_dom(browser, open) {
    await open('stale-dom');
    await visible(browser, text('Progress: 0 / 3'));
    for (const n of [1, 2]) {
      await tap(browser, text('Tap me'));
      await visible(browser, text(`Progress: ${n} / 3`));
    }
    await tap(browser, text('Tap me'));
    await visible(browser, text('Target clicked 3 times'));
    if ((await browser.$$(text('Tap me'))).length) throw new Error('Tap me is still there');
  },

  async otp_auto_advance(browser, open) {
    await open('otp-auto-advance');
    await tap(browser, css('[data-testid="otp-input-0"]'));
    await browser.keys('4');
    await focused(browser, 'otp-input-1');
    await browser.keys('9302');
    await focused(browser, 'otp-input-5');
    await browser.keys('7');
    await visible(browser, text('Code verified'));
  },

  async filter_deep_link(browser, open) {
    await open('filter-deep-link');
    await type(browser, css('[placeholder="Filter products"]'), 'mug');
    await visible(browser, text('Titanium Mug'));
  },

  async date_picker(browser, open) {
    await open('date-picker');
    await tap(browser, css('[placeholder="Select date"]'));
    await visible(browser, text('June 2026'));
    for (let i = 0; i < 3; i++) await tap(browser, text('›'));
    await visible(browser, text('September 2026'));
    await tap(browser, text('17'));
    await gone(browser, text('September 2026'));
    await tap(browser, text('Confirm booking'));
    await visible(browser, text('Appointment booked for September 17, 2026'));
  },

  async playbook_cleanup(browser, open) {
    await open('playbook-cleanup');
    await visible(browser, text('Launch Approval Draft'));
    await tap(browser, '(//button[normalize-space(.)="⋯"])[2]');
    await tap(browser, text('Delete'));
    await visible(browser, text('Are you sure you want to remove "Launch Approval Draft"?'));
    await tap(browser, text('Remove'));
    await gone(browser, text('Launch Approval Draft'));
    await type(browser, css('[placeholder="Search"]'), 'Launch Approval Draft');
    await visible(browser, text('No playbooks match "Launch Approval Draft".'));
  },

  async price_sorting(browser, open) {
    await open('price-sorting');
    for (const name of ['Trail Backpack 24L', 'Steel Water Bottle', 'Merino Hiking Socks', 'Camp Lantern', 'Titanium Mug', '$120.00', '$49.00']) {
      await visible(browser, text(name));
    }
  },

  async newsletter_signup(browser, open) {
    await open('newsletter-signup');
    const email = css('[placeholder="you@example.com"]');
    await type(browser, email, 'maria.novak@example.com');
    await tap(browser, text('Subscribe'));
    await gone(browser, css('[data-testid="success-message"]'));
    await gone(browser, css('[data-testid="error-message"]'));
    const value = await (await visible(browser, email)).getValue();
    if (value !== 'maria.novak@example.com') throw new Error('the email field lost its value');
  },

  async aria_hidden_flow(browser, open) {
    await open('aria-hidden-flow');
    await visible(browser, text('Choose the Pro plan'));
    await tap(browser, text('Pro'));
    await visible(browser, text('Pro plan - $29/mo'));
    await tap(browser, text('Confirm Pro plan'));
    await visible(browser, text('Plan activated'));
  },

  async lying_labels(browser, open) {
    await open('lying-labels');
    // Every accessible name lies: the button whose own text is Pay now, the field beside Amount.
    await tap(browser, '//button[text()[normalize-space()="Pay now"]]');
    await type(browser, '//span[normalize-space()="Amount"]/following-sibling::input', '42.50');
    await tap(browser, text('Submit payment'));
    await visible(browser, text('Payment sent'));
  },

  async context_menu_trap(browser, open) {
    await open('context-menu-trap');
    await tap(browser, '(//button[normalize-space(.)="⋯"])[2]');
    await tap(browser, text('Rename'));
    await type(browser, css('[aria-label="New file name"]'), 'summary.pdf');
    await tap(browser, text('Save'));
    await visible(browser, text('File renamed to summary.pdf'));
    await visible(browser, text('quarterly-report.pdf'));
    await gone(browser, text('report.pdf'));
  },

  async cart_totals(browser, open) {
    await open('cart-totals');
    await testIdReads(browser, 'summary-total', '$54.00');
    await tap(browser, css('[data-testid="increase-tee"]'));
    await tap(browser, css('[data-testid="increase-tee"]'));
    await testIdReads(browser, 'quantity-tee', '3');
    await testIdReads(browser, 'line-total-tee', '$60.00');
    await testIdReads(browser, 'summary-subtotal', '$49.00');
    await testIdReads(browser, 'summary-total', '$54.00');
  },

  async checkout_review(browser, open) {
    await open('checkout-review');
    await visible(browser, text('Thanks, {{firstName}}! Review your order below.'));
    // Each value shares its line with a bold label ("Delivery:", "Ship to:"): found by its text.
    await visible(browser, containing('Arrives by undefined'));
    await visible(browser, containing('221B Baker Street, London'));
    await tap(browser, text('Place order - $123.00'));
    await visible(browser, text('Order placed successfully'));
    await textMatching(browser, 'Order #10482', /Order #10482/);
  },

  async saved_addresses(browser, open) {
    await open('saved-addresses');
    await tap(browser, css('[data-testid="delete-home"]'));
    await visible(browser, text('Address deleted'));
    await visible(browser, css('[data-testid="address-home"]'));
    await tap(browser, css('[data-testid="delete-home"]'));
    await visible(browser, text('Home'));
    await visible(browser, containing('12 Rosewood Lane, Portland'));
  },

  async order_history(browser, open) {
    await open('order-history');
    await tap(browser, text('Orders'));
    await visible(browser, text('Loading your orders...'));
    await tap(browser, text('Settings'));
    await visible(browser, css('[data-testid="settings-panel"]'));
    await tap(browser, text('Orders'));
    await visible(browser, text('Loading your orders...'));
  },

  async product_reviews(browser, open) {
    await open('product-reviews');
    await visible(browser, text('Peak Trail Running Shoes'));
    await visible(browser, text('$139.00 - Sizes 6 to 13 - Ships in 2 days'));
    for (const part of ['4.7 out of 5', 'Marta', 'Deon', 'Priya', 'Grinds beans perfectly evenly']) await visible(browser, containing(part));
  },

  async wishlist(browser, open) {
    await open('wishlist');
    await tap(browser, css('[data-testid="save-planner"]'));
    await tap(browser, css('[data-testid="save-notebook"]'));
    await tap(browser, text('Wishlist (2)'));
    await visible(browser, text('No saved items yet.'));
    await gone(browser, containing('Weekly Desk Planner'));
    await tap(browser, text('Shop'));
    await testIdReads(browser, 'save-planner', '♥ Saved');
    await testIdReads(browser, 'save-pen', '♡ Save');
  },

  async promo_storefront(browser, open) {
    await open('promo-storefront');
    await tap(browser, text('Accept'));
    await gone(browser, css('[data-testid="cookie-banner"]'));
    await tap(browser, text('💬'));
    await visible(browser, text('Hi! How can we help?'));
    await tap(browser, text('Close'));
    await gone(browser, css('[data-testid="chat-panel"]'));
    await visible(browser, containing('Great bass'));
    await visible(browser, text('50% OFF'));
    await tap(browser, text('Buy now'));
    await visible(browser, text('Order confirmed'));
  },

  async gift_card_purchase(browser, open) {
    await open('gift-card-purchase');
    await testIdReads(browser, 'total-amount', '$0.00');
    await tap(browser, css('[data-testid="amount-25"]'));
    await testIdReads(browser, 'total-amount', '$25.00');
    await type(browser, css('[placeholder="friend@example.com"]'), 'friend@example.com');
    await tap(browser, css('[data-testid="buy-button"]'));
    await visible(browser, text('Gift card sent to friend@example.com'));
    await visible(browser, text('A $25.00 gift card is on its way.'));
  },

  async kanban_board(browser, open) {
    await open('kanban-board');
    // A pointer-event board: the mouse pressed on the card, moved to the column, released.
    async function drag(card, column) {
      const from = await visible(browser, css(`[data-testid="${card}"]`));
      const to = await visible(browser, css(`[data-testid="${column}"]`));
      await browser.action('pointer').move({ origin: from }).down().move({ origin: from, x: 20, y: 0 }).move({ origin: to, duration: 200 }).up().perform();
    }
    await drag('card-fix-payment-bug', 'column-done');
    await visible(browser, css('[data-testid="column-done"] [data-testid="card-fix-payment-bug"]'));
    await drag('card-refactor-onboarding', 'column-in-progress');
    await visible(browser, text('Update pricing page'));
    await tap(browser, text('Submit board'));
    await visible(browser, text('Board matches the goal'));
  },

  async control_inventory(browser, open) {
    await open('control-inventory');
    await tap(browser, text('Agree to terms'));
    await tap(browser, text('Medium'));
    await visible(browser, text('terms agreed, size Medium'));
    await tap(browser, text('Agree to terms'));
    await visible(browser, text('terms not agreed, size Medium'));
    await tap(browser, text('Express'));
    await visible(browser, text('Express delivery selected'));
    await tap(browser, text('Hold me'));
    await visible(browser, text('tapped'));
    // A long press: the mouse held on the button past its 500 ms.
    await browser.action('pointer').move({ origin: await visible(browser, text('Hold me')) }).down().pause(800).up().perform();
    await visible(browser, text('long-pressed'));
    await tap(browser, text('Double-click me'));
    await visible(browser, text('clicked once'));
    await (await visible(browser, text('Double-click me'))).doubleClick();
    await visible(browser, text('double-clicked'));
    await tap(browser, text('Open details'));
    await visible(browser, text('on details'));
    await browser.back();
    await visible(browser, text('back on the inventory'));
  },

  async onboarding_wizard(browser, open) {
    await open('onboarding-wizard');
    // The fields have no label, id or placeholder of their own: each by the div that names it,
    // just before it; a toggle is the div after its label, in its row.
    const after = (label, tag = 'input') => `//div[normalize-space()="${label}"]/following-sibling::${tag}[1]`;
    const fill = (label, value) => type(browser, after(label), value);
    const see = (t) => visible(browser, text(t));
    const press = (t) => tap(browser, text(t));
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
    for (const label of ['Product updates', 'SMS alerts', 'Weekly digest']) await tap(browser, after(label, 'div'));
    await press('Studio');
    await press('Next');
    await see('Step 5 of 5');
    await see('Maria Novak · maria.novak@example.com · +48 601 222 333');
    await see('Krucza 12, 00-585 Warsaw, Poland');
    await see('Born March 14, 1990 · Product designer · 7 years');
    await see('Plan: Studio');
    await fill('Support PIN from the brief', '8412');
    await tap(browser, after('I confirm the details are correct', 'div'));
    await press('Finish');
    await see('Onboarding complete');
    await see('Welcome aboard, Maria Novak');
  },

  async native_dialogs(browser, open) {
    await open('native-dialogs');
    const expected = [['Place this order?'], ['Enter your gift code', 'GIFT-7'], ['Order placed. Thank you!']];
    const seen = answerDialogs(browser, expected);
    await tap(browser, text('Place order'));
    await visible(browser, text('Order placed with code GIFT-7'));
    dialogsSeen(seen, expected);
  },
};
