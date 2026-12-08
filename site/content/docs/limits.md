# Limits

What localix-twin needs, what it costs, and what it does not do yet.

## What it needs

- A Mac with Apple silicon. The engine is Apple's Virtualization framework: there is no Intel or
  Linux host.
- Apple's terms and the framework allow two macOS guests at a time on one Mac. Linux guests are
  not limited this way.
- Windows is not run by twin: it is attached by its screen, with no agent inside, so `sh`,
  `put`, `get` and styles do not reach it (see [Windows](windows.md)).
- The entitlement to run virtual machines: `scripts/sign` after every build.

## What it costs

- A running twin holds its memory plus about 1.5 GB on the host, and does not give memory back
  while it runs. A 4 GB twin holds about 5.6 GB.
- A boot to a twin that answers commands takes 14 to 22 s.
- An image is about 21 GB on disk; twins cloned from it take only what they write.

## What it does not do yet

- **Resuming in a second.** `twin down --suspend` saves a running macOS twin in about 2 s, but
  the framework encrypts the saved state with a key in the Mac's Secure Enclave, and macOS gives
  that key only to an unlocked session: while the Mac's screen is locked, the state cannot be
  restored, so `twin up` drops it and boots the twin instead, in about 17 s. Resuming with the
  screen unlocked is not checked yet.
- **Ready images to download.** Every image is installed from Apple on the Mac that runs it (see
  [Images](images.md#sharing-images)).
- **USB devices and real phones.** The framework does not pass USB devices to a guest. Phones are
  simulated: Android in its emulator ([Android](android.md)), iPhone in Xcode's Simulator
  ([iPhone](ios.md)), which runs no agent, so an iPhone twin has no `sh`, `put` or `get`.
