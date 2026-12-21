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
    # Run 50627848030: Maestro's own scroll reached the Claim button in 5 of 5 runs; presto's did not
    # move the feed. #404's 16 swipes first made Maestro's search fail in 0 of 5 (run 50619215102), so
    # the flow has none: the search alone, with the longer wait.
    # Run 50691816312: both tools found the button and tapped it, and the page never said it was claimed:
    # a touch on a feed that is still gliding only stops it, so the button is tapped twice (a second tap
    # on a claimed ticket changes nothing).
    "infinite_scroll": [
        ("- scrollUntilVisible:\n    element: Claim\n", "- scrollUntilVisible:\n    element: Claim\n    timeout: 60000\n"),
        ("- tapOn: Claim\n", "- tapOn: Claim\n- tapOn: Claim\n"),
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
        ("- assertVisible: Step 1 of 5\n", "- assertVisible: Account\n"),
        ("- assertVisible: Step 2 of 5\n", "- assertVisible: Street\n"),
        ("- assertVisible: Step 3 of 5\n", "- assertVisible: Profile\n"),
        ("- assertVisible: Step 4 of 5\n", "- assertVisible: Preferences\n"),
        ("- assertVisible: Step 5 of 5\n", "- assertVisible: Review\n"),
        # Run 50691816312: a Tab typed after a field took the focus and the keyboard away (Email and Phone
        # stayed empty), while a tap on a label and one Tab reached the Full name box. Each field is reached so.
        ("- pressKey: Tab\n- inputText: maria.novak@example.com\n", "- tapOn: Email\n- pressKey: Tab\n- inputText: maria.novak@example.com\n"),
        ("- pressKey: Tab\n- inputText: +48 601 222 333\n", "- tapOn: Phone\n- pressKey: Tab\n- inputText: +48 601 222 333\n"),
        ("- pressKey: Tab\n- inputText: Warsaw\n", "- tapOn: City\n- pressKey: Tab\n- inputText: Warsaw\n"),
        ("- pressKey: Tab\n- inputText: 00-585\n", "- tapOn: Postal code\n- pressKey: Tab\n- inputText: 00-585\n"),
        # Temporary (the files are in /tmp/presto-shots, which the workflow uploads): pictures of where a field tap leaves the page and of what the Tabs did.
        ("- tapOn: Full name\n", "- tapOn: Full name\n- takeScreenshot: /tmp/presto-shots/dbg-wizard-after-label-tap-${Date.now()}\n"),
        ("- inputText: Maria Novak\n", "- inputText: Maria Novak\n- takeScreenshot: /tmp/presto-shots/dbg-wizard-after-first-input-${Date.now()}\n"),
        ("- inputText: maria.novak@example.com\n", "- inputText: maria.novak@example.com\n- takeScreenshot: /tmp/presto-shots/dbg-wizard-after-second-input-${Date.now()}\n"),
    ],
    # Temporary: pictures of the prompt before and after the code is typed.
    "native_dialogs": [
        ("- assertVisible: Enter your gift code\n- inputText: GIFT-7\n", "- assertVisible: Enter your gift code\n- takeScreenshot: /tmp/presto-shots/dbg-dialog-prompt-${Date.now()}\n- tapOn:\n    point: 50%,47%\n- inputText: GIFT-7\n- takeScreenshot: /tmp/presto-shots/dbg-dialog-typed-${Date.now()}\n"),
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
