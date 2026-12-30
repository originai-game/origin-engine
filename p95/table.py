"""table.py OUT: the slowest 5% of the frames beside the median ones, cost by cost.

The slowest are chosen by interval, frame to frame; the median ones are the 5%
round the middle of the same order. Each figure is the mean over those frames.
The first ten seconds of a round are left out: the town still settles. So are
frames in which the command script itself worked, such as the last screenshot."""
import csv, glob, json, os, sys
from collections import defaultdict

TICK_PARTS = {"cpu physics", "cpu ui", "cpu game systems", "cpu engine systems", "cpu host and tsx ui",
              "cpu script (test only)", "cpu invariants (test only)"}


def settled(ticks):
    first, last = min(ticks), max(ticks)
    return first + min(600, (last - first) / 4)


def load(path):
    rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(open(path))]
    rows = [r for r in rows if r["interval"] == r["interval"] and r["cpu script (test only)"] < 1]
    start = settled([r["tick"] for r in rows])
    return [r for r in rows if r["tick"] >= start]


def split(rows, key):
    order = sorted(rows, key=key)
    n = len(order)
    part = max(1, round(n * 0.05))
    middle = (n - part) // 2
    return order[middle:middle + part], order[n - part:]


def mean(rows, name):
    v = [r[name] for r in rows if name in r and r[name] == r[name]]
    return sum(v) / len(v) if v else float("nan")


def quantile(rows, name, q):
    v = sorted(r[name] for r in rows if r[name] == r[name])
    return v[int((len(v) - 1) * q)] if v else float("nan")


def table(title, rows):
    middle, slow = split(rows, lambda r: r["interval"])
    print(f"\n{title}: {len(rows)} frames, {len(slow)} slowest beside {len(middle)} median ones, ms")
    print(f"{'':38}{'median':>10}{'slowest':>10}{'more':>10}{'p50':>10}{'p95':>10}")

    def line(name, label=None):
        a, b = mean(middle, name), mean(slow, name)
        print(f"{label or name:38}{a:10.2f}{b:10.2f}{b - a:+10.2f}{quantile(rows, name, .5):10.2f}{quantile(rows, name, .95):10.2f}")

    for r in rows:
        r["outside"] = r["interval"] - r["work"]
    line("interval", "frame interval")
    line("work", "the engine's work")
    line("outside", "outside the engine's frame")
    line("gpu", "gpu frame")
    line("ticks", "ticks in the frame (count)")
    line("draws", "draw calls (count)")
    costs = [k for k in rows[0] if k.startswith(("cpu ", "gpu "))]
    more = {k: mean(slow, k) - mean(middle, k) for k in costs}
    for kind in ("cpu ", "gpu "):
        print(f"-- {kind.strip()}, by how much more the slowest frames spend; 0.05 ms and over")
        for k in sorted((k for k in costs if k.startswith(kind)), key=lambda k: -more[k]):
            if max(mean(slow, k), mean(middle, k)) >= 0.05:
                line(k, ("   in ticks: " if k in TICK_PARTS else "") + k)


def spacing(rows):
    _, slow = split(rows, lambda r: r["interval"])
    ticks = sorted(r["tick"] for r in slow)
    print("slowest at ticks:", " ".join(f"{t:.0f}" for t in ticks[:60]), "..." if len(ticks) > 60 else "")


def trace(path):
    """What ran within the slowest frames of the traced round, by span."""
    events = [e for e in json.load(open(path))["traceEvents"] if e.get("ph") == "X"]
    names = {e["tid"]: e["args"]["name"] for e in json.load(open(path))["traceEvents"]
             if e.get("ph") == "M" and e.get("name") == "thread_name"}
    frames = sorted((e for e in events if e["name"].split(" ")[0] == "frame"), key=lambda e: e["ts"])
    if len(frames) < 20:
        print(f"\nthe trace names {len(frames)} frames: too few to tell")
        return
    spans = [{"interval": (b["ts"] - a["ts"]) / 1000, "from": a["ts"], "to": b["ts"]} for a, b in zip(frames, frames[1:])]
    spans = spans[len(spans) // 4:]
    whole = {id(e) for e in frames}
    events = sorted((e for e in events if id(e) not in whole), key=lambda e: e["ts"])
    keys, i = set(), 0
    for s in spans:
        while i < len(events) and events[i]["ts"] < s["from"]:
            i += 1
        j, own = i, defaultdict(float)
        while j < len(events) and events[j]["ts"] < s["to"]:
            e = events[j]
            what = "tick" if e["name"].startswith("tick ") and e["name"][5:].isdigit() else e["name"]
            own[f"{names.get(e['tid'], e['tid'])}: {what}"] += e.get("dur", 0) / 1000
            j += 1
        s.update(own)
        keys |= own.keys()
    for s in spans:
        for k in keys:
            s.setdefault(k, 0.0)
    middle, slow = split(spans, lambda s: s["interval"])
    print(f"\nThe traced round, {len(spans)} frames (tracing itself costs time; spans nest, so they do not add up), ms")
    print(f"{'':62}{'median':>10}{'slowest':>10}{'more':>10}")
    for k in ["interval"] + sorted(keys, key=lambda k: mean(middle, k) - mean(slow, k))[:30]:
        a, b = mean(middle, k), mean(slow, k)
        print(f"{k[:61]:62}{a:10.2f}{b:10.2f}{b - a:+10.2f}")


out = sys.argv[1]
rounds = [load(p) for p in sorted(glob.glob(os.path.join(out, "round-*", "rows.csv")))]
for i, rows in enumerate(rounds, 1):
    print(f"round {i}: {len(rows)} frames, interval p50 {quantile(rows, 'interval', .5):.2f}  p95 {quantile(rows, 'interval', .95):.2f}  most {quantile(rows, 'interval', 1):.2f} ms")
    spacing(rows)
table("All rounds", [r for rows in rounds for r in rows])
for i, rows in enumerate(rounds, 1):
    table(f"Round {i}", rows)
path = os.path.join(out, "trace", "trace.json")
if os.path.exists(path):
    trace(path)
