<p align="center"><img src="docs/icon.svg" width="112" alt=""></p>
<h1 align="center">AnyKey</h1>
<p align="center">Auto clicker and key macro for Mac, Windows and Android.</p>
<p align="center">
  <a href="https://github.com/puzapupbusiness-coder/AnyKey/actions/workflows/build.yml"><img src="https://github.com/puzapupbusiness-coder/AnyKey/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center"><img src="docs/screenshot.png" width="860" alt="AnyKey: left click macro, a task in light and in dark"><br><sub>A click macro and a task, in light and dark. The background follows the desktop behind the window.</sub></p>

## Features

- **Three macros:** left click, right click and a keyboard key. Each has its own speed, options and shortcut, and they can run together.
- **Recorder:** records your keys, clicks and mouse, and plays them back at 0.5× to 5× speed.
- **Tasks:** write what to do in your own words, and AnyKey makes a list of steps that you can edit. You can also build the list by hand.
- **Click target:** drag a marker to any spot on the screen and every click lands there.
- **Any speed:** hours, minutes, seconds and milliseconds, down to 1 ms.
- **Double click**, **random offset** and **repeat limit**.
- **Single-key shortcuts** that work in the background. On a Mac you don't need to hold <kbd>fn</kbd>.
- **Updates:** downloads new versions by itself or when you ask, and finds old copies to delete.
- **10 languages:** English, Turkish, German, French, Spanish, Italian, Portuguese, Russian, Japanese and Chinese. Switch with the globe button.
- **Works with every keyboard layout.**
- Light and dark. Native Liquid Glass on macOS 26 and later, Acrylic on Windows 11.
- No accounts, ads or tracking. Settings and recordings stay on your computer. The app connects only to GitHub, to look for updates.

## Install

Download from [Releases](https://github.com/puzapupbusiness-coder/AnyKey/releases/latest).

| System | File |
| --- | --- |
| macOS 11 and later (Apple silicon and Intel) | `AnyKey-macOS.dmg` |
| Windows 10 / 11 (64-bit) | `AnyKey-Windows-Setup.exe` |
| Windows, no install | `AnyKey-Windows-Portable.exe` |
| Android 8 and later | `AnyKey-Android.apk` |

### First launch on Mac

The app is not notarized by Apple, so macOS blocks the first launch:

1. Open the DMG, drag AnyKey to **Applications** and try to open it once.
2. Go to **System Settings > Privacy & Security** and choose **Open Anyway**.
3. Allow AnyKey under **Privacy & Security > Accessibility**. macOS requires this for any app that clicks for you.

After an update macOS asks for Accessibility access again, because the app is not signed with an Apple certificate.

### First launch on Windows

If SmartScreen appears, choose **More info > Run anyway**.

### First launch on Android

1. Open the APK and allow your browser or file manager to install apps.
2. Open AnyKey, tap **Open Accessibility**, choose AnyKey and turn it on. AnyKey uses this to tap and type for you and to show its round button. It reads only the text field that a task types in, and stores nothing of it.
3. If Android says "Restricted setting", open the app info of AnyKey, tap **⋮** and choose **Allow restricted settings**. Then try again.

## Use

1. Pick a macro at the top: **Left click**, **Right click** or **Key**.
2. Set the speed with the slider or type it into the boxes.
3. Move the mouse to the target and press the shortcut. Press it again to stop.

| Macro | Default shortcut |
| --- | --- |
| Left click | <kbd>F6</kbd> |
| Right click | <kbd>F7</kbd> |
| Key | <kbd>F8</kbd> |
| Play the recording | <kbd>F9</kbd> |
| Record | <kbd>F10</kbd> |
| Task | <kbd>F4</kbd> |

While AnyKey is open on a Mac, these keys control the macros and not media or Do Not Disturb. Click a shortcut in the app to change it. Any single key works, but you can't type that key while AnyKey is open.

### Record your own macro

1. Open **Record** and press <kbd>F10</kbd>.
2. Do what you want to repeat, such as holding <kbd>W</kbd> and clicking. Press <kbd>F10</kbd> again.
3. Press <kbd>F9</kbd> to play it in a loop, and again to stop. A new recording replaces the last one.

Turn **Mouse movement** off to click wherever the mouse is. The mouse wheel is not recorded, and games that lock the mouse to turn the camera may ignore recorded movement.

### Describe a task

1. Open **Task** and write what to do, for example:

   > Open YouTube, press WASD, then wait 3 seconds and click 640, 360 five times. Repeat 10 times.

2. Click **Make steps** and check the list. Click a step to change, move or delete it, or choose **Add step** to add one yourself.
3. Press <kbd>F4</kbd> to run it, and again to stop.

Commas or "then" between the steps help, but you can leave them out. Put text to type in quotes if it contains a comma or a command. AnyKey recognizes commands such as open, press, hold, type, click, scroll, wait, search and repeat in all 10 languages, and shortcuts such as copy, paste, save, new tab and refresh. It forgives missing accents and small typing mistakes. It works with word lists on your computer, not with an online AI, so it can't answer questions or find buttons on the screen. Parts that it doesn't understand are shown and left out.

Click the name above the text to save more tasks, rename them or switch between them. <kbd>F4</kbd> runs the one that is open.

After opening something AnyKey waits 3 seconds. Make that step longer if the page or program loads slowly.

### Options

| Option | What it does |
| --- | --- |
| Random offset | Changes each interval by up to ± the milliseconds you enter. |
| Repeat limit | Stops after the number you enter. |
| Click target | Shows a marker on the screen. Drag it to where the macro should click. You can also click the coordinates and move the mouse there within 3 seconds. |

### On Android

The interface is the same, but smaller. **−** shrinks it to a round button that stays above your other apps. Tap the button to open AnyKey again. While a macro runs the button is red, and a tap stops it.

- **Tap** and **Long press** take the place of the left and right click. Drag the target to where to tap.
- **Record** repeats the taps and swipes you make, also with several fingers. Each touch reaches the app below when you lift your finger.
- **Task** opens apps and sites, taps, swipes, types and waits.
- Only one macro runs at a time, at up to 200 taps per second. Touching the screen interrupts it for a moment.
- Android doesn't let apps press keys in other apps, so there is no **Key** macro.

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

Tests: `npm test` and `cd src-tauri && cargo test`. For Android: `gradle -p android assembleRelease`. To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License and terms

AnyKey is licensed under [MIT](LICENSE): you can use, change and share it for free. See the [terms of use and privacy notes](TERMS.md) for responsible use.

Library licenses are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). The Inter font is licensed under the [SIL OFL 1.1](src/fonts/OFL.txt).

AnyKey is an independent project, not affiliated with OP Auto Clicker, Apple or Microsoft.
