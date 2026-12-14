// chromedp's ports of bench/web-flows, step for step with each flow: one function per flow, given
// the flow (its browser context and helpers). Each step waits for its element, visible, polling the
// page as a chromedp suite's helpers do; a step that does not come in time (or fails) aborts the
// flow, as t.Fatal ends a Go test: run (main.go) answers the panic as the flow's failure.
package main

import (
	"context"
	"encoding/json"
	"fmt"
	"regexp"
	"strings"
	"sync"
	"time"

	"github.com/chromedp/cdproto/input"
	"github.com/chromedp/cdproto/page"
	"github.com/chromedp/cdproto/target"
	"github.com/chromedp/chromedp"
)

const timeout = 17 * time.Second

// flow is one run: the browser's context, and whether it emulates a phone.
type flow struct {
	ctx   context.Context
	phone bool
}

// ---- selectors: an XPath (starts with / or "(") or a CSS selector -------------------------------

// q is an XPath string literal of t: XPath 1 has no escapes, so a text with both quotes is a concat().
func q(t string) string {
	switch {
	case !strings.Contains(t, `"`):
		return `"` + t + `"`
	case !strings.Contains(t, `'`):
		return `'` + t + `'`
	}
	parts := strings.Split(t, `"`)
	for i, p := range parts {
		parts[i] = `"` + p + `"`
	}
	return "concat(" + strings.Join(parts, `, '"', `) + ")"
}

// text is the innermost element whose whole text is t (whitespace normalized), however many text
// nodes it is made of.
func text(t string) string {
	return fmt.Sprintf(`//*[normalize-space(.)=%s][not(*[normalize-space(.)=%s])]`, q(t), q(t))
}

// containing is the innermost element whose text contains t.
func containing(t string) string {
	return fmt.Sprintf(`//*[contains(normalize-space(.),%s)][not(*[contains(normalize-space(.),%s)])]`, q(t), q(t))
}

func testid(id string) string { return fmt.Sprintf(`[data-testid="%s"]`, id) }

func jsString(s string) string {
	b, _ := json.Marshal(s)
	return string(b)
}

// nodesJS is a JavaScript expression for the array of elements sel finds.
func nodesJS(sel string) string {
	if strings.HasPrefix(sel, "/") || strings.HasPrefix(sel, "(") {
		return fmt.Sprintf(`(() => { const r = document.evaluate(%s, document, null, 7, null); return Array.from({ length: r.snapshotLength }, (_, i) => r.snapshotItem(i)); })()`, jsString(sel))
	}
	return fmt.Sprintf(`Array.from(document.querySelectorAll(%s))`, jsString(sel))
}

const isShown = `(el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden'; }`

// shownJS is a JavaScript expression for the first of the elements sel finds that is on screen.
func shownJS(sel string) string {
	return fmt.Sprintf(`(() => { const shown = %s; return %s.find(shown) || null; })()`, isShown, nodesJS(sel))
}

// ---- steps ---------------------------------------------------------------------------------------

func (f *flow) fail(format string, args ...any) { panic(fmt.Errorf(format, args...)) }

// stepCtx is a step's context: its time, from the flow's browser tab.
func (f *flow) stepCtx() (context.Context, context.CancelFunc) {
	return context.WithTimeout(f.ctx, timeout)
}

// do runs actions within the step's time.
func (f *flow) do(actions ...chromedp.Action[chromedp.Void]) {
	ctx, cancel := f.stepCtx()
	defer cancel()
	if err := chromedp.Do(ctx, actions...); err != nil {
		f.fail("%v", err)
	}
}

// answer runs one action within the step's time, and answers its value.
func answer[T any](f *flow, a chromedp.Action[T]) T {
	ctx, cancel := f.stepCtx()
	defer cancel()
	v, err := chromedp.Run(ctx, a)
	if err != nil {
		f.fail("%v", err)
	}
	return v
}

// eval answers a JavaScript expression's value, within five seconds (a check, not a wait).
func eval[T any](f *flow, expr string) (T, error) {
	ctx, cancel := context.WithTimeout(f.ctx, 5*time.Second)
	defer cancel()
	return chromedp.Run(ctx, chromedp.Evaluate[T](expr))
}

// until polls check until it holds, or the step's time is up.
func (f *flow) until(what string, check func() bool) {
	end := time.Now().Add(timeout)
	for !check() {
		if time.Now().After(end) {
			f.fail("%s: not so in %v", what, timeout)
		}
		time.Sleep(25 * time.Millisecond)
	}
}

// poll waits for a JavaScript expression to answer something other than false or null: what it answers.
func poll[T any](f *flow, expr string) T {
	return answer(f, chromedp.Poll[T](expr, chromedp.WithPollingTimeout(timeout)))
}

// visible waits for an element sel finds to be on screen.
// (The element itself cannot come back over the protocol: the poll answers whether there is one.)
func (f *flow) visible(sel string) { poll[bool](f, shownJS(sel)+` !== null`) }

// point is where the middle of the first element sel finds that is on screen is, once it is
// scrolled into view.
func (f *flow) point(sel string) (float64, float64) {
	pt := poll[[]float64](f, fmt.Sprintf(`(() => { const el = %s; if (!el) return null; el.scrollIntoView({ block: 'center', inline: 'center' }); const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`, shownJS(sel)))
	return pt[0], pt[1]
}

// tap clicks the middle of the element, once it is on screen.
func (f *flow) tap(sel string) {
	x, y := f.point(sel)
	f.do(chromedp.MouseClickXY(x, y))
}

// typ clears the field and types the value in it.
func (f *flow) typ(sel, value string) {
	f.tap(sel)
	f.do(chromedp.Func(func(ctx context.Context, t *chromedp.Target) error {
		_, err := chromedp.Run(ctx, chromedp.Evaluate[any](`document.activeElement && document.activeElement.select && document.activeElement.select()`))
		return err
	}), chromedp.KeyEvent(value))
}

// gone waits for no element sel finds to be on screen.
func (f *flow) gone(sel string) {
	f.until("still visible: "+sel, func() bool {
		none, err := eval[bool](f, shownJS(sel)+` === null`)
		return err == nil && none
	})
}

// onScreen is whether an element sel finds is on screen now.
func (f *flow) onScreen(sel string) bool {
	none, err := eval[bool](f, shownJS(sel)+` === null`)
	return err == nil && !none
}

// texts are the whole texts of the elements sel finds.
func (f *flow) texts(sel string) []string {
	out, err := eval[[]string](f, nodesJS(sel)+`.map((el) => el.innerText.trim())`)
	if err != nil {
		return nil
	}
	return out
}

// textMatching waits for the text of an element containing fragment to match re: the text.
func (f *flow) textMatching(fragment string, re *regexp.Regexp) string {
	var got string
	f.until(fragment, func() bool {
		for _, t := range f.texts(containing(fragment)) {
			if re.MatchString(t) {
				got = t
				return true
			}
		}
		return false
	})
	return got
}

// reads waits for the element with data-testid id to read exactly value.
func (f *flow) reads(id, value string) {
	f.until(id+" is "+value, func() bool {
		s, err := eval[string](f, fmt.Sprintf(`(document.querySelector(%s) || { innerText: '' }).innerText.trim()`, jsString(testid(id))))
		return err == nil && s == value
	})
}

// focused waits for the element with the focus to be the one with data-testid id.
func (f *flow) focused(id string) {
	f.until(id+" focused", func() bool {
		s, err := eval[string](f, `(document.activeElement && document.activeElement.getAttribute('data-testid')) || ''`)
		return err == nil && s == id
	})
}

func (f *flow) key(keys string) { f.do(chromedp.KeyEvent(keys)) }

func (f *flow) open(slug string) {
	url := base + "/e/" + slug
	f.do(chromedp.Navigate(url))
	// On GitHub's Windows runners the first navigation of a new session now and then never starts
	// (the page stays Chrome's start page): it is asked for again. Its time is chromedp's.
	if !strings.HasPrefix(answer(f, chromedp.Location()), base) {
		f.do(chromedp.Navigate(url))
	}
}

// dialogs answers the page's JavaScript dialogs as the flow expects, in order ([message, answer?]);
// what it saw is checked, once the flow has gone on, by seen.
type dialogs struct {
	mu       sync.Mutex
	messages []string
}

func (f *flow) answerDialogs(expected [][]string) *dialogs {
	d := &dialogs{}
	opening := chromedp.Events(f.ctx, page.JavascriptDialogOpening)
	// A dialog blocks the page, and so the click that opened it: another goroutine answers it.
	go func() {
		for ev, err := range opening {
			if err != nil {
				return
			}
			d.mu.Lock()
			n := len(d.messages)
			d.messages = append(d.messages, ev.Message)
			d.mu.Unlock()
			reply := ""
			if n < len(expected) && len(expected[n]) > 1 {
				reply = expected[n][1]
			}
			_, _ = chromedp.Call(f.ctx, page.HandleJavaScriptDialog, page.HandleJavaScriptDialogParams{Accept: true, PromptText: reply})
		}
	}()
	return d
}

func (f *flow) seen(d *dialogs, expected [][]string) {
	d.mu.Lock()
	defer d.mu.Unlock()
	want := make([]string, len(expected))
	for i, e := range expected {
		want[i] = e[0]
	}
	if fmt.Sprint(d.messages) != fmt.Sprint(want) {
		f.fail("dialogs %q, expected %q", d.messages, want)
	}
}

// centerOf is the middle of the first element sel finds that is on screen.
func (f *flow) centerOf(sel string) (float64, float64) {
	pt := poll[[]float64](f, fmt.Sprintf(`(() => { const el = %s; if (!el) return null; const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`, shownJS(sel)))
	return pt[0], pt[1]
}

// scrollUntil scrolls the box a screenful at a time (the mouse wheel over it) until sel finds an
// element on screen: what a user does with a feed or table that renders rows as they come.
func (f *flow) scrollUntil(sel, over string, limit time.Duration) {
	box := poll[[]float64](f, fmt.Sprintf(`(() => { const el = document.querySelector(%s); if (!el) return null; const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.height]; })()`, jsString(over)))
	step := box[2]
	if step > 800 {
		step = 800
	}
	step = float64(int(step * 0.8))
	end := time.Now().Add(limit)
	for !f.onScreen(sel) {
		if time.Now().After(end) {
			f.fail("not found after scrolling for %v", limit)
		}
		if f.phone {
			// Under a phone's touch emulation the wheel does nothing: the box is scrolled by script.
			_, _ = eval[any](f, fmt.Sprintf(`document.querySelector(%s).scrollBy(0, %f)`, jsString(over), step))
		} else {
			// The wheel event with both deltas (the typed params leave a zero out, and the protocol wants it).
			f.do(chromedp.Func(func(ctx context.Context, t *chromedp.Target) error {
				return t.Call(ctx, "Input.dispatchMouseEvent", map[string]any{"type": "mouseWheel", "x": box[0], "y": box[1], "deltaX": 0, "deltaY": step}, nil)
			}))
		}
	}
}

func (f *flow) mouse(kind input.DispatchMouseEventType, x, y float64) {
	f.do(chromedp.MouseEvent(kind, x, y, chromedp.ButtonLeft, chromedp.ClickCount(1)))
}

var (
	tabRe   = regexp.MustCompile(`^TAB-\d+$`)
	fourRe  = regexp.MustCompile(`^Your code is \d{4}$`)
	digitRe = regexp.MustCompile(`\d{4}`)
	row4322 = regexp.MustCompile(`^Row 4322.*`)
	order   = regexp.MustCompile(`Order #10482`)
)

// scenarios are the flows, by their names in bench/web-flows.
var scenarios = map[string]func(*flow){
	"login_form": func(f *flow) {
		f.open("login-form")
		f.typ(`[placeholder="Email"]`, "tester@tester.army")
		f.typ(`[placeholder="Password"]`, "benchmark123")
		f.tap(text("Log in"))
		f.visible(text("Logged in successfully"))
		f.tap(text("Log out"))
		f.visible(text("Log in"))
	},

	"shadow_dom_form": func(f *flow) {
		// Closed shadow roots are out of every query's reach; the usual answer is to have the page
		// open them, before it loads.
		answer(f, chromedp.Func(func(ctx context.Context, t *chromedp.Target) error {
			_, err := chromedp.Call(ctx, page.AddScriptToEvaluateOnNewDocument, page.AddScriptToEvaluateOnNewDocumentParams{Source: `{ const attach = Element.prototype.attachShadow;
				Element.prototype.attachShadow = function (init) { return attach.call(this, { ...init, mode: 'open' }); }; }`})
			return err
		}))
		f.open("shadow-dom-form")
		// The form is two shadow roots down; inside one, found by script.
		form := `(() => { for (const host of document.querySelectorAll('main div')) { const outer = host.shadowRoot; if (!outer) continue; for (const inner of outer.querySelectorAll('div')) { const root = inner.shadowRoot; if (root && root.querySelector('input')) return root; } } return null; })()`
		hint := poll[string](f, fmt.Sprintf(`(() => { const root = %s; if (!root) return null; for (const p of root.querySelectorAll('p')) { const t = p.innerText.trim(); if (/^Access code hint:/.test(t)) return t; } return null; })()`, form))
		code := regexp.MustCompile(`SHADOW-\d+`).FindString(hint)
		answer(f, chromedp.Evaluate[any](fmt.Sprintf(`(() => { const root = %s; const input = root.querySelector('input[placeholder="Access code"]'); input.focus(); input.select(); })()`, form)))
		f.key(code)
		poll[any](f, fmt.Sprintf(`(() => { const root = %s; for (const b of root.querySelectorAll('button')) { if (b.innerText.trim() === 'Submit') { b.click(); return true; } } return null; })()`, form))
		// The page takes the form down and says so itself.
		f.visible(text("Access granted"))
	},

	"div_soup": func(f *flow) {
		f.open("div-soup")
		// The keypad comes after the code's slots, which show the digits typed: its tile is the last.
		for _, glyph := range []string{"7", "2", "8", "‹", "9", "1", "→"} {
			f.tap(fmt.Sprintf(`(//*[normalize-space(.)=%s][not(*)])[last()]`, q(glyph)))
		}
		f.visible(text("Access granted"))
	},

	"iframe_form": func(f *flow) {
		f.open("iframe-form")
		frame := func(title string) *chromedp.Node {
			sel := chromedp.CSS(fmt.Sprintf(`iframe[title="%s"]`, title))
			f.do(chromedp.WaitVisible(sel))
			return answer(f, chromedp.Nodes(sel))[0]
		}
		// A script run in the frame's own page, polled until it answers.
		inFrame := func(fr *chromedp.Node, expr string) string {
			return answer(f, chromedp.Poll[string](expr, chromedp.WithPollingInFrame(fr), chromedp.WithPollingTimeout(timeout)))
		}
		coupon := frame("coupon-frame")
		code := inFrame(coupon, `(() => { for (const el of document.querySelectorAll('*')) { if (el.children.length) continue; const t = el.innerText.trim(); if (/^[A-Z]+-\d+$/.test(t)) return t; } return null; })()`)
		checkout := frame("checkout-frame")
		f.do(chromedp.SendKeys(chromedp.CSS(`[placeholder="Coupon code"]`), code, chromedp.FromNode(checkout)))
		inFrame(checkout, `(() => { for (const b of document.querySelectorAll('button')) { if (b.innerText.trim() === 'Apply') { b.click(); return 'clicked'; } } return null; })()`)
		// The page takes the frames down and says so itself.
		f.visible(text("Coupon applied"))
	},

	"async_states": func(f *flow) {
		f.open("async-states")
		f.until("the page loaded", func() bool {
			n, err := eval[int](f, `document.querySelectorAll('[data-testid="initial-loading"]').length`)
			return err == nil && n == 0
		})
		f.visible(text("Verify"))
		enabled, _ := eval[bool](f, `!(Array.from(document.querySelectorAll('button')).find((b) => b.innerText.trim() === 'Verify') || {}).disabled`)
		if enabled {
			f.fail("Verify is enabled with no code typed")
		}
		f.tap(text("Send code"))
		toast := f.textMatching("Your code is", fourRe)
		f.typ(`[placeholder="Verification code"]`, digitRe.FindString(toast))
		f.until("Verify enabled", func() bool {
			on, err := eval[bool](f, `!(Array.from(document.querySelectorAll('button')).find((b) => b.innerText.trim() === 'Verify') || { disabled: true }).disabled`)
			return err == nil && on
		})
		f.tap(text("Verify"))
		f.visible(text("Code verified successfully"))
	},

	"debounced_search": func(f *flow) {
		f.open("debounced-search")
		f.typ(testid("search-input"), "trail mix")
		f.tap(text("Trail Mix 500 g"))
		f.visible(text("Added Trail Mix 500 g to the cart"))
	},

	"infinite_scroll": func(f *flow) {
		f.open("infinite-scroll")
		f.scrollUntil(text("Claim"), testid("feed"), 20*time.Second)
		f.visible(text("Golden Ticket"))
		f.tap(text("Claim"))
		f.visible(text("Golden Ticket claimed"))
	},

	"virtualized_table": func(f *flow) {
		f.open("virtualized-table")
		f.visible(text("Row 1"))
		f.scrollUntil(text("Claim"), testid("table-viewport"), 140*time.Second)
		f.textMatching("Row 4322", row4322)
		f.tap(text("Claim"))
		f.visible(text("Golden Row claimed"))
	},

	"overlay_trap": func(f *flow) {
		f.open("overlay-trap")
		f.tap(text("Accept cookies"))
		f.tap(containing("close overlay"))
		f.tap(text("Continue"))
		f.visible(text("You made it past the overlay"))
	},

	"sticky_chrome": func(f *flow) {
		f.open("sticky-chrome")
		f.visible(text("Terms of Service"))
		f.gone(testid("success-message"))
		// A click on an element scrolled just into view lands on the sticky footer over it: tap
		// brings it to the middle of the screen first.
		f.tap(text("Accept terms"))
		f.visible(text("Terms accepted"))
	},

	"deferred_dialog": func(f *flow) {
		f.open("deferred-dialog")
		expected := [][]string{{"Really submit the report?"}}
		seen := f.answerDialogs(expected)
		x, y := f.point(text("Submit report"))
		f.do(chromedp.MouseClickXY(x, y, chromedp.ClickCount(2)))
		f.visible(text("Report submitted after deferred confirmation"))
		// (A second confirm would have been seen too.)
		f.seen(seen, expected)
	},

	"new_tab_flow": func(f *flow) {
		f.open("new-tab-flow")
		newTab := chromedp.WaitNewTarget(f.ctx, func(i *target.Info) bool { return i.Type == "page" })
		f.tap(text("Open verification tab"))
		var id target.ID
		select {
		case id = <-newTab:
		case <-time.After(timeout):
			f.fail("no tab opened")
		}
		tabCtx, cancelTab := chromedp.NewContext(f.ctx, chromedp.WithTargetID(id))
		tab := &flow{ctx: tabCtx}
		code := tab.textMatching("TAB-", tabRe)
		// Cancelling the tab's context closes the tab; it is given ten seconds.
		closed := make(chan struct{})
		go func() { cancelTab(); close(closed) }()
		select {
		case <-closed:
		case <-time.After(10 * time.Second):
			f.fail("the new tab did not close")
		}
		f.typ(`[placeholder="Verification code"]`, code)
		f.tap(text("Verify"))
		f.visible(text("Verified successfully"))
	},

	"stale_dom": func(f *flow) {
		f.open("stale-dom")
		f.visible(text("Progress: 0 / 3"))
		for n := 1; n <= 2; n++ {
			f.tap(text("Tap me"))
			f.visible(text(fmt.Sprintf("Progress: %d / 3", n)))
		}
		f.tap(text("Tap me"))
		f.visible(text("Target clicked 3 times"))
		if f.onScreen(text("Tap me")) {
			f.fail("Tap me is still there")
		}
	},

	"otp_auto_advance": func(f *flow) {
		f.open("otp-auto-advance")
		f.tap(testid("otp-input-0"))
		f.key("4")
		f.focused("otp-input-1")
		f.key("9302")
		f.focused("otp-input-5")
		f.key("7")
		f.visible(text("Code verified"))
	},

	"filter_deep_link": func(f *flow) {
		f.open("filter-deep-link")
		f.typ(`[placeholder="Filter products"]`, "mug")
		f.visible(text("Titanium Mug"))
	},

	"date_picker": func(f *flow) {
		f.open("date-picker")
		f.tap(`[placeholder="Select date"]`)
		f.visible(text("June 2026"))
		for i := 0; i < 3; i++ {
			f.tap(text("›"))
		}
		f.visible(text("September 2026"))
		f.tap(text("17"))
		f.gone(text("September 2026"))
		f.tap(text("Confirm booking"))
		f.visible(text("Appointment booked for September 17, 2026"))
	},

	"playbook_cleanup": func(f *flow) {
		f.open("playbook-cleanup")
		f.visible(text("Launch Approval Draft"))
		f.tap(`(//button[normalize-space(.)="⋯"])[2]`)
		f.tap(text("Delete"))
		f.visible(text(`Are you sure you want to remove "Launch Approval Draft"?`))
		f.tap(text("Remove"))
		f.gone(text("Launch Approval Draft"))
		f.typ(`[placeholder="Search"]`, "Launch Approval Draft")
		f.visible(text(`No playbooks match "Launch Approval Draft".`))
	},

	"price_sorting": func(f *flow) {
		f.open("price-sorting")
		for _, name := range []string{"Trail Backpack 24L", "Steel Water Bottle", "Merino Hiking Socks", "Camp Lantern", "Titanium Mug", "$120.00", "$49.00"} {
			f.visible(text(name))
		}
	},

	"newsletter_signup": func(f *flow) {
		f.open("newsletter-signup")
		email := `[placeholder="you@example.com"]`
		f.typ(email, "maria.novak@example.com")
		f.tap(text("Subscribe"))
		f.gone(testid("success-message"))
		f.gone(testid("error-message"))
		if value, err := eval[string](f, fmt.Sprintf(`document.querySelector(%s).value`, jsString(email))); err != nil || value != "maria.novak@example.com" {
			f.fail("the email field lost its value")
		}
	},

	"aria_hidden_flow": func(f *flow) {
		f.open("aria-hidden-flow")
		f.visible(text("Choose the Pro plan"))
		f.tap(text("Pro"))
		f.visible(text("Pro plan - $29/mo"))
		f.tap(text("Confirm Pro plan"))
		f.visible(text("Plan activated"))
	},

	"lying_labels": func(f *flow) {
		f.open("lying-labels")
		// Every accessible name lies: the button whose own text is Pay now, the field beside Amount.
		f.tap(`//button[text()[normalize-space()="Pay now"]]`)
		f.typ(`//span[normalize-space()="Amount"]/following-sibling::input`, "42.50")
		f.tap(text("Submit payment"))
		f.visible(text("Payment sent"))
	},

	"context_menu_trap": func(f *flow) {
		f.open("context-menu-trap")
		f.tap(`(//button[normalize-space(.)="⋯"])[2]`)
		f.tap(text("Rename"))
		f.typ(`[aria-label="New file name"]`, "summary.pdf")
		f.tap(text("Save"))
		f.visible(text("File renamed to summary.pdf"))
		f.visible(text("quarterly-report.pdf"))
		f.gone(text("report.pdf"))
	},

	"cart_totals": func(f *flow) {
		f.open("cart-totals")
		f.reads("summary-total", "$54.00")
		f.tap(testid("increase-tee"))
		f.tap(testid("increase-tee"))
		f.reads("quantity-tee", "3")
		f.reads("line-total-tee", "$60.00")
		f.reads("summary-subtotal", "$49.00")
		f.reads("summary-total", "$54.00")
	},

	"checkout_review": func(f *flow) {
		f.open("checkout-review")
		f.visible(text("Thanks, {{firstName}}! Review your order below."))
		// Each value shares its line with a bold label ("Delivery:", "Ship to:"): found by its text.
		f.visible(containing("Arrives by undefined"))
		f.visible(containing("221B Baker Street, London"))
		f.tap(text("Place order - $123.00"))
		f.visible(text("Order placed successfully"))
		f.textMatching("Order #10482", order)
	},

	"saved_addresses": func(f *flow) {
		f.open("saved-addresses")
		f.tap(testid("delete-home"))
		f.visible(text("Address deleted"))
		f.visible(testid("address-home"))
		f.tap(testid("delete-home"))
		f.visible(text("Home"))
		f.visible(containing("12 Rosewood Lane, Portland"))
	},

	"order_history": func(f *flow) {
		f.open("order-history")
		f.tap(text("Orders"))
		f.visible(text("Loading your orders..."))
		f.tap(text("Settings"))
		f.visible(testid("settings-panel"))
		f.tap(text("Orders"))
		f.visible(text("Loading your orders..."))
	},

	"product_reviews": func(f *flow) {
		f.open("product-reviews")
		f.visible(text("Peak Trail Running Shoes"))
		f.visible(text("$139.00 - Sizes 6 to 13 - Ships in 2 days"))
		for _, part := range []string{"4.7 out of 5", "Marta", "Deon", "Priya", "Grinds beans perfectly evenly"} {
			f.visible(containing(part))
		}
	},

	"wishlist": func(f *flow) {
		f.open("wishlist")
		f.tap(testid("save-planner"))
		f.tap(testid("save-notebook"))
		f.tap(text("Wishlist (2)"))
		f.visible(text("No saved items yet."))
		f.gone(containing("Weekly Desk Planner"))
		f.tap(text("Shop"))
		f.reads("save-planner", "♥ Saved")
		f.reads("save-pen", "♡ Save")
	},

	"promo_storefront": func(f *flow) {
		f.open("promo-storefront")
		f.tap(text("Accept"))
		f.gone(testid("cookie-banner"))
		f.tap(text("💬"))
		f.visible(text("Hi! How can we help?"))
		f.tap(text("Close"))
		f.gone(testid("chat-panel"))
		f.visible(containing("Great bass"))
		f.visible(text("50% OFF"))
		f.tap(text("Buy now"))
		f.visible(text("Order confirmed"))
	},

	"gift_card_purchase": func(f *flow) {
		f.open("gift-card-purchase")
		f.reads("total-amount", "$0.00")
		f.tap(testid("amount-25"))
		f.reads("total-amount", "$25.00")
		f.typ(`[placeholder="friend@example.com"]`, "friend@example.com")
		f.tap(testid("buy-button"))
		f.visible(text("Gift card sent to friend@example.com"))
		f.visible(text("A $25.00 gift card is on its way."))
	},

	"kanban_board": func(f *flow) {
		f.open("kanban-board")
		// A pointer-event board: the mouse pressed on the card, moved to the column, released.
		drag := func(card, column string) {
			fx, fy := f.centerOf(testid(card))
			tx, ty := f.centerOf(testid(column))
			f.mouse(chromedp.MousePressed, fx, fy)
			f.mouse(chromedp.MouseMoved, fx+20, fy)
			for i := 1; i <= 10; i++ {
				k := float64(i) / 10
				f.mouse(chromedp.MouseMoved, fx+20+(tx-fx-20)*k, fy+(ty-fy)*k)
			}
			f.mouse(chromedp.MouseReleased, tx, ty)
		}
		drag("card-fix-payment-bug", "column-done")
		f.visible(`[data-testid="column-done"] [data-testid="card-fix-payment-bug"]`)
		drag("card-refactor-onboarding", "column-in-progress")
		f.visible(text("Update pricing page"))
		f.tap(text("Submit board"))
		f.visible(text("Board matches the goal"))
	},

	"control_inventory": func(f *flow) {
		f.open("control-inventory")
		f.tap(text("Agree to terms"))
		f.tap(text("Medium"))
		f.visible(text("terms agreed, size Medium"))
		f.tap(text("Agree to terms"))
		f.visible(text("terms not agreed, size Medium"))
		f.tap(text("Express"))
		f.visible(text("Express delivery selected"))
		f.tap(text("Hold me"))
		f.visible(text("tapped"))
		// A long press: the mouse held on the button past its 500 ms.
		x, y := f.centerOf(text("Hold me"))
		f.mouse(chromedp.MousePressed, x, y)
		time.Sleep(800 * time.Millisecond)
		f.mouse(chromedp.MouseReleased, x, y)
		f.visible(text("long-pressed"))
		f.tap(text("Double-click me"))
		f.visible(text("clicked once"))
		dx, dy := f.point(text("Double-click me"))
		f.do(chromedp.MouseClickXY(dx, dy, chromedp.ClickCount(2)))
		f.visible(text("double-clicked"))
		f.tap(text("Open details"))
		f.visible(text("on details"))
		f.do(chromedp.NavigateBack())
		f.visible(text("back on the inventory"))
	},

	"onboarding_wizard": func(f *flow) {
		f.open("onboarding-wizard")
		// The fields have no label, id or placeholder of their own: each by the div that names it,
		// just before it; a toggle is the div after its label, in its row.
		after := func(label, tag string) string {
			return fmt.Sprintf(`//div[normalize-space()="%s"]/following-sibling::%s[1]`, label, tag)
		}
		fill := func(label, value string) { f.typ(after(label, "input"), value) }
		see := func(t string) { f.visible(text(t)) }
		press := func(t string) { f.tap(text(t)) }
		see("Step 1 of 5")
		fill("Full name", "Maria Novak")
		fill("Email", "maria.novak@example.com")
		fill("Phone", "+48 601 222 333")
		press("Next")
		see("Step 2 of 5")
		fill("Street", "Krucza 12")
		fill("City", "Warsaw")
		fill("Postal code", "00-585")
		press("Choose")
		press("Poland")
		press("Next")
		see("Step 3 of 5")
		see("June 2026")
		for i := 0; i < 3; i++ {
			press("«")
		}
		for i := 0; i < 6; i++ {
			press("‹")
		}
		for i := 0; i < 3; i++ {
			press("‹ month")
		}
		see("March 1990")
		press("14")
		see("Selected: March 14, 1990")
		press("Choose")
		press("Product designer")
		for i := 0; i < 7; i++ {
			press("+")
		}
		press("Next")
		see("Step 4 of 5")
		for _, label := range []string{"Product updates", "SMS alerts", "Weekly digest"} {
			f.tap(after(label, "div"))
		}
		press("Studio")
		press("Next")
		see("Step 5 of 5")
		see("Maria Novak · maria.novak@example.com · +48 601 222 333")
		see("Krucza 12, 00-585 Warsaw, Poland")
		see("Born March 14, 1990 · Product designer · 7 years")
		see("Plan: Studio")
		fill("Support PIN from the brief", "8412")
		f.tap(after("I confirm the details are correct", "div"))
		press("Finish")
		see("Onboarding complete")
		see("Welcome aboard, Maria Novak")
	},

	"native_dialogs": func(f *flow) {
		f.open("native-dialogs")
		expected := [][]string{{"Place this order?"}, {"Enter your gift code", "GIFT-7"}, {"Order placed. Thank you!"}}
		seen := f.answerDialogs(expected)
		f.tap(text("Place order"))
		f.visible(text("Order placed with code GIFT-7"))
		f.seen(seen, expected)
	},
}
