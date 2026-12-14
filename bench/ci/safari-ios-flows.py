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

# The flows at least one tool passes in Safari on the iOS simulator (run 49248396273: 15 flows tried, both tools
# failed context_menu_trap, date_picker, native_dialogs, new_tab_flow, playbook_cleanup and stale_dom, whose
# steps need a button with no text of its own, text Safari's tree splits, a system alert or a second tab).
FLOWS = [
    "aria_hidden_flow", "deferred_dialog", "div_soup", "filter_deep_link", "iframe_form",
    "overlay_trap", "price_sorting", "product_reviews", "shadow_dom_form",
]
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SOURCE = os.path.join(ROOT, "bench", "web-flows")
OUT = os.path.join(SOURCE, "safari-ios")


def translate(name):
    text = open(os.path.join(SOURCE, f"{name}.yaml"), encoding="utf8", newline="").read().replace("\r\n", "\n")
    header, body = text.split("\n---\n", 1)
    url = re.search(r"^url: (.+)$", header, re.M).group(1).strip()
    title = re.search(r"^name: (.+)$", header, re.M)
    steps = re.sub(r"^- launchApp:\n(    .*\n)*", "", body, flags=re.M)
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


main()
