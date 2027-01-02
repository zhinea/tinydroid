# Contributing

Useful things to send, roughly in this order: an app that does not work and how to see it, a test that fails, a repair, something from the [roadmap](docs/roadmap.md).

Before you spend days on something large, open an issue and say what you want to do. Others may know why it was not done, or are at it already.

## Reporting

For an app that does not work, say which one it is, where to get it, what you did, and what should have happened. Add the log ([where it is](docs/usage.md#when-something-goes-wrong)), but look through it first: it can contain what the app wrote about you. Do not attach an APK that you may not pass on.

A hole that lets an app out of its place, or lets somebody else in, is not for a public issue. [SECURITY.md](SECURITY.md) says how to report it.

## Setting up

[docs/building.md](docs/building.md) goes from an empty computer to the home screen, [docs/architecture.md](docs/architecture.md) explains how things work and in which files they are, and [docs/testing.md](docs/testing.md) describes the tests.

## What matters

1. Apps work as on a phone with Android 11. When you repair an app, look for the cause in the runtime and make it behave as Android does. A special case for one app is hardly ever right.
2. Memory. An ordinary app takes 50 MB at most, everything included, and the home screen 5 to 6 MB. What is not used costs nothing: a table, a thread or a library comes when somebody needs it, and goes again. Games may take more.
3. Even frames, and few writes to the disk.

If two of these are in each other's way, the first one wins.

## The code

- Write like the code around it. The Rust is dense: one idea per line, long lines are fine, few helpers, few types. There is no formatter, and `rustfmt.toml` keeps it from touching the files.
- Comments are plain English sentences that say why something is as it is, for a reader who was not there. What the code does can be read in the code. No remarks about how it was before, that is what the history is for.
- Do not add a crate or a thread without a strong reason. Say the reason in the pull request.
- `core` also runs in a browser. It uses no files, no threads and no `std::time::Instant` there; what it needs from the computer comes through the trait `Host`.
- What people read in the window, the settings or a question is in English in the code, as `tr("...")` in Java and `tr!("...")` in Rust, and in Indonesian in [lang/id.txt](lang/id.txt). `python3 tests/lang.py` finds what is missing there. Whole sentences with places for names, please, because other languages have another order of words. The log, the console and messages for developers are in English only, without `tr`.
- Translated code gives the same result as the interpreter, bit for bit. What cannot be translated is left to the interpreter.
- A system service in Java is a plain object that several threads may call. What has to stay together in it needs a lock, and whoever holds the lock asks no database and calls no code of the app.
- A change of what is written to `data/system` or to a cache changes the mark in the file as well, so that old files are ignored.
- Remove what becomes unused.

Do not copy or translate code of others unless its licence allows every use, also in a business, and then name it in the first line of the file and in [NOTICE](NOTICE). MIT, BSD and Apache 2.0 do, GPL and LGPL do not. The sources of Android are under Apache 2.0 for the most part, so you can read them and follow them. Tables from a standard are fine; say which standard.

## Translating

For another language, copy [lang/id.txt](lang/id.txt), name the copy after the language (`de.txt`, or `pt-BR.txt` for one country) and put your words into the second line of each pair. The beginning of the file explains plurals and the places for names. No code has to change, and the file does not have to be complete: what is missing appears in English, and `python3 tests/lang.py -v` lists it. Where Android has the same text, take what it says in your language.

## Tests

What you repair gets a test that fails without the repair ([how](docs/testing.md#adding-a-test)). Before you send something:

    cargo build --profile quick -p tinydroid
    tests/all.sh
    cargo test --profile quick -p tinydroid-core -p tinydroid

If you have changed `core` or `host`, these have to compile too:

    cargo build -p tinydroid-web --target wasm32-unknown-unknown --release
    cargo zigbuild --profile quick -p tinydroid --target x86_64-pc-windows-gnu
    cargo build --release -p tinydroid --no-default-features

If the change can cost memory or time, measure it before and after with the scripts in [docs/testing.md](docs/testing.md#speed-and-memory).

## Pull requests

| Branch | What it is for |
|---|---|
| `next` | Where pull requests go. What comes in the next release is tried here, together |
| `main` | What is released, or is about to be. It gets `next` when a release is made, and an urgent repair may go there at once |
| `macos` | The version for macOS until it is finished. Only what is just for macOS goes there |

- Begin your branch at `next`, and choose `next` as the base of the pull request. GitHub suggests `main`.
- One feature or one repair each. Every line is read before it goes in, and a large change with several subjects cannot be read well, so we ask you to split such a pull request first. Small commits, each of which builds and passes the suite.
- The first line of a commit is one plain sentence that says what changes for somebody who uses Tinydroid: "Apps that ask for the camera hear that there is none". No prefixes, no ticket numbers.
- In the description: what was wrong or missing, what you did, how you tested it, and numbers if there are any. Write only what you have measured or tried. "Not tried on Windows" is a good sentence.
- Everything is in English.
- It does not matter which tools you write with, but you have to understand what you send and to have run it.
- What you contribute, you give under the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0). It becomes part of Tinydroid, which is passed on under [its own license](LICENSE) and sold to businesses.

## What is not accepted

Tinydroid is for trying and developing apps. These limits are part of what it is, and changes that weaken them are not merged, however useful they are for a single case:

1. Google's packages, a client for the Play Store, or anything that pretends to be Google Play Services, the Play Store or a Google account.
2. A second device on the same computer, whether by an option, a variable, a file, a build profile or a cargo feature; and a device in a virtual machine, an emulator or a container such as Docker, because nobody can tell from in there whether it is the second one.
3. A way for `adb`, a script or another app to tap, type or read the views in an app that is not debuggable.
4. Root, or a shell that sees more than the shell of a phone.
5. Switches that only tests need, in what people download. They belong behind the cargo feature `trace`.
6. Anything that makes the device claim to be another one, that says an app came from a store when it did not, or that a check has passed when nobody has made it. The same goes for getting around licences, purchases, integrity checks and the protections of apps.

And two things about content: no APKs, code or analyses of commercial apps, not even in an issue; and no names of commercial apps in code, tests and documents. Open-source apps, for example from F-Droid, are fine.

[usage.md](docs/usage.md#what-tinydroid-does-not-do-and-why) gives the reasons.
