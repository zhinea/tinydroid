# For AI agents

This page is for coding agents that develop an Android app and want to see it run. It has the whole way, from the build to the log, as commands that end by themselves. The [API reference](api.md) has every option.

All pages of this site exist as markdown: add `.md` to the address of a page. [llms.txt](/llms.txt) lists them.

## Rules

- **Only the app under development.** `input`, `uiautomator`, `monkey` and the script commands `tap`, `text`, `key` and `views` work in debuggable apps, which is what Gradle's `debug` build makes. In a released app they end with an error. That is on purpose and part of the source code. Do not look for a way around it. Tell your user instead.
- **One device per computer.** A second start on Linux ends with code 3. Use the device that is there. To run tests on many devices at once, use the official emulator or a test lab.
- **No botting, no mass account creation, no cheating.** Tinydroid must not be used for any of that.
- **No Google services and no root.** An app that needs Google Play Services finds none here. Test that part somewhere else.
- **License.** Free for personal use and for developers who work alone, also for apps that they sell. If your user works for a company, it needs a [paid license](https://github.com/zhinea/tinydroid#license). Say so before you download it.

## Start the device

Linux, in the folder of the program:

    ./tinydroid --serve 8080 --net --adb > tinydroid.log 2>&1 &

`--net` gives apps the network, `--adb` opens port 5555 for this computer, and `--serve` shows the screen at `http://localhost:8080`, where your user can watch. On Windows, start the program: the window opens, and adb is on.

Then connect, and name the device in every command. adb may also list it as `emulator-5554`, and without `-s` it would ask which one you mean:

    adb connect localhost:5555
    export ANDROID_SERIAL=localhost:5555
    adb shell getprop ro.build.version.release      # 11

With `ANDROID_SERIAL` set, the commands below need no `-s`.

## Build, install, open

    ./gradlew assembleDebug
    adb install -r app/build/outputs/apk/debug/app-debug.apk
    adb shell am start -W -n org.example.app/.MainActivity

- `adb install` prints `Success`, or `Failure` with the reason in brackets.
- `am start -W` waits until the app is on the screen. Look for `Status: ok`.
- If the app has native code, build it for `arm64-v8a`. Other processors end in `INSTALL_FAILED_NO_MATCHING_ABIS`.
- If you do not know the activity, ask:

      adb shell cmd package resolve-activity --brief org.example.app

## Read the log

    adb logcat -c                       # forget what was there
    adb logcat -d -t 200                # the last 200 lines, and end
    adb logcat -d '*:E'                 # errors only
    adb logcat -d -s AndroidRuntime:E   # why the app crashed
    adb logcat -d -b crash              # this, and crashes in native code

The log begins anew with each app. If an app crashes and the home screen comes back, its lines may be gone when you ask. Let a second process write them down from the beginning. It goes on over a change of apps:

    adb logcat > app.log &

## See what is on the screen

    adb exec-out screencap -p > screen.png
    adb exec-out uiautomator dump /dev/tty

The first makes a PNG with 720x1280 pixels unless `--size` said something else. The second prints the views as XML with `text`, `resource-id` and `bounds`. The middle of `bounds` is where to tap.

## Use the app

    adb shell input tap 360 640
    adb shell input text 'hello%sworld'         # %s is a space
    adb shell input keyevent BACK
    adb shell input swipe 360 1000 360 300 300

After each step, look at the views again instead of waiting for a fixed time.

## Run tests

    ./gradlew connectedDebugAndroidTest

or by hand, with the test installed beside the app and signed with the same key:

    adb shell pm list instrumentation
    adb shell am instrument -w -r org.example.app.test/androidx.test.runner.AndroidJUnitRunner

Gradle uses every device that adb lists, unless `ANDROID_SERIAL` names one. Without that, a Tinydroid that is there twice runs the tests twice.

## Reach a server on the computer

In the app, `10.0.2.2` is the computer, as in the official emulator. If the app asks for `localhost`:

    adb reverse tcp:3000 tcp:3000

## Files of the app

    adb shell run-as org.example.app ls files
    adb shell run-as org.example.app cat shared_prefs/settings.xml
    adb shell pm clear org.example.app          # as after a fresh installation

`run-as` works for debuggable apps.

## Without adb: one command

A script starts the device, does its work and ends. That is handy in a loop, because nothing is left running:

    ./tinydroid app-debug.apk --data /tmp/agent --no-stats --log 2 \
        --script "until MainActivity 20000; idle 5000; views; shot /tmp/a.png; mem"

The log of the app is part of what it prints. Code 0 means that the script came to its end, not that the app is fine: look for `Crash(` in the output too. No other Tinydroid may be running. [All commands](api.md#scripts).

## Stop

If you have started the device in the background, end that process and no other. If your user had it open already, leave it open.

## What you cannot test here

- Breakpoints: there is no debugger (JDWP).
- Camera, microphone, location, sensors, Bluetooth and NFC.
- Work in the background: jobs and alarms run only while their app is open.
- Anything with Google Play Services.

[All limitations](../../docs/usage.md#limitations)

## For your notes

A block for the `AGENTS.md` of an app project, if your user wants one:

    ## Running the app
    - Device: Tinydroid (Android 11, arm64-v8a). Start: ./tinydroid --serve 8080 --net --adb
    - Connect: adb connect localhost:5555, then ANDROID_SERIAL=localhost:5555
    - Install and open: adb install -r APK, then adb shell am start -W -n PACKAGE/.ACTIVITY
    - Log: adb logcat -d -t 200. Screen: adb exec-out screencap -p > screen.png
    - Only debuggable builds can be tapped and read. One device per computer.
    - The computer is 10.0.2.2 in the app.
    - Reference: https://github.com/zhinea/tinydroid/blob/main/docs/usage.md#developing-with-adb
