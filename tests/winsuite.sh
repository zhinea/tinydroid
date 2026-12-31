#!/bin/bash
# winsuite.sh [more arguments for tinydroid]: tests/suite with the Windows program under Wine (apt-get install wine64 wine; tools/dev/winimage.sh; docs/building.md).
# TINYDROID_STRICT=1: files as they are with a virus scanner around: busy at first, what is mapped can be neither deleted nor cut off, folders with open files keep
# their names. (Without Segoe UI Emoji, which Wine has not, "where text may be cut" fails.) TINYDROID_SLOW=3: to open a file for the first time takes so many ms. ONLY=<word,word>: tests with these in their names. It takes ten times as long as on Linux.
cd "$(dirname "$0")/.."; . tools/dev/env.sh
[ -f target/suite.apk ] && [ -z "$(find tests/suite tests/apk.sh -newer target/suite.apk -type f)" ] || bash tests/apk.sh tests/suite target/suite.apk > /dev/null || exit 1
D=$(mktemp -d); python3 -B tests/server.py > $D/port & S=$!; while [ ! -s $D/port ]; do sleep 0.05; done
export TINYDROID_RAM=64
T=${T:-600} bash tools/dev/win.sh $D/root "$PWD/target/suite.apk" --net --sim id --prop debug.port=$(cut -d" " -f1 $D/port) --prop debug.tls=$(cut -d" " -f2 $D/port) --prop debug.mutual=$(cut -d" " -f3 $D/port) --prop debug.expired=$(cut -d" " -f4 $D/port) --prop debug.sig=$(java -jar ${BT:-$TOOLS/android-15}/lib/apksigner.jar verify --print-certs target/suite.apk 2>/dev/null | sed -n 's/.*SHA-256 digest: //p') ${ONLY:+--prop debug.only="$ONLY"} --log 4 "$@" --script "suite ${MS:-590000}; mem" > $D/log 2>&1
kill $S; grep -aq "Suite: done" $D/log || echo " Suite: the end: FAILED, it did not get there" >> $D/log
grep -a -A4 "Suite: .*: FAILED\|^crash" $D/log | cut -c1-200; b=$(grep -ac 'Suite: .*: FAILED' $D/log)
echo "$(grep -ac 'Suite: .*: ok' $D/log) ok, $b failed"; cp $D/log ${LOGTO:-/tmp/winsuite.log}; rm -rf $D; [ $b = 0 ]
