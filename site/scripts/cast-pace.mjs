// Paces a raw terminal recording for the page: node scripts/cast-pace.mjs <raw.cast> <out.cast> [pace.json]
//
// What is on screen stays what the programs printed; only the timing changes. A command line the
// shell echoed at once is played as keys typed at a person's pace, with a beat before Enter; each
// result stays long enough to be read before the next command is typed; a long wait for a machine
// (a boot, a download) is a short visible pause; a command named in `stream` keeps its output's
// real timing, so lines that arrive one by one are seen to; the last screen holds. A chapter
// (an asciinema marker) starts where its command starts being typed, so a click on it shows the
// command from its first key. Reads asciinema v2 or v3, writes v3.
//
// Then it says the frame's shape that shows the whole session without empty rows:
// `--film-aspect` for the site's content/theme.css (content/docs/landing.md, "The recording").
//
// pace.json (the site's own, beside its content), every field optional:
//   { "title": "…", "prompt": "$ ",
//     "chapters": [["the start of a command", "Its chapter"], …],
//     "stream": ["the start of a command whose output keeps its timing"],
//     "drop": ["the start of an output line the recorder printed, not the session"],
//     "width": 680,
//     "pace": { "key": [0.025, 0.06], "enter": 0.35, "read": 1.4, "wait": 1.8, "screen": 0.06, "end": 6 } }
import { readFileSync, writeFileSync } from 'node:fs';

const [src, dst, config] = process.argv.slice(2);
if (!src || !dst) {
  console.error('usage: node scripts/cast-pace.mjs <raw.cast> <out.cast> [pace.json]');
  process.exit(2);
}
const opts = config ? JSON.parse(readFileSync(config, 'utf8')) : {};
const pace = { key: [0.025, 0.06], enter: 0.35, read: 1.4, wait: 1.8, screen: 0.06, end: 6, ...opts.pace };
const prompt = opts.prompt ?? '$ ';
const drop = opts.drop ?? [];
const stream = opts.stream ?? [];

// The player's measures (src/features/film/Film.tsx): Mono's advance in em, a row's height in em
// as the player reckons the rows a frame holds (its measured pitch, about 1.5; xterm draws a
// little tighter), the largest type, the frame's side and top-and-bottom padding with its border
// and a few pixels to spare; and the fewest columns it fits (fit.ts).
const [CELL, ROW, LARGEST, PADDING, PADDING_BLOCK, FEWEST] = [0.6, 1.5, 15, 34, 34, 48];

const [head, ...rest] = readFileSync(src, 'utf8').split('\n').filter(Boolean);
const header = JSON.parse(head);
const term = header.term ?? { cols: header.width, rows: header.height };
// v2 gives each event its time since the start; v3 the time since the one before.
let last = 0;
const events = rest
  .map((line) => JSON.parse(line))
  .map(([t, kind, data]) => {
    const gap = header.version === 2 ? t - last : t;
    last = header.version === 2 ? t : last;
    return { gap, kind, data };
  })
  .filter((e) => e.kind === 'o' && !drop.some((d) => e.data.startsWith(d)));

const ANSI = /\x1b\[[0-9;?<>=]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Z0-9]|\x1b[=>78]/g;
const plain = (s) => s.replace(ANSI, '');

// Where each event leaves the screen's text, to find the prompts and the commands.
const seen = [];
let screen = '';
let whole = '';
for (const e of events) {
  whole += plain(e.data);
  screen = whole.slice(-4000);
  seen.push(screen);
}
const atPrompt = (i) => i >= 0 && seen[i].endsWith(prompt);

// A chapter begins at the first key of its command: the event right after the prompt before it.
const starts = new Map();
for (const [command, label] of opts.chapters ?? []) {
  let i = seen.findIndex((text, n) => text.includes(command) && !starts.has(n));
  if (i < 0) {
    console.error(`no command "${command}" in the recording: chapter "${label}" left out`);
    continue;
  }
  while (i > 0 && !atPrompt(i - 1)) i -= 1;
  starts.set(i, label);
}

/** A command's keys: the gaps vary as a person's do, and the same on every run. */
function* keys(command, seed) {
  const [fast, slow] = pace.key;
  for (let n = 0; n < command.length; n += 1) {
    const step = ((seed * 31 + n * 17) % 100) / 100;
    const word = command[n] === ' ' && step > 0.6 ? 0.12 : 0;
    yield [Number((fast + (slow - fast) * step + word).toFixed(3)), command[n]];
  }
}

const out = [];
let streaming = false;
events.forEach(({ gap, data }, i) => {
  if (starts.has(i)) out.push([0, 'm', starts.get(i)]);
  if (i === 0) return out.push([0.2, 'o', data]);
  const [line, ...after] = data.split('\r');
  if (atPrompt(i - 1) && after.length && line.trim()) {
    // The shell echoes a command line at once; it is played as the keys that typed it.
    streaming = stream.some((s) => line.startsWith(s));
    let n = 0;
    for (const [gap, ch] of keys(line, i)) out.push([n++ === 0 ? pace.read : gap, 'o', ch]);
    return out.push([pace.enter, 'o', `\r${after.join('\r')}`]);
  }
  const wait = gap > 3 && !streaming ? pace.wait : null;
  out.push([Number((wait ?? (streaming ? Math.min(gap, 3) : Math.min(gap, pace.screen))).toFixed(3)), 'o', data]);
});
out.push([pace.end, 'o', '']);

writeFileSync(
  dst,
  [JSON.stringify({ version: 3, term, ...(opts.title ? { title: opts.title } : {}) }), ...out.map((e) => JSON.stringify(e))].join('\n') + '\n',
);

// The frame: the columns the session used (as fit.ts finds them), the lines it ends with (it
// scrolls past the rows it was recorded in no further), at the type a frame of `width` gets.
const lines = whole.split('\n').map((l) => l.replace(/\r+$/, '').split('\r').pop() ?? '');
const used = Math.min(term.cols, Math.max(FEWEST, ...lines.map((l) => l.trimEnd().length + 1)));
const rows = Math.min(term.rows, lines.length);
const width = opts.width ?? 680;
const font = Math.min(LARGEST, (width - PADDING) / (used * CELL));
const aspect = width / (Math.ceil(font * ROW) * rows + PADDING_BLOCK);
const seconds = out.reduce((sum, e) => sum + (e[1] === 'o' ? e[0] : 0), 0);
console.log(`${dst}: ${seconds.toFixed(1)} s, ${starts.size} chapters${starts.size ? `: ${[...starts.values()].join(', ')}` : ''}`);
console.log(`${used} columns by ${rows} rows: in a frame ${width} px wide, --film-aspect: ${aspect.toFixed(2)} shows it whole`);
