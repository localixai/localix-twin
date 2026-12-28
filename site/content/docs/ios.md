# iPhone

An iPhone twin is a device of Xcode's iOS Simulator, started with no Simulator window and driven
by its screen: screenshots, taps, swipes, typing, the home and lock buttons, and waits.

## What you need

- Xcode with the iOS platform. `twin setup ios` brings it step by step: it waits while you get Xcode
  from the App Store, has its license accepted by an administrator (with `--accept-licenses`, in
  macOS's own dialog) and downloads iOS, about 8 GB. twin uses `$DEVELOPER_DIR` when it is set, then
  the Xcode `xcode-select` names, then the newest `/Applications/Xcode*.app`.
- Nothing inside the device: an iPhone twin runs no agent.

## Make one and start it

```sh
twin create phone --os ios                       # the newest iPhone Pro
twin create small --os ios --from "iPhone 17"    # or the device type named
twin up phone --wait
twin screenshot phone
```

`twin create` makes a new device in a device set of the twin's own, so the devices you see in
Xcode stay as they are. It runs the newest iOS your Xcode has.

`twin up` boots the device with no window and serves its screen to twin. It is ready once the home
screen is drawn with its icons: the first start of a new device takes about 20 seconds, later
ones about 10. On its first start the device is switched to dark mode.

## Drive it

```sh
twin click phone 600 1270                 # tap
twin drag phone 600 900 600 1800          # pull down: Search
twin type phone "Hello, twin"
twin key phone gohome                     # the home button; power is the lock button
twin wait phone --idle 800
```

A click is a tap and a drag is a swipe. Typing goes through a hardware keyboard with a US layout:
letters, digits and the symbols on it, Shift included. Text with a character that keyboard has no
key for, Cyrillic or an emoji, is refused before anything is typed, and the error names the
character.

Screenshots come at the device's full resolution (1206 by 2622 on an iPhone 18 Pro), scaled to
1568 pixels on the longer side unless you ask for more with `--scale 1` or `--max`.

To record a demo, `twin record` writes the screen into an MP4 on this Mac, every tap and swipe kept
beside it for the live camera's zoom:

```sh
twin record start phone --to ~/Movies --fps 30
twin record stop phone
twin record camera ~/Movies/phone-*.mp4 --preset short
```

## Stop it

`twin down phone` shuts the device down, and `twin rm phone` removes it with the twin.

## What it does not do

- Commands and files: `twin sh`, `exec`, `put` and `get` need an agent, and an iPhone twin has
  none.
- Suspending: `twin down --suspend` is refused, so a twin boots each time.
- Styles: `twin style apply` is for macOS and Linux.
- A real iPhone: twin runs simulated devices only.
