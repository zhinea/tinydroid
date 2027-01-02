# API reference

What you can tell Tinydroid from outside: with options, a script, the console and adb. This page describes the source code on the branch `main`. A release can be a little older, and `tinydroid --help` says what yours knows.

One rule holds everywhere on this page: a program may tap, type and read the views only in an app that is debuggable, and in Tinydroid's own home screen and settings. Released apps are not debuggable. [The reasons](../../docs/usage.md#what-tinydroid-does-not-do-and-why).

## Command line

    tinydroid [options] [app.apk]

An APK at the end is opened for this run, without being installed. Without options, Tinydroid opens a window. Up to version 0.11.5 only Windows has it: on Linux, give those `--serve` to see the screen. `--script` runs without a window.

### Screen and input

| Option | What it does |
|---|---|
| `--serve PORT` | Shows the screen as a page at `http://localhost:PORT`. Only this computer can open it. |
| `--size WxH` | Another screen, for example `1080x1920`. Without it, it has 720x1280. |
| `--dpi N` | Another density. |
| `--landscape` | Holds the device lying, for apps that do not mind. |
| `--tv` | A television instead of a phone: 1920x1080 unless `--size` says something else, and a remote control (arrow keys, Enter, Esc) instead of fingers. |
| `--fps N` | Frames per second for this run: 30, 60, 90, 120 or another number. `dynamic` draws when there is something new, up to 60. |
| `--565` | 16-bit colours, which takes less memory. |
| `--gl gpu`, `cpu`, `auto` | Who draws OpenGL: the graphics card, the processor, or whichever fits. |
| `--game`, `--no-game` | Game mode for everything, or for nothing. Without either it is on for games. |

### Apps, files and data

| Option | What it does |
|---|---|
| `--app FILE` | Installs an APK for this run. Can be given more than once. An archive (`.xapk`, `.apks`, `.apkm`, `.zip`) is installed for good. |
| `--share FOLDER` | A folder of the computer that apps see as `/sdcard/Computer`. |
| `--data FOLDER` | Another place for apps and their data. Without it, that is `storage` beside the program. |
| `--sys FOLDER` | Another place for the system image. Without it, that is `image` beside the program. |
| `--safe-writes` | Writes caches to the disk as well, and waits for the disk when an app asks for it. |

### Network, language and SIM card

| Option | What it does |
|---|---|
| `--net` | Lets apps use the network. With `--serve` or `--script` it is off without this. In a window it is on. |
| `--offline` | Blocks the network for apps. |
| `--proxy URL` | Reaches the network through an HTTP proxy. |
| `--locale id-ID` | Another language and country than that of the computer. |
| `--sim CC` | A SIM card from this country, such as `id`, to try an app with it. Otherwise there is none. |
| `--no-stats`, `--no-telemetry` | Sends no [statistics](../../docs/privacy.md) in this run. |

### Memory and code

| Option | What it does |
|---|---|
| `--budget MB` | Above this, pages of files are released and unused memory is packed. It is 50 unless you say something else. |
| `--no-pack` | Never packs memory. |
| `--no-jit` | Interprets native code instead of translating it. |

### Control and diagnosis

| Option | What it does |
|---|---|
| `--adb [PORT]` | Lets [adb](#adb) connect, on port 5555 or another one. In the window on Windows it is on. |
| `--no-adb` | Does not let adb connect. |
| `--console` | A shell of the device in this terminal, see [console](#console). On Linux up to version 0.11.5 it needs `--serve` beside it. |
| `--script "..."` | Runs [commands](#scripts) without a window, and ends. |
| `--log 2..7` | The least important message in the log: 2 is everything, 7 almost nothing. |
| `--prop NAME=VALUE` | Sets a system property for this run. Only names that begin with `debug.` or `log.` are accepted. |
| `--check [FILE]` | Only on Windows: tries all parts of Tinydroid on this computer, see [usage](../../docs/usage.md#when-something-goes-wrong). |
| `--link ADDRESS` | Not for you: the browser of the computer uses it to bring an address to an app that waits for one. |
| `--help`, `-h` | Lists the options. |

A development build knows a few more options for tests, among them `--trace`. [Building](../../docs/building.md#with-and-without-test-switches) has the details.

### Exit codes

| Code | What it means |
|---|---|
| `0` | The program has ended, or a script has run to its end. |
| `1` | It could not start, or a command of a script failed. The error output says why. |
| `2` | An option that does not exist, a value that does not fit, or an APK that is not there. |
| `3` | Tinydroid is already running on this computer, or it cannot make sure that it is the only one. Or this is no real computer but a virtual machine, an emulator or a container. |

An app that crashes does not change the code of a script. Look for `Crash(` in what the script prints.

## Scripts

    ./tinydroid app-debug.apk --data /tmp/try --no-stats \
        --script "until MainActivity 20000; idle 5000; shot /tmp/a.png; mem"

A script runs without a window. Commands are separated by semicolons and run one after the other. `--data` with a folder of its own keeps the device of the script apart from your apps. Without `--net` the app has no network.

Coordinates are pixels of the device. What is printed begins with the seconds since the start.

### Waiting

| Command | What it does |
|---|---|
| `wait 1000` | Lets the device run for so many milliseconds. |
| `idle 5000` | Until there is nothing to do, or so many milliseconds. |
| `until NAME 20000` | Until a window with this in its name has been drawn, or so many milliseconds. If it does not come, the script goes on. |

### Using an app under development

These end the script with an error if the app in front is not debuggable.

| Command | What it does |
|---|---|
| `tap X Y` | A short touch. |
| `press X Y MS` | A finger goes down and stays there. The script goes on after so many milliseconds. |
| `release X Y` | The finger comes up. |
| `swipe X Y X2 Y2 MS` | A finger moves from one place to the other in this time. |
| `text WORDS` | Types into the field that has the focus. |
| `key N` | Presses a key. The numbers are those of `KeyEvent`: 4 is Back, 3 is Home. |
| `hold N MS` | Keeps a key down for so many milliseconds. |
| `board 0 N`, `board 1 N` | A key goes down, or comes up, as at the window: it does what somebody has chosen for it in this app. |
| `views` | Prints the tree of views with places, texts and names. |

### The device

| Command | What it does |
|---|---|
| `app org.example.app` | Opens another app that is installed. |
| `rotate 0` to `rotate 3` | Holds the device another way, for apps that do not mind. |
| `fps 120` | Sets the frame rate. |
| `game on` | Sets the game mode: `on`, `off` or `auto`. |
| `trim` | Collects garbage, drops caches and gives memory back, as an idle device does. |
| `short 15` | Tells the app that memory gets short, with the level that Android uses for it. |

### Looking

| Command | What it does |
|---|---|
| `shot FILE.png` | Saves a picture of the screen on the computer. A window that forbids pictures is black in it, and a line says so. This works for any app. |
| `mem` | Prints how much memory the process takes. |
| `threads` | Prints where every thread stands. |
| `jank on`, `jank off NAME` | Measures the work that each picture in between took. |
| `gc` | Collects garbage. |
| `hist 30` | Prints the classes with the most objects. |

A command that does not exist ends the script with code 1. [Testing](../../docs/testing.md#trying-something-by-hand) shows how the project uses scripts for its own tests.

## Console

    ./tinydroid --serve 8080 --console

The console is a shell of the device, the same one that `adb shell` opens. `help` lists what Tinydroid adds to it, and `exit` closes it. All of this works through adb too, for example `adb shell fps 120`.

| Command | What it does |
|---|---|
| `fps [30\|60\|90\|120\|dynamic]` | Frames per second. Without a number it says what is chosen now. |
| `rate [SECONDS]` | Counts the frames that are shown, and how even the time between them is. |
| `game [on\|off\|auto]` | Game mode: no limit for memory, 60 frames per second. |
| `gl [auto\|gpu\|cpu]` | What draws OpenGL. A new choice is for the next app that opens. |
| `cores [auto\|1]` | How many processor cores apps may use. |
| `web [auto\|always\|off]` | When web pages in apps may start the browser of this computer. |
| `rotate [0\|1\|2\|3]` | Turns the screen, if the app wants that. |
| `dumpsys meminfo` | What memory is used for. |
| `dumpsys diskstats` | How much was written to the disk since Tinydroid was opened. |
| `top -n 1` | The threads that work most. |

## adb

Take `adb` from the Android SDK Platform-Tools. On Windows, Tinydroid listens on port 5555. On Linux, start it with `--adb`.

    adb connect localhost:5555
    adb -s localhost:5555 shell getprop ro.build.version.release

The port is open to this computer only, and it does not ask for a key. If an adb server is running when Tinydroid starts, it can find the device by itself and call it `emulator-5554`. After `adb connect` the same device is then in the list twice, and adb wants to know which one you mean: choose one with `-s`.

### What works

| | |
|---|---|
| Install and remove | `install` with `-r`, `-d` and `-g`, `install-multiple`, `uninstall` with `-k` |
| Files | `push`, `pull`, `ls`, `shell run-as PACKAGE` for debuggable apps |
| Ports | `forward`, `reverse` |
| Log | `logcat` with the usual formats and filters, `-d`, `-c`, `-t`, `-T`, `-e`, `-m`, `--pid`, `-b crash` |
| Pictures | `exec-out screencap -p`, of any app. Windows with `FLAG_SECURE` are black. |
| Activities | `shell am start` with `-W`, `-S`, `-n`, `-a`, `-d` and extras, `am force-stop`, `am broadcast`, `am start-service` for the app in front |
| Tests | `shell am instrument -w`, also with `-r`, `-m` and `-e`, if the test is signed with the same key as the app |
| Packages | `shell pm list packages`, `path`, `clear`, `grant`, `revoke`, `resolve-activity --brief` |
| Input and views | `shell input`, `uiautomator dump`, `monkey`, for debuggable apps. With a count of 1, `monkey` only opens an app, and that works for any. |
| State | `shell dumpsys` with `activity`, `battery`, `diskstats`, `display`, `meminfo`, `package`, `window`; `settings`, `appops`, `content`, `getprop` |
| Shell | pipes, loops, variables, and about a hundred Unix commands. `adb shell toybox` prints their names. |

### What is different from a phone

- One app is alive at a time, and every app gets a new process. `adb` stays connected over that. A plain `adb logcat` goes on with the next app, and so do the ports of `forward` and `reverse`. An open shell ends, and so does `logcat | grep` inside the device: filter on the computer instead.
- While `am instrument` runs, no other app opens, and `am start` ends with an error that says so.
- The log begins anew with each app. `logcat -d` shows the lines of the app that is in front now.
- `pidof` and `ps` give every app the same number, 4321.
- The device announces one processor, `arm64-v8a`.
- `wm size` and `wm density` only tell what is there. Choose the screen with `--size` and `--dpi`.
- `setprop` accepts names that begin with `debug.`, `log.`, `persist.debug.` and `persist.log.`.

### What does not work

- A debugger. There is no JDWP: "Run" in Android Studio works, "Debug" does not.
- `adb root`, `adb remount` and `adb tcpip`. There is no root, the system is read-only, and nobody but this computer can connect.
- `input`, `uiautomator` and `monkey` with more than one event in a released app. They end with an error that says so.
- `screenrecord`, `bugreport`, `pm disable` and `pm hide`.
- A test that drives other apps from an app of its own, because one app is alive at a time.

## Network addresses

The addresses are those of the official emulator, so an app that is set up for it finds its server here too. `10.0.2.2` and `10.0.2.3` need the network, which is off without `--net` when you use `--serve` or `--script`.

| Address in the app | What it is |
|---|---|
| `10.0.2.2` | The computer that Tinydroid runs on, its `127.0.0.1` |
| `10.0.2.3` | A name server that runs on the computer itself |
| `127.0.0.1` | The device itself, not the computer |

A server on port 3000 of the computer is `http://10.0.2.2:3000` in the app. If the app asks for `localhost` and you do not want to change that, bring the port in:

    adb -s localhost:5555 reverse tcp:3000 tcp:3000

`forward` goes the other way, from the computer to a server or a socket in the app:

    adb -s localhost:5555 forward tcp:9000 tcp:9000

## Environment variables

These two are for whoever uses Tinydroid:

| Variable | What it does |
|---|---|
| `TINYDROID_BROWSER` | The Chrome or Chromium that draws [web pages in apps](../../docs/usage.md#web-pages-in-apps), if it is not found by itself. |
| `TINYDROID_JIT` | `0` does the same as `--no-jit`. |

All others are for work on Tinydroid itself, and many of them do something only in a development build. They are described where they belong:

- [Variables that make rare paths common](../../docs/testing.md#the-suite-with-other-settings), such as `TINYDROID_GC` and `TINYDROID_SLICE`
- [Variables of the translator](../../docs/architecture.md#the-translator), such as `TINYDROID_DEX`
- [Variables of the build scripts](../../docs/building.md#environment-variables), such as `TOOLS` and `BIN`

No option and no variable starts a second device on the same computer, opens released apps to programs, or makes the device claim to be another one. [What is fixed in the source](../../docs/architecture.md#what-is-fixed-in-the-source).
