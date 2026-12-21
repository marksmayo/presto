"""Tests of bench/ci/safari-ios-flows.py: python -m unittest discover -s bench/ci -p "test_*.py"."""
import importlib.util
import os
import re
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("flows", os.path.join(HERE, "safari-ios-flows.py"))
flows = importlib.util.module_from_spec(spec)
spec.loader.exec_module(flows)


CONTINUE = "- tapOn:\n    text: Continue\n    optional: true\n"
TO_TOP = r"- repeat:\n    times: (\d+)\n    while:\n      notVisible: Onboarding Wizard\n    commands:\n      - swipe:\n          start: 50%,\d+%\n          end: 50%,\d+%\n          duration: \d+\n- swipe:\n    start: 50%,\d+%\n    end: 50%,\d+%\n    duration: \d+\n"
# Check run 50748069742: the key bar's Next, Previous and Done are named in both tools' trees; the space key is an id, not a text.
RETRY_NAME = r"(?:- repeat:\n    times: \d+\n    while:\n      notVisible:\n        id: space\n    commands:\n      - tapOn:\n          point: \d+%,\d+%\n)?"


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

    # Run 50707601843 (5 iterations): Maestro's own scroll stopped as soon as the Claim button was inside
    # the screen, but Safari's tree lists the rows the feed's box cuts off (the feed ends at 671 pt of 896,
    # the button was at 761 pt: tapped on the page's empty part, or on Safari's toolbar, whose More menu
    # opened), and presto's own drag started at 75% of the screen (672 pt), a point below the box, so the
    # feed never moved. The feed is swiped inside its box, slowly (no glide), until the button is above the
    # page's "alert" line (729 pt), then once more a little, so the button is inside the box.
    def test_the_feed_is_swiped_inside_its_box_until_the_button_is_inside_it(self):
        text = flows.translate("infinite_scroll")
        self.assertNotIn("- scrollUntilVisible", text)
        m = re.search(r"- repeat:\n    times: (\d+)\n    while:\n      notVisible:\n        text: Claim\n        above: alert\n    commands:\n      - swipe:\n          start: 50%,(\d+)%\n          end: 50%,(\d+)%\n          duration: (\d+)\n", text)
        self.assertIsNotNone(m, text)
        times, sy, ey, duration = map(int, m.groups())
        self.assertGreaterEqual(times, 40, "item 138 is about 8700 pt down: 29 swipes of 305 pt")
        # The feed's box is 192 to 671 pt of 896 (21% to 74%): both ends inside it, a swipe of 300 to 400 pt.
        for y in (sy, ey):
            self.assertTrue(24 <= y <= 72, y)
        self.assertTrue(300 <= (sy - ey) * 896 // 100 <= 400, (sy, ey))
        self.assertGreaterEqual(duration, 1500, "slow: a quick swipe glides on")

    def test_after_the_search_the_feed_is_moved_a_little_so_the_button_is_inside_its_box(self):
        text = flows.translate("infinite_scroll")
        m = re.search(r"      - swipe:\n.*\n- swipe:\n    start: 50%,(\d+)%\n    end: 50%,(\d+)%\n    duration: (\d+)\n- assertVisible: Golden Ticket\n", text, re.S)
        self.assertIsNotNone(m, text)
        sy, ey, duration = map(int, m.groups())
        # The button is between 424 and 729 pt when the search ends: 79 to 111 pt up puts it at 240 to 640 pt.
        self.assertTrue(85 <= (sy - ey) * 896 // 100 <= 105, (sy, ey))
        self.assertGreaterEqual(duration, 500)

    # Run 50707601843: five of eleven presto runs found the page blank (the tree has IsPageLoaded=false,
    # the page never came), so the link is opened again, up to three times, while the title is missing.
    def test_the_link_is_opened_again_while_the_page_is_blank(self):
        text = flows.translate("infinite_scroll")
        self.assertIn("- repeat:\n    times: 3\n    while:\n      notVisible: Infinite Scroll\n    commands:\n      - openLink: http://127.0.0.1:4280/e/infinite-scroll\n", text)
        self.assertLess(text.index("notVisible: Infinite Scroll"), text.index("above: alert"))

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

    # Run 50707601843: a tap on a label (a div) puts the cursor nowhere: in Maestro's run no keyboard came
    # and nothing was typed (Maestro cannot Tab into a field either); in presto's, the Tab after the label
    # of Email or Phone typed into nothing. The Full name box is tapped itself (the page is unscrolled:
    # its field is at 697 pt of 896, 78%), and the fields after it are reached with Safari's own next-field
    # arrow, in the bar above the keyboard (at 99 pt, 516 pt in presto's picture: 24%,58%).
    def test_the_first_wizard_field_is_tapped_itself_and_the_next_ones_by_the_keyboards_arrow(self):
        text = flows.translate("onboarding_wizard")
        self.assertNotIn("- tapOn: Full name\n", text)
        self.assertNotIn("- tapOn: Email\n", text)
        self.assertNotIn("- tapOn: Phone\n", text)
        m = re.search(r"- tapOn:\n    point: (\d+)%,(\d+)%\n" + RETRY_NAME + r"(?:- takeScreenshot: .*\n)?- inputText: Maria Novak\n", text)
        self.assertIsNotNone(m, text)
        self.assertTrue(40 <= int(m.group(1)) <= 60 and 76 <= int(m.group(2)) <= 80, m.groups())
        arrow = r"- tapOn:\n    point: 24%,58%\n"
        self.assertRegex(text, rf"- inputText: Maria Novak\n(?:- takeScreenshot: .*\n)?{CONTINUE}{arrow}- inputText: maria.novak@example.com\n(?:- takeScreenshot: .*\n)?{arrow}- inputText: \+48 601 222 333\n")

    # Check run 50748069742: Maestro 9 of 10 and presto 4 of 11 got to step 2 (Street asserted) and then the two
    # bare swipes down took the page to its top and pulled it past: Safari's pull-to-refresh reloaded the wizard
    # (step 1, every field empty, in the picture after the swipes; "Choose" not on the page, 10 of 10 failed
    # there). Each swipe is now short and slow, in a loop that stops when the page title is in sight, followed by
    # one small nudge to the very top: nothing pulls far past the top. Street's box is then at 359 to 420 pt of 896.
    def test_step_two_is_taken_to_its_top_by_short_slow_swipes_that_stop_at_the_title(self):
        text = flows.translate("onboarding_wizard")
        m = re.search(r"- assertVisible: Street\n" + TO_TOP + r"- waitForAnimationToEnd\n(?:- takeScreenshot: .*\n)?- tapOn:\n    point: (\d+)%,(\d+)%\n", text)
        self.assertIsNotNone(m, text)
        self.assertTrue(40 <= int(m.group(2)) <= 60 and 41 <= int(m.group(3)) <= 45, m.groups())

    def test_no_swipe_of_the_wizard_is_bare_or_longer_than_a_fifth_of_the_screen_or_quick(self):
        text = flows.translate("onboarding_wizard")
        swipes = re.findall(r"- swipe:\n( +)start: 50%,(\d+)%\n +end: 50%,(\d+)%\n +duration: (\d+)\n", text)
        self.assertEqual(len(swipes), 4, "two swipes (the loop's and the nudge) at each of the two page tops")
        self.assertEqual(text.count("- swipe:"), len(swipes), "every swipe has a duration")
        for indent, start, end, duration in swipes:
            self.assertLess(int(start), int(end), "a finger moving down takes the page to its top")
            self.assertLessEqual(int(end) - int(start), 20)
            self.assertGreaterEqual(int(duration), 1000, "slow: a quick swipe glides on past the top")
        self.assertEqual(len(re.findall(r"^- swipe:$", text, re.M)), 2, "the two nudges are outside any loop")
        self.assertEqual(text.count("      - swipe:\n"), 2, "the two loops")

    def test_the_address_fields_are_reached_the_same_way_and_the_keyboard_is_put_away_before_the_country(self):
        text = flows.translate("onboarding_wizard")
        self.assertNotIn("- tapOn: Street\n", text)
        self.assertNotIn("- tapOn: City\n", text)
        self.assertNotIn("- tapOn: Postal code\n", text)
        arrow = r"- tapOn:\n    point: 24%,58%\n"
        self.assertRegex(text, r"- inputText: Krucza 12\n(?:- takeScreenshot: .*\n)?" + CONTINUE + arrow + r"- inputText: Warsaw\n" + arrow + r"- inputText: 00-585\n(?:- takeScreenshot: .*\n)?- tapOn: Done\n- tapOn: Choose\n")

    # Check run 50727416851, presto's picture: iOS puts its "Speed up your typing" tip over the keyboard the
    # first time one is up in step 2, which covers the arrow bar (516 pt); its Continue button closes it.
    def test_the_keyboard_tip_is_closed_if_it_is_there_before_the_first_arrow_of_each_step(self):
        text = flows.translate("onboarding_wizard")
        self.assertEqual(len(re.findall(re.escape(CONTINUE), text)), 2, text)
        self.assertRegex(text, r"- inputText: Maria Novak\n(?:- takeScreenshot: .*\n)?" + CONTINUE)

    # Check run 50727416851: the PIN has no Tab to come after (the wizard's other fields found that out) and
    # its box is not in the tree while it is empty, so it is tapped by the places it can be in on the review
    # page (at its top), a step of 4% (36 pt, the box is 42) from the first until the keyboard is up.
    def test_the_pin_box_is_found_by_tapping_down_the_review_page_until_the_keyboard_is_up(self):
        text = flows.translate("onboarding_wizard")
        self.assertNotIn("- pressKey: Tab\n", text)
        self.assertNotIn("- tapOn: Support PIN from the brief\n", text)
        guarded = re.findall(r"- runFlow:\n    when:\n      notVisible:\n        id: space\n    commands:\n      - tapOn:\n          point: 94%,(\d+)%\n      - inputText: '8412'\n", text)
        ys = [int(y) for y in guarded]
        self.assertGreaterEqual(len(ys), 8, text)
        self.assertEqual(ys, sorted(ys))
        self.assertTrue(all(b - a <= 4 for a, b in zip(ys, ys[1:])), ys)
        self.assertTrue(ys[0] <= 40 and ys[-1] >= 68, ys)
        self.assertEqual(text.count("inputText: '8412'"), len(ys), "typed after each tap, in the same guarded step")
        self.assertIn("- takeScreenshot: dbg-wizard-review-top", text)

    # Check run 50748069742: the keyboard's space key is the id "space" with the text " " (both trees), so
    # `notVisible: space` (a text) was true with the keyboard up: every guarded tap would have typed 8412 again.
    def test_the_keyboard_is_known_by_the_space_keys_id_not_a_text(self):
        for name in flows.FLOWS:
            self.assertNotIn("notVisible: space\n", flows.translate(name), name)

    def test_the_review_page_is_taken_to_its_top_the_same_way_and_the_keyboard_put_away_after_the_pin(self):
        text = flows.translate("onboarding_wizard")
        self.assertRegex(text, r"- takeScreenshot: dbg-wizard-review-\$\{Date.now\(\)\}\n" + TO_TOP + r"- waitForAnimationToEnd\n- takeScreenshot: dbg-wizard-review-top-")
        self.assertRegex(text, r"- takeScreenshot: dbg-wizard-pin-typed-\$\{Date.now\(\)\}\n- tapOn: Done\n- tapOn:\n    text: 'Off'\n    rightOf: I confirm")

    # Check run 50748069742, presto's tree with the keyboard up: the key bar has its own "Previous", "Next" and
    # "Done", so `tapOn: Next` (and the scroll to it, finished at 0 ms) was the bar's down arrow: the page's Next
    # was never pressed (presto-3: still step 1, keyboard up, all three fields filled).
    def test_the_keyboard_is_put_away_by_its_done_before_the_pages_next_is_pressed(self):
        text = flows.translate("onboarding_wizard")
        self.assertRegex(text, r"- inputText: \+48 601 222 333\n(?:- takeScreenshot: .*\n)?- tapOn: Done\n- scrollUntilVisible:\n    element: Next\n- tapOn: Next\n- assertVisible: Street\n")

    # Check run 50748069742, presto-0: the tap on the name box brought no keyboard up (Full name stayed empty,
    # "Full name does not match the brief"); it is tapped again, twice at most, while no space key is on screen.
    def test_the_name_box_is_tapped_again_while_there_is_no_keyboard(self):
        text = flows.translate("onboarding_wizard")
        self.assertIn("- tapOn:\n    point: 50%,77%\n- repeat:\n    times: 2\n    while:\n      notVisible:\n        id: space\n    commands:\n      - tapOn:\n          point: 50%,77%\n", text)

    # Check run 50748069742: every rewarm of presto found the page blank (OpenLink 23 to 36 s, "Account" never
    # there) after a failed run, as in infinite_scroll.
    def test_the_wizards_link_is_opened_again_while_the_page_is_blank(self):
        text = flows.translate("onboarding_wizard")
        self.assertIn("- repeat:\n    times: 3\n    while:\n      notVisible: Onboarding Wizard\n    commands:\n      - openLink: http://127.0.0.1:4280/e/onboarding-wizard\n- assertVisible: Account\n", text)

    # Check run 50727416851, Maestro's last picture: its tree has "Order placed with code " and "GIFT-7" as two
    # elements, so the whole message matched none (5 of 5 runs failed on the last assert, with it on the screen).
    def test_the_end_message_is_asserted_in_its_two_parts(self):
        text = flows.translate("native_dialogs")
        self.assertNotIn("- assertVisible: Order placed with code GIFT-7\n", text)
        self.assertTrue(text.endswith("- tapOn: Close\n- assertVisible: Order placed with code.*\n- assertVisible: GIFT-7\n"), text)

    # Check run 50727416851, presto: the confirm never showed ("Order was cancelled" on the page, 5 of 5 runs):
    # presto taps an element again when the screen has not changed after the tap, and the second tap, at the
    # button's middle, lands on the confirm's Cancel. A tap on a point is not taken again; the button is at 219
    # to 263 pt (24 to 29%) on the page just loaded.
    def test_place_order_is_tapped_by_its_point_so_it_is_not_tapped_again_through_the_confirm(self):
        text = flows.translate("native_dialogs")
        self.assertNotIn("- tapOn: Place order\n", text)
        m = re.search(r"- tapOn:\n    point: (\d+)%,(\d+)%\n(?:- takeScreenshot: .*\n)?- assertVisible: Place this order\?\n", text)
        self.assertIsNotNone(m, text)
        self.assertTrue(40 <= int(m.group(1)) <= 60 and 25 <= int(m.group(2)) <= 28, m.groups())

    # Run 50691816312, presto's screenshots: the prompt's box has no cursor and no keyboard when the
    # code is typed, so the text went nowhere ("Invalid gift code" in both tools). The box is tapped first.
    def test_the_prompts_box_is_tapped_before_the_gift_code_is_typed(self):
        text = flows.translate("native_dialogs")
        m = re.search(r"- assertVisible: Enter your gift code\n(?:- takeScreenshot: .*\n)?- tapOn:\n    point: (\d+)%,(\d+)%\n(?:- takeScreenshot: .*\n)?- inputText: GIFT-7\n", text)
        self.assertIsNotNone(m, text)
        self.assertTrue(40 <= int(m.group(1)) <= 60 and 44 <= int(m.group(2)) <= 50, m.groups())

    # Run 50707601843: the alert's button in Safari is Close, not OK: the flow waited 20 s for an OK that is
    # not there in 4 of 5 Maestro runs and the warm-up, and left the alert up, so the next run's confirm
    # was cancelled by it (presto: "Order was cancelled" on the page, 5 of 5 failed on the first assert).
    def test_the_alerts_button_is_close_not_ok(self):
        text = flows.translate("native_dialogs")
        self.assertIn("- assertVisible: Order placed. Thank you!\n- tapOn: Close\n", text)
        self.assertEqual(text.count("- tapOn: OK\n"), 2, "the confirm's and the prompt's")

    # Run 50691816312: the button is tapped again when the first tap only stopped the feed gliding; it is
    # optional because a claimed ticket has no button.
    def test_the_claim_button_is_tapped_again_only_if_it_is_still_there(self):
        text = flows.translate("infinite_scroll")
        self.assertIn("- tapOn: Claim\n- tapOn:\n    text: Claim\n    optional: true\n", text)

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
    def test_the_infinite_feed_is_searched_for_the_ticket_by_swipes_with_a_cap(self):
        # Item 138 of a feed loading 20 at a time: about 29 swipes; the cap is twice that.
        text = flows.translate("infinite_scroll")
        self.assertRegex(text, r"- repeat:\n    times: (4\d|[5-9]\d)\n")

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
