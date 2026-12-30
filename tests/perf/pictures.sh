#!/bin/bash
# pictures.sh [kind...]: how even a list of pictures moves while two threads decode them (tests/pictures): jpeg, large (photos of 12 megapixels, shown small), png,
# webp, mixed (all of them), save (they are written again, too). From outside: BIN, SYS, O (where logs and pictures go), Z (size), DPI, ARGS
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/pictures}; mkdir -p $O; A=target/pictures.apk
[ -f $A ] && [ -z "$(find tests/pictures tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/pictures $A > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
all=(jpeg large png webp mixed save); bad=0; D=target/pictures.data
# run <kind> <log>: and the most memory that it ever had
run() {
  timeout ${T:-90} $BIN $A --sys $SYS --data $D --no-adb --log 4 --size ${Z:-480x854} --dpi ${DPI:-213} $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.pictures/.Pictures;S.kind=$1;end" \
    --script "suite 60000; shot ${2%.log}.png; mem" > $2 2>&1 < /dev/null & local t=$! p m; sleep .3; p=$(pgrep -P $t)
  while m=$(grep -s VmHWM /proc/$p/status) && [ -n "$m" ]; do most=$m; sleep .1; done; most=$(echo $most | tr -dc 0-9); wait $t || bad=1
  grep -aq "Test: done" $2 || { echo "$2: did not end"; bad=1; }
}
# the pictures are made once and stay: the same ones for every program that is compared
[ -f $D/made ] || { rm -rf $D; run 9 $O/made.log; grep -a " Pictures: " $O/made.log; [ $bad = 0 ] && touch $D/made; }
for n in "${@:-${all[@]}}"; do
  k=-1; for i in "${!all[@]}"; do [ ${all[i]} = $n ] && k=$i; done; [ $k -ge 0 ] || { echo "$n: no such kind"; bad=1; continue; }
  run $k $O/$n.log
  grep -aE " Pictures: |FATAL|panicked" $O/$n.log | sed 's/^ *[0-9.]* . Pictures: //' | cut -c1-230; echo "memory at most $((most / 1024)) MB"
done
exit $bad
