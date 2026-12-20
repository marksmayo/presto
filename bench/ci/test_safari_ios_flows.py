"""Tests of bench/ci/safari-ios-flows.py: python -m unittest discover -s bench/ci -p "test_*.py"."""
import importlib.util
import os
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
        for name in ("new_tab_flow", "control_inventory"):
            text = flows.translate(name)
            self.assertIn("- tapOn: Back\n", text, name)
            self.assertNotIn("\n- back\n", text, name)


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
        self.assertIn("- tapOn:\n    point: 18%,30%\n- inputText: '4'\n", text)
        self.assertNotIn("- tapOn: Enter code\n", text)
        self.assertNotIn("otp-input", text)
        self.assertIn("- assertVisible: Code verified\n", text)
        self.assertEqual(text.count("- inputText:"), 3, "the digits are typed as before")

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
