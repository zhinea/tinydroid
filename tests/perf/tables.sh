#!/bin/bash
# tables.sh [app.apk...]: what the tables about classes cost while an app is used, with what the starts before have learned (core/src/near.rs). Without a name: 50000
# classes of which 3000 are used often (tests/large/wide.py), whose list is scrolled; another one that is under development (android:debuggable) is used at random (tests/roam.sh). Each is started twice with
# the same data; for the second start: MB of tables, how much of that is in memory, questions for locked or packed pages a second and what lay there, work until
# the first picture, memory. From outside: BIN or P, SYS, O (logs), N (starts, 2)
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/tables}; mkdir -p $O; L=target/area.apk
[ $# -gt 0 ] || { [ $L -nt tests/large/wide.py ] && [ $L -nt tests/apk.sh ] || { rm -rf target/area; python3 tests/large/wide.py target/area && bash tests/apk.sh target/area $L; } > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }; set -- $L; }
s="swipe 360 1000 360 300 100; wait 300"; G=$s; for i in {1..19}; do G+="; $s"; done; bad=0
for a in "$@"; do n=$(basename "$a" .apk); D=$(mktemp -d); g=$G; [ "$a" = $L ] || g="roam 25 6 $n mute"
  for r in $(seq ${N:-2}); do MUTE=1 TINYDROID_WHO=$O/$n.who timeout ${T:-120} $BIN "$a" --sys $SYS --data $D --no-adb --log 3 --size 720x1280 --script "start 3000; $g; who on; jank on; $g; jank off g; tables; mem; who off" > $O/$n.$r.log 2>&1 < /dev/null || bad=1; done
  echo "$n: $(grep -aE "tables|used often|start:|jank g|mem :" $O/$n.$r.log | sed 's/^ *[0-9.]* //; s/^ *//' | cut -c1-${W:-260})"; python3 tools/dev/who.py $BIN $O/$n.who 0 12 | sed -n '1p; /what lies/,/innermost/p' | sed '$d' | cut -c1-120
  ! grep -aE "FATAL|panicked" $O/$n.$r.log | head -3 | grep . || bad=1; rm -rf $D
done; exit $bad
