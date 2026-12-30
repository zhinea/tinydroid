#!/bin/bash
# smooth.sh [what...]: how smooth lists are: work of the processor for each picture while they are flung, and for starting. The clock of the
# device goes only while it works (TINYDROID_CLOCK=work), so it is all the same what else this computer does, and waiting takes no time.
# The home screen and our own apps (tests/feed, tests/large), one line for each; with RUNS=3 the best of three. From outside: P (profile) or BIN, SYS (image),
# W (where the data lies: an app is started once before it is measured), O (logs), XARGS.
cd "$(dirname "$0")/../.."
BIN=${BIN:-target/${P:-release}/tinydroid}; SYS=${SYS:-image}; W=${W:-/tmp/smooth/d}; O=${O:-/tmp/smooth/out}; U=target/feed.apk; B=target/large.apk
mkdir -p $W $O
[ -f $U ] && [ -z "$(find tests/feed tests/apk.sh -newer $U -type f)" ] || bash tests/apk.sh tests/feed $U > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
[ $B -nt tests/large/make.py ] && [ $B -nt tests/apk.sh ] || { rm -rf target/large; python3 tests/large/make.py target/large && bash tests/apk.sh target/large $B; } > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
up="swipe 360 1000 360 300 120; wait 1500"; down="swipe 360 400 360 1100 120; wait 1500"
flings="$up; $up; $up; $up; $down; $down; $down"
# name | apk | what is opened in it
apps() { cat <<EOF
home||
cards|$U|id.tinydroid.feed/.Feed;S.scene=0
compose|$U|id.tinydroid.feed/.Feed;S.scene=1
feed|$U|id.tinydroid.feed/.Feed;S.scene=2
large|$B|id.tinydroid.large/.Large;S.area=12
area|$B|id.tinydroid.large/.Large;S.area=60
EOF
}
run() { # name, apk, what is opened, script
  local x=(); [ -z "$3" ] || x=(--open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=$3;end")
  TINYDROID_CLOCK=work timeout ${T:-300} $BIN $2 "${x[@]}" --sys $SYS --data $W/$1 --no-adb --log ${LOG:-5} $XARGS --script "$4" > $O/$1.log 2>&1 < /dev/null
}
PICK='s/.* jank [a-z0-9]*: \([0-9]*\) pictures, ms of work for each: mean \([0-9.]*\), half \([0-9.]*\), 95% \([0-9.]*\), worst \([0-9.]*\); drawing \([0-9.]*\); late \([0-9]*\);.*/\1 \2 \3 \4 \5 \6 \7/p; s/.* start: first picture after [0-9]* ms with \([0-9]*\) ms of work, quiet after [0-9]* ms with \([0-9]*\) .*/\1 \2/p; s/.* mem : rss [0-9]* KiB, pss [0-9]* KiB, private dirty \([0-9]*\) KiB.*/\1/p'
best() { awk -v n=$1 'NF >= 10 { if (!m || $4 < m) { m = $4; l = $0 } } END { split(l, v, " "); if (l == "") print n ": failed"; else printf "%-10s %8d | %6.2f %6.2f %6.2f %6.1f %6.2f %6d | %9d %9d | %5.1f\n", n, v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[1], v[2], v[10] / 1024 }'; }
printf '%-10s %8s | %6s %6s %6s %6s %6s %6s | %9s %9s | %5s\n' app pictures mean half 95% worst draw late first quiet MB
apps | while IFS='|' read -r n apk what; do
  [ $# -gt 0 ] && [[ " $* " != *" $n "* ]] && continue
  [ -f $W/$n/ready ] || { run $n "$apk" "$what" "wait 3000"; touch $W/$n/ready; }
  for r in $(seq 1 ${RUNS:-1}); do
    run $n "$apk" "$what" "start 20000; wait 500; jank on; $flings; jank off $n; mem"
    sed -n "$PICK" $O/$n.log | tr '\n' ' '; echo
  done | best $n
done
