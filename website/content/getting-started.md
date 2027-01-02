# Getting started

Tinydroid runs apps for Android 11 on Windows and Linux without emulating a phone. This page goes from the download to an open app. The [usage page](../../docs/usage.md) has everything else.

It is experimental. Of 368 free apps that were tried, 169 do what they are for, and 20 do not work at all. [The list](../../docs/apps.md) says which.

## Before you start

- Tinydroid is free for personal use and for developers who work alone. Companies need a [paid license](https://github.com/zhinea/tinydroid#license).
- A computer runs one Tinydroid at a time.
- Apps with native code need libraries for arm64-v8a. Apps without native code always fit.
- There are no Google services, so apps that need them to sign in, for maps or for purchases do not work, or only partly.

## Windows

You need 64-bit Windows 10 (1803) or newer on a real computer. Tinydroid does not start in a virtual machine.

1. Download `tinydroid-v<version>.zip` from [Releases](https://github.com/zhinea/tinydroid/releases).
2. Unpack the whole ZIP into a folder of its own.
3. Start `tinydroid-v<version>.exe` in that folder.
4. Drag an APK into the window.

The program is not signed. Windows may show "Windows protected your PC" the first time, and Windows Defender may flag the download. [Why that is, and how to check](../../docs/usage.md#a-virus-warning).

The buttons below the screen are Back, Home and, on the right, three dots with the quick settings. Apps may use the network, unless you turn that off there.

## Linux

You need x86-64 and glibc 2.35 or newer, as in Ubuntu 22.04, Debian 12 or Fedora 36, on a real computer: no virtual machine, no WSL and no container.

1. Download `tinydroid-v<version>-linux-x86_64.tar.xz` from [Releases](https://github.com/zhinea/tinydroid/releases).
2. Unpack it and go into the folder:

       tar xf tinydroid-v*-linux-x86_64.tar.xz
       cd tinydroid-linux-x86_64

3. Start it:

       ./tinydroid --serve 8080 --net

4. Open `http://localhost:8080` and drop an APK on the page.

The screen is then a page that only this computer can open. Versions after 0.11.5 also have a window: run `./tinydroid` without options and drag an APK into it. [What the window needs](../../docs/usage.md#linux).

With `--serve`, apps have no network unless you say `--net`, and without `--adb` nothing listens for adb.

## Browser

The same runtime exists as WebAssembly. It interprets all code, so it is much slower, and it has no network. There is no download for it: [building.md](../../docs/building.md#webassembly) says how to put the page together.

## Install an app

An app comes in through the window or the page, through [adb](api.md#adb), or from a store inside the device. [F-Droid](https://f-droid.org) works: download its APK and install it like any other.

Besides `.apk` you can use `.xapk`, `.apks`, `.apkm`, and a `.zip` with APKs in it. Other files that you drop go to the Download folder of the device.

## Update and uninstall

Everything lies in the folder of the program. `image` is Android, and `storage` has your apps and their data.

- To update on Windows, put the new program into the old folder and start it.
- To uninstall, delete the folder. If it could not be written to on Windows, the data is in `%LOCALAPPDATA%\Tinydroid`.

## If something fails

1. Look into the log. On Windows it is `storage\tinydroid.log`, on Linux it is printed in the terminal.
2. If an app stops by itself, try it once with `--no-jit` and once with `--no-pack`.
3. Look whether the app needs something from the [limitations](../../docs/usage.md#limitations).
4. [Report it](../../CONTRIBUTING.md#reporting): which app, where to get it, what you did, and the log. Read the log first, because it can contain what the app wrote about you.

## What it sends

Once a day the packages report how well Tinydroid ran, which apps crashed, and what kind of computer it runs on. The home screen says so before anything is sent. [What is sent, and how to turn it off](../../docs/privacy.md).

## Next

- [Usage](../../docs/usage.md): keys for games, graphics, frame rate, files
- [API reference](api.md): options, scripts, console, adb
- [For AI agents](agents.md): test your own app from a coding agent
