# Roadmap

What is missing, what is wrong, and what we would like to do next. If you look for something to work on, take anything from here, or an app that does not run. [CONTRIBUTING.md](../CONTRIBUTING.md) says how.

Nothing here has a date.

## Where help is needed most

- Apps. Try the ones that you use or write, and report what does not work.
- Real graphics cards. The path from OpenGL straight into the window has been tried with Mesa's software drivers, hardly with cards of Intel, AMD and NVIDIA (`core/src/gl/host.rs`, `host/src/win/gl.rs`).
- Windows. Most tests run on Linux and under Wine.
- The browser version. It is built with every change, and hardly anybody tries it (`web/`).

## Missing

| What | Where to begin |
|---|---|
| Notifications outside of the window of their app: on the home screen, or on the desktop of the computer | `java/tinydroid/Notes.java`, `Shade.java` |
| Alarms and jobs run only while their app is open, because one app is alive at a time | `java/tinydroid/Misc.java`, `Jobs.java` |
| Services that a manifest puts into a second process are not started | `java/tinydroid/Am.java` |
| Of the other apps that an app sees, a search finds the activities, but no services, receivers and providers: one app is alive at a time, so nobody would answer | `find` in `java/tinydroid/Pm.java` |
| Debugger (JDWP) | `core/src/adb/`, `core/src/interp.rs` |
| Camera, location, sensors | `java/tinydroid/Services.java`, `core/src/fw/bits.rs` |
| A microphone in the windows of Linux and Windows | `core/src/fw/microphone.rs` has the input from the page of `--serve` |
| A decoder for AV1 and one for VP9; now only apps that bring their own can play these | `core/src/h265/` shows how one is built in |
| HE-AAC with its high frequencies | `core/src/sound/` |
| xHE-AAC where the system has no decoder for it: there is silence now | `Usac` in `core/src/fw/media.rs` |
| Video encoders, `AMediaCodec_createEncoderByType` among them | `java/tinydroid/Codec.java` |
| Showing PDF files (`PdfRenderer`) | `core/src/fw/pdf.rs` |
| Printing on paper; now a page becomes a PDF file | `java/tinydroid/Paper.java` |
| RenderScript that an app brings itself; the ready-made scripts work | `core/src/fw/script.rs` |
| Hyphenation for other languages than English | `core/src/gfx/hyphen.rs` |
| Dark colours by force (`forceDarkAllowed`) | `core/src/fw/view.rs` |
| "Always" in the question which app opens something | `java/tinydroid/Atm.java` |
| `window.opener` in a WebView, and input inside frames from other sites | `java/tinydroid/WebPage.java`, `host/src/web.rs` |
| Input methods (Chinese, Japanese, Korean) in the window on Linux, and pictures of games that go from the graphics card straight into it | `host/src/unix/window.rs` |
| A system image that is built from the sources of AOSP ([why](building.md#licences)) | `tools/mkimage.py` |

## Wrong, and not understood yet

- With Mesa's OpenGL on Direct3D 12, which Microsoft offers for computers without a driver of their own, an app in game mode ended with E_INVALIDARG as soon as it drew.
- The tests of the ARM64 translator crashed once with SIGSEGV after a few seconds, on a busy computer with x86-64. More than a hundred attempts did not bring it back.
- On the ARM64 computers of GitHub the unit tests crash almost every time if those of `a64::jit` are in the same process and cargo has set `LD_LIBRARY_PATH`: a new thread, of `gl::pool`, finds the last page of its thread-local memory empty. Without one of the two it never happened, nor in a container on the same computers, nor in a virtual machine with the same Ubuntu, nor while strace watched. The kernel's own record shows nobody who touches that page. So CI runs `a64::jit` in a process of its own there. The program itself never did this.
- Once the installed apps in a data folder were gone: their folders in `/data/app` could not be read as packages. If that happens to you, the log has the contents of `/data/app`. Please send it.

## Faster and smaller

- The ARM64 translator: guessing where a function returns to, keeping registers across units, condition flags, the instructions for SHA (`core/src/a64/jit/`). Berberis and Digitalis below are worth reading for that.
- Several cores for native code that works in short bursts (`core/src/hands.rs`).
- Every app has its highest memory use in its first seconds. What is read or unpacked there only to be thrown away again?
- When regions of the Java heap are emptied, the search for references opens every packed page. Marking does without that already (`core/src/moves.rs`, `visits.rs`).
- Photos from WebP files stay in memory, because decoding one again takes too long for a frame, 40 ms for a large one. Those from JPEG files give their pixels back (`core/src/gfx/image.rs`, `paint.rs`).
- The tables about classes at the first start of a large app, before it is known which ones are used (`core/src/near.rs`).
- Late pictures in heavy apps, in general: `tests/perf/smooth.sh`, and `tools/dev/late.py`.

## Android's compatibility tests

In 25 modules of the CTS that need no hardware, 9,081 of about 9,735 tests passed when all of them were run. What is known about the others: DNG and lossy WebP, edges and colours of vector drawables, variable fonts, SQL functions that an app writes, dark colours by force, and pictures that are compared with those of a phone. The modules for media, WebView, telephony and security have not been looked at. [testing.md](testing.md#androids-own-tests) says how to run a module.

## What will not come

Google's services or something in their place, several devices on one computer, devices in virtual machines or containers, automation of released apps, root, and disguises. [usage.md](usage.md#what-tinydroid-does-not-do-and-why) says why.

## Reading

- What a device with Android 11 has to do: [Compatibility Definition](https://source.android.com/docs/compatibility/11/android-11-cdd)
- Translators: [why Rosetta 2 is fast](https://dougallj.wordpress.com/2022/11/09/why-is-rosetta-2-fast/), [Berberis](https://android.googlesource.com/platform/frameworks/libs/binary_translation/+/refs/heads/master), [Digitalis](https://digitalisx64.github.io/)
- Several cores: [QEMU](https://qemu.googlesource.com/qemu/+/021e68ea63c2ca29a657d59ca0a41ee37ecc4513/docs/devel/multi-thread-tcg.rst), [exclusive access on top of compare-and-swap](https://www.sld.cs.columbia.edu/pubs/cota_cgo17.pdf)
- Frames: [refresh rates in Android](https://developer.android.com/games/optimize/display-refresh-rate-change)
