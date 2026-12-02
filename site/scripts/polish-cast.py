#!/usr/bin/env python3
"""Turns a raw asciinema recording of scripts/record-demo.exp into public/demo.cast.

What is on screen is what twin printed, and the times it prints are the real ones; only the
pacing changes. Keys come at a person's pace, a beat before Enter, a long machine wait (a boot, a
shutdown) is a short visible pause with the cursor blinking, each result stays long enough to be
read before the next command is typed, streamed lines keep their real second, and the last screen
holds. A chapter starts where its command starts being typed. The window is cut to ROWS lines so
the frame is filled rather than mostly empty. Usage: python3 scripts/polish-cast.py raw out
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
    ("twin create", "Make a twin"),
    ("twin sh work -- 'sw_vers", "Run commands"),
    ("twin screenshot", "See its screen"),
    ("twin down", "Throw it away"),
]
ROWS = 16
KEY = (0.025, 0.06)   # the shortest and longest gap between two typed keys
ENTER = 0.35          # the beat before Enter
READ = 1.4            # a result on screen before the next command starts being typed
MACHINE = 1.8         # a wait for the machine itself (a boot, a shutdown), shown as this
STREAM = 1.0          # streamed lines keep their real second: they arrive as they happen
SCREEN = 0.06         # any other output
END_HOLD = 6.0
ANSI = re.compile(r"\x1b\[[0-9;?<>=]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\\\)|\x1b[()][A-Z0-9]|\x1b[=>78]")

# Where each event leaves the screen's text, to find the commands and the prompts.
plain, text = [], ""
for _, _, data in events:
    text = (text + ANSI.sub("", data))[-4000:]
    plain.append(text)

def at_prompt(i):
    return plain[i].endswith("$ ")

# A chapter begins at the first key of its command: the event right after the prompt it follows.
starts = {}
for key, label in CHAPTERS:
    done = next((i for i, t in enumerate(plain) if key in t and i not in starts), None)
    if done is None:
        continue
    begin = done
    while begin > 0 and not at_prompt(begin - 1):
        begin -= 1
    starts[begin] = label

def keys(command, seed):
    """A typed command, key by key: the gaps vary as a person's do, the same on every run."""
    for n, ch in enumerate(command):
        step = (seed * 31 + n * 17) % 100 / 100
        yield round(KEY[0] + (KEY[1] - KEY[0]) * step + (0.12 if ch == " " and step > .6 else 0), 3), ch

out, streaming = [], False
for i, (gap, _, data) in enumerate(events):
    if i in starts:
        out.append([0, "m", starts[i]])
    if i == 0:
        out.append([0.2, "o", data])
        continue
    if at_prompt(i - 1) and "\r" in data and data.split("\r")[0].strip():
        # The shell echoes a command line at once; it is played as the keys that typed it.
        command, rest = data.split("\r", 1)
        streaming = "for i in" in command
        for n, (pace, ch) in enumerate(keys(command, i)):
            out.append([READ if n == 0 else pace, "o", ch])
        out.append([ENTER, "o", "\r" + rest])
        continue
    shown = ANSI.sub("", data).lstrip()
    if streaming and shown.startswith("build step"):
        pace = STREAM
    elif gap > 3:
        pace = MACHINE
    else:
        pace = min(gap, SCREEN)
    out.append([round(pace, 3), "o", data])
out.append([END_HOLD, "o", ""])

term = {**term, "rows": ROWS}
with open(dst, "w") as f:
    f.write(json.dumps({"version": 3, "term": term, "title": "twin on a Mac"}) + "\n")
    f.writelines(json.dumps(e) + "\n" for e in out)
print(f"{sum(e[0] for e in out if e[1] == 'o'):.1f}s, {len(starts)} chapters: {', '.join(starts.values())}")
