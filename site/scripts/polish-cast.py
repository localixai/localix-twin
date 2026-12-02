#!/usr/bin/env python3
"""Turns a raw asciinema recording of scripts/record-demo.exp into public/demo.cast.

Drops expect's own lines, types briskly, cuts long waits (a boot, a shutdown) to a beat, pauses
where a result shows, marks a chapter per command, and holds the last screen. Nothing on screen
changes: the times twin prints are the real ones. Usage: python3 scripts/polish-cast.py raw out
"""
import json
import re
import sys

src, dst = sys.argv[1], sys.argv[2]
lines = open(src).read().splitlines()
term = json.loads(lines[0])["term"]
events = [json.loads(l) for l in lines[1:]]
events = [e for e in events if e[1] == "o" and not e[2].startswith("spawn ")]

CHAPTERS = [
    ("twin create", "Make a twin: a clone of an image"),
    ("twin up", "Start it, back once it runs commands"),
    ("twin sh", "Run commands in it"),
    ("twin screenshot", "Picture its screen"),
    ("twin down", "Stop it"),
]
READ = [("ready in", 2.5), ("Python 3", 2.5), ("step 3", 1.5), ("work.png", 2.0)]
END_HOLD = 6.0
ANSI = re.compile(r"\x1b\[[0-9;?<>=]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\\\)|\x1b[()][A-Z0-9]|\x1b[=>78]")
TYPING = 0.04
SCREEN = 0.06
LONG = 0.9  # a wait for the machine itself (a boot, a shutdown): shown as a beat
STREAM = 1.0  # the streamed steps keep their real second, to show they arrive as they happen

out, seen, said, tail, pending, streaming = [], set(), set(), "", None, False
for i, (gap, _, text) in enumerate(events):
    if pending is not None and gap >= 0.3:
        out.append([pending, "o", ""])
        pending = None
    plain_text = ANSI.sub("", text)
    if len(text) <= 2:
        cap = TYPING
    elif streaming and plain_text.startswith("step"):
        cap = STREAM
    elif gap > 3:
        cap = LONG
    else:
        cap = SCREEN
    out.append([round(0.2 if i == 0 else min(gap, cap), 3), "o", text])
    tail = (tail + text)[-1500:]
    plain = ANSI.sub("", tail)
    streaming = "for i in" in plain.splitlines()[-1] if plain.splitlines() else False
    for key, label in CHAPTERS[len(seen):len(seen) + 1]:
        if key in plain:
            seen.add(key)
            out.append([0, "m", label])
    for key, seconds in READ:
        if key not in said and key in plain:
            said.add(key)
            pending = seconds
out.append([END_HOLD, "o", ""])

with open(dst, "w") as f:
    f.write(json.dumps({"version": 3, "term": term, "title": "twin on a Mac"}) + "\n")
    f.writelines(json.dumps(e) + "\n" for e in out)
print(f"{sum(e[0] for e in out):.1f}s, {len(said)} read pauses, {len(seen)} chapters")
