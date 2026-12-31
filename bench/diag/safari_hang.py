# Diagnostic: how often safaridriver stops answering a script when the page changes under it, for
# scripts run as asynchronous ones (/execute/async) and as plain ones (/execute/sync).
import http.client, http.server, json, os, socket, subprocess, sys, threading, time

EVAL = """const [expression, preload, awaited, byValue, done] = arguments;
const fail = (e) => done({thrown: String(e)});
let v;
try { v = (0, eval)(expression); } catch (e) { fail(e); return; }
done({value: v === undefined ? null : v});"""
SYNC = "let r; const f = function() {" + EVAL + "}; f(arguments[0], arguments[1], arguments[2], arguments[3], (x) => { r = x; }); return r;"
WAIT = 10

class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    def do_GET(self):
        alert = "<script>if (location.pathname.startsWith('/x')) alert('Not found')</script>" if self.path.startswith("/x") else ""
        b = ("<!doctype html><title>t</title>" + alert + "<input id=i><p>hello</p>").encode()
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(b))); self.end_headers()
        try: self.wfile.write(b)
        except OSError: pass
    def log_message(self, *a): pass

class Hang(Exception): pass

class S:
    def __init__(s):
        k = socket.socket(); k.bind(("127.0.0.1", 0)); s.port = k.getsockname()[1]; k.close()
        s.p = subprocess.Popen(["/usr/bin/safaridriver", "--port", str(s.port)])
        for _ in range(1000):
            try:
                if s.raw("GET", "/status")[1]["ready"]: break
            except (OSError, http.client.HTTPException): pass
            time.sleep(0.02)
        v = s.raw("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "safari", "unhandledPromptBehavior": "ignore", "timeouts": {"script": 5000}}}}, 60)[1]
        s.id = v["sessionId"]
    def raw(s, m, path, body=None, wait=WAIT):
        c = http.client.HTTPConnection("127.0.0.1", s.port, timeout=wait)
        try:
            c.request(m, path, None if body is None else json.dumps(body), {"Content-Type": "application/json"})
            r = c.getresponse(); return r.status, json.loads(r.read()).get("value")
        finally: c.close()
    def __call__(s, m, path, body=None):
        try: return s.raw(m, "/session/" + s.id + path, body)[1]
        except TimeoutError: raise Hang(m + " " + path)
    def ev(s, kind, e):
        v = s("POST", "/execute/" + kind, {"script": EVAL if kind == "async" else SYNC, "args": [e, None, False, True]})
        return v
    def end(s, clean):
        if clean:
            try: s("DELETE", "")
            except Exception: pass
        s.p.kill(); s.p.wait()
        if not clean:
            subprocess.run(["pkill", "-9", "-x", "Safari"]); time.sleep(2)

STAGE = [""]
def look(s, e="location.pathname"):
    v = s.ev("async", e); return v.get("value") if isinstance(v, dict) else v

def until(s, path, how="script"):
    end = time.time() + 8; n = 0
    while time.time() < end:
        n += 1; STAGE[0] = STAGE[0].split("#")[0] + "#%d" % n
        if how == "url":
            u = s("GET", "/url")
            if isinstance(u, str) and u.endswith(path): return True
        elif look(s) == path: return True
    return False

def start(s, url):
    STAGE[0] = "url"; s("POST", "/url", {"url": url + "/a"})
    STAGE[0] = "to b"; look(s, "location.href = '/b'"); return until(s, "/b")

def script_back(s, url):       # as presto does it now
    ok = start(s, url); STAGE[0] = "history.back()"; look(s, "history.back()"); STAGE[0] = "after back"; return until(s, "/a") and ok
def wd_back(s, url):           # WebDriver's own Back
    ok = start(s, url); STAGE[0] = "POST /back"; s("POST", "/back", {}); STAGE[0] = "after back"; return until(s, "/a") and ok
def url_first(s, url):         # the address asked for (no script) until it has changed
    ok = start(s, url); STAGE[0] = "history.back()"; look(s, "history.back()"); STAGE[0] = "GET /url"; ok = until(s, "/a", "url") and ok; STAGE[0] = "after back"; return until(s, "/a") and ok
def pause_first(s, url):       # a moment let by after Back
    ok = start(s, url); STAGE[0] = "history.back()"; look(s, "history.back()"); time.sleep(0.1); STAGE[0] = "after back"; return until(s, "/a") and ok
def no_cache(s, url):          # the page left is one Safari does not keep (an unload handler)
    ok = start(s, url); look(s, "window.onunload = () => {}"); STAGE[0] = "history.back()"; look(s, "history.back()"); STAGE[0] = "after back"; return until(s, "/a") and ok
def early(s, url):             # no Back: a navigation let go, looked at until it is there, as a launch is
    for p in ("/a", "/b"):
        STAGE[0] = "early " + p; s("POST", "/timeouts", {"pageLoad": 1}); s("POST", "/url", {"url": url + p}); s("POST", "/timeouts", {"pageLoad": 300000})
        if not until(s, p): return False
    return True
ARMS = [script_back, wd_back, url_first, pause_first, no_cache, early]

def revive(s):
    for m, p, b in (("GET", "/window/handles", None), ("GET", "/url", None), ("GET", "/title", None), ("POST", "/refresh", {}), ("POST", "/url", {"url": URL[0] + "/a"}), ("POST", "/execute/sync", {"script": "return 1", "args": []})):
        b0 = time.time()
        try: r = repr(s.raw(m, "/session/" + s.id + p, b, 4))[:90]
        except Exception as e: r = "NO " + type(e).__name__
        print("   then", m, p, r, "%.1fs" % (time.time() - b0), flush=True)
URL = [""]

def main():
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
    URL[0] = url = "http://127.0.0.1:%d" % srv.server_port
    end = time.time() + float(sys.argv[1]); tally = {}; n = 0
    while time.time() < end:
        for what in ARMS[n % len(ARMS):] + ARMS[:n % len(ARMS)]:
            t = tally.setdefault(what.__name__, {"rounds": 0, "ok": 0, "hangs": 0, "other": 0, "secs": 0.0}); s = None; clean = True
            try:
                s = S()
                for i in range(15):
                    b = time.time(); t["rounds"] += 1; good = what(s, url); t["ok"] += bool(good); t["secs"] += time.time() - b
            except Hang as e:
                t["hangs"] += 1; clean = False; print("HANG", what.__name__, "round", i, "at", STAGE[0], e, flush=True)
                if t["hangs"] <= 2: revive(s)
            except Exception as e:
                t["other"] += 1; clean = False; print("OTHER", what.__name__, STAGE[0], repr(e), flush=True)
            if s: s.end(clean)
        n += 1
        print(n, {k: {**v, "secs": round(v["secs"], 1)} for k, v in tally.items()}, flush=True)
main()
