#!/bin/bash
# slow.sh [ms]: files that take 8 ms to open (or TINYDROID_SLOW), one new one after the other, from Java, java.nio, SQLite, native code, and from twelve threads at once
# (tests/slow): how long does the main thread wait for its turn? First with nobody who opens them on the side, as it was before host/src/ahead.rs, then with
# helpers. And no file may stay open. `ms`: how long each of the six goes on. From outside: BIN, SYS, O (logs), HANDS (which TINYDROID_HANDS), ARGS
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/slow}; mkdir -p $O; A=$O/slow.apk; W=${TINYDROID_SLOW:-8}; bad=0
[ -f $A ] && [ -z "$(find tests/slow tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/slow $A > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
for w in "$W!" "$W"; do
  D=$(mktemp -d); l=$O/slow${w//[0-9]}.log
  TINYDROID_SLOW=$w ${HANDS:+env TINYDROID_HANDS=$HANDS} timeout 120 $BIN $A --sys $SYS --data $D --no-adb --log 4 --size 480x854 $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.slow/.Slow;S.ms=${1:-3000};end" --script "suite 90000; wait 500; mem; wait 1000" > $l 2>&1 < /dev/null & p=$!
  # everything is over and done with: what is still open?
  until grep -aq " mem" $l 2>/dev/null || ! kill -0 $p 2>/dev/null; do sleep 0.1; done; k=$(pgrep -P $p tinydroid || echo $p); ls -l /proc/$k/fd 2>/dev/null | grep -E '/files/([0-9]+-|start)' > $O/open; left=$(wc -l < $O/open)
  wait $p; [ "$w" = "$W" ] && echo "== with helpers" || echo "== without"
  grep -a " slow: " $l | sed 's/.* slow: /   /' | grep -v done; echo "   still open: $left"; grep -aE "FATAL|panicked" $l | head -3
  [ $left = 0 ] && grep -aq "slow: done" $l && ! grep -aqE "FATAL|panicked|[1-9][0-9]* wrong" $l || { bad=1; echo "   FAILED"; }
  rm -rf $D
done
exit $bad
