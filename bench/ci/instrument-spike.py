"""SPIKE measurement: the agent as app_process (now) against the agent as an instrumentation.

For each model, several rounds: start, wait for the port to answer a ping, sample the process's
resident memory while it serves `screen` reads, then stop it. Prints a table.
"""
import json, socket, struct, subprocess, sys, time, statistics

TOKEN = "spiketoken0123456789abcdef"
def adb(*a, check=False, timeout=60):
    return subprocess.run(["adb", *a], capture_output=True, text=True, timeout=timeout).stdout

def frame(sock, obj):
    b = json.dumps(obj).encode()
    sock.sendall(struct.pack(">I", len(b)) + b)

def reply(sock):
    h = b""
    while len(h) < 4:
        c = sock.recv(4 - len(h))
        if not c: raise EOFError
        h += c
    n = struct.unpack(">I", h)[0]
    d = b""
    while len(d) < n:
        c = sock.recv(n - len(d))
        if not c: raise EOFError
        d += c
    return d

def connect(port, deadline):
    while time.time() < deadline:
        try:
            s = socket.create_connection(("127.0.0.1", port), timeout=2)
            s.settimeout(10)
            frame(s, {"token": TOKEN}); frame(s, {"op": "ping"}); reply(s)
            return s
        except Exception:
            time.sleep(0.05)
    return None

def rss_of(name_part):
    best = None
    for line in adb("shell", "ps", "-A", "-o", "PID,RSS,ARGS").splitlines():
        p = line.split()
        # The process's own name: the `am instrument` command that starts an instrumentation has the
        # package in its arguments, and is another process (the shell's own client).
        if len(p) >= 3 and p[2] == name_part:
            try:
                v = (int(p[0]), int(p[1]))
            except ValueError:
                continue
            if best is None or v[1] > best[1]: best = v
    return best

def meminfo(pid):
    print("FACTS pid", pid)
    print(adb("shell", f"pp=$(awk '/^PPid/{{print $2}}' /proc/{pid}/status); echo parent $pp $(tr '\\0' ' ' < /proc/$pp/cmdline); echo cmdline $(tr '\\0' ' ' < /proc/{pid}/cmdline); echo selinux $(cat /proc/{pid}/attr/current); grep -E 'Uid|Seccomp' /proc/{pid}/status; grep -E 'boot-framework.art|boot.art' /proc/{pid}/maps | awk '{{print $1, $2, $6}}' | head -4"))
    out = adb("shell", "dumpsys", "meminfo", str(pid))
    print(out)
    print(adb("shell", f"cat /proc/{pid}/smaps_rollup"))
    print(adb("shell", f"awk '/^[0-9a-f]+-[0-9a-f]+ /{{n=$6}} /^Rss:/{{r[n]+=$2}} END{{for(k in r) if(r[k]>1500) print r[k], k}}' /proc/{pid}/smaps | sort -rn | head -25"))
    for l in out.splitlines():
        if l.strip().startswith("TOTAL PSS") or l.strip().startswith("TOTAL:"):
            return l.strip()
    return out.strip().splitlines()[-1] if out.strip() else ""

MODELS = {
    "app_process (now)": dict(
        port=8765, match="presto-agent",
        start=lambda port: subprocess.Popen(["adb", "shell", f"CLASSPATH=/data/local/tmp/spike-agent.jar exec app_process / --nice-name=presto-agent dev.presto.agent.Main {port} {TOKEN}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)),
    "instrumentation": dict(
        port=8766, match="dev.presto.spike",
        start=lambda port: subprocess.Popen(["adb", "shell", f"am instrument -w -e port {port} -e token {TOKEN} dev.presto.spike/dev.presto.agent.Instr"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)),
}

def stop(m, proc, sock):
    try:
        if sock: frame(sock, {"op": "quit"}); sock.close()
    except Exception: pass
    adb("shell", "am", "force-stop", "dev.presto.spike")
    adb("shell", "pkill", "-f", "presto-agent")
    try: proc.kill()
    except Exception: pass
    time.sleep(3)

rows = {k: [] for k in MODELS}
for rnd in range(4):
    for name, m in MODELS.items():
        adb("forward", f"tcp:{m['port']}", f"tcp:{m['port']}")
        t0 = time.time()
        proc = m["start"](m["port"])
        sock = connect(m["port"], t0 + 60)
        if not sock:
            print(f"round {rnd} {name}: no answer in 60 s"); stop(m, proc, None)
            print(adb("logcat", "-d", "-s", "presto-spike:*", "AndroidRuntime:E", "System.out:*")[-1500:])
            continue
        start_ms = (time.time() - t0) * 1000
        idle = rss_of(m["match"])
        peak = idle[1] if idle else 0
        pid = idle[0] if idle else 0
        t1 = time.time(); ok = 0
        while time.time() - t1 < 8:
            frame(sock, {"op": "screen", "all": True, "fresh": True}); reply(sock); ok += 1
            r = rss_of(m["match"])
            if r: peak = max(peak, r[1])
        pss = meminfo(pid) if rnd == 0 and pid else ""
        rows[name].append((start_ms, idle[1] / 1024 if idle else 0, peak / 1024, ok))
        if pss: print(f"{name} meminfo: {pss}")
        stop(m, proc, sock)

print()
print(f"{'model':20} {'start ms':>9} {'idle MB':>8} {'peak MB':>8} {'screens/8s':>10}")
for name, r in rows.items():
    if r:
        print(f"{name:20} {statistics.median(x[0] for x in r):9.0f} {statistics.median(x[1] for x in r):8.1f} {statistics.median(x[2] for x in r):8.1f} {statistics.median(x[3] for x in r):10.0f}   rounds={len(r)}")


# The floors: an instrumentation that does nothing, and one that only holds a UiAutomation.
for mode in ("bare", "ua"):
    adb("shell", "am", "force-stop", "dev.presto.spike")
    proc = subprocess.Popen(["adb", "shell", f"am instrument -w -e mode {mode} dev.presto.spike/dev.presto.agent.Instr"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(8)
    r = rss_of("dev.presto.spike")
    print(f"floor, instrumentation mode={mode}: pid/rss(KB) {r}")
    if r: print(adb("shell", f"cat /proc/{r[0]}/smaps_rollup | grep -E 'Rss|Pss|Private_Dirty|Shared_Dirty|Shared_Clean'"))
    adb("shell", "am", "force-stop", "dev.presto.spike")
    try: proc.kill()
    except Exception: pass
    time.sleep(2)
print("ordinary processes (RSS KB, name):")
print(adb("shell", "ps -A -o RSS,NAME | sort -n | awk '$1>20000' | tail -25"))
