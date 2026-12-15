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
        text = flows.translate("new_tab_flow")
        self.assertIn("- tapOn: Back\n", text)
        self.assertNotIn("\n- back\n", text)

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
