#!/bin/bash
# A real Android 11 linker, JNI calls and two visits to the app, on one headless device.
set -eu
cd "$(dirname "$0")/.."
. tools/dev/env.sh
NDK_BIN=$(ls -d "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME}"/toolchains/llvm/prebuilt/darwin-*/bin 2>/dev/null | head -1)
export PATH="${NDK_BIN:?Android NDK darwin toolchain not found}:$PATH"
command -v clang >/dev/null && command -v ld.lld >/dev/null || { echo "Android NDK tools not found" >&2; exit 1; }
[ -f "$SYS/system/framework/tinydroid.dex" ] || { echo "Build the image and Java services first" >&2; exit 1; }
mkdir -p target
out=$(mktemp -d "$PWD/target/mac-jni.XXXXXXXX")
echo "$out"
bash tests/apk.sh tests/mac-jni "$out/pages.apk"
unzip -Z1 "$out/pages.apk" | grep -qx 'lib/arm64-v8a/libpages.so'
app=id.tinydroid.pages
commands="until Home 10000; app $app; until Pages 10000; idle 1500; views; shot $out/app.png; key 3; until Home 10000; idle 1500; shot $out/home.png; app $app; until Pages 10000; idle 1500; views; mem"
"$BIN" --sys "$SYS" --data "$out/data" --offline --no-adb --log 3 --app "$out/pages.apk" --script "$commands" > "$out/run.log" 2>&1 || { tail -30 "$out/run.log"; exit 1; }
grep -E 'Drawn\(|Pages: JNI|Android 11 JNI|mem :' "$out/run.log"
! grep -qE ' E (native|fw|AndroidRuntime):|Crash\(' "$out/run.log" || exit 1
[ "$(grep -c 'Pages: JNI result verified' "$out/run.log")" -ge 2 ]
[ "$(grep -c 'Android 11 JNI result=42' "$out/run.log")" -ge 2 ]
awk '/Drawn\("id.tinydroid.home\// && (s == 0 || s == 2) { s++ }
     /Drawn\("id.tinydroid.pages\// && (s == 1 || s == 3) { s++ }
     END { exit s != 4 }' "$out/run.log"

# The linker reads the ZIP directory with a read-only shared mapping.
cp -R tests/mac-jni "$out/inside"
sed 's/<application /<application android:extractNativeLibs="false" /' tests/mac-jni/AndroidManifest.xml > "$out/inside/AndroidManifest.xml"
bash tests/apk.sh "$out/inside" "$out/inside.apk"
"$BIN" --sys "$SYS" --data "$out/other" --offline --no-adb --log 3 "$out/inside.apk" --script 'until Pages 10000; idle 1500; views' > "$out/inside.log" 2>&1 || { tail -30 "$out/inside.log"; exit 1; }
grep -F 'base.apk!/lib/arm64-v8a/libpages.so' "$out/inside.log"
grep -F 'Android 11 JNI result=42' "$out/inside.log"
! grep -qE ' E (native|fw|AndroidRuntime):|Crash\(' "$out/inside.log" || exit 1
