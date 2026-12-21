"""The web flows of bench/web-flows as the iOS field of Safari runs them (bench/web-flows/safari-ios).

    python3 bench/ci/safari-ios-flows.py            # rewrite the folder from the flows named below
    python3 bench/ci/safari-ios-flows.py --check    # fail if the folder is not what this writes

A flow there is its source's steps, unchanged, in the simulator's Safari: appId
com.apple.mobilesafari; Safari brought forward as it is (not stopped and started: that brings its
first-run tip back and takes 20 s or more); then an openLink to the flow's url. The same file is
run by every tool of the field (presto, Maestro). The flows are the ones whose steps name text on
the page: Safari's accessibility tree has no ids, and its position selectors, scrolls by script and
`login_form`'s Save Password sheet are not for it (see bench/results/s2-plan.md).
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SOURCE = os.path.join(ROOT, "bench", "web-flows")
OUT = os.path.join(SOURCE, "safari-ios")

# Every web flow: none is left out for what Safari's accessibility tree cannot name (that is for
# presto and the other tools to handle, or to fail on, in the table).
FLOWS = sorted(f[: -len(".yaml")] for f in os.listdir(SOURCE) if f.endswith(".yaml"))

# What Safari's tree calls a thing, where it is not what the page draws: a button whose visible
# text is a glyph is named by its aria-label, and Safari has its own Back button in the toolbar
# (Maestro's `back` is Android's key). Each is (the step as the flow has it, as Safari names it).
# iOS's "Speed up your typing" tip covers the keyboard's arrow bar once; its button closes it, when it is there.
CONTINUE = "- tapOn:\n    text: Continue\n    optional: true\n"
# Check run 50748069742: two long swipes down took the page to its top and pulled it past it, and Safari's
# pull-to-refresh reloaded the wizard (step 1, empty). A page is taken to its top by short slow swipes (134 pt,
# 1.5 s: no glide) while the page title is out of sight, then one nudge of 72 pt to the very top.
TO_TOP = ("- repeat:\n    times: 20\n    while:\n      notVisible: Onboarding Wizard\n    commands:\n      - swipe:\n          start: 50%,40%\n          end: 50%,55%\n          duration: 1500\n"
          "- swipe:\n    start: 50%,40%\n    end: 50%,48%\n    duration: 1200\n")
# The key bar above the keyboard has its own Previous, Next and Done (a tap on "Next" with the keyboard up is its
# down arrow, not the page's button); Done puts the keyboard away.
DONE = "- tapOn: Done\n"
# The keyboard's space key is the id "space" (its text is a blank), so a keyboard is up when that id is.
NO_KEYBOARD = "notVisible:\n        id: space\n"

REWRITES = {
    "context_menu_trap": [("    text: '\u22ef'\n", "    text: 'More actions for.*'\n")],
    # The no-match message wraps on the phone; presto joins wrapped lines only for a pattern that is
    # plain text, which a bare "." at the end is not.
    "playbook_cleanup": [
        ("    text: '\u22ef'\n", "    text: 'More actions for.*'\n"),
        ("Draft\".'\n", "Draft\"\\.'\n"),
    ],
    # Presto scrolls this table at about 16 rows a second on the phone: row 4322 is about 270 s down.
    "virtualized_table": [("    timeout: 140000\n", "    timeout: 360000\n")],
    # Safari's Back did not return to the first tab (5 of 5 runs of 49750626329), so the code was typed
    # on the second tab's page. The page checks only the code typed, so the copied code is typed into
    # the page opened again where the tool is, which is the same page in either tab.
    "new_tab_flow": [("- back\n", "- openLink: http://127.0.0.1:4280/e/new-tab-flow\n")],
    "control_inventory": [("- back\n", "- tapOn: Back\n")],
    # The page's ids are not in Safari's tree: its text and controls are, so an id is the text the
    # tree shows for it. A "$" is a text of its own there, so an amount is its number; a button
    # that is one of several of the same text is the nth of them, in page order.
    # The results are buttons Safari names with their text twice; the bare name is also the bold
    # span of the instruction paragraph above them, and it is that a tap on it would land on.
    # Item 138 of a feed that loads 20 at a time, after 400 ms: about 25 to 30 s at the rate seen,
    # over the default 20 s.
    # Run 50707601843: Maestro's own scroll stopped as soon as the Claim button was inside the screen, but
    # Safari's tree lists the rows the feed's box cuts off (the box ends at 671 pt of 896; the button was
    # at 761 pt: a tap on the page's empty part, or on Safari's toolbar, whose More menu opened), and
    # presto's own drag starts at 75% of the screen (672 pt), a point below the box, so its feed never
    # moved. The feed is swiped inside its box (70% to 36%, 305 pt, slowly: a quick swipe glides on) until
    # the button is above the page's "alert" line (729 pt), so it is 424 to 729 pt; one more swipe of 99 pt
    # puts it at 325 to 630 pt, inside the box. The first tap may only stop a glide, so it is tapped again
    # while there is a button. Five of eleven presto runs found the page blank (IsPageLoaded=false), so
    # the link is opened again while the title is missing.
    "infinite_scroll": [
        ("# The feed loads more as it scrolls, until the Golden Ticket.\n- scrollUntilVisible:\n    element: Claim\n- assertVisible: Golden Ticket\n- tapOn: Claim\n",
         "- repeat:\n    times: 3\n    while:\n      notVisible: Infinite Scroll\n    commands:\n      - openLink: http://127.0.0.1:4280/e/infinite-scroll\n"
         "# The feed loads more as it scrolls, until the Golden Ticket.\n"
         "- repeat:\n    times: 60\n    while:\n      notVisible:\n        text: Claim\n        above: alert\n    commands:\n      - swipe:\n          start: 50%,70%\n          end: 50%,36%\n          duration: 1800\n"
         "- swipe:\n    start: 50%,55%\n    end: 50%,44%\n    duration: 800\n"
         "- assertVisible: Golden Ticket\n"
         "# Temporary: where the button is when it is tapped.\n- takeScreenshot: dbg-feed-before-claim-${Date.now()}\n"
         "- tapOn: Claim\n- tapOn:\n    text: Claim\n    optional: true\n"),
    ],
    # The tree names a button by its aria-label, and this page's labels lie on purpose: the button
    # that says Pay now is "Cancel order" there, the field that says Amount is "Reference" (the
    # first of that name), and Submit payment is "Discard draft". The tree is what both tools read.
    "lying_labels": [
        ("- tapOn: Pay now\n", "- tapOn: Cancel order\n"),
        ("- tapOn:\n    rightOf: Amount\n", "- tapOn:\n    text: Reference\n    index: 0\n"),
        ("- tapOn: Submit payment\n", "- tapOn: Discard draft\n"),
    ],
    # The card is checked by its text. The swipes were the desktop's pixels (430,215 -> 833,267), past
    # the right edge of the phone. The board is pointer events on three columns, touch-action none: a
    # slow drag from the card into the column. Measured on the screenshot of run 50627848030 (414 x 896
    # pt): the first card of Todo is at 257-332 pt (33% centre), the second (after the first has gone)
    # at 341-416 pt (42%); the columns run 219-495 pt, Todo from 18% of the width, In Progress about
    # 50%, Done about 82%. #404's 38% was the gap between the first two cards.
    "kanban_board": [
        ("- assertVisible:\n    id: card-fix-payment-bug\n", "- assertVisible: Fix payment bug\n"),
        ("# Maestro has no drag from one element to another: a swipe between their centres, in the\n# 1280 x 800 window every tool runs in (the second card has moved up when it is dragged).\n",
         "# Maestro has no drag from one element to another: a slow swipe between points, in percent of the\n# phone's screen (the second card has moved up when the first is dragged).\n"),
        ("    start: 430,215\n    end: 833,267\n", "    start: 22%,33%\n    end: 82%,40%\n    duration: 1000\n"),
        ("    start: 430,264\n    end: 632,267\n", "    start: 22%,42%\n    end: 50%,40%\n    duration: 1000\n"),
    ],
    # Maestro's tree splits "Step 1 of 5" into "Step ", "1" and " of 5" (run 50627848030: 5 of 5 runs
    # failed on the first assert with the text on the screen), so a step is known by its section title.
    "onboarding_wizard": [
        # Check run 50748069742: after a failed run every presto rewarm found the page blank (OpenLink 23 to 36 s).
        ("- assertVisible: Step 1 of 5\n", "- repeat:\n    times: 3\n    while:\n      notVisible: Onboarding Wizard\n    commands:\n      - openLink: http://127.0.0.1:4280/e/onboarding-wizard\n- assertVisible: Account\n"),
        ("- assertVisible: Step 2 of 5\n", "- assertVisible: Street\n"),
        ("- assertVisible: Step 3 of 5\n", "- assertVisible: Profile\n"),
        ("- assertVisible: Step 4 of 5\n", "- assertVisible: Preferences\n"),
        ("- assertVisible: Step 5 of 5\n", "- assertVisible: Review\n"),
        # Run 50707601843: a tap on a label (a div) puts the cursor nowhere (Maestro: no keyboard, nothing
        # typed, and it cannot Tab into a field; presto: Email and Phone empty). The Full name box is
        # tapped itself and the next fields by Safari's next-field arrow in the bar above the keyboard
        # (99 pt, 516 pt in presto's picture: 24%,58%); its check mark (89%,58%) puts the keyboard away.
        # Check run 50727416851: the name box is at 666 to 701 pt (or 680 to 715 when the page has moved 14 pt),
        # so 77% (690 pt) is in it either way; step 2's first box was a guess (40%) that was City's in Maestro's
        # picture and Street's nowhere (presto's page stood 126 pt higher): the page is swiped to its top
        # first, where Street's box is at 359 to 420 pt, and tapped at 43% (385 pt). iOS's "Speed up your
        # typing" tip covers the arrow bar once (its Continue closes it, when it is there).
        ("- tapOn: Full name\n- pressKey: Tab\n- inputText: Maria Novak\n- pressKey: Tab\n- inputText: maria.novak@example.com\n- pressKey: Tab\n- inputText: +48 601 222 333\n",
         "# Temporary (Maestro keeps the files in its test folder; presto writes them in its working directory, which the debug step copies): pictures of where the taps leave the page.\n- tapOn:\n    point: 50%,77%\n"
         "- repeat:\n    times: 2\n    while:\n      " + NO_KEYBOARD + "    commands:\n      - tapOn:\n          point: 50%,77%\n"
         "- takeScreenshot: dbg-wizard-after-name-tap-${Date.now()}\n"
         "- inputText: Maria Novak\n- takeScreenshot: dbg-wizard-after-name-${Date.now()}\n" + CONTINUE +
         "- tapOn:\n    point: 24%,58%\n- inputText: maria.novak@example.com\n- takeScreenshot: dbg-wizard-after-email-${Date.now()}\n"
         "- tapOn:\n    point: 24%,58%\n- inputText: +48 601 222 333\n- takeScreenshot: dbg-wizard-after-phone-${Date.now()}\n" + DONE),
        ("- tapOn: Street\n- pressKey: Tab\n- inputText: Krucza 12\n- pressKey: Tab\n- inputText: Warsaw\n- pressKey: Tab\n- inputText: 00-585\n- tapOn: Choose\n",
         TO_TOP + "- waitForAnimationToEnd\n- takeScreenshot: dbg-wizard-step2-top-${Date.now()}\n- tapOn:\n    point: 50%,43%\n- takeScreenshot: dbg-wizard-after-street-tap-${Date.now()}\n"
         "- inputText: Krucza 12\n- takeScreenshot: dbg-wizard-after-street-${Date.now()}\n" + CONTINUE +
         "- tapOn:\n    point: 24%,58%\n- inputText: Warsaw\n- tapOn:\n    point: 24%,58%\n- inputText: 00-585\n- takeScreenshot: dbg-wizard-after-postal-${Date.now()}\n"
         + DONE + "- tapOn: Choose\n"),
        ("- assertVisible: Profile\n", "- assertVisible: Profile\n- takeScreenshot: dbg-wizard-profile-${Date.now()}\n"),
        ("- assertVisible: Preferences\n", "- assertVisible: Preferences\n- takeScreenshot: dbg-wizard-preferences-${Date.now()}\n"),
        # Check run 50727416851: the PIN has no Tab to come after and its box is not in the tree while it is
        # empty, so the review page (swiped to its top) is tapped down in steps of 4% (36 pt; the box is
        # 42 pt) at 94% across (clear of the summary's text and its phone-number link), and the PIN typed
        # at the first tap that brings the keyboard up (its space key is then in the tree).
        ("- tapOn: Support PIN from the brief\n- pressKey: Tab\n- inputText: '8412'\n",
         "- takeScreenshot: dbg-wizard-review-${Date.now()}\n" + TO_TOP + "- waitForAnimationToEnd\n- takeScreenshot: dbg-wizard-review-top-${Date.now()}\n"
         + "".join(f"- runFlow:\n    when:\n      {NO_KEYBOARD}    commands:\n      - tapOn:\n          point: 94%,{y}%\n      - inputText: '8412'\n" for y in range(40, 76, 4))
         + "- takeScreenshot: dbg-wizard-pin-typed-${Date.now()}\n" + DONE),
    ],
    # Run 50707601843: the alert's button in Safari is Close, not OK (the flow waited 20 s for an OK, 4 of 5
    # Maestro runs and the warm-up, and left the alert up: the next run's confirm was cancelled by it).
    # Check run 50727416851: presto taps an element again when the screen shows no change after the tap, and
    # the second tap, at the button's middle, landed on the confirm's Cancel ("Order was cancelled", 5 of 5
    # runs): the button is tapped by a point (219 to 263 pt on the page just loaded: 27% is 242 pt). Maestro's
    # tree has the end message as "Order placed with code " and "GIFT-7": two asserts.
    # Temporary: pictures of the confirm and of the prompt before and after the code is typed.
    "native_dialogs": [
        ("- tapOn: Place order\n- assertVisible: Place this order?\n", "- tapOn:\n    point: 50%,27%\n- takeScreenshot: dbg-dialog-confirm-${Date.now()}\n- assertVisible: Place this order?\n"),
        ("- assertVisible: Order placed. Thank you!\n- tapOn: OK\n", "- assertVisible: Order placed. Thank you!\n- tapOn: Close\n"),
        ("- assertVisible: Enter your gift code\n- inputText: GIFT-7\n", "- assertVisible: Enter your gift code\n- takeScreenshot: dbg-dialog-prompt-${Date.now()}\n- tapOn:\n    point: 50%,47%\n- inputText: GIFT-7\n- takeScreenshot: dbg-dialog-typed-${Date.now()}\n"),
        ("- assertVisible: Order placed with code GIFT-7\n", "- assertVisible: Order placed with code.*\n- assertVisible: GIFT-7\n"),
    ],
    "debounced_search": [
        ("- tapOn:\n    id: search-input\n", "- tapOn: Search snacks\n"),
        ("- tapOn: Trail Mix 500 g\n", "- tapOn: Trail Mix 500 g, Trail Mix 500 g\n"),
    ],
    # The raw keys in this page's tree ("btn_purchase_label", "gift_card_amount_option_undefined",
    # "{{recipient_email_label}}", "Total: $NaN") are its aria-labels on purpose (an accessibility
    # trap, not strings that failed to load), and the visible total is aria-hidden: only presto's
    # OCR reads it. The steps use the tree's names, which both tools read; the purchase message
    # at the end names the amount.
    "gift_card_purchase": [
        ("# An amount, a recipient, the purchase.\n", "# An amount, a recipient, the purchase. The controls are named by the page's aria-labels (the\n# raw keys on purpose), and the aria-hidden total is not asserted: the end message names the amount.\n"),
        ("- assertVisible:\n    id: total-amount\n    text: \\$0.00\n", ""),
        ("- tapOn:\n    id: amount-25\n", "- tapOn:\n    text: gift_card_amount_option_undefined\n    index: 1\n"),
        ("- assertVisible:\n    id: total-amount\n    text: \\$25.00\n", ""),
        ("- tapOn: friend@example.com\n", "- tapOn: '\\{\\{recipient_email_label\\}\\}'\n"),
        ("- tapOn:\n    id: buy-button\n", "- tapOn: btn_purchase_label\n"),
    ],
    "cart_totals": [
        ("- assertVisible:\n    id: summary-total\n    text: \\$54.00\n", "- assertVisible: '54.00'\n"),
        ("- tapOn:\n    id: increase-tee\n", "- tapOn:\n    text: '+'\n    index: 0\n"),
        ("- assertVisible:\n    id: quantity-tee\n    text: '3'\n", "- assertVisible: '3'\n"),
        ("- assertVisible:\n    id: line-total-tee\n    text: \\$60.00\n", "- assertVisible: '60.00'\n"),
        ("- assertVisible:\n    id: summary-subtotal\n    text: \\$49.00\n", "- assertVisible: '49.00'\n"),
    ],
    # The chat button is a glyph with an aria-label, and the banner and panel are known by what
    # they say. Safari puts its Save Password sheet up once the email is in: "Not Now" dismisses
    # it, when it is there (an optional tap waits only a moment when it is not).
    "promo_storefront": [
        ("- tapOn: \U0001f4ac\n", "- tapOn: Open support chat\n"),
        ("- assertNotVisible:\n    id: cookie-banner\n", "- assertNotVisible: Accept\n"),
        ("- assertNotVisible:\n    id: chat-panel\n", "- assertNotVisible: Hi! How can we help?\n"),
    ],
    "otp_auto_advance": [
        # The first box only: the page moves the focus on by itself, which is what the flow checks.
        # Each digit is a step of its own (run 50579828444: "4", "9302" and "7" typed, nothing verified).
        ("- tapOn:\n    id: otp-input-0\n", "- tapOn:\n    point: 18%,29%\n"),
        ("- inputText: '9302'\n", "- inputText: '9'\n- inputText: '3'\n- inputText: '0'\n- inputText: '2'\n"),
        ("- assertVisible:\n    id: otp-input-1\n    focused: true\n", ""),
        ("- assertVisible:\n    id: otp-input-5\n    focused: true\n", ""),
    ],
    "login_form": [("- tapOn: Password\n", "- tapOn:\n    text: Not Now\n    optional: true\n- tapOn: Password\n")],
    "order_history": [("- assertVisible:\n    id: settings-panel\n", "- assertVisible: 'Email: alex@example.com'\n")],
    "saved_addresses": [
        ("- tapOn:\n    id: delete-home\n", "- tapOn:\n    text: Delete\n    index: 0\n"),
        ("- assertVisible:\n    id: address-home\n", "- assertVisible: Home\n"),
    ],
    "wishlist": [
        ("- tapOn:\n    id: save-planner\n", "- tapOn:\n    text: \u2661 Save\n    index: 0\n"),
        ("- tapOn:\n    id: save-notebook\n", "- tapOn:\n    text: \u2661 Save\n    index: 1\n"),
        ("- assertVisible:\n    id: save-planner\n    text: \u2665 Saved\n", "- assertVisible: \u2665 Saved\n"),
        ("- assertVisible:\n    id: save-pen\n    text: \u2661 Save\n", "- assertVisible: \u2661 Save\n"),
    ],
}


# A sheet with a "Not Now" button can be in front of the page when a flow starts (3 of 5 login_form
# runs: the Email tap took 20 s and the typed email was lost to the sheet). Each is (the step, the
# optional dismissal put before it); a run with no sheet waits only a moment on the tap.
SHEET_FIRST = {
    "login_form": ("- tapOn: Email\n", "- tapOn:\n    text: Not Now\n    optional: true\n"),
}


def translate(name):
    text = open(os.path.join(SOURCE, f"{name}.yaml"), encoding="utf8", newline="").read().replace("\r\n", "\n")
    header, body = text.split("\n---\n", 1)
    url = re.search(r"^url: (.+)$", header, re.M).group(1).strip()
    title = re.search(r"^name: (.+)$", header, re.M)
    steps = re.sub(r"^- launchApp:\n(    .*\n)*", "", body, flags=re.M)
    for old, new in REWRITES.get(name, []):
        assert old in steps, f"{name}: {old!r} is not in its steps"
        steps = steps.replace(old, new)
    for name_, (step, sheet) in SHEET_FIRST.items():
        if name_ == name:
            assert step in steps, f"{name}: {step!r} is not in its steps"
            steps = steps.replace(step, sheet + step, 1)
    head = f"# {title.group(1).strip()} in the simulator's Safari: the flow of bench/web-flows/{name}.yaml, translated by bench/ci/safari-ios-flows.py.\n" if title else ""
    return f"{head}appId: com.apple.mobilesafari\n---\n- launchApp:\n    stopApp: false\n- openLink: {url}\n{steps}"


def main():
    check = "--check" in sys.argv
    wanted = {f"{n}.yaml": translate(n) for n in FLOWS}
    if check:
        have = sorted(os.listdir(OUT)) if os.path.isdir(OUT) else []
        bad = [n for n in have if n not in wanted] + [n for n in wanted if n not in have]
        for n, t in wanted.items():
            if n in have and open(os.path.join(OUT, n), encoding="utf8", newline="").read().replace("\r\n", "\n") != t:
                bad.append(n)
        if bad:
            sys.exit(f"bench/web-flows/safari-ios is not what bench/ci/safari-ios-flows.py writes: {sorted(set(bad))}")
        return
    os.makedirs(OUT, exist_ok=True)
    for stale in os.listdir(OUT):
        if stale not in wanted:
            os.remove(os.path.join(OUT, stale))
    for n, t in wanted.items():
        with open(os.path.join(OUT, n), "w", encoding="utf8", newline="") as f:
            f.write(t)
    print(f"wrote {len(wanted)} flows to {OUT}")


if __name__ == "__main__":
    main()
