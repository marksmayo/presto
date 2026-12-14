"""A web flow of bench/web-flows as Maestro runs it on iOS: in the simulator's Safari.

    python3 bench/ci/safari-maestro-flow.py <flow name> <output file>

The flow's `url:` becomes an openLink after Safari's own launchApp; the flow's own launchApp
step (which clears a web app's state) is dropped, and its other steps are kept as written.
"""
import re
import sys

name, dest = sys.argv[1], sys.argv[2]
text = open(f"bench/web-flows/{name}.yaml", encoding="utf8").read()
header, body = text.split("\n---\n", 1)
url = re.search(r"^url: (.+)$", header, re.M).group(1).strip()
body = re.sub(r"^- launchApp:\n(    .*\n)*", "", body, flags=re.M)
with open(dest, "w", encoding="utf8") as out:
    out.write(f"appId: com.apple.mobilesafari\n---\n- launchApp\n- openLink: {url}\n{body}")
