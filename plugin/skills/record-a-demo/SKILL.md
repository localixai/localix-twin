---
name: record-a-demo
description: Record a demo video of an app or a flow in a twin and cut it into finished films - a vertical short, a 16:9 demo, a square clip - with the live camera that comes in where things are clicked and typed. Use when asked for a screen recording, a demo, a short or reel, a GIF-like clip, a product video or a walkthrough of something on a Mac.
---

# Record a demo

A twin records its own screen, keeps what you did on it beside the video, and
films the recording again through a live camera as often as you like. You act once; the cuts are
made afterwards. Tools are `twin_*` from this plugin; the commands at the end are for a terminal.
Every twin records: a macOS twin inside the guest, with the cursor and click rings; Linux,
Android, iPhone and Windows twins on this Mac from their screen, with no cursor or rings drawn.

## The recipe

1. **Set the scene.** `twin_up` with `wait: true` (it also brings the twin's agent up to date
   and makes it ready to record). Open the app, place its window, close what should not be seen,
   then `twin_wait` and a `twin_screenshot` to check. Run the steps once without recording first:
   apps show first-run screens (Spotlight's tips, a welcome window) only once, so the rehearsal
   clears them and the take stays clean. A styled twin (`style-a-twin`) looks cleaner.
   Note the coordinates you will click from that screenshot.
2. **Write the steps** as one `twin_do` list, so the rhythm is even. Start from a template in
   `steps/` beside this file and put in your coordinates and text:
   - `steps/click-and-type.json`: open something, type into it, confirm. The shape of most demos.
   - `steps/tour.json`: glide over a few places and click each, a calm look around an app.
   - `steps/drag.json`: pick something up and drop it elsewhere.
   Use `glide` 600 to 1200 ms on every `move`, `click` and `drag` (a step without it jumps), `cps`
   12 to 16 on `type`, a `pause` of 400 to 900 ms between beats and about 1500 ms at each end, so
   the camera has time to come in and go out.
3. **Record.** `twin_record_start` with `to` (a folder on this Mac), then `twin_do` with the
   steps, then `twin_record_stop`. Act only through twin's tools while it records: the camera
   follows what twin did, nothing else.
4. **Cut the films** from the one recording with `twin_record_camera` and a `preset`:
   | preset | shape | for |
   | --- | --- | --- |
   | `short` | 9:16, zoom 2.2 | Shorts, Reels, TikTok, a phone |
   | `demo` | 16:9, zoom 1.8 | a site, a README, YouTube |
   | `square` | 1:1, zoom 2.0 | X, LinkedIn feeds |
   | `screen` | the screen's shape, zoom 1.8 | an exact record of the screen |
   `zoom` (1 to 4) and `aspect` override a preset. Give each cut its own `out` file, or each one
   replaces `<name>-camera.mp4`. `from` and `to` (ms) keep only a part: drop the set-up at the
   start or a slow end without recording again. Dead time, where nothing was done and the screen
   stood still (you checking a screenshot, a wait longer than needed), is cut down to a breath on
   its own, so you may stop mid-take to look; `keepPauses: true` keeps it.
5. **Check before you hand it over.** `twin_record_sheet` on the film shows 12 frames of it in
   one picture, each with its time: the camera should be in on each click and on the typed line,
   and nothing should be cut off. Look at the first and the last tiles for a tidy start and end.
   Use the times to pick `from` and `to` for a tighter cut.

Tell the person where each file is. The recording itself never changes, so a cut that is wrong is
only filmed again.

## What makes it look good

- Keep related clicks close together in place and time (within 2.5 s): the camera films them as
  one shot and holds still, instead of moving to each.
- After a key that opens something (Return in Spotlight, a shortcut), click in what opened within
  3 s: the camera shows that part of the screen.

- One idea per film; under 30 s for a short, under 60 s for a demo.
- Big text reads in 9:16: make the app's text larger, or use `short`'s zoom.
- Type real text at `cps` 12 to 16; the camera frames the line as it grows.
- Leave the pointer still for a moment after the last click, so the camera settles before the end.
- `clicks: true` on `twin_record_start` draws a ring on each press, which helps a silent video.

## From the command line

```sh
twin record start mac --to ~/Movies --clicks
twin do mac steps.json
twin record stop mac                                    # prints the file, e.g. mac-20261203T101500Z.mp4
V=~/Movies/mac-20261203T101500Z.mp4
twin record camera $V --preset short  --out ~/Movies/short.mp4
twin record camera $V --preset demo   --out ~/Movies/demo.mp4 --from 1200 --to 14000
twin record sheet ~/Movies/short.mp4                    # ~/Movies/short-sheet.png
```
