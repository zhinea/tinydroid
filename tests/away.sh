#!/bin/bash
# away.sh <tinydroid binary> <image>: apps that go away and come back: what they have kept, and what the system tells them about their end.
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; tail -${L:-6} $T/log | cut -c1-200; fi; }
mkdir -p $T/d/data/app; cp target/suite.apk $T/d/data/app/
# accounts that an app keeps by itself, from one life to the next
own() { $B --sys $I --data $T/d --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Logins%24Lasting;end' --script "wait 1500" > $T/log 2>&1; }
own; ok "nobody has signed in with the app" "grep -q 'accounts: 0$' $T/log"
own; ok "and then somebody has" "grep -q 'accounts: 1 Lasting There pass-w0rd \"é\" 77 t-1$' $T/log"
ok "nobody else can read them" "[ \$(stat -c %a $T/d/data/system/app-accounts) = 600 ]"
# the folder of an older version, which had other names: accounts, settings and the number of the device are the same. What only that version knew nobody says a word about, and nobody throws it away
(cd $T/d && mv data/system/app-accounts data/system/akun-aplikasi && rm -f data/system/seed data/system/prefs && printf %032d 7 > data/system/benih && printf 'google=1\ntoko=1\naman=1\n' > data/system/setelan && echo old > data/system/akun); own
ok "what an older version has left" "grep -q 'accounts: 1 Lasting There ' $T/log && ! grep -qiE 'google|shop' $T/log && [ \"\$(grep -xE 'google=1|toko=1|safe=1' $T/d/data/system/prefs | sort | xargs) \$(cat $T/d/data/system/akun $T/d/data/system/seed | xargs)\" = 'google=1 safe=1 toko=1 old $(printf %032d 7)' ]"
# an app that falls ends, even if what it fell with cannot be printed
$B --sys $I --data $T/e --log 4 --prop debug.fall=1 target/suite.apk --script "wait 6000; say still there" > $T/log 2>&1
ok "an app that falls ends" "grep -q '^exit 10' $T/log && ! grep -q 'still there' $T/log"
# somebody goes home and comes back: what an app has kept is there again, but for what cannot be read
$B --sys $I --data $T/f --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart%24Leftover;end' --app target/suite.apk --script "wait 1500; key 3; wait 1000; app id.tinydroid.suite; wait 1500" > $T/log 2>&1
ok "a page comes back with what can be read" "grep -q 'left: 5 false text \[1, two\] false false ends 13$' $T/log && ! grep -q '^ *[0-9.]* Crash' $T/log"
$B --sys $I --data $T/g --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart%24Bottom;end' --app target/suite.apk --script "wait 1500; key 3; wait 1000; app id.tinydroid.suite; wait 1500" > $T/log 2>&1
ok "and with it the page that is seen behind it" "[ \"\$(grep -oE '(below|above): .*' $T/log | paste -sd'|' -)\" = 'below: new|above: new|below: stopped|above: again|below: again' ]"
# an app that cannot live with what it has kept opens anew, once, and nobody is told that it has stopped
$B --sys $I --data $T/h --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart%24Fails;end' --app target/suite.apk --script "wait 1500; key 3; wait 1000; app id.tinydroid.suite; wait 3000; say still there" > $T/log 2>&1
ok "an app that falls when it is brought back opens anew" "[ \$(grep -c 'falls: again' $T/log) = 1 ] && [ \$(grep -c 'it opens anew' $T/log) = 1 ] && ! grep -q '^ *[0-9.]* Crash' $T/log && grep -q 'Open(\"/data/app/suite.apk\")' $T/log && grep -q 'still there' $T/log"
$B --sys $I --data $T/h --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart%24Fails;end' --app target/suite.apk --script "wait 1500" > $T/log2 2>&1
ok "and can ask why it ended" "grep -q 'falls: new ends$' $T/log && grep -q 'falls: again ends 13$' $T/log && grep -q 'falls: new ends 4 13$' $T/log2"
# a page without a place in the history does not come back. Whoever waits for it hears that when he is in front again, and if he ends because of it the page below is there
asks() { $B --sys $I --data $T/o --log 4 --open "/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart;S.way=$1;end" --app target/suite.apk --script "wait 1500; key 3; wait 1000; app id.tinydroid.suite; wait 1500; say Back; key 4; wait 1000" > $T/log 2>&1; ok "left without a place in the history: $1" "[ \"\$(grep -oE '(asks.* [0-9]|below: [^s]|above: |Back$).*' $T/log | paste -sd'|' -)\" = '$2' ]"; }
asks asks "asks 0|below: new|above: new|below: again|below: hears 0|asks 0 with state|Back"
asks asks,%20page "asks, page 0|below: new|above: new|Back|below: again|below: hears 0|asks, page 0 with state"
asks asks,%20glass "asks, glass 0|below: new|above: new|above: new|above: again|below: again|Back|below: hears 0|asks, glass 0 with state"
# an app that has all forgotten that it has stored ends with that, and begins the next time as if it had never been there
: > $T/log; for i in 1 2; do $B --sys $I --data $T/j --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Answers%24Forgets;end' --app target/suite.apk --script "until tinydroid.home 20000; until tinydroid.home 20000; say at home" >> $T/log 2>&1; done
ok "an app that forgets itself" "[ \$(grep -c 'forgets: new$' $T/log) = 2 ] && [ \$(grep -c 'forgets: ' $T/log) = 2 ] && [ \$(grep -c 'at home' $T/log) = 2 ] && [ ! -e $T/j/data/user/0/id.tinydroid.suite/files/note ]"
# a job whose time has not come when its app is left begins when the app is there again and its time has come, not before
: > $T/log; for i in "wait 1000; key 3; until tinydroid.home 20000" "wait 10000"; do $B --sys $I --data $T/m --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Answers%24Waits;end' --app target/suite.apk --script "$i" >> $T/log 2>&1; done
A=$(grep -oE 'waits: begins after [0-9]+' $T/log | tr -dc '0-9\n'); ok "a job outlasts its app" "[ \"\$(grep -oE 'waits: (new|still)' $T/log | xargs)\" = 'waits: new waits: still' ] && [ \"$A\" -ge 8000 ] && [ \"$A\" -lt 20000 ]"
# what an app says before it closes can be read on the next screen, for as long as it wanted: there is something dark, and then no more
dot() { python3 -I -c 'import struct, sys, zlib; d = open(sys.argv[1], "rb").read(); w, n = struct.unpack(">I", d[16:20])[0], struct.unpack(">I", d[33:37])[0]; print(sum(zlib.decompress(d[41:41 + n])[1070 * (w * 4 + 1) + 1 + 360 * 4:][:3]) // 256)' $1; }
$B --sys $I --data $T/k --log 4 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Restart%24Pamit;end' --app target/suite.apk --script "until tinydroid.home 9000; until tinydroid.home 9000; wait 300; shot $T/a.png; wait 4000; shot $T/b.png" > $T/log 2>&1
ok "the last words of an app" "[ \"\$(dot $T/a.png) \$(dot $T/b.png)\" = '0 2' ]"
# the name of an app on the home screen is in the language of the device, also if it came when that was another one
H=target/hello.apk; [ -f $H ] && [ -z "$(find tests/hello -newer $H -type f)" ] || bash tests/apk.sh tests/hello $H > /dev/null; mkdir -p $T/i/data/app; cp $H "$T/i/data/app/Hello World (1).APK"
name() { $B --sys $I --data $T/i --log 4 --locale $1 --script "until tinydroid.home 20000; wait 3000" >> $T/log 2>&1; sed -n 3p "$T/i/data/system/apps/data-app-Hello World (1).APK.txt"; }
ok "the home screen names an app in the language of the device" "[ \"\$(name en-US), \$(name id-ID), \$(name en-US)\" = 'Hello Tinydroid, Salam Tinydroid, Hello Tinydroid' ]"
$B --sys $I --data $T/i --log 4 --script "until tinydroid.home 20000; wait 500; app id.tinydroid.hello; until id.tinydroid.hello 20000" > $T/log 2>&1
ok "it opens, whatever its file is called" "grep -q 'Drawn(\"id.tinydroid.hello' $T/log"
# a newer file of an app takes the place of the one before. Who is on the way to that one at this moment gets to the app all the same
mkdir -p $T/n/data/app; for i in old new; do cp $H $T/n/data/app/$i.apk; $B --sys $I --data $T/n --log 4 --script "until tinydroid.home 20000; wait 3000" > $T/log 2>&1; done; ok "a newer file takes the place of the one before" "[ \"\$(ls $T/n/data/app)\" = new.apk ]"
$B --sys $I --data $T/n --log 4 --open /data/app/old.apk --script "until id.tinydroid 20000" > $T/log 2>&1; ok "and whoever wants that one gets to the app" "grep -q 'Drawn(\"id.tinydroid.hello' $T/log"
# a name on the command line without a file is a mistake. If the file goes later (here a link that leads nowhere), nobody looks for it again and again
timeout 20 $B --sys $I --data $T/l target/nowhere.apk --script "wait 500" > $T/log 2>&1; C=$?
ok "a file that is not there" "[ $C = 2 ] && grep -qx 'There is no file target/nowhere.apk.' $T/log && [ ! -e $T/l ]"
mkdir -p $T/l/data/app; ln -s nowhere.apk $T/l/data/app/gone.apk; $B --sys $I --data $T/l --log 4 --script "until tinydroid.home 20000; wait 1000" > $T/log 2>&1
ok "a file that has gone" "grep -q 'Drawn(\"id.tinydroid.home' $T/log && [ \$(grep -c 'cannot install' $T/log) -le 1 ]"
# what an app gives to one certain other app arrives there, although whoever could be asked for it has gone by then
sed 's/package="id.tinydroid.gives"/package="id.tinydroid.takes"/; s/authorities="id.tinydroid.gives/authorities="id.tinydroid.takes/' tests/gives/AndroidManifest.xml > $T/takes.xml; cp -r tests/gives $T/takes; mv $T/takes.xml $T/takes/AndroidManifest.xml; mkdir -p $T/p/data/app
bash tests/apk.sh tests/gives $T/p/data/app/gives.apk > $T/log 2>&1 && bash tests/apk.sh $T/takes $T/p/data/app/takes.apk > $T/log 2>&1; ok "two apps to give and to take" "[ -f $T/p/data/app/takes.apk ]"
$B --sys $I --data $T/p --log 4 --script "until tinydroid.home 20000; wait 2000" > $T/log 2>&1
gives() { $B --sys $I --data $T/p --log 4 --open "/data/app/gives.apk intent:#Intent;component=id.tinydroid.gives/.Gives;S.how=$1;end" --script "until Takes 8000; wait 500" > $T/log 2>&1; ok "given to one app: $1" "grep -q 'id.tinydroid.takes $2\.\s*$' $T/log"; }
gives package "stream: file one, clip: file one, text: words"
gives class "stream: file one, clip: file one"
gives several "stream: file one, stream: file two, clip: file one, clip: file two"
gives list "stream: file one, stream: file two, clip: file one, clip: file two"
gives address "stream: https://example.test/x, clip: https://example.test/x"
gives text "text: words"
gives view "data: file one"
gives own "data: file one"
gives clip "stream: file one, clip: file one"
gives open "data: file one"
gives both "data: geo:1,2, stream: file one, clip: file one"
gives place "data: geo:1,2"
# what is not a file, and what the other app may not read on a phone either, arrives as it is
gives row "data: unreadable row"
gives private "data: unreadable one"
# while a file is still being copied somebody goes back, turns the device, or goes home and comes back: it arrives once, or not at all
slow() { $B --sys $I --data $T/p --log 4 --open "/data/app/gives.apk intent:#Intent;component=id.tinydroid.gives/.Gives;S.how=slow;end" --script "wait 1000; $1; wait 4000; say done" > $T/log 2>&1; ok "given slowly, and then $1" "[ \$(grep -c 'id.tinydroid.takes stream: file slow' $T/log) = $2 ] && grep -q done $T/log"; }
slow "wait 1" 1; slow "key 4" 0; slow rotate 1; slow "key 3; wait 1000; app id.tinydroid.gives" 0
rm -rf $T; echo "$N ok, $F failed"; [ $F = 0 ]
