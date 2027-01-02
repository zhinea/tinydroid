# How Tinydroid works

A phone with Android runs dozens of processes that send messages to each other. Before the first app opens, zygote, system_server, SystemUI and surfaceflinger already hold hundreds of megabytes. Tinydroid asks the question the other way round: what does the one app on the screen need?

The answer is one process. It contains a virtual machine that runs the Java code of Android 11 straight from its files, an interpreter and a translator for the ARM64 code of apps, a renderer, and the system services as ordinary Java objects. The platform code itself is that of AOSP, unchanged. There is no Android kernel, no binder, no zygote and no emulated machine.

This document explains the ideas and says in which files they are. [Building](building.md) and [testing](testing.md) have the practical side.

## Where things are

| Path | Contents |
|---|---|
| `core/src/interp.rs`, `vm.rs`, `class.rs`, `dex.rs` | virtual machine for DEX code, threads and their scheduler |
| `core/src/heap.rs`, `steps.rs`, `seeds.rs`, `visits.rs`, `moves.rs` | Java heap and garbage collector |
| `core/src/dj/` | translator from DEX to x86-64 and ARM64 |
| `core/src/a64/` | ARM64: interpreter, translator (`jit/`), system calls (`proc.rs`), functions of libc in Rust (`hle.rs`), `malloc` (`blocks.rs`), JNI |
| `core/src/hands.rs` | more processor cores for native code |
| `core/src/fw/` | native side of the framework: `view.rs` screen, `pulse.rs` time of the frames, `input.rs`, `text.rs`, `res.rs`, `audio.rs`, `os.rs` |
| `core/src/gfx/` | 2D drawing, fonts, picture files |
| `core/src/gl/` | OpenGL ES: a renderer of our own, and `host.rs` for the graphics card |
| `core/src/h264/`, `h265/`, `sound/` | decoders for video and sound |
| `core/src/natives/` | native methods of `java.*`: files, ICU, SQLite, sockets, cryptography, heap dumps |
| `core/src/pack/`, `host/src/cold.rs` | memory compression |
| `core/src/adb/` | adb, the shell and its commands |
| `core/src/machine.rs` | the device as a whole; what a host calls |
| `core/src/keymap.rs` | keys that stand for fingers in games, as somebody has chosen them for each app |
| `java/tinydroid/` | system services: `Boot` start, `Pm` packages, `Atm` activities, `Am` processes, `Wm` windows, `Media`, `Installer`, `Settings` and others |
| `apps/home/` | home screen, file manager, settings page |
| `lang/` | what Tinydroid says, in other languages than English |
| `host/src/` | the program for Linux (`unix/`), macOS (`mac/`, and what it shares with Linux in `unix/`) and Windows (`win/`); `main.rs` has the options and the script commands |
| `web/` | the browser version |
| `tests/`, `tools/` | tests, and what builds the system image and the packages |

`core` knows nothing about the operating system. It also runs in a browser, so it uses no files, threads or clocks of the standard library; a host hands them in.

## One process, one app

- The device runs on one thread of the operating system. Java threads and pthreads are green threads that the virtual machine schedules (`vm.rs`). Native code that computes a lot can get more cores for that time, see "More than one core". Whoever starts or wakes another thread goes on for a quarter of a millisecond before that one has a turn (`called` in `front.rs`). On a phone it begins about that much later, on another processor, and many an app relies on it without knowing: it starts a task in a constructor and only then sets what the task needs. A lock is another matter: who has waited for it goes next (`handed`), or a thread that gives it back only to take it again would never let anybody else have it.
- System services run in the thread that calls them, without a process, a lock or a thread of their own (`java/tinydroid/`). There is no binder: the interface of a service is a local object, and calling it is calling a method. This is safe because nobody is interrupted in the middle of a service. If a time slice ends there, with no code of the app above it, the thread goes on until it is out, for at most 3 ms (`serve` in `core/src/front.rs`). It stops being safe where a service waits for a lock, a file or a class that is being loaded. What has to stay together there needs a lock, and whoever holds that lock asks no database, calls no code of the app and waits for no class. `tests/services.sh` looks for mistakes of this kind.
- A service is made when somebody asks for it. Methods that nobody has written answer with default values; their classes are generated at run time (`Sys.implement`).
- There is no compositor process and no framebuffer while nothing moves. What has changed is drawn in strips of 128 rows straight into the window.
- A display that an app makes for itself (`createVirtualDisplay`: toolkits put maps and web pages into their own picture with it) is a second pass of the same code. What lies there becomes one picture in the surface that the app has brought, and only when something on it has changed.
- The services of an app run beside its activities, whatever process its manifest gives them. One case needs more: an app that wants several services of a kind at once, each in a process of its own, as a browser has one for each page and one for the graphics card. They would take from each other what is there once in a process. Each service of such an app that asks for another process gets a *realm* (`core/src/realm.rs`, `java/tinydroid/Realm.java`): a number, a main thread, the threads of `AsyncTask`, an `Application`, classes, handlers of signals, and a copy of the app's native libraries, which the linker keeps in a namespace of its own, together with a small library that holds what libc has once for a process: the variables and the thread keys (`core/src/a64/own.rs`). What goes from one realm to another goes through a parcel to a thread of whoever is asked, as between two processes. Files, shared memory, the platform's classes and the services of the system are the same for all. When a realm ends, its threads, files and memory go, and whoever had to do with it hears that a process has died. What libc had given to it stays until the app closes.
- One app is alive at a time. When another one opens, the state of the first is saved as Android saves it before it ends a process, and the process is replaced: `exec` on Linux, a new process on Windows, with `--open <apk> [intent]`. Nothing of the old app can stay in memory.

## Java code

### In place

DEX files are mapped and read where they lie (`dex.rs`). Classes, methods and `Class` objects are made when they are touched. There is no dex2oat and no boot image. The header of an object has 4 bytes, a reference 32 bits.

The platform code in the image is arranged so that what an app needs while it opens lies on the same pages. `tools/mkimage.py` merges the platform's JAR files into one set of DEX files, and `tools/arrange.py` puts strings and code that starts need next to each other. That saves 3 to 4 MB for each start.

### Tables about classes

A large app loads tens of thousands of classes and goes on with a few thousand of them. Most of the tables would be in memory for the sake of a tenth of their contents, so:

- A method has a record only once somebody asks for it (`class.rs`). A class says which numbers its methods have in the DEX file; `Vm::made` has one word for each method, and `Vm::make` reads the rest from the DEX when the method is first found. The number of a method therefore says nothing about its class or its order; use `in_order`, `virt` or `known_methods`. Fields have no record at all. Where they lie follows from the DEX (`Vm::laid`).
- What the numbers in DEX code stand for is known only as long as somebody asks (`answers.rs`). One hashed table for all files, 16 to 512 KB, forgets what was not used lately. In front of it is a small one with the latest answers, where the interpreter looks first. An answer that is needed again is found by the hash of its name in about a microsecond.
- What is used often lies together (`near.rs`). While an app runs, it is noted which classes and methods keep being asked for (`data/system/places-<hash>`, `places` for the platform). At the next start they get numbers from a range of their own. No class is loaded for this. `TINYDROID_NEAR=3` treats an arbitrary third as used often, for tests; the script command `tables` shows the contents.
- What can be known about the methods of a DEX file once and for all is computed after an app has first opened, and mapped at later starts (`facts.rs`): the hash of name and descriptor, how many words the arguments take, whether the code is empty. A file that is missing, cut off or of another version is ignored and made again. Whoever changes its contents has to change `END`.

Which registers of a frame hold references is worked out when the garbage collector sees that frame, for that place only (`regmap.rs`). An object lives until its register is overwritten or its method ends, even if nobody reads it any more. Code such as `new Canvas(bitmap).drawOval(...)` relies on that.

### The translator

All Java code starts in the interpreter (`interp.rs`). Methods that do a lot of work are translated to machine code (`core/src/dj/`: `mod.rs` runs, counts, enters and leaves, `gen.rs` generates code). There is one translator for both processors: it asks for instructions of x86-64, and on ARM64 `arm.rs` makes one to three of its own out of each. One rule holds everywhere: the result is the same as that of the interpreter, bit for bit, and what cannot be translated is left to it.

- Finding hot methods costs nothing for each call. The interpreter works in portions of 2000 units, and whoever is working when a portion ends is noted. The translator starts only when the interpreter was busy for a tenth of a second within one second, so small apps never carry its memory. The threshold doubles with every 384 KB of code, up to a limit of 4 MB (`dj::room`; games get more).
- The frame remains that of the interpreter, the values do not. As long as nobody else can look, values stay in 8 integer and 14 floating-point registers, across blocks and loops. An exit is one call followed by four bytes: which instruction, why, and where the list of values is that are not in the frame yet. `land` writes them there. So exceptions, the garbage collector, stack traces and thread switches need to know nothing about translated code.
- The start of a method, loop headers, exception handlers and the place behind every call can be entered. What is known at an entry must also hold for an interpreter that left somewhere else and enters here again (`pass`).
- Calls go through one record per method (`Rec`), with the first six arguments in processor registers. Virtual calls compare with the class that came last to that place; others are looked up in a shared table.
- There are two tiers. If the slices of a thread keep ending inside one method, it is translated again: small methods are inlined, and calls that always meet one class go straight to the method of that class. If that guess is wrong, the interpreter does the call, and after ten times the code is made anew without the guess.
- What has not been overridden is called directly. A class that is loaded later can change that (`Vm::overrides`); from then on, code that relied on it is not used any more, and whoever runs it leaves.
- Lengths and contents of strings, `Math`, atomics, `arraycopy` and the like become a few instructions.
- Frames do not wait for the translator. While frames are coming it gets at most 0.7 ms of each (`SHARE`), and the rest waits for a pause.
- When its space is full, only code goes that nobody has visited for two seconds (`look`, `sweep`). Ten seconds without a frame leave 512 KB.

Two things are kept for the next start:

- Which methods were worth translating (`dj/warm.rs`, in `data/system/warm-<hash>` and `warm`), four bytes for each. At the next start they are translated in the pauses, at most 1.5 ms at a time. Without such a list the `baseline.prof` that many APKs contain is used.
- For apps with a lot of Java, the machine code itself (`dj/kept.rs`, in `data/system/code-<hash>.<n>`; that of the platform in `code-android.0`, which all apps share). It is made while nobody touches the app, and mapped at the next start. It contains no address of this process. The key is the program, the processor and all DEX files. `TINYDROID_KEPT=0` turns it off.

Apps do not see any of these files.

To find mistakes, a development build knows these variables:

| Variable | Effect |
|---|---|
| `TINYDROID_DEX=0`, `=all` | only interpret; translate everything from the first call |
| `TINYDROID_DEX_HOT=<n>` | second tier after n slices (6; 0 is at once) |
| `TINYDROID_DEX_LEAVE=<n>` | leave at any instruction, after n at the latest |
| `TINYDROID_DEX_NOT=<name>:<from>-<to>` | interpret just these instructions |
| `TINYDROID_DEX_CAP=<bytes>` | space for code |
| `TINYDROID_DEX_DUMP=<folder>` | write the machine code |
| `TINYDROID_SLICE=<n>` | time slices as short as n, also for native code |
| `TINYDROID_GC=<KiB>` | collect garbage each time so much is new |

`tests/fuzz.sh` makes random Java programs, runs them in the JVM of the computer, interpreted and translated, and compares every line.

## ARM64 code

### Interpreter and translator

All code starts in the interpreter (`cpu.rs`, `simd.rs`, `fast.rs`). In a browser it stays there. What runs often is translated (`core/src/a64/jit/`), into code for x86-64 or, much simpler, for ARM64 itself: there an instruction stays as it is but for the numbers of its registers (`gen_arm.rs`), and most of what follows is about x86-64:

- A unit is a group of blocks that have been passed through before, at most 384 instructions, so that a loop does not leave the processor registers. Condition flags are computed only if somebody reads them. Targets that are known only at run time are looked up in a table without leaving translated code. An instruction that has no translation calls its function in the interpreter.
- "Often" begins at 60 times and doubles with every 256 KB of code, up to 480. The space is a ring of 3 MB (64 MB for games); when it is full, the oldest 384 KB go, and what is still in use soon comes back.
- The code lies in memory that is mapped twice, once for writing and once for executing. If the system refuses that, everything is interpreted.
- Nearly all vector instructions have a translation (`jit/vec.rs`), and some pairs that often come together are done at once. `tests/perf/neon.sh` measures real decoders.
- The result is the same as the interpreter's, bit for bit. `jit/test.rs` compares the two with random programs, and the interpreter was compared with QEMU. NaN values differ between Arm and x86, but every such case makes x86 report "invalid"; that report becomes a fault, and the interpreter repeats the instruction (`fpu.rs`).

### The kernel that is not there

The dynamic linker and libc of AOSP run unchanged on about 100 system calls of our own (`proc.rs`). The functions of libc that are used most (`malloc`, `memcpy`, `strlen`, the locks of pthread) are written in Rust (`hle.rs`). Libraries of the platform such as liblog, libandroid, EGL, OpenSL ES and mediandk are small ELF files that are made when they are needed (`elfw.rs`); their functions are in Rust as well (`ndk.rs`, `sound.rs`, `gl.rs`, `mediandk.rs`, `activity.rs`).

- A system call does not trust an address. A wrong one becomes EFAULT, as on Linux.
- A wild pointer in the code of an app becomes a signal for that app, with the right address and registers, and does not end the process (`trap.rs`).
- A signal belongs to the app first, however often it comes, as on a phone. If there is no handler, that native call ends and its caller in Java gets an InternalError. Signals also end a system call that waits (`signal.rs`), which the garbage collectors of game engines depend on.
- Native methods called from Java run inside the same net (`trap::method`). The program is built with `panic = "unwind"`, so a panic inside of one becomes an InternalError in the app, too.
- `fork` gives a child that may do what nearly every child does: change a few descriptors and become another program, or end (`child.rs`). The thread that forks does that itself, and is the parent again afterwards. A child that wants more gets no process of its own, and `fork` answers EAGAIN. Protections that check an app from a second process cannot do so, and they are not deceived.
- ARM64 programs that an app starts (`ProcessBuilder`, scripts) get a process of their own, as on Android: this program once more with `--program` (`host/src/prog.rs`), without a window and without an app. Those that are linked statically, as Go does it, bring no dynamic linker and run without one. An app and its programs have the same ports and local sockets all the same, so a program may be a server that the app talks to: each side of the pipe between two of them says what is open there, the other side opens the same, and hands on who connects (`core/src/adb/kin.rs`). Datagrams stay within one process.
- Such a program may split in two at any time, as shells do for every pipe. Both then live in the same process and take turns at the same addresses: what can be written to in the memory of the one that is not there lies aside, and whoever waits, or computes for long, makes room. A child that becomes another program gets a process of its own, so most of them are short. If the program itself ends first, its children go on until they end. All of this is for programs with one thread; `fork` in one with several is the one from above.
- A program has the open files of whoever started it, under the same numbers, and its terminal, if there is one. Input is fetched from outside only when it reads, so what it leaves is still there for others. The terminal (`pty.rs`) is in the process that opened it; programs in it hand on keys, settings, the size of the window and Ctrl-C.
- A socket that is bound to an address is heard by everyone on the device who sends there, without the network of the computer (`near` in `host/src/net.rs`). Games that are their own server depend on this.

### Memory of native code

Small blocks (below 800 KB, `blocks.rs`) lie in chunks of 64 KiB whose places all have the same size. Which ones are used is noted outside of their pages, so `free` does not touch a cold page, and the packer knows which places are empty. Pages without blocks are given back after 0.1 to 0.2 seconds. Every size has a lock of its own. The script command `holes` shows the contents.

Large blocks have a place of their own (`ghost.rs`), where memory can also have an address without contents: an app that copies pictures from buffer to buffer only moves the note "this row of that picture". The contents are made if somebody reads them outside of that path.

Dart (all Flutter apps) and V8 reserve several gigabytes at once so that 32 bits are enough for their pointers. The first such place (`cage` in `unix/fs.rs` and `win/mem.rs`) is packed like the rest.

### More than one core

The Java heap, windows and services have no locks, because one thread owns them all. ARM64 code that computes touches none of that. So there is one big lock that is free while ARM64 code runs or the first thread sleeps, and up to three other "hands" that go on with threads of the app that compute (`hands.rs`).

- A hand handles futexes, clocks, sleep and files itself, under the lock, and `malloc` and `memcpy` without it. For Java, OpenGL, windows and sound the thread goes back to the first hand.
- Hands come only when native code has used the processor for 40 ms more than a quarter of its time while other threads were waiting (`full`), or when several native threads do so in short bursts and wait for each other, as those of a decoder do (`short`). If nobody has worked outside for 200 ms they sleep, and there is no lock any more. Most apps run without them nearly all the time.
- Atomic operations, ordered stores and barriers are translated differently when there is more than one hand (`lone` in `a64/jit`). Code from before is thrown away when a second hand comes for the first time.
- On Windows a page that is brought back cannot appear together with its contents, so the other hands are stopped for that moment (`quiet` in `host/src/win/mod.rs`). Only threads that have registered are stopped (`hands::hello`). A thread that has not registered must not read the heap of the program.
- Long native methods such as decoding a picture, compressing or a digest are handed to up to two helpers (`ship`, `back`). Only the Java thread that asked for it waits. A job owns everything that it uses: no references into the Java heap, no `Rc`, no `Vm`.
- `TINYDROID_HANDS=1` never uses a second hand, `<n>!` uses n at every opportunity, for tests. The console command `cores` changes it while the device runs, and the script command `jit` prints what each hand did.

On Windows a virus scanner reads a file that is new to it before anybody gets it, which takes 5 to 25 ms. Once two files in a row were slow to open, a helper opens them on the side (`host/src/ahead.rs`). `TINYDROID_SLOW=<ms>` makes new files slow, to try this on Linux (`tests/perf/slow.sh`).

## Memory

The goal is 50 MB for an ordinary app, everything included, and 6 to 8 MB for the home screen. 84 open-source apps from F-Droid took 25 MB on average and 42 MB at their peak. What is not used must cost nothing.

### Packed pages

Pages that are not in use are packed inside of the process, like zram but without privileges (`host/src/cold.rs`). Two hands of a clock go round the heap of the program, the Java heap and the memory of native code. The first one takes away the right to access a page. Whoever still needs it gets a fault, and the right comes back. What is still locked when the second hand passes is packed to about a quarter (`core/src/pack/`).

- `pack/bytes.rs` is made for opening quickly: about 2 µs for a page. A run of literals together with the copy behind it is one byte and a few bits beside it, and where the next byte is does not depend on this one.
- What nobody has asked for in half a minute is packed once more, four pages together with a search for the cheapest way, and gets another fifth smaller (`press`, `squeeze` in `cold.rs`).
- Pages of a large Java heap use a dictionary of 32 KB, made once from the heap of that app (`pack/heap.rs`).
- Pages of photos contain nothing twice. What is kept is how far each pixel is from the one before it: a third of the size, and 1 µs to unpack (`pack/pixels.rs`).
- Packed pages lie in a log that is filled from the front, in pieces of 32 KB. What goes leaves a hole, and the contents of the piece with the most holes are moved.
- Most pages that come back are looked at only once. So a page is opened for reading and its packed copy is kept; a moment later it goes again without being packed. Whoever comes back soon, or writes, gets it for real.
- For four seconds after the last touch nothing is packed while the screen stands still (`READING` in `machine.rs`): somebody is reading, and the next touch needs all of it again. After a longer rest, what the previous touch needed comes back a piece at a time (`wake`, `go_on`).
- Packing has a budget of time: a sixteenth while there is room, a third above the budget of memory, and at most 8 ms in one step.

A stronger general packer did not help. On real pages deflate at level 9 is only a few per cent smaller, and a table of codes for each page costs more than it saves. The tables in `core/src/pack` were chosen from the memory of apps by `tools/dev/pack*.rs`.

### The garbage collector

Objects lie in regions of 64 KiB (`heap.rs`). New ones are collected often and quickly; the survivors grow old.

- Old objects are marked in steps of 1 ms, between two slices or while nothing runs (`steps.rs`), and so are the roots. Every store of a reference marks the card of its object. The small collection looks at those cards anyway, and marks what an already marked object now points to. The end is therefore just one small collection plus the weak references. Nothing moves; survivors fill the holes later.
- Native code that stores references has to use `wref`, `aset`, `store` or `static_set`, or call `dirty`. `TINYDROID_STEPS=<microseconds>` marks all the time and checks at every end that nothing was missed.
- Marking does not enter packed pages (`seeds.rs`). Before a page of the Java heap is locked, every object outside of it that something in it points to gets a seed. Marking takes what begins in a packed page as alive and everything with a seed as a root. Garbage in cold pages stays until a thorough marking, which comes when an app calls `System.gc`, when memory is short or when the heap has grown.
- A thorough marking reads packed pages without opening them for others (`visits.rs`): what it finds there waits until nothing else is left, then the pages come one after the other. A page that contains nothing but garbage is dropped without being unpacked.
- An array with more than 3070 references has a card for each few elements (`heap::LONG`).
- When the device is quiet, what is alive in the emptiest regions is moved together, region by region, in steps of 1 ms (`moves.rs`). A finger that arrives in the middle waits for one step at most.

`tests/perf/garbage.sh` measures the pauses, `tests/perf/feed.sh` has scenes with a lot of garbage.

### Pictures

- Photos are drawn from their packed pages (`through` in `gfx/paint.rs`, `need` and `read` in `cold.rs`). A list that is scrolled needs each row of a photo once, so what is needed is unpacked into a buffer of 128 KB.
- Each bitmap remembers in which picture of the screen it was last drawn (`leave` in `fw/graphics.rs`). One that went without for ten pictures and half a second goes to the packer at once. If it came from a JPEG or a lossy WebP, its pixels go altogether and the file stays (`Pixels`, `Source` in `gfx/paint.rs`); whoever asks for the pixels has them decoded again.
- Photos are there before they are seen. The walk through the tree of views also passes what is just outside of the screen, and a helper decodes what comes near (`Walk::photos` in `gfx/damage.rs`, `near` in `fw/graphics.rs`). If somebody paints it earlier, he waits: what is drawn is always the photo, never something in its place.
- PNG is decoded row by row and lossy WebP in bands of 24 lines (`gfx/image.rs`, `gfx/vp8.rs`), so that a smaller picture never exists at full size.
- A frame of a video is a promise, see "Video and sound".

### Files and the budget

Pages of mapped files are released when they exceed seven eighths of the budget, or every second if they have grown by 6 MB. What is read once from an APK is released after every megabyte. On Windows, which leaves such pages in the working set until somebody asks, the pages of this program and of the libraries of Windows are released, too (`host/src/win/count.rs`). They stay in the memory of the system while there is room, so what is touched again comes back at once.

An app that needs more than the budget is asked to give back its caches (`Keeper` in `machine.rs`): `onTrimMemory`, as on a phone that is short of memory, after three seconds above the budget, then at most every 20 seconds. It hears nothing while somebody scrolls.

### Small things that matter

- `memset` with zeros and large `calloc` do not touch pages, and pages that hold only zeros are given back.
- The regular expressions of `android.util.Patterns` are compiled when somebody uses them, and the providers of `java.security` are made when somebody asks for one (`Safe.java`, `Keys.java`). The framework would do both at every start.
- Every window, dialog and view with a style of its own gets a copy of the theme of the app, more than a thousand attributes, and changes a few of them. The copies share their layers and own only the last one (`fw/res.rs`).
- Apps see two processors, unless they are games. Their pools of threads follow that number, and every thread takes memory even if it does nothing.

An honest number for memory includes the pages of files. RSS alone can look small while the kernel holds hundreds of megabytes on behalf of an app; `tools/limit.sh` runs the program with a limit that counts them.

`python3 tests/perf/memory.py` opens apps, uses them, leaves them alone and prints one table with what the memory consisted of. Run it before and after a change that may cost memory.

## What is on the screen

### The beat

`fw/pulse.rs` makes the beat of the screen: a grid in time, not a pause after the last frame. On Windows the grid begins right after the monitor starts to show a frame, so that an app has as much time as possible. The distance is a whole multiple of the monitor's frame, the one closest to 60 a second or to what somebody has chosen (`fit`).

Every frame belongs to one beat, and what moves is drawn where it is at that moment. A frame is shown at the same time after its beat however long it took to make (`lead`); one that is finished earlier waits. The distance is short for apps that are always fast, and grows until it is enough for nine out of ten frames. Movements of a finger arrive together with the beat and are computed for the same moment (`Wm.tell`). Games wait for nothing.

Some game engines count beats in a thread and start the next frame after so many of them. A thread that only counts gets all beats that it missed (`next_for`), and an engine that would stay at 60 on a screen with 120 is told that its screen has 60 while the beat is 120 (`Prefs.hz`).

### What has changed and what has only moved

Every frame begins with finding out how it differs from the one before (`look` in `fw/view.rs`, `gfx/damage.rs`):

1. `Walk` goes through the tree of nodes. Every command that paints something becomes an item: where it was, where it is now, whether it is the same. Commands are recognised by a hash of their contents without their place, so a list that is recorded again with the same contents is not new.
2. Shadows, rounded corners, layers, windows, videos and the status bar are items, too.
3. `plan` chooses one move for the whole frame, the one that the largest part of the screen makes. Pixels whose contents moved by that distance are copied, the rest is drawn as a few rectangles that do not overlap. Without a difference there is no frame.

Copying has to give the same pixels as drawing. For that, the position in whole pixels is kept apart from the matrix (`Place`), and rows are counted from the origin of a shape, not from the edge of a strip.

One forgotten condition leaves wrong pixels until that part is drawn again. `TINYDROID_PAINT` finds them (`fw/proof.rs`):

| Value | Effect |
|---|---|
| `check` | compares every frame with one that is drawn completely; a difference is a line with `WRONG` in the log, which `suite.sh` and `feed.sh` count as a failure |
| `check!` | the same, and the program ends there |
| `full` | always draws everything, to see whether a mistake comes from here |
| `sheets` | does without checking what happens in a window of Windows, for measuring on Linux |

The unit tests in `gfx/moves.rs` do the same with random trees; `TINYDROID_SEEDS=1000,900` checks others.

### Painting

- A colour that covers a whole strip is written only if something is drawn on top of it before another colour covers it (`Ren::wait`).
- Shadows come from a quarter of a small picture of their corner (`Shade`). Clips with rounded corners know which part of each row is whole.
- Layers, gradients and small photos are done four pixels at a time with SSE2, or eight with AVX2 (`gfx/canvas.rs`, `gfx/paint.rs`, `gfx/wide.rs`). Both give the same numbers as the plain code.
- A frame that would take one thread more than 1.2 ms is painted by the main thread together with up to three helpers (`Crew::wanted`, `gl/pool.rs`). The main thread writes down finished commands (`Tape` in `fw/view.rs`), and all of them paint strips from that list, which is only read. Only the main thread touches an `Rc`, a `RefCell` or a cache. The helpers leave after 3 seconds without work.

Milliseconds of work for one frame in `tests/perf/feed.sh`, with two sheets as on Windows:

| Scene | 480x854 | 720x1280 |
|---|---|---|
| shimmer, a layer over the whole screen | 0.68 | 1.34 |
| shimmer, each row by itself | 0.39 | 0.66 |
| a feed that is scrolled | 0.31 | 0.51 |
| a spinner | 0.17 | 0.19 |

`tests/perf/smooth.sh` flings lists and prints the work for each picture. The clock of the device goes only while its process works (`TINYDROID_CLOCK=work`), so other programs on the same computer do not change the numbers. `jank on` and `jank off` in a script measure any part.

### Text and languages

Letters are drawn by code of our own (`gfx/font.rs`, `fw/text.rs`). Where they change with their neighbours, as in Arabic and in the scripts of India, they go through the tables of the font first (`gfx/forms.rs`, `gfx/layout.rs`). Lines that run in both directions follow the algorithm of Unicode (`gfx/bidi.rs`), and dictionaries know where a word ends in Thai, Lao, Khmer and Burmese (`gfx/words.rs`). The image has fonts for Latin, Greek and Cyrillic letters. Those for all other scripts belong to the computer, and one is mapped when its first letter is drawn (`host/src/fonts.rs`).

The rules and words of English and Indonesian are always at hand. Those of all other languages lie in two more files, of which nothing is loaded until the device or an app wants one of them: `world66l.dat` for dates, numbers, names and sorting (`natives/bundle.rs`, `natives/world.rs`), and `words.arsc` for the words of Android itself (`fw/res.rs`). An older image may lack the first one. Then every other language becomes English, with the customs of its region (`spoken` in `natives/world.rs`).

Language, region, time zone and the way of counting hours are those of the computer (`Config::here` in `machine.rs`) until somebody chooses others (`Place.java`). `zone.rs` reads the rules of time zones from the image, for the status bar, the shell and the databases.

What Tinydroid itself says to people stands in the code in English, as `tr("Install {0}?", name)` in Java, `tr!` in Rust and `[[Back]]` in the page of `--serve`. That text is also what its translation is found by, in one file for each language (`lang/id.txt`), which `build.rs` puts into the program. `core/src/lang.rs` looks a text up when it is shown. It keeps no table: English costs nothing, and of another language only the pages of its file are in memory while somebody reads. The language is that of the device, so a change in the settings counts for the next text that is shown. The log, the console, `--help`, answers to `adb` and the self-check are for developers, and always in English.

### On its way into the window

On Windows the device draws straight into a sheet, a DIB section with the colours in the order of Windows (`win/carry.rs`). One thread copies the parts that have changed, one `BitBlt` for each rectangle, and waits if it is not time yet; the app meanwhile draws into a second sheet, which exists only while it is needed. If the window has another size than the device, `Fit` computes the pixels (`gfx/fit.rs`). That thread never reads the heap of the program, because its pages may be packed.

### Rotation

`Atm.wanted` finds the rotation that the front activity asks for, or that the user has chosen. It is applied before that activity starts, so a landscape game never sees a portrait screen. Until its windows have drawn in the new size, the old picture stays.

An activity that another activity has started waits until other threads that have work have done it, 30 ms at most (`Atm.others`). On a phone that delay exists by itself, and some apps rely on it.

## OpenGL ES

The renderer is in `core/src/gl/`. It needs no graphics card and no other libraries. Native code and Java use the same functions (`fw/gl.rs`).

- Commands are recorded. Vertices are computed at once, because the app may overwrite its data, and triangles are sorted into tiles of 64 by 64. `eglSwapBuffers` hands the recording to the compositor, which draws it tile by tile into its strips. Colour, depth and stencil exist for one tile only, so a screen needs no buffer of its own. The pixels of a whole screen are made only if somebody reads them.
- Textures stay as they were sent: RGB565 stays 565, ETC1, ETC2, EAC and ASTC stay compressed. Pages of a large atlas that nobody has written take no memory.
- There is never more than one sample for a pixel in memory. `GL_EXT_multisampled_render_to_texture` lets apps draw into a texture at once.
- Shaders in GLSL ES 1.00 and 3.00 become a graph of scalar values (`lex.rs`, `parse.rs`, `lower.rs`, `ir.rs`, `code.rs`). Functions are inlined, short loops unrolled, branches become choices. What is the same for the whole picture is computed once, the rest for eight pixels at a time. With AVX2, straight pieces become machine code (`jit.rs`), and reading textures, testing depth and blending have loops of their own (`fast.rs`). Without AVX2 the result is the same, to the last bit.
- Helper threads exist only while OpenGL is in use, three at most.
- Native code can also draw into a window without OpenGL (`ANativeWindow`, `a64/ndk.rs`): RGBA, RGBX, RGB565, RGBA_1010102, YV12, NV21 and P010.

`TINYDROID_GL=record=<file>` records all calls of an app; `tools/gl/harness` plays them again here and in Mesa, and compares the pictures. `TINYDROID_GL=errors,time,shaders,calls` reports while an app runs, `slow` turns the fast ways off.

### With a graphics card

Games may use the graphics card of the PC: `--gl gpu`, or the settings. Without a driver the processor draws; the log says who does.

- `gl/host.rs` hands calls to the driver as they are. What changes is "framebuffer 0", video textures, ETC1 and ASTC where the card does not know them (`astc.rs`), and formats that desktop OpenGL does not have. OpenGL ES 1 stays with our own renderer.
- `host/src/win/gl.rs` loads opengl32.dll, `host/src/unix/gl.rs` loads libEGL, both only when they are used.
- In game mode a finished frame goes straight from the card to the window, and what lies above it (status bar, dialogs) becomes one texture (`Above`, `front`, `present` in `gl/host.rs`). On Windows `Eye` compares 25 points of the desktop with the frame. If the window turns out to be empty, the frame is fetched into memory as without this. "Straight to the window" in the settings turns it off.
- A driver runs inside of this process. If it takes the program down, the next start goes on without it (`host/src/card.rs`).

## Video and sound

H.264 and H.265 (8 bits, progressive) are decoded in `core/src/h264` and `core/src/h265`, with common parts in `video.rs`. They are announced as codecs of the device (`Codec.java`). For AV1 and VP9, apps have to bring a decoder of their own, which runs through the translator. Video with 10 bits is refused when the codec starts, so that the app can choose another decoder.

A frame is a promise. The decoder first reads only the headers, to know which frames there are and in what order, and makes the contents just before somebody looks. A player that asks for eleven frames in advance gets eleven promises, not nine megabytes.

Video players often put the planes of a picture into textures and compute the colours in a shader, which costs more than one core without a graphics card. A texture that is filled from the planes of a decoded picture points to that picture instead of copying it. If the finished frame turns out to be one upright rectangle that covers everything, it is replaced by that picture (`only`, `planes` in `gl/show.rs`). What the shader means is found out by trying it on sixteen colours.

Sound files are decoded in `core/src/sound` (MP3, Vorbis, Opus, FLAC, WAV; AAC by Symphonia), a piece at a time. xHE-AAC goes to the decoder of the system: Media Foundation on Windows (`host/src/win/usac.rs`) and AudioToolbox on macOS (`host/src/mac/usac.rs`). Android has had it since version 9, so apps send it without asking; where there is no decoder they get silence of the same length, because a player whose sound fails stops its pictures too. `fw/audio.rs` mixes what all tracks have. OpenSL ES and AAudio are on top of the same mixer (`a64/sound.rs`).

## Game mode

A game may use as much memory, as many cores and as many frames as it wants. `Prefs.decide` says whether an app is one before any of its code runs. In game mode the keeper of the memory does nothing, the ARM64 translator starts earlier and has all of its space, OpenGL gets as many helpers as there are cores, and the app sees a device with 4 GB of RAM (`game` in `fw/os.rs`). Every app gets a new process, so nothing has to be undone.

## Services

### Packages

There is no database of packages: `Pm.java` reads manifests straight from the APKs, with the framework's own `PackageParser`. An app that consists of several APKs is a folder `/data/app/<package>` with `base.apk` and `split_*.apk`. `Bundles.java` unpacks archives (.xapk, .apks, .apkm, .apk+, .zip), chooses the parts that are needed, and puts OBB files into `Android/obb/<package>`.

`Installer.java` serves `PackageInstaller` sessions. What an app hands in is checked (complete, signature, processor, version), then `Install.java` asks the user. An app hears the truth about who has installed it.

`Queries.java` has the rules of Android 11 about which other apps an app sees. `Pm.sees` is the one place that decides. The manifest of the app is read when it asks about others for the first time, or when one comes or goes, and those of the others only if it asks for what they open or for their providers; nothing of that is written down.

A search for activities (`Pm.activities`) looks into the manifests of the others that the app sees, and one that is to open something looks into all, because Android 11 does not ask there who sees whom. Manifests of apps that are not seen are kept apart from the others for that, so that nobody who asks for a name gets an answer from them. Some things stay with the system although another app takes them, too: a page goes to the browser of the computer, and what is shared or opened as a file goes to the sheet of `Share.java`, which copies the files before their app goes.

When several activities take an intent equally well, `Pm.resolveIntent` answers with `ResolverActivity`, and `Atm` shows the sheet of `Share.java`.

### Work for later, accounts, permissions

- `Jobs.java` runs jobs of `JobScheduler` while their app is open. Unfinished ones are written down and go on when it is opened again. Nothing runs in the background. The same holds for alarms and for `Sync.java`, which wakes the `SyncAdapter` of an app.
- `Accounts.java` is the account manager. It has the accounts that apps make themselves, in `data/system/app-accounts`. That file is sealed on Windows and hidden from apps (`host/src/vault.rs`).
- Permissions are asked for once for each group (`Ask.java`). After two refusals nobody asks again; the page of the app in the settings changes them. What is granted is in `data/system/grants`. The camera and the telephone do not exist, so these are refused without a question.
- The app runs in the same process as the services. Permissions are checked by the providers (`Table.need`); they do not protect files against an app that opens their path itself. Tinydroid is not a sandbox for malware. See "What an app can reach".

### Notifications, printing, the start of an app

- `Notes.java` keeps the channels of an app for good, and its notifications while it runs: a dot beside the clock, and a list when somebody pulls at the status bar (`Shade.java`). A service in the foreground runs as long as its app does.
- `Paper.java` stands in for a printer. An app lays out its pages as on a phone, and they become a PDF file among the downloads.
- `Splash.java` shows the background of an app's theme if its first picture takes more than 120 ms. Flutter apps have their logo there.
- `Vpn.java` gives an app its VPN after one question. Nothing of other apps goes through it, because only one app runs at a time.
- What the device does not have is said in the words that apps know: no camera and no recording of the screen (`Ask.java`), no place for widgets on the home screen (`Widgets.java`), no driver for Vulkan (`a64/pict.rs`).

### Contacts, calendar, messages, media

- `People`, `Dates`, `Calls` and `Texts` (on top of `Table.java`) are empty until an app writes something, and have no files before that. When a repeating event takes place is worked out for each question (`Repeat.java`, RFC 5545). No message or call goes out or comes in; `SmsManager` answers `RESULT_ERROR_NO_SERVICE`.
- The media store (`Media.java`, `Index.java`) learns about files from whoever changes them (`core/src/watch.rs`). The size of pictures and the length of videos are read only when somebody asks for those columns.
- File picker, share sheet and file manager are activities that run in the process of the app that asks for them. A file that another app shall get is copied to a place that the provider of documents can read, before the process changes. The same page does that without a question when an app opens a certain other one with files of its own (`Share.give`).
- A statement of SQLite runs on a stack of its own on the same thread (`core/src/fiber.rs`). After 3 ms it steps aside.

### The way back from the browser

An app that opens a page of the computer's browser, to sign in for example, gets its answer through an address with a name of its own. `Atm` tells the host which names the app takes; the host registers them with the system while an answer may come, and notes that in `data/system/schemes` (`host/src/link.rs`). The browser then starts `tinydroid --link ADDRESS`, which hands the address to the Tinydroid that runs, or becomes it. `--link` is always the last option and everything behind it is part of the address, so an address cannot add options.

## Files and the disk

`/system` is the image and cannot be written. Everything else is an ordinary folder on the computer, `storage` beside the program (`host/src/unix/fs.rs`, `host/src/win/fs.rs`; `core/src/vfs.rs` has the descriptors). With `--share`, `/sdcard/Computer` is one folder of the computer; links that lead out of it are treated as if they did not exist. The links that apps make themselves are a table of their own (`core/src/links.rs`), because neither Windows nor the browser has any, and on Linux they would lead to another place of the computer. What an app makes in its own folder is for its user alone (0700 and 0600, as on a phone), and `chmod` changes that, but never so that others can write there; Windows and the browser keep no such rights. Any file can be run, whether it is marked as a program or not. Older versions had other names for what the system keeps in `data/system`; the first start of a device gives those files the names of today (`host/src/old.rs`).

A feed of videos writes hundreds of megabytes an hour into its cache, looks at them once and deletes them. None of that has to reach an SSD (`host/src/disk.rs`):

- On Linux the contents of cache folders are in `/dev/shm`, at most an eighth of the free memory and no more than 64 MB. What was used in the last two minutes and does not fit moves to the disk, with a link in its place, and older files go; pictures and videos that a library keeps go in any case.
- On Windows such files are marked as temporary and written through a mapping that is kept (`win/keep.rs`), so they stay in the memory of the system. The limits are the same.
- `fsync` calls are collected. Linux is asked to write 10 seconds later at the latest, Windows does so by itself within a few seconds. A process that is killed loses nothing (`tests/kill.sh`); a power failure can lose what was written in that time. `--safe-writes`, or turning off "Cache in RAM" in the settings, writes at every `fsync`.

## Web pages

There is no web engine in Tinydroid. A WebView is shown by the Chrome or Chromium that is on the computer, without a window and with a folder of its own for each app. It runs as a separate process with its protections intact. The status bar gives its memory separately.

- It runs only while a page can be seen. A WebView that is only created, `CookieManager` and the name of the browser are answered without it (`Web.java`, `WebCookies.java`). Ten seconds after the last page has gone it is ended.
- `WebEngine` speaks the DevTools protocol through two pipes (`host/src/web.rs`), `WebPage` turns that into the callbacks of Android, `WebBridge` serves `addJavascriptInterface`.
- Every document is held until the app has answered `shouldOverrideUrlLoading`. Addresses that belong to apps never reach the browser. What `loadDataWithBaseURL` and `shouldInterceptRequest` supply comes in at the same point, so the origin of the page is right.
- Calls from the page to the app have to be answered on the spot. The only thing in a browser that waits is `prompt()`, so a call is a prompt with a random word in front, answered by the thread `JavaBridge`.
- `WebPort` is the end of a message channel on the side of the app. What the library `androidx.webkit` adds is in `WebGlue`. Only what exists is announced.
- The page arrives as JPEG and is decoded into the bitmap of the WebView, so it is in screenshots, too.
- Questions of the browser itself (save the password? open another program?) would wait forever in a window that nobody sees, so they are prevented.

On Windows `TINYDROID_BROWSER=edge` takes WebView2 instead (`host/src/win/web.rs`). Chrome for Windows does not run under Wine; `tests/chrome-win` stands in for it there.

## adb, the shell and the console

The protocol of adb, the shell and its hundred or so commands are in `core/src/adb/`, as futures that go on after every slice of the device, without processes and threads. The console (`--console`) is the same shell without the protocol. When the app changes, the next process inherits the socket, so `adb` stays connected. Its streams end with the old process, but for those that name a command which the next one goes on with (`Cx::follow`): `logcat`, if it is the last command and nothing in the device filters it, `am instrument -w`, `am start -W` and `monkey`. The log itself begins anew with each process.

It is the shell of a phone that somebody has bought: no root, and `run-as` only for debuggable apps.

## What is fixed in the source

Tinydroid is for one person at a window and for developing apps. Some limits belong to that. They are part of the code, and no option, file, variable or build profile changes them:

- One device per computer. A second start brings the first one to the front or ends with a message, whichever user, folder or copy of the program it comes from.
- A real computer. Tinydroid does not start in a virtual machine, an emulator or a container.
- What a program does to an app (taps, keys, text, a random monkey, reading its views) works only while the app in front is debuggable or belongs to Tinydroid (`core/src/robot.rs`). This holds for adb and for scripts in the same way.
- Keys that stand for fingers (`core/src/keymap.rs`) do so for the keyboard of whoever sits at the window. One press is one finger, and nothing there repeats or waits. What a program sends does not come through there.
- No root, and no data of other apps through adb, unless they are debuggable.
- The device says what it is. It does not take the name of another phone, it does not claim that a store installed an app, and it reports no check as passed that was not made.

[CONTRIBUTING.md](../CONTRIBUTING.md) says why changes to these are not accepted.

### What an app can reach

Everything that an app opens goes through the file layer of the device. It sees `/system`, its own data, the shared storage, and the folder given with `--share`. It does not see other files of the computer or the keys of other apps. ARM64 code runs in the same process as the device, however, and Tinydroid makes no promise against code that attacks it on purpose. Do not open an app here that you would not open on your computer.

## In a browser

WebAssembly has no page faults, so readers of files announce what they are going to read (`mem::need`), and pieces of 4 KiB are filled at that moment. In the program for Linux the same function produces no code. With the feature `lazy`, pages that nobody has announced are protected there, so that a forgotten announcement is found at once.

The system image is one pack of blocks of 32 KiB that are compressed separately (`tools/mkpack.py`, `web/src/fs.rs`). Large files are kept in the browser's private file system, small ones are written as snapshots now and then (`web/www/device.js`). Every app is an instance of its own; changing the app throws the instance away. There is no translator there, no network and no WebView.

## When something breaks

- The window on Linux (`host/src/unix/window.rs`) speaks the protocol of X11 over its socket (`x11.rs`), because a library for windows would take more memory than the home screen. The page in the browser and the window have the same interface to the device (`Front` in `serve.rs`). When another app comes, the process replaces itself; the socket and the number of the window go along, so the window stays. The picture lies in memory that the X server reads, too, and its pages go back a second after the last one. Another size than that of the device is made by the server (RENDER).
- The window on macOS (`host/src/mac/screen.rs`) is TinyDroidWindow (`tools/TinyDroidWindow.swift`), a process of its own that AppKit draws. The device makes the window, joins it by a socketpair and hands it the descriptors of the 16 MiB picture (`mac/frame.rs`), which both open; input, audio, titles, the menu and frame notices go over the socket. When another app comes, the next process takes the same descriptors from `--fds` and the window stays.
- On Windows the app comes back by itself (`remember`, `rise` in `host/src/win/window.rs`). The broken process writes its record, starts the next one and ends. All of that happens without the heap and without locks, because those may be what is broken. An app that did not even run for half a minute goes back to the home screen.
- If the main loop does not go round for 2 seconds, the place is written to the log; after 10 seconds the user is asked (`watch` in `host/src/win/mod.rs`).
- If the main thread of an app does not take a touch for 10 seconds, Tinydroid offers to open the app again, as Android does (`Machine::listens`).
- Windows ends a program that frees a block with the wrong size, Linux says nothing. With `TINYDROID_STRICT_HEAP=1` every block is checked (`core/src/strict.rs`; always in `cargo test`).
- If an app ends with an error, the log has its last 60 events with files and the network.
- With statistics on, the crash is also described for them: its kind and up to three places in the code. Both are taken where the runtime knows them (`core/src/fall.rs`), never out of a message, which may hold a name or a link. They wait in `data/system/tally`, hidden from apps (`host/src/tally.rs`), until the home screen sends them (`Stats.java`, [privacy.md](privacy.md)). On Windows the next process writes down how the one before it broke.

The log explains slow frames without any tools, also in released versions, and only if there is something to say:

- Frames per second and milliseconds for each frame during five slow seconds: where the time of the first thread went, and which threads used it (`tick` in `fw/ledger.rs`). With a graphics card also how many frames it did not finish in time. A game with that at most of its frames is limited by the card.
- The longest slice that made the main thread wait, and which method was called last in it (`held`).
- A frame that took more than one and a quarter beats: how long the main thread worked, was ready but waited for its turn, or waited for another thread (`Late`).
- Memory: what it consists of, what is packed, and how many pages a second had to be opened again (`made_of` in `core/src/machine.rs`).

[Testing](testing.md) describes the tools for looking closer.

## macOS

The program for Macs has the same core and both translators. These things are different (`host/src/mac/`):

- **Pages.** Apps and Intel Macs use 4 KiB pages. Apple silicon uses 16 KiB. `mem.rs` does the memory calls of an app: a page of the system that holds pages of several mappings is memory of its own with copies of what belongs there, and allows whatever one of them allows. So an app that writes to memory it has made read-only may get away with it. A library whose parts lie in its file in steps of 4 KiB takes more memory than on Linux, because parts of it are copied.
- **Code.** Memory that is written is never executable at the same address: the same pages lie at two places (`code.rs`). Code in files is only executed if it is signed, so translated Java code that was kept (`dj/kept.rs`) is copied into memory, and counts as ours.
- **Memory is not packed**, because `cold.rs` works with pages of 4 KiB. macOS compresses what nobody uses by itself, in its own time.
- **The lowest 4 GB of addresses belong to nobody.** Programs that are linked for a fixed address there, such as some that Go makes, do not start.
- **The claim of the device** is a lock on `/dev/null` (`one.rs`), because there is no `/dev/full`.
- **Files.** The usual file system of macOS takes `a` and `A` for the same name. An app that has both in one folder finds one of them.
- **The window.** It is AppKit in a process of its own (`tools/TinyDroidWindow.swift`); `mac/screen.rs` is the device's side. The picture lies in 16 MiB that both open; a socketpair carries touches, keys, text, a gamepad, audio, titles, the menu and frame notices. The quick settings lie at the end of the same memory in pixels of the monitor, and the window puts them above the picture, so they are sharp and keep their size. While a text field has the focus, a key goes to the input method of macOS first: a word that it still works on stands in the app (`compose` in `Wm.java`), and its list of words opens where the app has its caret. Those for Korean and Vietnamese write a syllable anew with every key instead: what is different then goes with Backspace. Without a text field the window offers macOS nothing to write into, and a key is a key. `--serve` is only for the browser.
- **Two drivers for the graphics card** (`mac/gl.rs`). The optional ANGLE libraries provide OpenGL ES through Metal. Without them, or if somebody chooses it, the OpenGL 4.1 of macOS draws (`mac/apple.rs`): `core/src/gl/host.rs` translates the shaders of an app for it, unpacks ETC2 textures and does what that version does not have. If neither works, the core draws everything. The browser receives no addresses from the app.
