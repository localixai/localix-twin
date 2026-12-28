# Limits

What localix-twin needs, what it costs, and what it does not do yet.

## What it needs

- A Mac with Apple silicon: macOS and Linux twins run on Apple's Virtualization framework, and
  there is no Intel or Linux host. Android twins need Google's emulator, which
  `twin setup android` brings (about 2.4 GB); iPhone twins need Xcode with the iOS platform.
- Apple's terms and the framework allow two macOS guests at a time on one Mac. Linux, Android and
  iPhone twins are not limited this way.
- Windows is not run by twin: it is attached by its screen, with no agent inside, so `sh`,
  `put`, `get` and styles do not reach it (see [Windows](windows.md)).
- The entitlement to run virtual machines: the released `twin` has it. When you
  build from source, run `scripts/sign` after every build.

## What it costs

- A running macOS twin holds its memory plus about 1.5 GB on the host, and does not give memory
  back while it runs. A 4 GB twin holds about 5.6 GB. A Linux twin holds what its guest has
  touched: about 0.8 GB for a fresh Ubuntu desktop with 4 GB.
- A new macOS twin is ready in about 4 s: it resumes the machine its image keeps booted. One twin
  at a time can, as the framework ties a saved machine to its network address; a second one started
  beside it boots, and so does every later start, in 14 to 28 s; a Linux twin shows its desktop in
  about 4 s.
- A macOS image is about 21 GB on disk, and its quick start 1.5 GB more; twins cloned from it take only what they write.

## What it does not do yet

- **Resuming while the Mac is locked.** `twin down --suspend` saves a running macOS twin in
  about 2 s and `twin up` resumes it in 2 to 3 s, but the framework encrypts the saved state with
  a key in the Mac's Secure Enclave, and macOS gives that key only to an unlocked session: while
  the Mac's screen is locked, the state cannot be restored, so `twin up` refuses and keeps it
  until the screen is unlocked; `twin up --fresh` drops it and boots the twin, in about 17 s.
- **Ready images to download.** Every image is installed from Apple on the Mac that runs it (see
  [Images](images.md#sharing-images)).
- **USB devices and real phones.** The framework does not pass USB devices to a guest. Phones are
  simulated: Android in its emulator ([Android](android.md)), iPhone in Xcode's Simulator
  ([iPhone](ios.md)), which runs no agent, so an iPhone twin has no `sh`, `put` or `get`.
