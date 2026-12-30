#!/bin/bash
# garbage.sh [class...]: how long the collector stops everything (tests/garbage): S5 S15 S30 keep so many MB alive and change them as fast as it goes, B30 does it for
# a picture every 16 ms, T30 beside a thread that makes 200 MB more, P20 makes one text of 20 MB out of the other. A line for each: the shortest run of N (3), with its number of collections, their time and the longest; the sums must be the same.
# From outside: BIN, P, SYS, O (logs), TINYDROID_GC and TINYDROID_STEPS (marking in steps all the time, and a check at each end)
cd "$(dirname "$0")/../.."; . tools/dev/env.sh; [ -n "$P" ] && BIN=target/$P/tinydroid; O=${O:-target/garbage}; mkdir -p $O; J=tests/garbage/Main.java
[ $O/classes.dex -nt $J ] || { rm -rf $O/c; mkdir -p $O/c; javac -J-Xshare:auto -nowarn --release 8 -Xlint:none -g -d $O/c $J && java -cp $TOOLS/android-15/lib/d8.jar com.android.tools.r8.D8 --min-api 23 --lib $TOOLS/android-11/android.jar --output $O $(find $O/c -name '*.class') || exit 2; }
bad=0
for c in "${@:-S5 S15 S30 B30 T30 P20}"; do for c in $c; do
    best=; sums=
    for i in $(seq ${N:-3}); do
        l=$O/$c.$i.log; d=$(mktemp -d); TINYDROID_GC_COUNT=1 timeout ${T:-300} $BIN --sys $SYS --data $d --raw "L$c;" $O/classes.dex > $l 2>&1 || { echo "$c: exit $?: $(grep -m1 panicked -A1 $l | tail -1)"; bad=1; }; rm -rf $d
        t=$(sed -n 's/.*changed \([0-9]*\) ms.*/\1/p' $l); sums="$sums $(sed -n 's/.*sum //p' $l)"
        [ -n "$t" ] && { [ -z "$best" ] || [ $t -lt ${best% *} ]; } && best="$t $l"
    done
    [ $(echo $sums | tr ' ' '\n' | sort -u | wc -l) = 1 ] || { echo "$c: the sums differ: $sums"; bad=1; }
    [ -n "$best" ] && { sed -n "s/.*GARBAGE/$c:/p" ${best#* }; sed -n 's/^gc/   /p' ${best#* }; }
done; done; exit $bad
