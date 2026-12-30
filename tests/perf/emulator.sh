#!/bin/bash
# emulator.sh <app.apk> [package]: the memory of Android Studio's emulator with this app open, to compare it with Tinydroid (docs/usage.md#measurements).
# Needs KVM and the Android SDK (ANDROID_HOME, with cmdline-tools); downloads the emulator and the image, about 2 GB. IMAGE=google_apis|aosp_atd, REST=seconds until it is measured
set -e; A=$(realpath "$1"); I=${IMAGE:-google_apis}; W=${REST:-45}; N=tinydroid-compare-$I; T=$ANDROID_HOME/cmdline-tools/latest/bin; D=$ANDROID_HOME/platform-tools/adb
export ANDROID_AVD_HOME=${ANDROID_AVD_HOME:-$HOME/.android/avd}; mkdir -p "$ANDROID_AVD_HOME"
"$T/sdkmanager" emulator platform-tools build-tools\;35.0.0 "system-images;android-30;$I;x86_64" > /dev/null
P=${2:-$("$ANDROID_HOME/build-tools/35.0.0/aapt2" dump packagename "$A")}
echo no | "$T/avdmanager" create avd --force -n "$N" -k "system-images;android-30;$I;x86_64" -d pixel > /dev/null
"$ANDROID_HOME/emulator/emulator" -avd "$N" -no-window -no-audio -no-boot-anim -no-snapshot > /tmp/$N.log 2>&1 & E=$!
trap '"$D" emu kill > /dev/null 2>&1; wait $E; "$T/avdmanager" delete avd -n "$N" > /dev/null' EXIT
# what all processes of it have in memory, shared pages counted once (MB)
memory() { local s=0 p k; for p in $E $(pgrep -P $E); do k=$(awk '/^Pss:/ { print $2 }' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${k:-0})); done; echo "$1: $((s / 1024)) MB"; }
timeout 300 "$D" wait-for-device; until [ "$("$D" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do sleep 2; done
sleep $W; memory "$I, home screen"
"$D" install -r "$A" > /dev/null; "$D" shell monkey -p "$P" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep $W; memory "$I, $P open"
