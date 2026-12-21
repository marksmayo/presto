"""Tests of bench/ci/safari-ios-flows.py: python -m unittest discover -s bench/ci -p "test_*.py"."""
import importlib.util
import os
import re
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("flows", os.path.join(HERE, "safari-ios-flows.py"))
flows = importlib.util.module_from_spec(spec)
spec.loader.exec_module(flows)


class Translation(unittest.TestCase):
    def test_every_web_flow_is_translated(self):
        self.assertEqual(len(flows.FLOWS), len([f for f in os.listdir(flows.SOURCE) if f.endswith(".yaml")]))
        self.assertGreaterEqual(len(flows.FLOWS), 34)

    def test_a_flow_brings_safari_forward_and_opens_its_link(self):
        for name in flows.FLOWS:
            text = flows.translate(name)
            self.assertIn("appId: com.apple.mobilesafari\n---\n- launchApp:\n    stopApp: false\n- openLink: ", text, name)
            self.assertEqual(text.count("- launchApp:"), 1, f"{name}: the source's own launchApp is left out")

    def test_a_glyph_button_is_found_by_its_aria_label(self):
        for name in ("context_menu_trap", "playbook_cleanup"):
            text = flows.translate(name)
            self.assertIn("text: 'More actions for.*'", text, name)
            self.assertNotIn("⋯", text, name)

    def test_back_is_safaris_button_not_a_key(self):
        text = flows.translate("control_inventory")
        self.assertIn("- tapOn: Back\n", text)
        self.assertNotIn("\n- back\n", text)


    # Safari's tree has no ids and gives a web page's text and controls only; these flows name
    # elements by id, so they are found by what the tree shows (bench/results work notes: the
    # on-screen lists of the discovery run).
    def test_an_id_is_replaced_by_the_text_safari_shows_for_it(self):
        for name in ("cart_totals", "debounced_search", "order_history", "saved_addresses", "wishlist"):
            self.assertNotIn("id:", flows.translate(name), name)

    def test_a_search_box_is_its_label(self):
        self.assertIn("- tapOn: Search snacks\n", flows.translate("debounced_search"))

    def test_an_amount_is_its_number_as_the_tree_splits_the_currency_sign_off(self):
        text = flows.translate("cart_totals")
        for number in ("54.00", "60.00", "49.00"):
            self.assertIn(f"- assertVisible: '{number}'\n", text)
        self.assertNotIn("\\$", text)

    def test_a_row_button_is_the_nth_of_its_text(self):
        text = flows.translate("saved_addresses")
        self.assertIn("- tapOn:\n    text: Delete\n    index: 0\n", text)
        wishlist = flows.translate("wishlist")
        self.assertIn("- tapOn:\n    text: \u2661 Save\n    index: 0\n", wishlist)
        self.assertIn("- tapOn:\n    text: \u2661 Save\n    index: 1\n", wishlist)

    def test_a_panel_is_known_by_its_text(self):
        self.assertIn("- assertVisible: 'Email: alex@example.com'\n", flows.translate("order_history"))


    def test_a_chat_button_is_found_by_its_aria_label_not_its_glyph(self):
        text = flows.translate("promo_storefront")
        self.assertIn("- tapOn: Open support chat\n", text)
        self.assertNotIn("\U0001f4ac", text)
        self.assertNotIn("id:", text)

    def test_the_save_password_sheet_is_dismissed_where_safari_puts_it_up(self):
        text = flows.translate("login_form")
        before_password = text.index("- tapOn: Password\n")
        sheet = text.rindex("- tapOn:\n    text: Not Now\n    optional: true\n")
        self.assertLess(sheet, before_password)
        self.assertLess(text.index("- inputText: tester@tester.army"), sheet, "after the email is in")

    def test_the_code_boxes_are_tapped_by_a_point_under_the_instruction_line(self):
        # Safari's tree has no digit boxes or ids, and a tap on the "Enter code" text focuses
        # nothing (no keyboard came up in 5 of 5 runs), so the digits had no target.
        text = flows.translate("otp_auto_advance")
        self.assertIn("- tapOn:\n    point: 18%,29%\n- inputText: '4'\n", text)
        self.assertNotIn("- tapOn: Enter code\n", text)
        self.assertNotIn("otp-input", text)
        self.assertIn("- assertVisible: Code verified\n", text)

    # Run 50579828444: "4", "9302" and "7" were typed and the page still said "Enter code 493027". A
    # multi-character inputText arrives faster than the page moves its focus on after a box fills,
    # so each digit is a step of its own; one tap, so the page's auto-advance is still what moves
    # from box to box (a guess: it needs a Mac run).
    def test_each_digit_of_the_code_is_typed_by_a_step_of_its_own(self):
        text = flows.translate("otp_auto_advance")
        steps = re.findall(r"^- inputText: (.*)$", text, re.M)
        self.assertEqual(steps, ["'4'", "'9'", "'3'", "'0'", "'2'", "'7'"])
        self.assertEqual(text.count("- tapOn:"), 1, "only the first box is tapped: the page advances the rest")

    # Run 50627848030 (main) against #404's check run 50619215102: with the tool's own scroll alone
    # Maestro reached the Claim button in 5 of 5 runs; with 16 swipes first it found it in 0 of 5. The
    # swipes are not in the flow; the search for the ticket is the tool's own scroll, with a longer wait.
    def test_the_feed_is_searched_by_the_tools_own_scroll_with_no_swipes_before_it(self):
        text = flows.translate("infinite_scroll")
        self.assertNotIn("swipe", text)
        self.assertNotIn("repeat", text)
        self.assertIn("- scrollUntilVisible:\n    element: Claim\n    timeout: 60000\n", text)

    # Run 50579828444: the swipes were the desktop's pixels (430,215 -> 833,267), past the right
    # edge of a 402 pt phone, so no card was ever grabbed.
    def test_the_kanban_drags_are_in_percent_of_the_phone_not_desktop_pixels(self):
        text = flows.translate("kanban_board")
        swipes = re.findall(r"- swipe:\n    start: (.*)\n    end: (.*)\n    duration: (\d+)\n", text)
        self.assertEqual(len(swipes), 2, text)
        for start, end, duration in swipes:
            for point in (start, end):
                x, y = point.split(",")
                self.assertTrue(x.endswith("%") and y.endswith("%"), point)
            self.assertGreaterEqual(int(duration), 600, "slow enough for the page's pointermove events")
        # Card 1 (the first of Todo, the left column) to Done (the right one); then the card that
        # moved up into second place to In Progress (the middle column).
        self.assertTrue(swipes[0][0].startswith("22%,") and swipes[0][1].startswith("82%,"))
        self.assertTrue(swipes[1][0].startswith("22%,") and swipes[1][1].startswith("50%,"))
        # The screenshot of run 50627848030 (414 x 896 pt): the cards are 75 pt tall with 9 pt between,
        # the first at 257-332 pt (29% to 37%), the next below it at 341-416 pt (38% to 46%); the
        # columns run 219-495 pt (24% to 55%). #404's 38% was the gap above the second card.
        first, second = (int(s[0].split(",")[1].rstrip("%")) for s in swipes)
        self.assertTrue(30 <= first <= 36, first)
        self.assertTrue(40 <= second <= 44, second)
        for _, end, _ in swipes:
            self.assertTrue(26 <= int(end.split(",")[1].rstrip("%")) <= 52, end)
        self.assertNotIn("1280 x 800", text)
        self.assertIn("- assertVisible: Update pricing page\n- tapOn: Submit board\n- assertVisible: Board matches the goal\n", text)

    # Run 50627848030: Maestro's tree for the wizard has "Step ", "1" and " of 5" as three elements, so
    # "Step 1 of 5" matched none of them (5 of 5 runs failed on the first assert, with the text on the
    # screen). Each step is known by the title of its section, which is one element.
    def test_the_wizard_steps_are_known_by_their_section_titles_not_by_the_split_step_counter(self):
        text = flows.translate("onboarding_wizard")
        self.assertNotIn("of 5", text)
        titles = re.findall(r"^- assertVisible: (Account|Street|Profile|Preferences|Review)$", text, re.M)
        self.assertEqual(titles, ["Account", "Street", "Profile", "Preferences", "Review"])

    # Run 50691816312, presto's screenshots: a tap on the first label and one Tab put the cursor in the
    # Full name box (keyboard up), but the Tab after the typing took the focus and the keyboard away, and
    # the next text went nowhere (Email and Phone stayed empty). What worked is a tap on a label and one
    # Tab, so each field is reached that way.
    def test_each_wizard_field_is_reached_by_a_tap_on_its_label_and_one_tab(self):
        text = flows.translate("onboarding_wizard")
        self.assertNotRegex(text, r"- inputText: .*\n(- takeScreenshot: .*\n)?- pressKey: Tab\n")
        for label, value in (("Email", "maria.novak@example.com"), ("Phone", "+48 601 222 333"), ("City", "Warsaw"), ("Postal code", "00-585")):
            self.assertRegex(text, rf"- tapOn: {label}\n- pressKey: Tab\n- inputText: {re.escape(value)}\n")

    # Run 50691816312, presto's screenshots: the prompt's box has no cursor and no keyboard when the
    # code is typed, so the text went nowhere ("Invalid gift code" in both tools). The box is tapped first.
    def test_the_prompts_box_is_tapped_before_the_gift_code_is_typed(self):
        text = flows.translate("native_dialogs")
        m = re.search(r"- assertVisible: Enter your gift code\n(?:- takeScreenshot: .*\n)?- tapOn:\n    point: (\d+)%,(\d+)%\n(?:- takeScreenshot: .*\n)?- inputText: GIFT-7\n", text)
        self.assertIsNotNone(m, text)
        self.assertTrue(40 <= int(m.group(1)) <= 60 and 44 <= int(m.group(2)) <= 50, m.groups())

    # Run 50691816312: both tools found the Claim button and tapped it, and the page never said it was
    # claimed: a touch while the feed is still gliding only stops it, so the button is tapped twice.
    def test_the_claim_button_is_tapped_twice_the_first_may_only_stop_the_glide(self):
        text = flows.translate("infinite_scroll")
        self.assertIn("- tapOn: Claim\n- tapOn: Claim\n", text)

    def test_a_sheet_in_front_of_the_login_page_is_dismissed_before_the_email_is_typed(self):
        # In the failing runs a "Not Now" sheet took the email; it is an optional tap, so a run
        # without the sheet only waits a moment.
        text = flows.translate("login_form")
        sheet = "- tapOn:\n    text: Not Now\n    optional: true\n"
        self.assertEqual(text.count(sheet), 2)
        self.assertLess(text.index(sheet), text.index("- tapOn: Email\n"))
        self.assertLess(text.index("- tapOn: Email\n"), text.index("- inputText: tester@tester.army"))
        self.assertLess(text.index("- openLink"), text.index(sheet))

    # The no-match message wraps over two lines on the phone; presto joins wrapped lines only for a
    # plain-text pattern, and an unescaped "." makes the pattern a regex.
    def test_the_no_match_message_ends_in_an_escaped_dot_so_the_pattern_is_plain_text(self):
        text = flows.translate("playbook_cleanup")
        self.assertIn("- assertVisible: 'No playbooks match \"Launch Approval Draft\"\\.'\n", text)
        self.assertNotIn("Draft\".'", text)

    # Presto scrolls this table at about 16 rows a second: row 4322 takes about 270 s, so the
    # source's 140 s is too short on the phone.
    def test_the_table_scroll_has_time_to_reach_the_golden_row(self):
        text = flows.translate("virtualized_table")
        self.assertIn("    timeout: 360000\n", text)
        self.assertNotIn("140000", text)

    # The fixes of safari-ios-harness-fixes-3: what the logs of run 49750626329 showed.
    def test_the_infinite_feed_has_time_to_reach_the_golden_ticket(self):
        # Item 138 of a feed loading 20 at a time: about 25 to 30 s at the rate seen, not the default 20 s.
        self.assertIn("- scrollUntilVisible:\n    element: Claim\n    timeout: 60000\n", flows.translate("infinite_scroll"))

    def test_the_new_tab_is_left_by_opening_the_page_again_not_by_back(self):
        # Safari's Back did not return to the first tab (5 of 5 runs), so the code was typed on the second.
        text = flows.translate("new_tab_flow")
        self.assertNotIn("- tapOn: Back", text)
        self.assertNotIn("\n- back\n", text)
        self.assertLess(text.index("- copyTextFrom:"), text.index("- openLink: http://127.0.0.1:4280/e/new-tab-flow\n", text.index("- copyTextFrom:")))
        self.assertLess(text.index("- openLink: http://127.0.0.1:4280/e/new-tab-flow\n", text.index("- copyTextFrom:")), text.index("- inputText:"))

    def test_lying_labels_are_tapped_by_the_name_the_tree_gives_not_the_one_the_page_draws(self):
        text = flows.translate("lying_labels")
        # Visible "Pay now" is the button whose aria-label is "Cancel order", and the other way round.
        self.assertIn("- tapOn: Cancel order\n", text)
        self.assertNotIn("- tapOn: Pay now", text)
        # The Amount field has the aria-label Reference; "Amount" is not a thing to be right of.
        self.assertNotIn("rightOf", text)
        self.assertIn("- tapOn:\n    text: Reference\n    index: 0\n", text)
        # Submit payment is named Discard draft in the tree.
        self.assertIn("- tapOn: Discard draft\n", text)
        self.assertIn("- assertVisible: Payment sent\n", text)

    def test_the_kanban_card_is_checked_by_its_text_not_an_id(self):
        text = flows.translate("kanban_board")
        self.assertNotIn("id:", text)
        self.assertIn("- assertVisible: Fix payment bug\n", text)

    def test_the_gift_card_form_is_driven_by_the_names_the_tree_has_for_both_tools(self):
        # The raw keys are the page's aria-labels on purpose, not strings that failed to load, and the
        # total is aria-hidden: only presto's OCR reads it, so no step depends on it.
        text = flows.translate("gift_card_purchase")
        self.assertIn("- tapOn:\n    text: gift_card_amount_option_undefined\n    index: 1\n", text)
        self.assertIn("- tapOn: '\\{\\{recipient_email_label\\}\\}'\n", text)
        self.assertIn("- tapOn: btn_purchase_label\n", text)
        self.assertNotIn("id:", text)
        self.assertNotIn("0\\.00", text.split("- tapOn: btn_purchase_label")[0])
        self.assertIn("- assertVisible: A \\$25.00 gift card is on its way.\n", text)


class DebugFolders(unittest.TestCase):
    workflow = open(os.path.join(HERE, "..", "..", ".github", "workflows", "safari-ios-bench.yml"), encoding="utf8", newline="").read().replace("\r\n", "\n")

    def test_the_debug_folders_of_both_tools_are_copied_into_the_workspace(self):
        # presto writes ~/.presto/tests and Maestro ~/.maestro/tests, outside what an upload can see.
        self.assertIn("~/.presto/tests/", self.workflow)
        self.assertIn("~/.maestro/tests/", self.workflow)
        self.assertIn("--exclude '*.mp4'", self.workflow)

    def test_the_debug_folders_are_uploaded_even_when_the_run_failed(self):
        at = self.workflow.index("name: safari-ios-debug-${{ matrix.group }}")
        step = self.workflow[self.workflow.rindex("- uses:", 0, at):at]
        self.assertIn("if: always()", step)
        self.assertIn("path: safari-debug", self.workflow[at:at + 200])
        self.assertIn("safari-debug", self.workflow[:at])

    def test_a_rewrite_that_no_longer_applies_is_an_error(self):
        saved = flows.REWRITES.get("div_soup")
        flows.REWRITES["div_soup"] = [("this is not in the flow\n", "x\n")]
        try:
            with self.assertRaises(AssertionError):
                flows.translate("div_soup")
        finally:
            if saved is None:
                del flows.REWRITES["div_soup"]
            else:
                flows.REWRITES["div_soup"] = saved

    def test_the_folder_is_what_the_script_writes(self):
        for name in flows.FLOWS:
            have = open(os.path.join(flows.OUT, f"{name}.yaml"), encoding="utf8", newline="").read().replace("\r\n", "\n")
            self.assertEqual(have, flows.translate(name), name)


if __name__ == "__main__":
    unittest.main()
