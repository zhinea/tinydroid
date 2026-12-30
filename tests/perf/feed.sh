#!/bin/bash
# feed.sh [scene...]: the work of the processor for each picture in an app that imitates the feed of a social app and the shimmer it shows while it loads
# (tests/feed): shimmer, compose, feed (is scrolled), spinner (a spinner above it), slow (its main thread needs 36 ms for each picture), photo (feed with
# big photos that nobody recycles), cold (35 MB of objects that are not used any more, and some that come and go), sleep, lock, pictures (the main thread sleeps
# 30 ms for each picture, waits as long for a lock, or decodes a big picture: the log has to say so), album (back to photos that were not on the screen for a while), touch (60 MB of objects at rest,
# a quarter of them new, and a finger that comes while all of them are collected: `finger`, how long until its picture is there), barn (40 MB of settings that are
# read once, and pages of a feed that are packed long before they go: how much garbage stays), index (an array with 150,000 elements, one of
# which changes with each picture: how long the small collections take, with so little memory that it is packed).
# One line for each: `jank`, and what the ledger says about slow pictures. From outside: BIN, SYS, O (where logs and pictures go), Z (size), DPI, MS (how long), ARGS
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/feed}; mkdir -p $O; A=$O/feed.apk
[ -f $A ] && [ -z "$(find tests/feed tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/feed $A > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
up="swipe 240 640 240 200 250; wait 700"; down="swipe 240 250 240 700 250; wait 700"; all=(shimmer compose feed spinner slow photo cold sleep lock pictures album touch barn index); D=$(mktemp -d); bad=0
for n in "${@:-${all[@]}}"; do
  k=-1; for i in "${!all[@]}"; do [ ${all[i]} = $n ] && k=$i; done; [ $k -ge 0 ] || { echo "$n: no such scene"; bad=1; continue; }
  s="wait ${MS:-3000}"; [ $n = feed ] && s="$up; $up; $up; $down; $up; $up"; more=
  # the log tells about slow pictures after ten seconds
  case $n in slow|sleep|lock|pictures) s="wait ${MS:-12000}";; esac
  # without a rest, in which the runtime would clean up; and how much memory that takes, and how long the collections
  [ $n = photo ] && { more="--trace gc"; s=; for i in {1..12}; do for j in 1 2 3 4 5; do s+="swipe 240 700 240 150 80; wait 60; "; done; s+="mem $i; "; done; s=${s%; }; }
  # ten photos with grain that the app keeps are packed while nothing happens, and it scrolls through them again
  [ $n = album ] && { s=; for i in {1..11}; do s+="swipe 240 700 240 200 400; wait 250; "; done; s+="wait 6000; jank off fresh; mem still; jank on; "; for i in 1 2 3 4; do s+="$down; "; done; s+="wait 5000; "; for i in 1 2 3 4; do s+="$up; "; done; s=${s%; }; }
  # (N fingers, the first F and the last U ms after the one that makes the garbage)
  [ $n = touch ] && more="--trace gc" s="wait 3000; finger ${N:-16} 100 400 380 400 ${F:-380} ${U:-700}; mem"
  # what the collector brings back of what was packed, and what it costs
  [ $n = cold ] && more="--trace gc" s="wait 12000; cold; mem; wait ${MS:-20000}; cold; mem"
  [ $n = barn ] && { more="--trace gc"; s="wait 15000; cold; "; for i in 0 1 2 3 4 5 6 7 8 9; do s+="mem barn; wait 3000; "; done; s+="cold; contents; gc; mem without garbage"; }
  [ $n = index ] && { more="--trace gc"; s="wait ${MS:-9000}"; more+=" --budget 16"; }
  TINYDROID_GC_COUNT=1 timeout ${T:-90} $BIN $A --sys $SYS --data $D --no-adb --log 4 --size ${Z:-480x854} --dpi ${DPI:-213} $ARGS $more --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.feed/.Feed;S.scene=$k;end" \
    --script "wait 2000; jank on; $s; jank off $n; shot $O/$n.png; mem" > $O/$n.log 2>&1 < /dev/null || bad=1
  echo "$n: $(grep -a " jank $n:" $O/$n.log | sed "s/.* jank $n: //" | cut -c1-230)"; grep -a "frames per second" $O/$n.log | head -2 | cut -c1-600; grep -a "late frames" $O/$n.log | head -${LATE:-1} | sed 's/^/  /' | cut -c1-1100; ! grep -aE "FATAL|panicked|paint: WRONG" $O/$n.log | cut -c1-600 | head -3 | grep . || bad=1
  [ $n = cold ] && { grep -ao 'packed [0-9]* KiB into.*held)\|scanned: [0-9]*' $O/$n.log | paste -sd' ' | sed 's/^/  /'; grep -a '^gc ' $O/$n.log | tail -5 | cut -c1-260 | sed 's/^/  /'; grep -a ' mem' $O/$n.log | tail -1 | cut -c1-300 | sed 's/^/  /'; }
  [ $n = barn ] && { grep -a 'barn.*pages' $O/$n.log | sed 's/.*pages/pages/'; ! grep -a 'BROKEN' $O/$n.log || bad=1; grep -ao 'packed [0-9]* KiB into.*held)\|scanned: [0-9]*\|looked: [0-9]*\|pain: [0-9]*' $O/$n.log | paste -sd' '; grep -a '^gc ' $O/$n.log | tail -5 | cut -c1-260; grep -a 'marking all' $O/$n.log | wc -l | sed 's/$/ thorough markings/'; grep -a ' mem barn:' $O/$n.log | sed 's/.*rss \([0-9]*\).*java heap \([0-9]*\).*/\1 \2/' | awk '{ r += $1; h += $2; if ($1 > m) m = $1; if ($2 > k) k = $2 } END { printf "rss: mean %.1f MiB, most %.1f; java heap: mean %.1f, most %.1f\n", r / NR / 1024, m / 1024, h / NR / 1024, k / 1024 }'; grep -a ' mem without' $O/$n.log | cut -c1-130; grep -a '^java' $O/$n.log; } | sed 's/^/  /'
  [ $n = index ] && { grep -ao 'index.*sum .*' $O/$n.log; grep -a ' gc: minor' $O/$n.log | awk '$1 > 4 { n++; t += $7; if ($7 > w) w = $7; p += $(NF - 2) } END { printf "after 4 s: %d small collections, %.2f ms on average, longest %.2f, %.0f pages opened by each\n", n, t / n, w, p / n }'; } | sed 's/^/  /'
  [ $n = touch ] && { grep -a ' finger ' $O/$n.log | cut -c1-400; grep -a '^gc ' $O/$n.log | tail -8 | cut -c1-260; grep -a ' mem' $O/$n.log | tail -1 | cut -c1-200; } | sed 's/^/  /'
  [ $n = album ] && grep -a " mem still" $O/$n.log | cut -c1-230 | sed 's/^/  /'
  [ $n = photo ] && awk '/ mem [0-9]+:/ { if ($5 > m) m = $5; s += $5; k++ } / gc: |gc #/ { f = /full gc/; for (i = 1; i < NF; i++) if ($(i + 1) == "ms,") { n[f]++; t[f] += $i; if ($i > w[f]) w[f] = $i } } END { printf "  rss: mean %.0f MiB, most %.0f; collections: %d small, %.1f ms, worst %.1f; %d full, %.1f ms, worst %.1f\n", s / k / 1024, m / 1024, n[0], t[0], w[0], n[1], t[1], w[1] }' $O/$n.log
done
rm -rf $D; exit $bad
