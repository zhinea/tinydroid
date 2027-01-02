# Usage

- [Windows](#windows)
- [Linux](#linux)
- [Browser](#browser)
- [Installing apps](#installing-apps)
- [Developing with adb](#developing-with-adb)
- [Options](#options)
- [Frame rate](#frame-rate)
- [Rotation, full screen and keys](#rotation-full-screen-and-keys)
- [Game mode and graphics](#game-mode-and-graphics)
- [Web pages in apps](#web-pages-in-apps)
- [Files, disk and memory](#files-disk-and-memory)
- [One device per computer](#one-device-per-computer)
- [What Tinydroid does not do, and why](#what-tinydroid-does-not-do-and-why)
- [When something goes wrong](#when-something-goes-wrong)
- [Measurements](#measurements)
- [Limitations](#limitations)
- [Patents](#patents)

Most settings are in Settings, on the home screen. What you change often is behind the three dots below the picture, above any app: open an APK, full screen, rotate, the network, FPS, game mode and the keys for games. Settings opens from there as well. They are kept in the folder `storage`, together with the apps and their data. Language, region, time zone and the way of counting hours are those of the computer until you choose others there.

## Windows

You need 64-bit Windows 10 (1803) or newer on a real computer. Tinydroid [does not start in a virtual machine](#one-device-per-computer).

Unpack the whole ZIP into a folder and start `tinydroid-v<version>.exe`. The program is not signed, so Windows may show "Windows protected your PC" the first time: choose "More info", then "Run anyway".

### A virus warning

Windows Defender, and sometimes other scanners, may report the ZIP as `Trojan:Script/Wacatac.B!ml`. The `!ml` ending marks a detection from Defender's machine-learning heuristic, not a match against a known virus, and `Wacatac.B!ml` is a result it often returns for new programs that are not code-signed. Tinydroid is unsigned, and it translates and runs code through its own loader, which such a heuristic can take for a packer.

A heuristic like this can be wrong, so it is worth checking rather than trusting either way. The source is public: you can read it, or [build the program yourself](building.md) from sources you control. You can also upload the download to a service such as [VirusTotal](https://www.virustotal.com) and see what the range of engines reports. Up to 0.11.1 the ZIP also had our own test app in it, which asks for nearly every permission; some scanners took it for malware. It is a download of its own now, for the self-check. Code-signing the Windows build would stop this, but it costs money and is not planned for now.

Drag an `.apk`, `.xapk`, `.apks`, `.apkm`, `.apk+` or a `.zip` with APKs into the window to install it. Other files go to the Download folder of the device. The buttons below the picture are Back, Home and, on the right, three dots with the quick settings. There you can also keep all apps off the network.

Everything lies in the folder of the program. `image` is Android, `storage` has the apps, their data and the log `tinydroid.log`. If that folder cannot be written to, the data goes to `%LOCALAPPDATA%\Tinydroid`. To update, put the new program into the old folder and start it. To uninstall, delete the folder.

## Linux

The package needs x86-64 and glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36), on a real computer: no virtual machine, no WSL and no container. A program that you have built yourself also needs a glibc that is not older than on the computer where it was built.

Run `./tinydroid`, and a window opens with the home screen (from version 0.12 on). Drop an APK on it to install and open it. The buttons below the picture are Back, Home and, on the right, three dots with the quick settings, such as full screen and rotation. Apps may use the network, unless you turn that off there or say `--offline`.

The window speaks X11 by itself and needs no toolkit. On a desktop with Wayland it runs through Xwayland, which nearly all of them have. Sound goes through ALSA, which PipeWire and PulseAudio answer as well. The choice of a file and the question before an app opens your browser need `zenity` or `kdialog`. Input methods for Chinese, Japanese and Korean do not work in it yet; they do in the page.

On a computer without a display, with 0.11.5 and older versions, or if you prefer it, the screen is a page that only this computer can open:

    ./tinydroid --serve 8080                          # the screen is at http://localhost:8080
    ./tinydroid --serve 8080 --net                    # apps may use the network
    ./tinydroid --serve 8080 --net --adb              # and adb can connect
    ./tinydroid --serve 8080 --app app.apk            # install an APK for this run only
    ./tinydroid --serve 8080 --share ~/Documents      # apps see that folder as /sdcard/Computer

Files that you drop on the page go to the Download folder of the device, APKs are installed. What you copy into `storage/data/app` is installed as well. `storage` is made next to the program, or at the top of the source tree if the program was started from `target`.

With `--serve`, apps have no network unless you say `--net`.

## macOS

There is a package for Apple silicon (`arm64`) and one for Intel (`x86_64`). It needs macOS 11 or newer, on a real Mac and not in a virtual machine.

Apple has not checked the program, because that takes a paid account. So macOS blocks it if a browser has downloaded it: after the first try, open System Settings, Privacy & Security, and choose "Open Anyway". It can ask more than once, because several files of the package run. What you download in the Terminal is not blocked:

    curl -LO https://github.com/zhinea/tinydroid/releases/download/v0.12.1/tinydroid-v0.12.1-macos-arm64.zip
    unzip -q tinydroid-v0.12.1-macos-arm64.zip
    cd tinydroid-macos-arm64
    ./tinydroid

`shasum -a 256` on the ZIP has to say what `SHA256SUMS` beside it says. Or [build it yourself](building.md#on-macos).

A window opens with the home screen. Drop an APK on it to install and open it. Everything lies in the folder of the program, as on Windows: to update, copy the files of a new package except `storage` over the old ones, and to uninstall, delete the folder. `./tinydroid --serve 8080` shows the screen in the browser instead.

## Browser

The same runtime also exists as WebAssembly. It interprets all code, so it is much slower, and it has no network. [building.md](building.md#webassembly) says how to put the page together.

## Installing apps

Native libraries of an app have to be there for arm64-v8a. Apps without native code always fit.

An app comes in through the window, through `adb install`, or from a store inside the device. [F-Droid](https://f-droid.org) works: download its APK and install it like any other. Apps that install or remove others always ask you first.

Of an app that consists of several APKs, only the parts for the processor, the density and the languages of the device are installed. OBB files go to `Android/obb`. An update keeps the data of an app if both versions are signed with the same key. An app that is signed only in the old way, from before Android 7, cannot be updated in place: it has to be uninstalled first, and its data goes with it.

An app sees the other installed apps that the `<queries>` of its manifest ask for, and the one that installed it, as on a phone. It sees all of them if it declares `QUERY_ALL_PACKAGES` or was made for an older version than Android 11. What other apps can do for it, opening a link or taking a shared text, works in any case.

## Developing with adb

Take `adb` from the Android SDK Platform-Tools. On Windows, Tinydroid listens on port 5555 (`--no-adb` turns that off). On Linux add `--adb`.

    adb connect localhost:5555
    adb install -r app-debug.apk
    adb shell am start -n org.example.app/.MainActivity
    adb logcat

Android Studio, Gradle, Flutter and React Native find the device as soon as `adb` is connected. If your app has native code, build it for arm64-v8a, which is the only processor that the device announces.

| | |
|---|---|
| Files | `push`, `pull`, `run-as` for debuggable apps |
| Packages | `install`, `install-multiple`, `uninstall`, `pm`, `cmd package` |
| Tests | `am instrument`, if the test is signed with the same key as the app |
| Input and views | `input`, `monkey`, `uiautomator dump`, `UiAutomation`, for debuggable apps |
| Ports | `forward` and `reverse`. As in the official emulator, an app reaches the computer as `10.0.2.2`, and a name server that runs on the computer itself as `10.0.2.3` |
| Looking | `logcat`, `dumpsys`, `screencap`, `settings`, `wm`, `top`, and about a hundred Unix commands |

`screencap` leaves windows black that forbid pictures (`FLAG_SECURE`), as on a phone, and says so in `logcat`. In the window of Tinydroid and on the page of `--serve` they are there.

Every app gets a new process of Tinydroid. `adb` stays connected over that, and `adb logcat` goes on with the lines of the next app, so it can be started before the app, as `flutter run` does it. So do the ports of `forward` and `reverse`. What else is open ends when the app changes: a shell somebody types into, `logcat | grep` inside the device (filter on the computer instead: `adb logcat | grep`), and connections through a forwarded port.

There is no debugger (JDWP) yet: "Run" in Android Studio works, "Debug" does not.

The port is open to this computer only, and it does not ask for a key. The shell is that of a phone from the shop: it has no root and sees no data of apps that are not debuggable.

`tinydroid --console` opens the same shell without adb. `help` lists what Tinydroid adds to it.

## Options

| Option | |
|---|---|
| `--serve PORT` | show the screen as a page at `http://localhost:PORT` |
| `--app FILE` | install an APK for this run; can be given more than once. An archive (`.xapk` and so on) is installed for good |
| `--net`, `--offline` | allow the network (with `--serve` or a script, off unless given), block it (in a window, on unless given) |
| `--no-stats` | send no [statistics](privacy.md) in this run; `--no-telemetry` is the same |
| `--share FOLDER` | a folder of the computer that apps see as `/sdcard/Computer` |
| `--adb [PORT]`, `--no-adb` | let `adb` connect, on port 5555 or another one; do not |
| `--console` | a shell of the device in this terminal |
| `--fps N` | frame rate for this run |
| `--game`, `--no-game` | game mode for everything, or for nothing |
| `--gl gpu`, `cpu`, `auto` | who draws OpenGL; on a Mac also `angle` or `apple`, the graphics card with one of its two drivers |
| `--landscape` | hold the device lying, for apps that do not mind |
| `--tv` | a television instead of a phone: 1920x1080 unless `--size` says something else, a remote control (the arrow keys, Enter and Esc) instead of fingers, and the page that an app has for televisions |
| `--size WxH`, `--dpi N` | another screen, for example `--size 1080x1920 --dpi 480` |
| `--locale id-ID` | another language and country than that of the computer |
| `--565` | 16-bit colours, which takes less memory |
| `--budget MB` | above this, pages of files are released and unused memory is packed (50) |
| `--no-pack` | do not pack memory |
| `--no-jit` | interpret native code instead of translating it |
| `--safe-writes` | write caches to the disk as well, and wait for the disk when an app asks for it |
| `--proxy URL` | reach the network through an HTTP proxy |
| `--sim CC` | a SIM card from this country, such as `id`, to try an app with it; otherwise there is none |
| `--data FOLDER`, `--sys FOLDER` | another place for apps and data, or for the system image |
| `--script "..."` | without a window: wait, take pictures, measure, and use an app under development; `--help` lists the commands |
| `--log 2..7` | the least important message in the log: 2 is everything, 7 almost nothing |
| `--check [FILE]` | only on Windows: try all parts, see [below](#when-something-goes-wrong) |

`tinydroid --help` lists them all. A development build has a few more, for tests.

## Language

Tinydroid speaks the language of the computer if it knows it, and otherwise English. So far it knows English, Indonesian and Simplified Chinese; [another language is one text file](../CONTRIBUTING.md#translating). "Language and region" in Settings changes it at once, for Tinydroid and for the apps. The words of Android itself, such as Copy and Paste, are there in 80 languages. The log, the console and `--help` are always in English.

## Frame rate

The rate can be dynamic, which is about 60, or 30, 60, 90 or 120 frames per second. A frame is only drawn when something has changed. On Windows the rate goes with the monitor: 120 on a 60 Hz monitor gives 60, dynamic on a 144 Hz monitor gives 72.

Set it in Settings, behind the three dots below the picture, or through adb:

    adb shell settings put system peak_refresh_rate 120

In the console, `fps 120` sets it, and `rate 5` counts for five seconds how many frames were shown and how evenly they came.

If an app is too heavy for the chosen rate, it gets an even fraction of it, for example 60 instead of 120. Games do not: each of their frames is shown as soon as it is there.

## Rotation, full screen and keys

The device turns when an app asks for it. Rotation and full screen are remembered for each app.

| Key | |
|---|---|
| F11, Alt+Enter | full screen; the buttons appear when the mouse touches the lower edge |
| Ctrl+R | turn the device |
| F10 | show the frame rate |
| Ctrl+V | paste text |
| Ctrl+Shift+F9 | what the keys do in this game (see below) |
| Esc, right mouse button | Back |
| Arrows, Enter | on the home screen: go to an app and open it; hold Enter for its menu |
| Wheel | scroll |
| Pinch, rotate on a Mac trackpad | zoom and rotate in an app, as two fingers |

The keyboard types into the text field that has the focus. Input methods such as those for Chinese, Japanese and Korean work there on Windows, on a Mac and in the page, and a Mac shows the accents of a letter that is held. If there is no text field, apps get the keys themselves, which games use (arrows, WASD, Space, Enter). On a Mac, the menu has Back (Command-[), Home (Command-1), Open APK (Command-O), Quick settings (Command-comma), Rotate screen (Command-R), Full screen (Control-Command-F) and Paste (Command-V).

**Gamepad.** On Windows, use an XInput controller in the native window, for example an Xbox controller. On a Mac, use any controller that macOS knows, in the window. In a browser, click the screen and press and release a button on a standard controller. Open the game, let go of the controls and press Ctrl+Shift+F9. Press a button instead of a key. A○ is the bottom face button. For a stick, move the left stick or press the directional pad, let go, click "Stick" and choose its center. The stick acts as four directions, including pairs for diagonals. One controller works at a time. The app gets the touches or keys you chose. After leaving the window or connecting a controller, release all buttons and triggers and center the stick before playing again. On Windows it can take a few seconds to find a new controller.

**Keys for games that are made for fingers.** Open the game and press Ctrl+Shift+F9. A layer opens above it. Press a key, then click the place that it is to touch, or drag for a swipe. "Stick" makes a stick out of W, A, S and D or four other keys, and "Another key" makes one key into another, for example J into Enter. A click on a circle deletes it. "Done" or Ctrl+Shift+F9 closes the layer, and from then on the keys work whenever this app is open. A finger stays down as long as its key does, and several keys are several fingers. While a text field has the focus every key is what it is, and Esc is always the back button. Settings → "Keys for games" lists the apps that have such keys. There you can switch them off, copy them to another app and delete them. A place is a part of the width and height of the screen, so copied keys fit an app that has its buttons at the same places and is held the same way. In a browser the keys for this are letters, digits, the arrows, Space, Enter, Tab, Backspace, Delete, Home, End, Shift and the left Ctrl. Ctrl together with another key belongs to the browser there: Ctrl+W closes the tab. One press is one touch: there is no turbo, no repeating and no recording, because that would be an auto clicker, and Tinydroid does not help bots.

## Game mode and graphics

Game mode removes the limit on memory, packs nothing, uses all cores for drawing and keeps 60 frames per second. It turns itself on for apps that declare themselves as games, that use a known engine (Unity, Cocos, Godot, libGDX, SDL and others) or that draw the whole screen with OpenGL, and it ends with the game. Settings, `--game` and `--no-game`, or `game on|off|auto` in the console override it.

In game mode OpenGL is drawn by the graphics card, if its driver supports OpenGL 4.3 or OpenGL ES 3. Everything else uses a renderer of our own on the processor, because loading a driver can take hundreds of megabytes. Settings, `--gl`, or `gl gpu|cpu|auto` in the console override that. If a driver takes Tinydroid down, the next start uses the processor.

A Mac has two drivers for the graphics card: ANGLE, which draws with Metal, and Apple's OpenGL. ANGLE is used if it is there. If a game looks wrong or does not start, choose the other one in Settings, or with `--gl apple`. It counts for apps that start after that.

From its second start on, a game that the graphics card draws has as many pixels as its window shows, up to 1920x1080. If the card cannot keep up with that for half a minute, the game gets fewer the next time.

The graphics card has been tested with Mesa's software drivers, and little with real cards. If the window of a game stays black or flickers, turn off "Straight to the window" in Settings. If the picture is wrong, let the processor draw. A report with the name of the card helps.

## Web pages in apps

Tinydroid has no web engine of its own. A WebView is drawn by the Chrome or Chromium of this computer, which runs without a window, with a folder of its own in `storage`, and only while a page can be seen. It takes about 240 MB then, which are not part of Tinydroid's own memory; the title of the window shows them separately. Without a browser an app gets a button that opens the page outside. `TINYDROID_BROWSER` can name the program if it is not found.

An app can also open a page in the browser that you use yourself, to sign in for example, and get the answer back through an address of its own (`org.example.app:/callback`). For that, Tinydroid registers the name with the system for the current user, for 15 minutes at most: under `HKCU\Software\Classes` on Windows, as a `.desktop` file on Linux. It does so only if no other program has that name, and takes it back when the answer is there.

## Files, disk and memory

The shared storage of the device is `storage/storage/emulated/0`. The app Files shows it, and on Windows it can open a folder in Explorer.

Caches of apps stay in memory and are not written to the disk. Everything else is written, but not at once: a crash of an app or of Tinydroid loses nothing, a power failure can lose the last seconds and may damage a database that was just being written. `--safe-writes`, or the switch in Settings, writes as a phone does. Settings also shows how much has been written since the start.

An app that needs more than its budget of memory gets it. It is only asked to give back caches, as on a phone that is short of memory.

## One device per computer

A computer runs one Tinydroid at a time, whichever user starts it, from whichever folder, and whatever the program is called.

- On Windows a second start brings the open window to the front and hands it the APK or address that you wanted to open. If another version is open, it asks whether to close that one.
- On Linux a second start prints that Tinydroid is already running on this computer, and ends with code 3.
- In a browser a second tab waits until the first one is closed.
- In a virtual machine, an emulator or a container Tinydroid does not start. Docker, WSL and Wine are among them. No program can see from in there what else runs on the computer. Tinydroid says so, with the reason in brackets, and ends with code 3. If that happens on a real computer, please [open an issue](https://github.com/zhinea/tinydroid/issues) with that line.

This is part of the source code. There is no option, variable or file for it, because Tinydroid is meant for trying and developing apps, not for running many phones at once.

To run the tests of an app on many devices at the same time, use the official emulator or a test lab.

## What Tinydroid does not do, and why

These limits are part of the source code as well. [CONTRIBUTING.md](../CONTRIBUTING.md#what-is-not-accepted) says what that means for changes.

**No Google services.** Google Play Services and the Play Store belong to Google and are not included. Nothing pretends to be them either: an app that asks hears that the package is not there, as on every phone without Google. Many apps get along with that. Those that need Google to sign in, to receive push messages, for maps or for purchases do not, or only partly. Apps that Google Play has protected against changes (`libpairipcore.so`) do not start, and Tinydroid says so. A link to the Play Store shows a page that says so and offers F-Droid or your browser.

**No automation of released apps.** A person at the window can do anything. A program can tap, type, and read the views of an app only while the app is debuggable, which is what Android Studio builds while you work on it, and what released apps are not. Our own home screen and settings are open to it as well. This holds for `adb`, for scripts, and for other apps. Pictures of the screen are not covered: `screencap` takes one of any app, as the button of your keyboard does. And what comes in through the window, or through the page of `--serve`, counts as a person; a program that moves the mouse cannot be told from one. Automating the apps of others is what bots do, and Tinydroid shall not be a tool for that. If you test your own app, use its debug build.

**No root.** The shell has the rights that the shell of a phone has. `run-as` opens the data of debuggable apps.

**No disguise.** The device says that it is Tinydroid. It does not take the name of another phone, does not claim that a store has installed an app, and reports no check as passed that it has not made. Apps that insist on a certified phone, as many banking apps and some games do, refuse to run. That is their decision, and we do not work around it.

## When something goes wrong

The log is `storage\tinydroid.log` on Windows; on Linux it is printed. It can contain names of apps and addresses of web pages, so read it before you pass it on.

On Windows, `Check.cmd` (or `--check`) tries all parts of Tinydroid on this computer in about two minutes, with a data folder that is deleted afterwards. It needs `tinydroid-v<version>-check.zip` from [Releases](https://github.com/zhinea/tinydroid/releases), unpacked into the folder of the program. The result is in `storage\check.txt` and contains no personal data.

If an app stops by itself, try it once with `--no-jit` and once with `--no-pack`. If one of the two helps, please say so in the report.

## Measurements

The numbers are megabytes of RAM for the whole process: Android, the runtime and the app together, without any limit set from outside (RSS, on Linux x86-64).

| | |
|---|---|
| Home screen | 5 to 6 MB |
| 84 open-source apps from F-Droid in use, without a network, third start | 25 MB on average |
| The same apps, the highest moment of each | 42 MB on average; 16 of them go above 50 MB for a moment, mostly games and Flutter apps |

One app beside Android Studio's emulator: [Markor](https://f-droid.org/packages/net.gsantner.markor/) from F-Droid, freshly installed, its first page open, nobody touches it for 45 seconds. Both devices have Android 11.

| | Memory | Home screen only | System on the disk |
|---|---|---|---|
| Emulator, image `google_apis` | 2,962 MB | 2,897 MB | 3,284 MB |
| Emulator, image `aosp_atd` (without Google) | 2,506 MB | 2,489 MB | 3,195 MB |
| Tinydroid | 6 MB | 5 to 6 MB | 120 MB, with the program |

The emulator ran on Linux with KVM and without a window, as a Pixel with 1.5 GB. Its number counts shared pages once (PSS).

An app that is being used takes more than one that waits: compare 25 MB from the first table with 6 MB from the second. Native code, photos and videos are what makes the difference.

To measure yourself, build Tinydroid and run `python3 tests/perf/memory.py`, or `tools/limit.sh`, which sets a hard limit that also counts the pages of files.

## Limitations

- One app at a time. Nothing goes on in the background: jobs and alarms run while their app is open. So does what it notifies about: a dot beside the clock says that there is something, and pulling at the status bar shows it. A tool that drives an app from an app of its own does not work here for the same reason.
- Games with an anti-cheat that checks what they run on are not supported.
- An app has one process. A service that its manifest puts into a second one is not started; if the app binds to it, it runs in the same process. Only an app that wants several services of a kind at once, as Firefox does for its pages, gets something like a process for each.
- Keyboards and wallpapers that apps bring along are not used.
- Programs in a terminal app: Ctrl-Z does nothing, and what is left running in the background ends with the app.
- Native code only for arm64-v8a.
- No camera, microphone, location, sensors, Bluetooth, NFC, USB or telephone, and no app can record the screen.
- Video: H.264 and H.265 with 8 bits, and VP9 with 8 bits and 4:2:0. AV1 and others only if the app brings a decoder. Of a WebM or MKV file with such a video, the built-in player plays only the sound.
- Sound: AAC, MP3, Ogg Vorbis, Opus, FLAC and WAV. HE-AAC plays without its high frequencies. xHE-AAC needs Windows 11 22H2 or later; elsewhere it is silent, and a video with it plays.
- Without a graphics card OpenGL ES 1.1 to 3.0 is drawn by the processor. That is fine for 2D games and too slow for heavy 3D games.
- Chinese, Japanese, Arabic, Hindi and other scripts are drawn with the fonts of the computer. Where it has none for a script, boxes stand in for the letters.
- No debugger.
- What an app prints becomes a PDF file in the folder with the downloads.
- In the browser: no network, no web pages in apps, and everything is interpreted.

[roadmap.md](roadmap.md) says which of these are being worked on, and where help is welcome.

## Patents

Tinydroid contains decoders for H.264, H.265 and AAC. In some countries patents of others may cover these standards. The license grants rights only to patents of the contributors. Whoever distributes or sells Tinydroid has to find out for themselves whether a licence is needed.
