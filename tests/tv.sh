#!/bin/bash
# tv.sh <tinydroid binary> <image>: a device that was started as a television (--tv), as an app sees it that has a page for phones and one for televisions, and one that only has the latter.
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; grep -aE ' tv: |unknown option|no launcher' $T/log | tail -8 | cut -c1-200; fi; }
sed 's/<activity android:name=".Phone">.*//; s/"Both"/"Only"/; s/package="id.tinydroid.tv"/package="id.tinydroid.only"/; s/android:name=".Tv"/android:name="id.tinydroid.tv.Tv"/' tests/tv/AndroidManifest.xml > $T/only.xml
cp -r tests/tv $T/only; mv $T/only.xml $T/only/AndroidManifest.xml
bash tests/apk.sh tests/tv $T/both.apk > $T/log 2>&1 && bash tests/apk.sh $T/only $T/only.apk >> $T/log 2>&1 || { cat $T/log; exit 1; }
mkdir -p $T/d/data/app; cp $T/both.apk $T/only.apk $T/d/data/app/
# the home screen looks into new apps; then one of them opens from there. The same folder each time: what is remembered about an app holds for both kinds of device
run() { local app=$1 s=$2; shift 2; $B --sys $I --data $T/d --log 4 --locale en-US "$@" --script "until tinydroid.home 20000; wait 1500; app $app; until $app 10000; wait 700; $s" > $T/log 2>&1; }
has() { grep -aq "tv: $1" $T/log; }
run id.tinydroid.tv ""
ok "without the option nothing is different" "has 'page: Phone mode 1 1 touch 3 keys 1 features 0011 '"
run id.tinydroid.tv "key 20; key 66; key 3; until tinydroid.home 5000" --tv
ok "a television has the page for it, a remote control, and 960 dp" "has 'page: Tv mode 4 4 touch 1 keys 2 features 1101 width 960'"
ok "the focus is there before a key is pressed, and follows the arrows" "[ \"\$(grep -aoE '(focus|pressed): .*' $T/log | tr -d '\r' | paste -sd'|')\" = 'focus: one|focus: two|pressed: two' ]"
run id.tinydroid.tv "" --tv --size 1280x720
ok "a smaller one shows as much" "has 'page: Tv mode 4 4 .* width 96[01]'"
run id.tinydroid.only "" --tv
ok "an app that is made for televisions only" "has 'page: Tv mode 4 4 '"
$B --sys $I --data $T/e --log 4 --locale en-US --tv $T/both.apk --script "until id.tinydroid.tv 20000; wait 500" > $T/log 2>&1
ok "a file that is opened directly" "has 'page: Tv mode 4 4 '"
run id.tinydroid.tv ""
ok "and afterwards it is a phone again, whatever was left open on the television" "has 'page: Phone mode 1 1 '"
rm -rf $T; echo "$N ok, $F failed"; [ $F = 0 ]
