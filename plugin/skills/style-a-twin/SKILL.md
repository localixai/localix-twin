---
name: style-a-twin
description: Prepare a twin for clean screenshots and demos with twin_style - dark or light appearance, accent colour, a solid or image wallpaper, dock, desktop icons, menu bar clock, display resolution, services the image turned off, packages, files and setup programs. Use before taking pictures for a README, a site or a launch post, or to give a twin the tools a task needs.
---

# Style a twin

`twin_style` turns a profile into steps and runs them inside the twin through its agent. Every
field is optional:

```json
{
  "appearance": "dark",
  "accent": "blue",
  "wallpaper": { "color": "#1e1e2e" },
  "dock": { "autohide": true, "size": 48 },
  "desktopIcons": false,
  "menuBarClock": false,
  "resolution": { "width": 1920, "height": 1080 },
  "packages": ["jq"],
  "files": [{ "from": "/host/path/demo.txt", "to": "/Users/twin/Desktop/demo.txt" }],
  "services": ["spotlight"],
  "run": [["defaults", "write", "com.apple.finder", "AppleShowAllFiles", "-bool", "true"]]
}
```

1. Show the plan first: call `twin_style` with the twin's `name` and `apply: false`, read the steps, and
   check that they are what the person wants. Steps are programs with arguments, never shell
   strings, so profile text cannot run as code.
2. Apply it: `twin_style` with the twin's `name`. It stops at the first failing step and names
   it; fix that and apply again (the steps are safe to repeat).
3. `twin_wait`, then `twin_screenshot` and look at the result before using it anywhere.

For pictures: a dark appearance, a calm solid wallpaper, the dock hidden and no desktop icons
make a screen that reads at a glance. A wallpaper `path` is a file on this machine, copied in.
The image turns off what nobody at the screen uses; `services` turns one back on in this twin
when a task needs it: `spotlight` (indexing and search), `siri`, `photos`, `widgets`,
`suggestions`, `home`, `calls`, `intelligence`, `timeMachine`. Indexing comes back at once, the
rest from the next login (`twin_down`, then `twin_up`).
A Linux twin styles its Xfce desktop: packages (apt), files, run, appearance, wallpaper, desktop
icons and resolution; the dock, accent, menu bar clock and services are macOS's and say
`unsupported`, naming the field. Android and iPhone twins are not styled.
