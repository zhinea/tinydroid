#!/bin/bash
# suite.sh [more arguments for tinydroid]: run the tests that look at the runtime from inside of an app. DATA=<folder>: with that data, which stays
cd "$(dirname "$0")/.."
[ -f target/suite.apk ] && [ -z "$(find tests/suite tests/apk.sh -newer target/suite.apk -type f)" ] || bash tests/apk.sh tests/suite target/suite.apk > /dev/null || exit 1
D=$(mktemp -d); python3 -B tests/server.py > $D/port & S=$!
while [ ! -s $D/port ]; do sleep 0.05; done
# (the languages of this computer do not matter)
LC_ALL=C TINYDROID_RAM=64 timeout ${T:-300} target/${P:-debug}/tinydroid target/suite.apk --sys ${SYS:-image} --data ${DATA:-$D/root} --net --locale en-US --sim id ${TINYDROID_GC:+--prop debug.checked=1} $([ "$(uname)" != Darwin ] || echo --prop debug.high=1) --prop debug.port=$(cut -d" " -f1 $D/port) --prop debug.tls=$(cut -d" " -f2 $D/port) --prop debug.mutual=$(cut -d" " -f3 $D/port) --prop debug.expired=$(cut -d" " -f4 $D/port) --prop debug.sig=$(java -jar ${BT:-${TOOLS:-$HOME/tinydroid-tools}/android-15}/lib/apksigner.jar verify --print-certs target/suite.apk 2>/dev/null | sed -n 's/.*SHA-256 digest: //p') --log 4 "$@" --script "${SCRIPT:-suite ${MS:-240000}; shot $D/suite.png; mem}" > $D/log 2>&1
kill $S; grep -q "Suite: done" $D/log || [ -n "$SCRIPT" ] || echo " Suite: the end: FAILED, it did not get there" >> $D/log
awk '/Suite:|panick|Crash|paint: WRONG/ { n = 5; print substr($0, 1, 200); next } /^Caused/ { n = 5 } n > 0 { n--; print substr($0, 1, 160) }' $D/log; tail -1 $D/log
N=$(grep -c 'Suite: .*: ok' $D/log); F=$(grep -cE 'Suite: .*: FAILED|paint: WRONG' $D/log)
# web pages have an app and a script of their own, and an image that lacks the data of most languages (docs/building.md) has a test of its own; WEB=0 leaves both out
more() { "$@" > $D/more; sed '$d' $D/more; set -- $(tail -1 $D/more); N=$((N + ${1:-0})); F=$((F + ${3:-1})); }
[ "${WEB:-1}" = 0 ] || [ -n "$SCRIPT" ] || {
    more bash tests/web.sh; I=$(realpath ${SYS:-image}); rm -rf target/few; cp -alT $I target/few 2> /dev/null || cp -aT $I target/few; rm -f target/few/apex/com.android.i18n/etc/icu/world66l.dat
    more env SYS=target/few DATA= WEB=0 LOGTO=$D/few.log bash tests/suite.sh --locale de-DE --prop debug.only=few; rm -rf target/few
}
echo "$N ok, $F failed"; cp $D/log ${LOGTO:-/tmp/suite.log}; rm -rf $D; [ $F = 0 ]
