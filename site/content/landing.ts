import type { Block, Card, LandingContent, Line, Media } from '@/shared/config';

// The landing's words. The design is the template's; this file is the site's. Every terminal shows
// what twin printed on a Mac with an M-series chip and 24 GB, guest macOS 26.6.2: the demo session,
// `twin image list`, `twin sh`, `twin style plan`. The figures are the ones measured in the
// repository's map and CHANGELOG; the picture is a real screenshot taken with `twin screenshot`.
const DOCS = '/docs';
const GITHUB = 'https://github.com/localixai/localix-twin';

const ui = (...lines: Line[]): Block => ({ ui: lines });
const terminal = (blocks: Block[], label: string): Media => ({ kind: 'terminal', blocks, label });

const CARDS: Card[] = [
  {
    tag: 'Engine',
    title: 'Its own engine, one binary',
    text: 'twin runs macOS and Linux on Apple’s Virtualization framework itself: no other VM tool to install. A twin is a copy-on-write clone of an image, made in a hundredth of a second and ready for commands about 16 seconds after `twin up --wait`.',
    links: [{ href: `${DOCS}/how-it-works`, label: 'How it works' }],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', 'twin create work --from tahoe']],
          [['', 'created work from tahoe']],
          [['dim', '$ '], ['', 'twin up work --wait']],
          [['ok', 'work is up and ready in 15.7 s']],
          [['dim', '$ '], ['', 'twin down work']],
          [['', 'work is down']],
        ),
      ],
      'twin create makes a twin from the tahoe image, twin up --wait reports it ready in 15.7 seconds, twin down stops it',
    ),
  },
  {
    tag: 'Systems',
    title: 'macOS, Linux, and any screen',
    text: '`twin image install ubuntu --os linux` makes Ubuntu 24.04 with an Xfce desktop in 45 seconds, from Ubuntu’s cloud image and with nobody at the screen; a twin of it answers commands about 2 seconds after `twin up --wait`. Windows, or any machine with a VNC server, is attached by its screen: twin sees, clicks and types into it with nothing installed inside.',
    links: [
      { href: `${DOCS}/images#linux`, label: 'Linux' },
      { href: `${DOCS}/windows`, label: 'Windows' },
    ],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', 'twin image install ubuntu --os linux']],
          [['ok', 'image ubuntu (linux) installed in 45 s']],
          [['dim', '$ '], ['', 'twin create box --os linux']],
          [['', 'created box from ubuntu']],
          [['dim', '$ '], ['', 'twin up box --wait']],
          [['ok', 'box is up and ready in 2.2 s']],
          [['dim', '$ '], ['', "twin sh box -- 'uname -sr'"]],
          [['', 'Linux 6.8.0-151-generic']],
        ),
      ],
      'twin image install ubuntu --os linux makes the image in 45 seconds; a twin of it is up and ready in 2.2 seconds and runs uname',
    ),
  },
  {
    tag: 'Phones',
    title: 'Android and iPhone too',
    text: 'An Android twin is a copy-on-write clone of a device you made in Android Studio, and an iPhone twin is a device of Xcode’s Simulator kept in a set of its own, so your devices stay as they are. Both start with no window, and taps, swipes, typing, keys, screenshots and waits work as on any twin. Android also runs `twin sh` in the device and comes back from a suspend in about 2 seconds. An iPhone twin has no shell inside.',
    links: [
      { href: `${DOCS}/android`, label: 'Android' },
      { href: `${DOCS}/ios`, label: 'iPhone' },
    ],
    media: {
      kind: 'image',
      src: '/oses.jpg',
      alt: 'Four twins pictured by twin screenshot: Ubuntu 24.04 with a terminal, macOS 26 with Finder open on its apps, Android 17 and an iPhone with iOS 27 on their home screens',
      width: 1600,
      height: 1000,
    },
  },
  {
    tag: 'Fleet',
    title: 'Every twin at a glance',
    text: '`twin list` shows every twin: ready or still booting, its image, size, IP address and uptime. `twin show` gives one in full, down to its disk, process and saved state. Your agent reads the same through MCP and makes, starts, stops and throws away twins on its own.',
    links: [{ href: `${DOCS}/commands#twins`, label: 'list, show, rm' }],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', 'twin show work']],
          [['', 'work  vz · macos · '], ['ok', 'running, ready']],
          [['dim', 'image     '], ['', 'tahoe, made 2026-12-02 12:19 UTC']],
          [['dim', 'machine   '], ['', '4 cpus, 4 GiB, display 3024x1964 at 254 ppi']],
          [['dim', 'disk      '], ['', '64 GiB, 27.8 GiB allocated']],
          [['dim', 'network   '], ['', '32:e7:e5:3a:d6:3c, 192.168.64.51']],
          [['dim', 'process   '], ['', 'pid 54087, up 19s, can suspend']],
        ),
      ],
      'twin show work: running and ready, made from tahoe, 4 CPUs and 4 GiB, its disk, MAC and IP address, process and uptime',
    ),
  },
  {
    tag: 'Screen',
    title: 'It sees and clicks; you keep your screen',
    text: 'Screenshots, clicks, typing, keys, scrolling and drags go to the twin’s own screen, from the host. Nothing is granted inside the guest, and nothing touches the Mac in front of you. A full screenshot takes 10 to 40 ms.',
    links: [{ href: `${DOCS}/commands#screen`, label: 'Screen commands' }],
    media: {
      kind: 'image',
      src: '/screen.jpg',
      alt: 'A twin’s screen taken with twin screenshot: macOS in dark mode with a TextEdit window open on notes.md',
      width: 1600,
      height: 1000,
    },
  },
  {
    tag: 'Shell',
    title: 'Commands like your own shell',
    text: '`twin sh` runs a command in the twin and gives back its output as it comes, its exit code, and your standard input. No terminal is opened in the guest. A command costs about 7 ms on top of its own work.',
    links: [{ href: `${DOCS}/commands#commands-in-the-twin`, label: 'sh, exec, put, get' }],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', "twin sh work -- 'sw_vers -productVersion; node -v; bun -v'"]],
          [['', '26.6.2']],
          [['', 'v26.14.0']],
          [['', '1.4.5']],
          [['dim', '$ '], ['', "twin sh work -- 'for i in 1 2 3; do echo step $i; sleep 1; done'"]],
          [['', 'step 1']],
          [['', 'step 2']],
          [['', 'step 3']],
        ),
      ],
      'twin sh prints the guest’s macOS, Node and Bun versions, then three steps that arrive one second apart as they happen',
    ),
  },
  {
    tag: 'Images',
    title: 'Your own image, from Apple',
    text: '`twin image install` downloads macOS from Apple and makes it the one image every twin starts from, with nobody at the screen: an agent with its permissions, automatic login, Xcode’s command line tools, Homebrew, Node, Bun and Python, no sleep, no updates, no banners, and the services nobody at the screen uses off. A style profile turns one back on for a twin that needs it.',
    links: [{ href: `${DOCS}/images`, label: 'Images' }],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', 'twin image install tahoe']],
          [['dim', 'prepare: '], ['', 'first boot: the user twin, autologin and the agent']],
          [['dim', 'prepare: '], ['', 'golden settings, services off, the developer tools']],
          [['dim', 'prepare: '], ['', 'desktop drawn, stopping']],
          [['ok', 'image tahoe installed and made ready']],
        ),
      ],
      'twin image install tahoe: macOS from Apple made ready in one command, its steps printed as they run',
    ),
  },
  {
    tag: 'Agents',
    title: 'For any agent, through MCP',
    text: '`twin mcp` serves every command as a tool: list, show, create, up, down, rm, images, screenshot, click, move, type, key, scroll, drag, wait, do, exec, put, get, style, permissions, record. A screenshot comes back as a picture. The Claude Code plugin is the first client, with skills on how to drive a twin, style one and record a demo.',
    links: [{ href: `${DOCS}/agents`, label: 'Agents and the plugin' }],
  },
  {
    tag: 'Style',
    title: 'A clean screen for screenshots',
    text: 'A style profile sets the look: dark or light, the accent, the wallpaper, the Dock, desktop icons, the resolution. twin shows the plan first, programs with their arguments and no shell, then applies it in the guest.',
    links: [{ href: `${DOCS}/commands#style`, label: 'Style' }],
    media: terminal(
      [
        ui(
          [['dim', '$ '], ['', 'twin style plan look.json --os macos']],
          [['dim', 'appearance       '], ['', 'dark appearance']],
          [['dim', 'accent           '], ['', 'blue accent']],
          [['dim', 'wallpaper-set    '], ['', 'set the wallpaper']],
          [['dim', 'dock-autohide    '], ['', 'dock autohide']],
          [['dim', 'dock-size        '], ['', 'dock icon size']],
          [['dim', 'desktop-icons    '], ['', 'desktop icons']],
        ),
      ],
      'twin style plan lists the steps of a profile before anything runs: appearance, accent, wallpaper, Dock and desktop icons',
    ),
  },
  {
    tag: 'Honest',
    title: 'What it needs, and what it doesn’t do yet',
    text: 'A Mac with Apple silicon. Apple allows two macOS guests at a time on one Mac. A running twin holds its memory plus about 1.5 GB on the host. A suspended macOS twin resumes in 2 to 3 seconds, but only while the Mac is unlocked; otherwise it boots again.',
    links: [{ href: `${DOCS}/limits`, label: 'Limits' }],
  },
];

const landing: LandingContent = {
  hero: {
    title: { before: 'A second', chip: 'Mac', rest: 'for your agent' },
    lede: 'localix-twin runs macOS and Linux virtual machines, Android emulators and iPhone simulators on your Mac that an agent, or you, can see, click, type into and run commands in, and drives any other system by its screen. One binary, an MCP server, and a Claude Code plugin.',
    links: [
      { label: 'GitHub', href: GITHUB },
      { label: 'How to use', href: `${DOCS}/getting-started` },
    ],
    under: 'A real session on a Mac: a twin made, started, given commands, pictured and thrown away.',
    film: {
      src: '/demo.cast',
      label:
        'twin in a real terminal, recorded with asciinema: twin create from the developer image, twin up --wait ready in 18 seconds, twin sh printing the macOS, Node and Bun versions and then build steps as they happen, twin screenshot, twin down and twin rm',
    },
  },
  loop: {
    title: 'What it does',
    aside: 'Engine, systems, screen, shell, images, agents, style',
    cards: CARDS,
  },
  docs: { title: 'Documentation' },
  closing: {
    title: 'Give your agent its own Mac',
    aside: 'Free · MIT license',
    steps: [
      { title: 'Install twin', text: 'One signed, notarized binary from the latest release, into `~/.local/bin`; or build it from source.' },
      { title: 'Install macOS', text: '`twin image install tahoe` downloads macOS from Apple, installs it and makes it ready, about 25 minutes once. Ubuntu takes 45 seconds: `twin create box --os linux` makes it the first time.' },
      { title: 'Make a twin', text: '`twin create work --from tahoe` and `twin up work --wait`; add the plugin to drive it from Claude Code.' },
    ],
    links: [
      { label: 'Get started', href: `${DOCS}/getting-started` },
      { label: 'Source on GitHub', href: GITHUB },
    ],
  },
};

export default landing;
