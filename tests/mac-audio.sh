#!/bin/bash
# Check Android's mixer without opening a speaker. The same APK can be used in the desktop window.
set -eu
cd "$(dirname "$0")/.."
. tools/dev/env.sh
mkdir -p target
out=$(mktemp -d "$PWD/target/mac-audio.XXXXXXXX")
echo "$out"
xcrun clang -std=c11 -O2 -Wall -Wextra -Werror tests/mac-audio/queue.c -framework AudioToolbox -o "$out/queue"
"$out/queue"
bash tests/apk.sh tests/mac-audio "$out/pulse.apk"
"$BIN" --sys "$SYS" --data "$out/data" --offline --no-adb --log 3 "$out/pulse.apk" \
    --script "wav $out/pcm.wav; until Pulse 10000; wait 3000; wav" >"$out/run.log" 2>&1 || { tail -30 "$out/run.log"; exit 1; }
grep 'Pulse: played 96$' "$out/run.log"
grep 'Pulse: played 48000$' "$out/run.log"
python3 - "$out/pcm.wav" <<'PY'
import struct, sys, wave
with wave.open(sys.argv[1], 'rb') as w:
    assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (48000, 2, 2)
    frames = list(struct.iter_unpack('<hh', w.readframes(w.getnframes())))
# A mixer tick can include silence after the end of either track.
at = 0
for n in (96, 48000):
    for i in range(n):
        expected = (-8 if i & 16 else 8, 4 if i & 32 else -4)
        assert frames[at] == expected, (at, frames[at], expected)
        at += 1
    while at < len(frames) and frames[at] == (0, 0):
        at += 1
assert at == len(frames)
print('48096 stereo frames verified')
PY
