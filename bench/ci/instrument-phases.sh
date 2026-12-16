#!/bin/bash
# TEMPORARY: the assertions flow, branch against main, alternately on one emulator, with each step's
# time (PRESTO_TIMINGS) and the start's steps (PRESTO_DEBUG); then exec_can_mark_the_settle_start_first
# ten times on each. Prints a summary.
export PRESTO_DEVICE=emulator-5554
ROOT=$PWD
BR=$ROOT/target/release/presto
MAIN_DIR=$ROOT/../main-tree
MAIN=$MAIN_DIR/target/release/presto
mkdir -p phases
reset() {
  adb shell 'am force-stop dev.presto.agent; p=$(pidof presto-agent) && kill $p; pm clear com.android.settings >/dev/null; input keyevent KEYCODE_HOME; sleep 1' >/dev/null 2>&1
}
for i in 1 2 3 4 5 6 7 8 9 10; do
  for tool in branch main; do
    bin=$BR; [ $tool = main ] && bin=$MAIN
    reset
    s=$(date +%s%N)
    PRESTO_TIMINGS=1 PRESTO_DEBUG=1 $bin test --no-ansi --device emulator-5554 bench/flows/assertions.yaml > phases/$tool-$i.out 2> phases/$tool-$i.err
    e=$(date +%s%N)
    echo "$(( (e - s) / 1000000 ))" > phases/$tool-$i.wall
  done
done
python3 - <<'P'
import glob,re,statistics as st,collections
for tool in ("branch","main"):
    walls=[int(open(f).read()) for f in sorted(glob.glob(f"phases/{tool}-*.wall"))]
    steps=collections.defaultdict(list); trace=collections.defaultdict(list); conn=[]
    for f in sorted(glob.glob(f"phases/{tool}-*.err")):
        for l in open(f,errors="replace"):
            m=re.match(r"timing: step (\d+) ms \w+: (.*)",l)
            if m: steps[m.group(2).strip()].append(int(m.group(1)))
            m=re.match(r"timing: connect (\d+) ms",l)
            if m: conn.append(int(m.group(1)))
            m=re.match(r"\[trace\] (\w+) \+([\d.]+) ms (.*)",l)
            if m: trace[m.group(3).strip()].append(float(m.group(2)))
    print(f"== {tool}: wall median {st.median(walls)} ms over {len(walls)} runs; connect median {st.median(conn) if conn else None}")
    for k,v in trace.items(): print(f"   trace {k}: median +{st.median(v):.0f} ms (n={len(v)})")
    for k,v in steps.items(): print(f"   step {k[:70]}: median {st.median(v)} ms (n={len(v)})")
P
cd "$ROOT"
for tool in branch main; do
  dir=$ROOT; [ $tool = main ] && dir=$MAIN_DIR
  pass=0
  for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
    if (cd $dir && cargo test --release -p presto --test device_agent exec_can_mark_the_settle_start_first -- --test-threads=1 >/dev/null 2>&1); then pass=$((pass+1)); fi
  done
  echo "exec_can_mark_the_settle_start_first on $tool: $pass of 12 pass"
done
