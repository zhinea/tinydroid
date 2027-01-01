# Testing

    tests/all.sh              # everything that is quick enough
    tests/all.sh suite adb    # only these

This prints a line for each test, and then what went wrong; in that case it ends with an error. The logs are in `target/tests`. A test is good if it ends with `0 failed` or `all the same`; how many checks it has changes all the time.

- [What you need](#what-you-need)
- [Correctness](#correctness)
- [The suite with other settings](#the-suite-with-other-settings)
- [Trying something by hand](#trying-something-by-hand)
- [Adding a test](#adding-a-test)
- [Windows and the browser](#windows-and-the-browser)
- [Speed and memory](#speed-and-memory)
- [Finding out why](#finding-out-why)
- [Android's own tests](#androids-own-tests)
- [Random use](#random-use)

## What you need

A program in `target/quick` and an image in `image/`, as [building.md](building.md#from-nothing-to-the-home-screen) describes, and:

    sudo apt install ffmpeg openssl python3-pil fonts-noto-cjk fonts-noto-color-emoji
    tools/dev/fdroid.sh         # seven apps from F-Droid that the tests open, 42 MB

Tests with web pages also need Chromium or Chrome. The fonts are for the tests of Korean letters and of emoji: letters that the image lacks come from the computer, and other fonts put them together differently.

A computer has one device ([usage.md](usage.md#one-device-per-computer)), and that holds for tests too. They run one after the other. In a development build, a device that a script starts waits until no other one runs, so two scripts at the same time take turns instead of failing. And it has to be a real computer: in a virtual machine, in WSL, in a container and under Wine no device starts. Whoever has none lets GitHub run the tests, with a draft pull request.

The [rule about automation](usage.md#what-tinydroid-does-not-do-and-why) holds for tests as well. The apps in `tests/` are debuggable, so scripts can use them. A released app can be opened by a script, watched and measured, but not touched.

## Correctness

| Script | What it checks |
|---|---|
| `P=quick tests/suite.sh` | the runtime from the inside, by an app that calls it (`tests/suite`), then web pages, and an image that knows only English and Indonesian; `WEB=0` leaves those two out |
| `P=quick tests/one.sh` | one device per computer: a second start, changes of the app while others try, a killed device, starts from other namespaces, two tabs of a browser, and on GitHub the Windows program under Wine; none starts in Docker or in a virtual machine |
| `tests/adb.sh target/quick/tinydroid image` | the real `adb` against the device |
| `tests/queries.sh target/quick/tinydroid image` | which other apps an app sees by the `<queries>` of its manifest: by name, by what they open and by their providers, whoever is asked, and also when one comes, changes or goes meanwhile |
| `P=quick tests/split.sh` | apps that consist of several APKs, in all kinds of archives |
| `tests/link.sh target/quick/tinydroid image` | an app that signs in through the browser of the computer |
| `tests/stats.sh target/quick/tinydroid image` | statistics: the home screen says once that they are sent, nothing is written down or goes out before that or when they are off, then once a day, and only what [privacy.md](privacy.md) says; what is told about crashes of all kinds, and that apps cannot read it; on GitHub also with the Windows program under Wine |
| `tests/away.sh target/quick/tinydroid image` | apps that go away, come back, or crash, and files that one gives to a certain other app before it goes |
| `cargo test --profile quick -p tinydroid gamepad` | the Windows controller with simulated XInput states, including focus loss, the first press after reconnecting, idle scans and the wait for the controls to return to rest; runs on Linux too |
| `node tests/gamepad.js` | a standard gamepad in the browser, with simulated frames and no hardware (Node 18 or later) |
| `tests/keys.sh target/quick/tinydroid image` | keys and gamepad buttons that stand for fingers and for other keys, also those of the pages in a browser, and on GitHub of the Windows program under Wine |
| `tests/window.sh target/quick/tinydroid image` | the window on Linux, on a display that nobody sees: mouse, keyboard, full screen, another app, closing it, and how much memory it takes (needs `xvfb openbox xdotool x11-utils x11-apps`) |
| `tests/tv.sh target/quick/tinydroid image` | a device that was started as a television, as an app with a page for it sees it |
| `tests/restart.sh target/quick/tinydroid image` | an app that ends its process and starts itself again |
| `P=quick tests/kill.sh 5` | what is on the disk after the process was killed |
| `tests/full.sh`, as root | databases on a disk that is full |
| `tests/damaged.sh target/quick/tinydroid` | damaged index files, and an app that does not answer |
| `tests/kept.sh` | the suite three times, with translated Java code that is kept between starts |
| `tests/kept-damaged.sh target/quick/tinydroid` | the same code damaged, cut off, or from another version |
| `tests/patch.sh target/quick/tinydroid` | the same code when modules that an app loads later have changed |
| `tests/together.sh` | what only shows where several parts meet: packed photos that several threads draw, kept code while objects move, two versions of an app, finalizers that wait |
| `tests/services.sh` | system services that several threads use at the same time, with short turns and slow files |
| `tests/fuzz.sh [first] [count]` | random Java programs: translated, interpreted, and on the JVM of the computer |
| `tests/avc.sh`, `tests/hevc.sh` | H.264 and H.265 streams with many settings, bit for bit against ffmpeg |
| `python3 tests/lang.py` | the texts that people see: each has its translation, none is left over, and both have the same places for names and numbers; `-v` lists what is missing |
| `python3 tests/sqlite.py` | `core/sqlite/sqlite3.c` is the file that SQLite has published, by its checksum |
| `cargo test --profile quick -p tinydroid-core jit` | the ARM64 translator against the interpreter |
| `python3 tests/patterns.py > /tmp/p.txt; TINYDROID_PATTERNS=/tmp/p.txt TINYDROID_SYS=$PWD/image cargo test --profile quick -p tinydroid-core patterns` | regular expressions against those of the ICU of this computer, which Android has them from |
| `python3 tests/order.py > /tmp/o.txt; TINYDROID_ORDER=/tmp/o.txt TINYDROID_SYS=$PWD/image cargo test --profile quick -p tinydroid-core collate` | the same for the order of words in 98 languages |
| `cargo test --profile quick -p tinydroid-core -p tinydroid` | unit tests; with `TINYDROID_SYS=$PWD/image` also those that need fonts and ICU data from the image |

`tests/suite.sh` takes more arguments for the program. `--prop debug.only=word,word` runs only the tests with these words in their names.

The suite talks to `tests/server.py`. Two of its ports want a certificate from whoever comes. `tests/certs.py` makes the keys for that anew at each start, and the test app fetches them from the server: no key lies in the repository or in an app.

## The suite with other settings

`plain` runs the suite with a program as in a package, which knows no options for tests.

These variables make rare paths common. `all.sh` uses some of them for `suite2` and `suite3`.

| Variable | Effect |
|---|---|
| `TINYDROID_HANDS='4!'` | extra cores come and go as often as they can |
| `TINYDROID_PAINT=check` | every partial frame is compared with a full one |
| `TINYDROID_STRIPS=check` | every frame is drawn by several threads and by one, and compared; `0`: always by one |
| `TINYDROID_GC=512` | a garbage collection for every 512 KiB |
| `TINYDROID_STEPS=100` | the collector always marks in small steps |
| `TINYDROID_OLD=0` | packed pages are packed again at once, not after 30 seconds |
| `TINYDROID_PHOTOS=0` | a picture that came from a JPEG loses its pixels as soon as nobody holds it, and is decoded again when somebody looks |
| `TINYDROID_LOUD=1` | programs that an app starts write their log to the error output |
| `TINYDROID_JAVA=16` | the Java heap gets its dictionary once 16 of its pages are packed, not 2048 |
| `TINYDROID_ANSWERS=1` | there is hardly room for the answers to what a number in a DEX file stands for, so they are looked up again and again |
| `TINYDROID_NEAR=3` | a random third of all classes and methods counts as used often, so their order changes |
| `TINYDROID_FACTS=check` | what is stored about methods is compared with the DEX file |
| `TINYDROID_DEX=all` | all Java code is translated at once; `0`: none |
| `TINYDROID_SLICE=50` | time slices as short as that |
| `TINYDROID_ALONE=0` | a thread in a system service is protected from the others for so many microseconds, not for 3 ms. Together with short slices this shows what lacks a lock |
| `TINYDROID_SLOW=8` | every file takes 8 ms to open for the first time |
| `TINYDROID_STRICT_HEAP=1` | every block of native memory is checked when it is freed |

[architecture.md](architecture.md) explains what most of them are about.

## Trying something by hand

A development build takes a script, and shows no window then:

    target/quick/tinydroid app.apk --data /tmp/try --net \
        --script "until MainActivity 20000; idle 5000; shot /tmp/a.png; mem"

`--data` names the folder for apps and data, so that nothing gets into `storage`. Commands are separated by semicolons:

| Command | |
|---|---|
| `wait 1000` | let the device run for so many ms |
| `idle 5000` | until there is nothing to do, or so many ms |
| `until NAME 20000` | until a window with this in its name has been drawn, or so many ms |
| `tap X Y`, `swipe X Y X2 Y2 MS`, `text WORDS`, `key 4` | a finger and a keyboard; the numbers of keys are those of `KeyEvent`: 4 is Back, 3 is Home |
| `board 0 51`, `board 1 51` | a key goes down, or comes up, as at the window: it does what somebody has chosen for it in this app |
| `app org.example.app` | open another app that is installed |
| `shot FILE.png` | a picture of the screen; a window that forbids pictures is black in it, and a line says so |
| `views` | the tree of views |
| `mem` | what is in memory, by kind |
| `threads` | where every thread stands |
| `jank on`, `jank off NAME` | the work that each picture in between took |
| `gc`, `hist 30` | collect garbage; the classes with the most objects |
| `trim`, `short 15` | what Android tells an app when memory gets short |
| `fps 120`, `game on`, `rotate` | frame rate, game mode, the device held another way |

The coordinates are pixels of the device, 720x1280 unless `--size` says something else. `--log 2` shows everything that the app logs. `--trace class,call,exc,native,svc` shows what the runtime does: classes, calls, exceptions, native methods, system calls.

`tools/dev/try.sh app.apk "SCRIPT"` does this with a new device each time and no network.

## Adding a test

What an app can call belongs into `tests/suite`. A test is a name and a few lines, in the class whose subject fits best:

    s.test("a pipe that is closed", () -> {
        ParcelFileDescriptor[] p = ParcelFileDescriptor.createPipe();
        p[1].close();
        eq(new FileInputStream(p[0].getFileDescriptor()).read(), -1);
    });

Expect what a phone does, not what Tinydroid happens to do. If in doubt, read the sources of Android 11, or try it in the official emulator.

What can be checked without an app is a unit test in the same Rust file. What needs several starts, a crash or a full disk is a script in `tests/` with a small app of its own; `tests/apk.sh FOLDER OUT.apk` builds one from a manifest, `src/`, `res/` and C files in `jni/`, without Gradle.

A mistake that was repaired gets a test that fails without the repair.

## Windows and the browser

    cargo zigbuild --profile quick -p tinydroid --target x86_64-pc-windows-gnu
    tools/dev/winimage.sh
    tests/winsuite.sh

This is the suite with the Windows program under Wine. It starts there on GitHub's computers only, so a workflow in your fork has to run this. It takes twice as long as on Linux, and two tests about web pages fail, because there is no browser under Wine. `TINYDROID_STRICT=1` makes files behave as they do beside a virus scanner: busy at first, and not to be deleted while they are mapped.

On a real Windows, `Check.cmd` in the package tries all parts in two minutes, with the test apps of `tinydroid-v<version>-check.zip` unpacked beside it, and `TINYDROID_CHECK=rotate` only the part with a game that turns the screen. Wine is no replacement for that. Browsers, for example, do not run there; `tests/chrome-win` and `tests/webview2` are stand-ins that show whether we ask them for the right things.

The browser version has to compile after every change in `core/`:

    cargo build -p tinydroid-web --target wasm32-unknown-unknown --release

## Speed and memory

These print numbers. Run them alone, and compare them with an older program on the same computer. `BIN=` names another program, `SYS=` another image.

| Script | What it measures |
|---|---|
| `tests/perf/feed.sh [scene]` | a made-up feed in Views and in Compose: work for each picture, evenness, memory |
| `tests/perf/video.sh [scene]` | feeds with videos: lost pictures, sound, memory |
| `tests/perf/pictures.sh [kind]` | a list that moves while pictures are decoded |
| `tests/perf/busy.sh [scene]` | the main thread beside threads that are always busy |
| `tests/perf/slow.sh` | how long the main thread waits for slow files |
| `tests/perf/garbage.sh` | pauses of the garbage collector with 5, 15 and 30 MB of objects |
| `tests/perf/gallery.sh` | the media store with 2000 photos and 200 videos |
| `tests/perf/neon.sh [what]` | video decoders that apps bring along, and whether their pictures are right |
| `tests/perf/tables.sh` | tables about classes |
| `tests/perf/warm.sh` | the first touch after a start against the tenth |
| `tests/perf/smooth.sh` | lists in our own apps and on the home screen: how many frames come late |
| `tests/perf/memory.py`, `tests/perf/startup.py` | memory, start times and disk writes of many apps, and `tests/perf/memory-compare.py`, which compares two versions |
| `tests/perf/emulator.sh app.apk` | the same app in the emulator of Android Studio, for the table in [usage.md](usage.md#measurements); needs KVM and the Android SDK, and downloads 2 GB |
| `tools/limit.sh MB COMMAND` | whether something still runs with a hard limit that includes the pages of files; needs root and cgroup v1 |

The first lines of each script say which scenes there are and what the numbers mean.

With the `trace` feature, set `TINYDROID_PERF=frame` to collect frame intervals in game mode. The log then includes p50, p95 and p99 in milliseconds. The 1% and 0.1% lows are the frame rates from the mean duration of the slowest fraction of frames (at least one). Each report uses up to 10,000 positive intervals of at most 150 ms. With at least ten samples left after excluding spikes over 100 ms, a second set of figures marked `steady` shows their effect.

With the `trace` feature, set `TINYDROID_PERF=lock,gl,slow` or pick one. The game log then reports lock wait, spin and hold time per hand (spin is part of wait), the 12 GL calls with the most total elapsed time, and the 25 most frequent instruction classes handled by the interpreter from translated code. Collect these separately from frame rate comparisons: timing and counting calls adds work.

For OpenGL without a graphics card, `TINYDROID_GL=gpu,direct,window,nodraw` leaves out the drawing and shows what everything else takes. `tools/gl/harness` runs our own renderer on scenes and recordings, and compares two versions of it.

Memory is what this project is about. A change that takes more of it needs a reason, and `python3 tests/perf/memory.py` before and after belongs into the pull request if it touches the runtime.

## Finding out why

- Late pictures: build with `CARGO_PROFILE_QUICK_DEBUG=1`, run `tests/perf/smooth.sh`, then `tools/dev/late.py` splits the time of each late picture into kinds such as packed pages, interpreted Java, classes and photos.
- Time in general: `TINYDROID_CPU=/tmp/cpu.txt` with the script commands `cpu on` and `cpu off`, then `tools/dev/cpusym.py`.
- Wrong results of translated Java: the variables in [architecture.md](architecture.md#the-translator) narrow it down to one instruction.
- Wrong results of translated ARM64: try `--no-jit`. If that helps, `jit/test.rs` compares single instructions and random programs.
- Class files: `tools/dev/dis.sh` disassembles a class of the image.

## Android's own tests

The compatibility tests of Android 11 (CTS) are the best description of what apps can expect.

    tools/dev/cts.sh daftar                                  # which modules there are
    tools/dev/cts.sh CtsUtilTestCases                        # run one
    tools/dev/cts.sh CtsTextTestCases 'android.text.cts.S*'  # only these classes
    tools/dev/cts.sh satu CtsUtilTestCases android.util.cts.LruCacheTest#testCacheSize

It fetches single modules out of Google's package, which has 4 GB. The results are in `target/cts/<module>`. With `OLD=<a copy of that from before a change>` it also says what is better or worse now.

Of about 9,700 tests in 25 modules that need no hardware, about 9,100 pass. What fails is mostly on the list in [roadmap.md](roadmap.md). Tests that need a second app, a telephone or a camera fail as well.

## Random use

    tests/roam.sh app-debug.apk 4 150 1

Four rounds of 150 random taps, swipes, words and keys, on one device. The last number is that of the first round, and a round with the same number does the same again. `MUTE=1` types nothing, for apps that ask for an account.

    python3 tests/lives.py app-debug.apk

The same person, who also goes home, comes back, turns the device, and is cut off in the middle. It prints what went wrong and how much a page differs after coming back; a sheet with all pictures is in `target/lives`.

`tools/dev/apps.sh 1` (up to 6) fetches open-source apps to try.
