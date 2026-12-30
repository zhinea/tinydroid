#!/bin/bash
# warm.sh [app...]: how much worse the first touch after a start is than the later ones: the work for each picture in the first, the second and the tenth fling, and what
# the translator of Java did in each. The app is started RUNS times (2) with the same data: what one start learns helps the next. The clock is that of smooth.sh.
# large and area are made by tests/large/make.py: a lot of Java for each row, that of 12 kinds and of 60, which is more than there is room for.
# From outside: P or BIN, SYS, W (prepared data; an app is taken through its first pages once), O (logs)
cd "$(dirname "$0")/../.."
BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; W=${W:-/tmp/warm/d}; O=${O:-/tmp/warm/out}; U=target/feed.apk; mkdir -p $W $O
B=target/large.apk
[ $B -nt tests/large/make.py ] && [ $B -nt tests/apk.sh ] || { rm -rf target/large; python3 tests/large/make.py target/large && bash tests/apk.sh target/large $B; } > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
[ -f $U ] && [ -z "$(find tests/feed tests/apk.sh -newer $U -type f)" ] || bash tests/apk.sh tests/feed $U > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
up="swipe 360 1000 360 300 120; wait 1500"; down="swipe 360 400 360 1100 120; wait 1500"
# name | apk | the first time | where the list is | two flings
apps() { cat <<END
feed|$U|wait 3000|wait 500|$up|$down|id.tinydroid.feed/.Feed;S.scene=2
large|$B|wait 3000|wait 500|$up|$down|id.tinydroid.large/.Large;S.area=12
area|$B|wait 3000|wait 500|$up|$down|id.tinydroid.large/.Large;S.area=60
END
}
one() { # name, apk, the first time, where the list is, a fling, the fling back, what is opened
  local n=$1 d=$W/$1 x=() r g; [ -n "$7" ] && x=(--open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=$7;end")
  m() { TINYDROID_CLOCK=work timeout ${T:-120} $BIN $2 "${x[@]}" --sys $SYS --data $d --log ${LOG:-5} --no-adb --script "$1" > $3 2>&1 < /dev/null; }
  [ -f $d/ready ] || { m "$3" $2 $O/$n.0.log; touch $d/ready; }
  g="jank on; $5; jank off f1; jit; jank on; $6; jank off f2; jit; $5; $6; $5; $6; $5; $6; $5; jit; jank on; $6; jank off f10; jit"
  for r in $(seq 1 ${RUNS:-2}); do
    m "start 20000; $4; jit; $g; mem; wait 6000; mem" $2 $O/$n.$r.log
    python3 - $n $r $O/$n.$r.log <<'END'
import re, sys
n, r, f = sys.argv[1:]
t = open(f, errors="replace").read()
j = [(int(a or 0), int(b or 0), int(c or 0)) for a, b, c in re.findall(r"java: (?:only|(\d+) methods translated, .*? in (\d+) ms \(.*?, (\d+) flushes)", t)]
k = {a: (int(b), float(c), float(d), float(e), float(g)) for a, b, c, d, e, g in re.findall(r"jank (f\d+): (\d+) pictures, ms of work for each: mean ([\d.]+), half [\d.]+, 95% ([\d.]+), worst ([\d.]+);.*?together (\d+) ms", t)}
s = re.search(r"start: first picture after \d+ ms with (\d+) ms of work, quiet after \d+ ms with (\d+)", t)
m = re.findall(r" mem : rss \d+ KiB, pss \d+ KiB, private dirty (\d+) KiB", t)
if len(k) < 3 or len(j) < 5: print(f"{n:9} {r}: failed, see {f}"); sys.exit()
d = [(b[0] - a[0], b[1] - a[1]) for a, b in ((j[0], j[1]), (j[1], j[2]), (j[3], j[4]))]
print(f"{n:9} {r}: start {s and s[1]}/{s and s[2]} ms |" + " |".join(f" {q}: {k[q][4]:4.0f} ms, {k[q][1]:5.2f} each, 95% {k[q][2]:5.1f}, worst {k[q][3]:5.1f}, +{x[0]} in {x[1]} ms" for q, x in zip(("f1", "f2", "f10"), d)) + f" | {j[4][0]} methods, {j[4][1]} ms, {j[4][2]} flushes | " + " ".join(f"{int(x)/1024:.1f}" for x in m) + " MB")
END
  done
}
while IFS='|' read -r a b c d e f h; do
  [ $# -gt 0 ] && [[ " $* " != *" $a "* ]] && continue
  [ -f "$b" ] || { echo "$a: no $b"; continue; }
  one "$a" "$b" "$c" "$d" "$e" "$f" "$h"
done < <(apps)
