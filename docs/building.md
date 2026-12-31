# Building

Tinydroid is developed on Linux, x86-64 (Ubuntu 24.04 and Debian 13). The Windows program is built on Linux as well. WSL2 with Ubuntu is enough to build both, but [no device starts in it](usage.md#one-device-per-computer): start the [Windows program](#windows) on Windows itself. Building directly on Windows has not been tried.

## From nothing to the home screen

    sudo apt install clang lld openjdk-17-jdk zip unzip curl python3 e2fsprogs ca-certificates
    curl --proto '=https' -sSf https://sh.rustup.rs | sh        # Rust, see https://rustup.rs

    git clone https://github.com/zhinea/tinydroid
    cd tinydroid
    tools/dev/setup.sh                        # Google's build tools and the system image
    tools/dev/java.sh                           # the system services and the home screen, in Java
    cargo build --profile quick -p tinydroid    # the program
    target/quick/tinydroid --serve 8080 --net

Then open http://localhost:8080. [usage.md](usage.md) says how to go on from there, [testing.md](testing.md) how to run the tests.

A stable Rust from the last months is fine; 1.97 and 1.99 are known to work. A computer with 8 GB of RAM and 5 GB of free disk is enough.

`setup.sh` fetches 570 MB from Google, needs 1.4 GB while it works and leaves 0.4 GB. It asks you to accept the licence of the Android SDK first; with `-y` you say that you have. What it leaves:

| Path | |
|---|---|
| `~/tinydroid-tools/android-15` | build tools: `aapt2`, `d8`, `apksigner` |
| `~/tinydroid-tools/android-11` | `android.jar` of platform 30 |
| `~/tinydroid-tools/platform-tools` | `adb` |
| `~/tinydroid-tools/fwstubs.jar` | the classes of the framework with the hidden ones, made out of the image by `tools/dev/dexstub.py`; our Java code is compiled against it |
| `image/` | the system image, 100 MB |

## On ARM64

The same steps work on Linux on ARM64. There is no package for it yet.

Google has `aapt2` and `zipalign`, which build our own apps, only for x86-64. The system can run them with qemu if the C library that belongs to them is there: `qemu-user-static`, and `libc6`, `libstdc++6`, `libgcc-s1` and `zlib1g` for the architecture `amd64`. The job `linux` in `.github/workflows/test.yml` shows how to install them on Ubuntu. Google's `adb` is for x86-64, too: take that of the system, with `ADB=/usr/bin/adb` for the tests.

## On macOS

On Apple silicon and Intel Macs, Rust and the command line tools of Xcode are enough for the program itself. The steps above that make `image/` and our apps are for Linux: do them there, or in a container, and take the folder `image` along. Then

    cargo build --release -p tinydroid
    ./target/release/tinydroid --serve 8080 --net --sys image

For optional GPU rendering, set `TINYDROID_ANGLE_DIR` to the absolute directory containing the matching macOS builds of `libEGL.dylib` and `libGLESv2.dylib` from ANGLE. Use libraries you trust. Add `--gl gpu` to request OpenGL ES through Metal. Without the libraries the CPU draws the picture.

For an AppKit window on Intel Macs, build the release binary above, put the Android image in `image/` at the repository root, and run these commands from that root with port 8080 free.

    xcrun swiftc -O tools/IntelWindow.swift -o target/release/TinyDroidWindow
    target/release/TinyDroidWindow --test
    tools/appkit.sh --net --no-stats

The launcher uses `storage/` for app data. It shares pixels with the window through a private 16 MiB mapping and uses a loopback WebSocket for input, audio and frame notifications. Close the window to stop the server: an app in front gets the time to save. Without `--size` the screen is 720x1600. A second start brings the open window to the front.

The buttons below the picture are Back (Escape or the right mouse button), Home (Command-1), Open APK (Command-O), Network, a menu with the frame rate and the game mode, Rotate (Command-T) and Full screen (Command-F or F11). In full screen they come when the mouse touches the lower edge. Network is remembered, and can be switched only when the launcher got `--net`. F10 or Command-P shows the frame rate, Command-V pastes, and Command-K or Ctrl+Shift+F9 opens the keys of a game. Where nobody writes text, letters and digits are keys that can be held.

 "Open APK" on the home screen asks for a file, and files can be dropped on the window, with one app at most: an app is installed and opens, anything else goes to the Download folder of the device.

Only one viewer is connected at a time, and an open page of `--serve` takes the connection from the window. Close the page, then press Command-R in the window to connect it again.

What is different there, and why, is in [architecture.md](architecture.md#macos). `cargo test -p tinydroid-core -p tinydroid` works, and so do `tests/suite.sh` and most of the other scripts if GNU's `realpath`, `stat`, `sed` and `cp` come first in the path.

## After a change

| What you changed | What to build |
|---|---|
| `core/`, `host/` | `cargo build --profile quick -p tinydroid` |
| `java/`, `apps/home/` | `tools/dev/java.sh`, which puts the result into `image/` |
| `tests/<app>/` | nothing, the scripts build their apps with `tests/apk.sh` |
| `tools/mkimage.py` | the image: by hand as [below](#the-system-image), or delete `image/` and run `tools/dev/setup.sh`, which fetches the package again; then `tools/dev/java.sh` |

The `Makefile` has short names for these commands and those of [testing.md](testing.md): `make` lists them.

The profile `quick` is for work: a few per cent slower than a release, and much faster to build.

## With and without test switches

The cargo feature `trace` is on by default. It contains what only tests need: `--raw`, `--trace`, `--dex` and `--stats`, the checks of the heap, and several of the environment variables that [testing.md](testing.md) describes. Our tests run on the virtual computers of GitHub, and with this feature a device starts there too. The packages are built without it:

    cargo build --release -p tinydroid --no-default-features

`--script` is in both, because the check of the Windows package needs it; so are some variables that change speed and memory. The rules are the same in both: one device per computer, on the computer itself, and only apps under development can be automated.

Whoever works on the code should check once that this still compiles.

## Windows

    rustup target add x86_64-pc-windows-gnu
    python3 -m venv ~/zig && . ~/zig/bin/activate && pip install --require-hashes -r tools/dev/zig.txt
    cargo zigbuild --profile quick -p tinydroid --target x86_64-pc-windows-gnu

(On Ubuntu, `python3 -m venv` needs the package `python3-venv`.)

The flags for this target are in `.cargo/config.toml`. `RUSTFLAGS` in the environment would replace them, and the program would break at its first exception.

Under Wine it starts for [our tests on GitHub](testing.md#windows-and-the-browser) only, because no program can see from in there what else runs on the computer. To try it yourself, make a [package](#packages) and start that on a computer with Windows.

## WebAssembly

    rustup target add wasm32-unknown-unknown
    cargo build --profile quick -p tinydroid
    tools/web.sh image calculator=calculator.apk
    python3 -m http.server -d web/www 8000

`tools/web.sh` puts the page together in `web/www`: the program, the image as a pack that is loaded piece by piece, the apps that you name, and what the licences want beside them. All of it has to go onto the server. `NOTICE.txt` there lists the apps with their versions and where F-Droid keeps the source code of each; if it does not have an app, the script says so, and you have to add it. The program for Linux looks into them once, so that the page knows their names and icons. SQLite is compiled with `clang` for this target. Browsers give a page its storage only on `https` or on `localhost`.

Behind the address of the page, `?level=2` puts every message into its log, and `?forget` starts without what is stored.

## Packages

    tools/dist.sh image tinydroid-linux-x86_64.tar.xz
    tools/dist-win.sh image tinydroid-windows-x86_64.zip

Both need `tools/dev/java.sh` before, and a [real computer](usage.md#one-device-per-computer), because a device starts on the way. They build the program without the test switches, start a development build once to make the index of all classes, and pack the program with the image, `LICENSE` and `NOTICE`. Beside the package they put `openjdk-classes-src.tar.gz`, the source code of the classes in the image that come from OpenJDK (`tools/licences.sh`). The GPL wants it offered at the same place, so it has to go wherever the package goes. A program from these scripts also has the Java part in it, so that it can repair the `image/` of another version when somebody updates by copying only the program (`host/src/own.rs`).

Before you give a package to others, read the next section, [NOTICE](../NOTICE) and the [license](../LICENSE), which does not allow business use.

## The system image

`image/` is the part of Android 11 that runs unchanged: the framework, the core libraries, ICU, fonts, libc and the dynamic linker. It is not in this repository.

`setup.sh` makes it in two steps, which you can also do by hand:

    tools/dev/sysroot.py arm64-v8a-30_r02.zip SYSROOT
    tools/mkimage.py SYSROOT image --d8 ~/tinydroid-tools/android-15/lib/d8.jar

`sysroot.py` reads the system partition and its modules (APEX) out of the package `system-images;android-30;aosp_atd;arm64-v8a` of the Android SDK. That is Android 11 as Google builds it from the sources of AOSP for automated tests, without apps of Google. `mkimage.py` takes what apps need and leaves out the rest: 20 JAR files become one set of DEX files, resources and locale data keep the languages and densities that are asked for (`--locales`, `--density`, `--width`), and of the fonts a few remain. The locale data of all other languages go into a file of their own, `world66l.dat`, of which only the pages of the languages in use are read. The words of Android itself, such as Copy and Cancel, are in `java/words/words.txt` for 80 other languages: `java.sh` makes a second table of resources out of them (`tools/words.py`), which only a device opens that speaks one of these. The code itself is not changed, with one exception: the libraries `libssl.so` and `libcrypto.so` get other names, because apps bring their own under these.

The image in that package is from 2020 and 2021. `mkimage.py` adds the root certificates that are trusted today, from the package `ca-certificates` of your system. `tools/mkimage.py --certs image` does only that, for an image that is there already. Images that were made with an older `mkimage.py` lack some pictures of old themes: `java.sh` adds them out of the `android.jar` of the SDK. If they lack `world66l.dat` as well, a device knows only English and Indonesian: `tools/mkimage.py --world image SYSROOT` adds it, and so does `setup.sh`, which fetches the package for that. The package scripts do not take an image without it.

### Licences

| Part | Licence |
|---|---|
| Framework, modules, most native code | Apache License 2.0 |
| `core-oj`, the part of the core libraries that comes from OpenJDK | GNU GPL version 2 with the Classpath Exception |
| ICU and its data | Unicode License |
| bionic, linker, libc++, zlib | BSD, Apache 2.0 with LLVM exceptions, zlib and others |
| Conscrypt, BoringSSL | Apache License 2.0; OpenSSL, SSLeay and ISC licences |
| Roboto, Droid Sans Mono | Apache License 2.0 |
| Noto Sans Symbols, Noto Serif | SIL Open Font License 1.1 |
| Time zones | public domain |
| Root certificates | those of AOSP, and Mozilla's list (MPL 2.0) |

`mkimage.py` writes the full texts into `image/NOTICE.txt`, as they come with Google's package, for the parts that are in the image. The package scripts do not take an image without it. [NOTICE](../NOTICE) names the same parts once more, together with everything else that is in a package.

About the package itself: Google offers it under the [Android SDK License Agreement](https://developer.android.com/studio/terms). You accept it for yourself when you run `setup.sh`, so read it first. It is for developing apps for compatible implementations of Android (3.1, 3.2), and it does not allow passing the SDK on (3.4). It also says that components under an open-source licence are governed by that licence alone (3.5), and the parts in the image are all of that kind. Whoever does not want to rely on that can build the image from the sources of AOSP, tag `android-11.0.0_r48` or a similar one: `mkimage.py` takes any folder with `system/`, the unpacked modules in `apex/<name>/`, and a `NOTICE.txt`. We have not tried that yet. This is what we understand, not legal advice.

### The order of things in the image

What every start needs should lie on the same pages, because pages are what memory costs. `tools/arrange.py` puts strings and code that starts need next to each other within each DEX file. `mkimage.py`, `java.sh` and the package scripts call it. The list is `tools/start.used`, with hashes of names, so that it fits any image. To make it anew, open some apps with a development build and let each write down what it used:

    TINYDROID_USED=1 target/quick/tinydroid app.apk --script "wait 8000; used /tmp/app.used"
    tools/arrange.py --learn image /tmp/*.used

`mkimage.py --profile FILE` also sorts classes by whether they ran. A development build writes such a file with the script command `profile FILE`. On the home screen we could not measure a difference, so `setup.sh` does without.

## Environment variables

| Variable | Meaning |
|---|---|
| `TOOLS` | where Google's tools are, `~/tinydroid-tools` unless you say something else |
| `SYS`, `WSYS` | the system image, and the one for Windows: `image`, `image-win` |
| `BIN`, `EXE` | the program that scripts start: `target/quick/tinydroid` and the one for Windows |
| `BT`, `PF`, `STUBS`, `LIB` | single tools in other places: the build tools, `android.jar` for apps, `fwstubs.jar`, `android.jar` for our Java part |
| `WINE`, `WINEPREFIX` | another Wine, another folder for it |

`tools/dev/env.sh` sets what is missing.

## Making a release

1. Raise the version in `host/Cargo.toml`, `host/win/tinydroid.rc` (there also in the form `0,12,0,0`) and `host/win/tinydroid.manifest`. Then make the resource file again:

       cd host/win && python3 -m ziglang rc /:auto-includes none /:output-format coff /:target x64 tinydroid.rc tinydroid.o

2. Run all tests ([testing.md](testing.md)). If a library has another version now, or the image has changed, correct `NOTICE`. Describe the release in `docs/releases/v<version>.md`.
3. Push the tag: `git tag v0.12.0 && git push origin v0.12.0`. GitHub builds both packages from nothing, tries the Windows package on a Windows of its own, and publishes everything together (`.github/workflows/release.yml`): the packages, the single program for an update, `LICENSE` and `NOTICE`, `openjdk-classes-src.tar.gz` and the checksums. If the check fails, the release stays a draft. To try a branch on a real Windows without publishing anything, run `gh workflow run release.yml --ref <branch> -f publish=false`; its version must not have a release yet.

   `tools/release.sh OUT` makes the same files on a computer of your own. Try them, and publish them with GitHub's tool:

       gh release create v0.12.0 --title "Tinydroid 0.12.0" --notes-file docs/releases/v0.12.0.md OUT/*
4. On Windows, copy only the new program into the folder of the version before, and look whether apps and data are still there.
