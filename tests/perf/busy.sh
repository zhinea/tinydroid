#!/bin/bash
# busy.sh [scene...]: how long the main thread waits beside threads that are always busy (tests/busy), and how far those get. Scenes: quiet (main alone: what this
# computer itself does), plain (4 ms of work for each beat beside ten threads), photo (one of the ten decodes a big picture again and again), full (main has 20 ms
# of work for each beat: the others still need something). Scenes for core/src/hands.rs, at so many pictures a second (tests/busy/jni): burst30, burst60 (a list
# is scrolled while native threads work in short bursts), outside30 (the packets come from a server outside of the app), wait30 (main waits for one of the native threads
# in each picture). From outside: HANDS (which TINYDROID_HANDS), EXTRA ("S.work=13;": more for
# the main thread), BIN, SYS, O (logs), S (seconds), ARGS
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/busy}; mkdir -p $O; A=${APK:-target/busy.apk}; S=${S:-12}
[ -f $A ] && [ -z "$(find tests/busy tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/busy $A > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
one() {
  local n=$1 x D=$(mktemp -d); case $n in quiet) x="S.quiet=1";; plain) x="S.work=4";; photo) x="S.photo=1";; full) x="S.work=20";; *) echo "$n: no such scene" > $O/$n.txt; return;; esac
  timeout $((S + 60)) $BIN $A --sys $SYS --data $D --no-adb --log 4 --size 480x854 $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.busy/.Busy;$x;S.seconds=$S;end" --script "suite $((S * 1000 + 45000)); mem" > $O/$n.log 2>&1 < /dev/null
  { echo "== $n"; grep -a " busy: " $O/$n.log | sed 's/.* busy: /   /' | grep -v done | cut -c1-420; grep -aE "held up in|frames per second,|FATAL|panicked" $O/$n.log | head -4 | cut -c1-900; grep -aq "busy: done" $O/$n.log || { echo "   not finished:"; tail -5 $O/$n.log | cut -c1-300; }; } > $O/$n.txt; rm -rf $D
}
# processor time (ms) and memory of a process while the app measures
burst() {
  local n=$1 x=$EXTRA D=$(mktemp -d) f=${1//[a-z]} l=$O/$1.log port= q= p k m=0 s=0 c=0 r t0 t1; rm -f $l
  [[ $n = wait* ]] && x="S.wait=1;$x"
  [[ $n = outside* ]] && { rm -f $D/port; python3 -c '
import socket, struct, sys, time
l = socket.create_server(("127.0.0.1", 0)); open(sys.argv[1] + "~", "w").write(str(l.getsockname()[1])); import os; os.rename(sys.argv[1] + "~", sys.argv[1]); l.settimeout(60); s, _ = l.accept(); s.setsockopt(6, 1, 1); n = time.monotonic()
while True:
    n += 5 / 450; time.sleep(max(0, n - time.monotonic())); t = struct.pack("<q", time.clock_gettime_ns(time.CLOCK_MONOTONIC))
    try: s.sendall((t + bytes(4088)) * 5)
    except OSError: break
' $D/port & q=$!; until [ -f $D/port ]; do sleep 0.05; done; port="S.port=$(cat $D/port);"; rm $D/port; }
  env ${HANDS:+TINYDROID_HANDS=$HANDS} timeout $((S + 60)) $BIN $A --sys $SYS --data $D --no-adb --log 4 --size 480x854 --fps $f ${port:+--net} $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.busy/.Burst;${port}${x}S.seconds=$S;end" --script "suite $((S * 1000 + 45000)); jit; mem" > $l 2>&1 < /dev/null & p=$!
  until grep -aq "busy: start" $l 2> /dev/null || ! kill -0 $p 2> /dev/null; do sleep 0.05; done; k=$(pgrep -P $p | head -1); k=${k:-$p}; t0=$(awk '{ print $14 + $15 }' /proc/$k/stat 2> /dev/null)
  until grep -aq "busy: enough" $l || ! kill -0 $p 2> /dev/null; do t1=$(awk '{ print $14 + $15 }' /proc/$k/stat 2> /dev/null); r=$(awk '/VmRSS/ { print $2 }' /proc/$k/status 2> /dev/null); r=${r:-0}; s=$((s + r)) c=$((c + 1)); [ $r -gt $m ] && m=$r; sleep 0.1; done; wait $p; [ -n "$q" ] && { kill $q; wait $q; } 2> /dev/null
  { echo "== $n${HANDS:+, TINYDROID_HANDS=$HANDS}"; grep -a " busy: " $l | sed 's/.* busy: /   /' | grep -v "done\|start\|enough" | cut -c1-420; echo "   processor $(((t1 - t0) * 100 / S / $(getconf CLK_TCK)))% of one core; rss $((s / (c + !c) / 1024)) MB on average, at most $((m / 1024))"; grep -a "hands came" $l | cut -c1-300; [ -n "$MORE" ] && grep -a "frames per second,\|late frames" $l | head -3 | cut -c1-900; grep -aE "FATAL|panicked|failed" $l | head -4 | cut -c1-600; grep -aq "busy: done" $l || { echo "   not finished:"; tail -5 $l | cut -c1-300; }; } > $O/$n.txt; rm -rf $D
}
set -- "${@:-quiet}" $([ $# = 0 ] && echo plain photo full burst30 burst60 wait30 wait60); for n; do if [[ $n =~ ^(burst|outside|wait)[0-9]+$ ]]; then burst $n; else one $n; fi; done
for n; do cat $O/$n.txt; done; ! grep -q "no such\|not finished\|FATAL\|panicked" $(for n; do echo $O/$n.txt; done)
