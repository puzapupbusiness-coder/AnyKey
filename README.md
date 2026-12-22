<p align="center"><img src="docs/icon.svg" width="112" alt=""></p>
<h1 align="center">AnyKey</h1>
<p align="center">Auto clicker and key macro for Mac and Windows.</p>
<p align="center">
  <a href="https://github.com/puzapupbusiness-coder/AnyKey/actions/workflows/build.yml"><img src="https://github.com/puzapupbusiness-coder/AnyKey/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center"><img src="docs/screenshot.png" width="720" alt="AnyKey window in light and dark"><br><sub>Light and dark. The background follows the desktop behind the window.</sub></p>

## Features

- **Three macros:** left click, right click and a keyboard key. Each has its own speed, options and shortcut, and they can run together.
- **Any speed:** hours, minutes, seconds and milliseconds, down to 1 ms.
- **Double click**, **random offset**, **repeat limit** and **fixed position**.
- **Custom shortcuts** that work while the window is in the background.
- **10 languages:** English, Turkish, German, French, Spanish, Italian, Portuguese, Russian, Japanese and Chinese. Switch with the globe button.
- **Works with every keyboard layout.**
- Light and dark. Native Liquid Glass on macOS 26 and later, Acrylic on Windows 11.
- Sends nothing to the internet. Settings stay on your computer.

## Install

Download from [Releases](https://github.com/puzapupbusiness-coder/AnyKey/releases/latest).

| System | File |
| --- | --- |
| macOS 11 and later (Apple silicon and Intel) | `AnyKey-macOS.dmg` |
| Windows 10 / 11 (64-bit) | `AnyKey-Windows-Setup.exe` |
| Windows, no install | `AnyKey-Windows-Portable.exe` |

### First launch on Mac

The app is not notarized by Apple, so macOS blocks the first launch:

1. Open the DMG, drag AnyKey to **Applications** and try to open it once.
2. Go to **System Settings > Privacy & Security** and choose **Open Anyway**.
3. Allow AnyKey under **Privacy & Security > Accessibility**. macOS requires this for any app that clicks for you.

If clicking stops working after an update, remove AnyKey from the Accessibility list and add it again.

### First launch on Windows

If SmartScreen appears, choose **More info > Run anyway**.

## Use

1. Pick a macro at the top: **Left click**, **Right click** or **Key**.
2. Set the speed with the slider or type it into the boxes.
3. Move the mouse to the target and press the shortcut. Press it again to stop.

| Macro | Default shortcut |
| --- | --- |
| Left click | <kbd>F6</kbd> |
| Right click | <kbd>F7</kbd> |
| Key | <kbd>F8</kbd> |

On a MacBook keyboard, hold <kbd>fn</kbd> too (<kbd>fn</kbd> + <kbd>F6</kbd>), or change the shortcut.

| Option | What it does |
| --- | --- |
| Random offset | Changes each interval by up to ± the milliseconds you enter. |
| Repeat limit | Stops after the number you enter. |
| Fixed position | Always clicks the same point. Click the coordinates, then move the mouse to the target within 3 seconds. |

## Tips

- **Start at 100 ms (10 per second).** Many apps can't process clicks faster than 10 ms, and very high speeds can freeze them.
- **Try the stop shortcut first.** Stopping with the mouse is hard at high speed.
- **Set a repeat limit** when you walk away.
- **Keep it away from delete, send and buy buttons.**
- **Check the rules of your game.** Many online games ban macros and may close your account. AnyKey does not hide from anti-cheat software.
- **To click in a Windows program that runs as administrator,** run AnyKey as administrator too.

## Build from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22+ and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/puzapupbusiness-coder/AnyKey.git
cd AnyKey
npm ci
npm run dev        # development
npm run build      # installer
```

Tests: `cd src-tauri && cargo test`. To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License and terms

AnyKey is licensed under [MIT](LICENSE): you can use, change and share it for free. See the [terms of use and privacy notes](TERMS.md) for responsible use.

Library licenses are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). The Inter font is licensed under the [SIL OFL 1.1](src/fonts/OFL.txt).

AnyKey is an independent project, not affiliated with OP Auto Clicker, Apple or Microsoft.
