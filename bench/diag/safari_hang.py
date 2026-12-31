# Diagnostic: how often safaridriver stops answering a script when the page changes under it, for
# scripts run as asynchronous ones (/execute/async) and as plain ones (/execute/sync).
import http.client, http.server, json, os, socket, subprocess, sys, threading, time

EVAL = """const [expression, preload, awaited, byValue, done] = arguments;
const fail = (e) => done({thrown: String(e)});
let v;
try { v = (0, eval)(expression); } catch (e) { fail(e); return; }
done({value: v === undefined ? null : v});"""
SYNC = "let r; const f = function() {" + EVAL + "}; f(arguments[0], arguments[1], arguments[2], arguments[3], (x) => { r = x; }); return r;"
WAIT = 12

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
            r = c.getresponse(); return r.status, json.loads(r.read())["value"]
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

def until(s, kind, path, pause):
    end = time.time() + 10
    while time.time() < end:
        v = s.ev(kind, "location.pathname")
        if isinstance(v, dict) and v.get("value") == path: return True
        time.sleep(pause)
    return False

def back(s, kind, url, n):
    # As the web test: a page, on to another, Back, with looks at the page all the while.
    pause = [0, 0.005, 0.05][n % 3]
    s("POST", "/url", {"url": url + "/a"})
    s.ev(kind, "location.href = '/b'"); ok = until(s, kind, "/b", pause)
    s.ev(kind, "history.back()"); return until(s, kind, "/a", pause) and ok

def alert(s, kind, url, n):
    # A page that opens an alert as it loads, looked at all the while.
    s("POST", "/timeouts", {"pageLoad": 1}); s("POST", "/url", {"url": url + "/a"}); s("POST", "/timeouts", {"pageLoad": 300000})
    until(s, kind, "/a", 0)
    s("POST", "/timeouts", {"pageLoad": 1}); s("POST", "/url", {"url": url + "/x%d" % n})
    end = time.time() + 5; seen = False
    while time.time() < end and not seen:
        v = s.ev(kind, "location.pathname"); seen = isinstance(v, dict) and "alert" in str(v.get("error"))
        if isinstance(v, dict) and v.get("value", "").__class__ is str and v["value"].startswith("/x"):
            v = s("GET", "/alert/text"); seen = v == "Not found"
    s("POST", "/timeouts", {"pageLoad": 300000}); s("POST", "/alert/dismiss", {})
    return seen

def main():
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
    url = "http://127.0.0.1:%d" % srv.server_port
    end = time.time() + float(sys.argv[1]); tally = {}; n = 0
    while time.time() < end:
        for what in (back, alert):
            for kind in (("async", "sync"), ("sync", "async"))[n % 2]:
                t = tally.setdefault((what.__name__, kind), {"rounds": 0, "ok": 0, "hangs": 0, "other": 0, "secs": 0.0})
                s = None; clean = True
                try:
                    s = S()
                    for i in range(15):
                        b = time.time(); t["rounds"] += 1
                        good = what(s, kind, url, i); t["ok"] += bool(good); t["secs"] += time.time() - b
                except Hang as e:
                    t["hangs"] += 1; clean = False; print("HANG", what.__name__, kind, "round", i, e, flush=True)
                    try: print("   then", s.ev("sync", "1"), flush=True)
                    except Hang: print("   and the session is stuck", flush=True)
                    except Exception as e2: print("   then", repr(e2), flush=True)
                except Exception as e:
                    t["other"] += 1; clean = False; print("OTHER", what.__name__, kind, repr(e), flush=True)
                if s: s.end(clean)
        n += 1
        print(n, {" ".join(k): {**v, "secs": round(v["secs"], 1)} for k, v in tally.items()}, flush=True)
main()
