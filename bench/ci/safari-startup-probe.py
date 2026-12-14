"""Where a Safari session's start-up time goes, with no benchmark tool in it.

    python3 bench/ci/safari-startup-probe.py [runs]

Talks to safaridriver over WebDriver classic: start safaridriver, wait for it to answer, create a session, open
a page, delete the session, stop safaridriver; each phase timed, and whether a Safari process was already
running when the run began. Two ways, `runs` times each (default 8):

  restart   a new safaridriver for every session, as a benchmark run that starts its own does;
  kept      one safaridriver, a session after a session.

Prints a table (milliseconds) and a summary: a start-up that is 2 s one run and 10 s the next shows here
whichever tool is on top.
"""
import http.client
import json
import os
import socket
import subprocess
import sys
import time

PAGE = "data:text/html,<title>probe</title><p>probe"


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def call(port, method, path, body=None, timeout=120):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    c.request(method, path, json.dumps(body) if body is not None else None, {"Content-Type": "application/json"} if body is not None else {})
    r = c.getresponse()
    text = r.read().decode("utf8", "replace")
    c.close()
    return r.status, (json.loads(text) if text else {})


def safari_running():
    return subprocess.run(["pgrep", "-x", "Safari"], capture_output=True).returncode == 0


def start_driver():
    port = free_port()
    t0 = time.monotonic()
    proc = subprocess.Popen(["safaridriver", "--port", str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while True:
        try:
            status, body = call(port, "GET", "/status", timeout=2)
            if status == 200 and body.get("value", {}).get("ready"):
                break
        except OSError:
            pass
        if time.monotonic() - t0 > 60:
            raise SystemExit("safaridriver never answered ready")
        time.sleep(0.02)
    return proc, port, (time.monotonic() - t0) * 1000


def session(port):
    t0 = time.monotonic()
    status, body = call(port, "POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "safari", "unhandledPromptBehavior": "ignore"}}})
    sid = body["value"]["sessionId"]
    create = (time.monotonic() - t0) * 1000
    t0 = time.monotonic()
    call(port, "POST", f"/session/{sid}/url", {"url": PAGE})
    navigate = (time.monotonic() - t0) * 1000
    t0 = time.monotonic()
    call(port, "DELETE", f"/session/{sid}")
    delete = (time.monotonic() - t0) * 1000
    return create, navigate, delete


def one_run(keep=None):
    warm = safari_running()
    if keep is None:
        proc, port, ready = start_driver()
    else:
        proc, port, ready = keep
        ready = 0.0
    create, navigate, delete = session(port)
    if keep is None:
        t0 = time.monotonic()
        proc.terminate()
        proc.wait()
        stop = (time.monotonic() - t0) * 1000
    else:
        stop = 0.0
    return warm, ready, create, navigate, delete, stop


def table(title, rows):
    print(f"\n== {title}")
    print(f"{'run':>3} {'Safari up':>9} {'driver ready':>12} {'session':>9} {'navigate':>9} {'delete':>8} {'stop':>6} {'total':>8}")
    for i, (warm, ready, create, navigate, delete, stop) in enumerate(rows, 1):
        total = ready + create + navigate + delete + stop
        print(f"{i:>3} {str(warm):>9} {ready:>12.0f} {create:>9.0f} {navigate:>9.0f} {delete:>8.0f} {stop:>6.0f} {total:>8.0f}")
    totals = sorted(sum(r[1:]) for r in rows)
    print(f"total ms: min {totals[0]:.0f}, median {totals[len(totals) // 2]:.0f}, max {totals[-1]:.0f}")


def ending_run(how):
    """A restart-style run whose end is done the way `how` says; what follows it is what is measured."""
    warm = safari_running()
    proc, port, ready = start_driver()
    t0 = time.monotonic()
    status, body = call(port, "POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "safari", "unhandledPromptBehavior": "ignore"}}})
    sid = body["value"]["sessionId"]
    create = (time.monotonic() - t0) * 1000
    t0 = time.monotonic()
    call(port, "POST", f"/session/{sid}/url", {"url": PAGE})
    navigate = (time.monotonic() - t0) * 1000
    t0 = time.monotonic()
    if how != "no delete":
        call(port, "DELETE", f"/session/{sid}")
    delete = (time.monotonic() - t0) * 1000
    t0 = time.monotonic()
    if how.startswith("wait "):
        time.sleep(float(how.split()[1]))
    if how == "SIGINT":
        proc.send_signal(2)
    elif how == "SIGKILL":
        proc.kill()
    elif how == "quit Safari":
        subprocess.run(["osascript", "-e", 'tell application "Safari" to quit'], capture_output=True)
        time.sleep(1)
        proc.terminate()
    else:
        proc.terminate()
    proc.wait()
    stop = (time.monotonic() - t0) * 1000
    return warm, ready, create, navigate, delete, stop


def endings(runs):
    """How the previous run ended, against how long the next one's session takes to create."""
    print("\n== the next session's creation time, by how the run before it ended (ms; 6 runs each)")
    for how in ("terminate", "wait 3", "wait 10", "SIGINT", "SIGKILL", "no delete", "quit Safari"):
        times = []
        for _ in range(runs):
            ending_run(how)
            nxt = one_run()
            times.append(nxt[2])
        times.sort()
        print(f"  after {how:12s}: next session creation min {times[0]:6.0f}  median {times[len(times) // 2]:6.0f}  max {times[-1]:6.0f}   all {[round(t) for t in times]}")


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 8
    print("Safari:", subprocess.run(["defaults", "read", "/Applications/Safari.app/Contents/Info", "CFBundleShortVersionString"], capture_output=True, text=True).stdout.strip(), "| runner:", os.uname().release)
    # One unrecorded session first: the first of a job is the cold one every number after it is compared to.
    first = one_run()
    print("first session of the job (cold):", " ".join(f"{x:.0f}" for x in first[1:]), "ms")
    table("restart: a new safaridriver for every session", [one_run() for _ in range(runs)])
    keep = start_driver()
    table("kept: one safaridriver, a session after a session", [one_run(keep) for _ in range(runs)])
    keep[0].terminate()
    # Quiet gaps between sessions: does Safari's start-up depend on how long it has been idle?
    rows = []
    for gap in (0, 5, 15, 30):
        time.sleep(gap)
        rows.append(one_run())
    table("restart after a gap of 0, 5, 15 and 30 s", rows)
    endings(6)


main()
