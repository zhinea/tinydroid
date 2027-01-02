#!/bin/bash
# queries.sh <tinydroid binary> <image>: which other apps an app sees, by the <queries> of its manifest, and which of their activities it finds and opens by an intent. Small apps ask (tests/queries), others are asked for, and one of those comes, changes and goes meanwhile. ADB=<client>
B=$(realpath "$1"); I=$(realpath "$2"); ADB=${ADB:-${TOOLS:-$HOME/tinydroid-tools}/platform-tools/adb}; cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0; J=0; P=${PORT:-6400}
export ANDROID_ADB_SERVER_PORT=${ANDROID_ADB_SERVER_PORT:-15038} HOME=$T/home ANDROID_ADB_LOG_PATH=$T/adb.log TOOLS=${TOOLS:-$HOME/tinydroid-tools}; mkdir -p $HOME $T/d/data/app
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; grep -aE 'queries: |not read|FATAL|panicked' $T/log | grep -a "$W1" | tail -${L:-4} | cut -c1-600; fi; }
# apk <package> <target> <version> <what stands beside the application> <what stands in it>
apk() { local d=$T/$1-$3 m; cp -r tests/queries $d; m=$(<$d/AndroidManifest.xml)
  m=${m/id.tinydroid.queries\"/$1\"}; m=${m/targetSdkVersion=\"30/targetSdkVersion=\"$2}; m=${m/versionCode=\"1/versionCode=\"$3}; m=${m/<!-- queries.sh*for here -->/"$4"}; echo "${m/<!-- and here*others -->/"$5"}" > $d/AndroidManifest.xml
  # (six at a time)
  bash tests/apk.sh $d $T/$1-$3.apk > $d.log 2>&1 & J=$((J + 1)); [ $((J % 6)) != 0 ] || wait; }
built() { wait; local d; for d in $T/id.*[0-9]; do [ -f $d.apk ] || { cat $d.log; exit 1; }; done; }
A='android:name="android.intent.action.' a='android:name="id.tinydroid.'
part() { echo "<$1 android:name=\"$2\" $3>${4:+<intent-filter>$4</intent-filter>}</$1>"; }
opens="$(part activity x.Opens 'android:exported="true"' "<action ${A}VIEW\" /><category android:name=\"android.intent.category.DEFAULT\" /><category android:name=\"android.intent.category.BROWSABLE\" /><data android:scheme=\"tiny\" android:host=\"droid\" android:pathPrefix=\"/in\" />")"
wide="$(part activity x.Wide 'android:exported="true"' "<action ${A}VIEW\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:scheme=\"wide\" />")"
other() { apk id.tinydroid.other.$1 30 ${3:-1} "" "$2"; }
apk id.tinydroid.other.plain 30 1 '<uses-feature android:name="id.tinydroid.plugin" />' '<meta-data android:name="id.tinydroid.plugin.name" android:value="demo" />'
other opens "$opens$wide$(part activity x.Takes 'android:exported="true"' "<action ${A}SEND\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:mimeType=\"image/png\" />")"
other holds "$(part provider x.Holds 'android:exported="true" android:authorities="tiny.first;tiny.second"')$(part service x.Works 'android:exported="true"' "<action ${a}WORK\" />")$(part service x.Off 'android:exported="true" android:enabled="false"' "<action ${a}OFF\" />")$(part receiver x.Hears 'android:exported="true"' "<action ${A}BOOT_COMPLETED\" /><action ${a}NEWS\" />")$(part provider x.Files 'android:exported="true" android:authorities="tiny.files"' "<action ${a}FILES\" />")"
other hides "$(part provider x.Holds 'android:exported="false" android:authorities="tiny.hidden"')$(part service x.Works 'android:exported="false"' "<action ${a}HIDDEN\" />")"
other late "$wide" 1
# (two that open something. What stands in x. is only looked for. That one of them wants to come first does not count: only the system may say so)
views() { echo "<action ${A}VIEW\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:scheme=\"$1\" ${2:+android:host=\"$2\" }/>"; }
O='id.tinydroid.queries.Opens' E='android:exported="true"' X='</intent-filter><intent-filter>'
other first "$(part activity $O "$E" "$(views https example.test)</intent-filter><intent-filter android:priority=\"100\">$(views both)")$(part activity x.Secret 'android:exported="false"' "$(views secret)")$(part activity x.Off "$E android:enabled=\"false\"" "$(views off)")$(part activity x.Shy "$E" "<action ${A}VIEW\" /><data android:scheme=\"shy\" />")$(part activity x.Takes "$E" "<action ${A}SEND\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:mimeType=\"text/plain\" />")"
other second "$(part activity $O "$E" "$(views both)$X$(views only)$X<action ${A}MAIN\" /><category android:name=\"android.intent.category.DEFAULT\" /><category android:name=\"android.intent.category.APP_EMAIL\" />")"
other late "$(part activity $O "$E" "$(views late)")" 2
# asks <name> <expected> <what stands in <queries>> [target] [more beside it]: once here, looked at below
S="until tinydroid.home 20000; wait 2500" W=()
asks() { apk id.tinydroid.ask.$1 ${4:-30} 1 "${3:+<queries>$3</queries>}$5"; S+="; app id.tinydroid.ask.$1; until id.tinydroid.ask.$1 15000; wait 100"; W+=("$1|$2"); }
all="plain:1<holds opens:1<store holds:1 hides:1"
i() { echo "<intent>$1</intent>"; }
asks named "plain:1 hides:1" '<package android:name="id.tinydroid.other.plain" /><package android:name="id.tinydroid.other.hides" />'
asks none ""
asks finds "" '<package android:name="id.tinydroid.other.first" /><package android:name="id.tinydroid.other.second" />'
asks half "" '<package android:name="id.tinydroid.other.second" />'
asks every "$all" "" 30 '<uses-permission android:name="android.permission.QUERY_ALL_PACKAGES" />'
asks old "$all" "" 29
asks view "opens:1" "$(i "<action ${A}VIEW\" /><data android:scheme=\"wide\" />")"
# (whoever takes one host only is not found by somebody who names none)
asks nohost "" "$(i "<action ${A}VIEW\" /><data android:scheme=\"tiny\" />")"
asks host "opens:1" "$(i "<action ${A}VIEW\" /><category android:name=\"android.intent.category.BROWSABLE\" /><data android:scheme=\"tiny\" android:host=\"droid\" />")"
asks any "opens:1" "$(i "<action android:name=\"*\" /><data android:scheme=\"tiny\" android:host=\"*\" />")"
asks type "opens:1" "$(i "<action ${A}SEND\" /><data android:mimeType=\"image/*\" />")"
asks near "" "$(i "<action ${A}VIEW\" /><data android:scheme=\"tinier\" />")$(i "<action ${A}VIEW\" /><data android:scheme=\"tiny\" android:host=\"other\" />")$(i "<action ${A}SEND\" /><data android:mimeType=\"text/plain\" />")$(i "<action ${A}VIEW\" /><category android:name=\"android.intent.category.APP_MAPS\" /><data android:scheme=\"tiny\" />")$(i "<action ${A}VIEW\" />")"
asks service "holds:1" "$(i "<action ${a}WORK\" />")"
asks off "holds:1" "$(i "<action ${a}OFF\" />")"
asks receiver "holds:1" "$(i "<action ${a}NEWS\" />")"
asks files "holds:1" "$(i "<action ${a}FILES\" />")"
asks system "" "$(i "<action ${A}BOOT_COMPLETED\" />")"
asks hidden "" "$(i "<action ${a}HIDDEN\" />")<provider android:authorities=\"tiny.hidden\" />"
asks provider "holds:1" '<provider android:authorities="tiny.nobody;tiny.second" />'
asks notprovider "" '<provider android:authorities="tiny.first.more" /><provider android:authorities="tiny" />'
asks tests "opens:1" "" 30 '<instrumentation android:name="id.tinydroid.queries.Tests" android:targetPackage="id.tinydroid.other.opens" />'
asks main "$all" "$(i "<action ${A}MAIN\" />")"
# who brought it is seen, and not the other way round. Who brought another one is said only if he is seen, too
mkdir -p $T/d/data/system/apps; from() { printf %s $2 > $T/d/data/system/apps/data-app-$1-1.apk.from; }
asks brought "opens:1"; from id.tinydroid.ask.brought id.tinydroid.other.opens
asks store ""; from id.tinydroid.other.opens id.tinydroid.ask.store; from id.tinydroid.other.plain id.tinydroid.other.holds
# what is odd: nothing, itself, who is not there, two of them, and hundreds
asks empty "" " "
asks self "" '<package android:name="id.tinydroid.ask.self" /><package android:name="org.example.nobody" />'
asks twice "plain:1<holds holds:1" '<package android:name="id.tinydroid.other.plain" /></queries><queries><provider android:authorities="tiny.first" />'
asks many "opens:1 hides:1" "$(for k in {1..300}; do echo "<package android:name=\"org.example.a$k\" /><provider android:authorities=\"org.example.a$k\" />$(i "<action android:name=\"org.example.a$k\" />")"; done)<package android:name=\"id.tinydroid.other.hides\" />$(i "<action ${A}VIEW\" /><data android:scheme=\"wide\" />")"
# a manifest that no phone would install asks for nothing
asks wrong "" "<package android:name=\"id.tinydroid.other.plain\" />$(i "<action ${A}VIEW\" /><action ${A}SEND\" />")"
apk id.tinydroid.ask.own 30 1 "" "$(part activity $O "$E" "$(views https example.test)")"
apk id.tinydroid.ask.late 30 1 '<queries><package android:name="id.tinydroid.other.late" /></queries>'
built; cp $T/*.apk $T/d/data/app/; rm $T/d/data/app/id.tinydroid.other.late-*
timeout ${LIMIT:-400} $B --sys $I --data $T/d --log 4 --locale en-US --script "$S" > $T/log 2>&1
said() { grep -aoE "queries: $1 .*" $T/log | tr -d '\r' | sed "s/^queries: $1 //" | grep -v '^knows'; }
for w in "${W[@]}"; do W1="${w%%|*} "; ok "${w%%|*}: [${w#*|}]" '[ "$(said ${w%%|*})" = "sees [${w#*|}]" ]'; done
W1=knows; ok "how big an app is only those know that see it" "! grep -aq 'queries: .* knows how big' $T/log"
W1=; ok "nobody falls" "! grep -aqE 'FATAL|panicked|^ *[0-9.]* Crash' $T/log"
# one that comes, becomes another version and goes, while the app that asks is there
a() { timeout 40 $ADB -s localhost:$P "$@" 2>&1; }
cp $T/log $T/first; $B --sys $I --data $T/d --adb $P --log 4 --locale en-US --script "wait 600000" > $T/log 2>&1 & M=$!
for k in $(seq 100); do $ADB connect localhost:$P 2> /dev/null | grep -q "connected to" && break; sleep 0.2; done
# (each answer is waited for: how many there are by then)
again() { local n=$(said $1 | grep -c sees); a shell am start -n id.tinydroid.ask.$1/id.tinydroid.queries.Queries > /dev/null; for k in $(seq 60); do [ $(said $1 | grep -c sees) -gt $n ] && break; sleep 0.2; done; sleep 0.5; }
comes() { again $1; a install $T/id.tinydroid.other.late-1.apk > /dev/null; again $1; a install -r $T/id.tinydroid.other.late-2.apk > /dev/null; again $1; a uninstall id.tinydroid.other.late > /dev/null; again $1; said $1 | paste -sd'|' -; }
L=12 ok "one that is asked for by name comes, changes and goes" '[ "$(comes late)" = "sees []|hears ADDED|sees [late:1]|hears ADDED|hears REPLACED|sees [late:2]|hears REMOVED|hears FULLY_REMOVED|sees []" ]'
L=12 ok "one that is seen for what it opens, until it does not open that any more" '[ "$(comes view)" = "sees [opens:1]|hears ADDED|sees [opens:1 late:1]|hears REPLACED|sees [opens:1]|sees [opens:1]" ]'
L=12 ok "one that nobody has asked for comes and goes without a word" '[ "$(comes none)" = "sees []|sees []|sees []|sees []" ]'
# (as if the store had brought it)
bring() { printf id.tinydroid.ask.store > $T/d/data/system/apps/data-app-id.tinydroid.other.late.apk.from; }
brings() { again store; a install $T/id.tinydroid.other.late-1.apk > /dev/null; bring; a install -r $T/id.tinydroid.other.late-2.apk > /dev/null; bring; again store; a uninstall id.tinydroid.other.late > /dev/null; again store; said store | paste -sd'|' -; }
L=12 ok "who brought one hears of another version and of its end" '[ "$(brings)" = "sees []|hears ADDED|hears REPLACED|sees []|hears REMOVED|sees []" ]'
# what is gone but for its data is not seen any more
kept() { a install $T/id.tinydroid.other.late-1.apk > /dev/null; again late; a shell pm uninstall -k id.tinydroid.other.late > /dev/null; again late; said late | tail -2 | paste -sd'|' -; }
L=12 ok "one that leaves its data behind is gone, too" '[ "$(kept)" = "sees [late:1]|sees []" ]'
tells() { a shell am start -n id.tinydroid.ask.none/id.tinydroid.queries.Queries --es $1 id.tinydroid.other.$2 > /dev/null; }
# ---- who takes an intent ----
tell() { a shell "am start -n id.tinydroid.ask.$1/id.tinydroid.queries.Queries --es $2 '$3'" > /dev/null; }
# finds <who asks> <intent> <expected>
finds() { local n=$(said $1 | grep -c finds) w e="finds $3"; tell $1 find "$2"; for k in $(seq 40); do [ $(said $1 | grep -c finds) -gt $n ] && break; sleep 0.2; done; w=$(said $1 | grep finds | tail -1); W1="$1 finds"; L=1 ok "$1 looks for $2: $3" '[ "$w" = "$e" ]'; }
again finds
finds finds "both:x" "first/Opens second/Opens, best android/ResolverActivity"
finds finds "only:x" "second/Opens, best second/Opens"
finds finds "both:x#Intent;package=id.tinydroid.other.first;end" "first/Opens, best first/Opens"
finds finds "#Intent;component=id.tinydroid.other.first/x.Shy;end" "first/Shy, best first/Shy"
# (by its name a phone also finds one that is not exported, and refuses only to open it, but none that is switched off)
finds finds "#Intent;component=id.tinydroid.other.first/x.Secret;end" "first/Secret, best first/Secret"
finds finds "#Intent;component=id.tinydroid.other.first/x.Off;end" ", best nobody"
finds finds "shy:x" "first/Shy, best nobody"
# (as Intent.makeMainSelectorActivity makes it, for "open my mail")
mail="#Intent;action=android.intent.action.MAIN;category=android.intent.category.LAUNCHER;SEL;action=android.intent.action.MAIN;category=android.intent.category.APP_EMAIL;end"
finds finds "$mail" "second/Opens, best second/Opens"
for k in secret off neither; do finds finds "$k:x" ", best nobody"; done
# what the system takes itself stays with it: pages go to the browser of the computer, and what is shared goes to the sheet, which copies files
finds finds "https://example.test/x" "android/Browser first/Opens, best android/Browser"
finds finds "#Intent;action=android.intent.action.SEND;type=text/plain;end" "android/Share, best android/Share"
again half; finds half "both:x" "second/Opens, best second/Opens"
again none; finds none "both:x" ", best nobody"
finds none "both:x#Intent;package=id.tinydroid.other.first;end" ", best nobody"
again view; a install $T/id.tinydroid.other.late-1.apk > /dev/null; finds view "wide:x" "late/Wide opens/Wide, best android/ResolverActivity"
a install -r $T/id.tinydroid.other.late-2.apk > /dev/null; finds view "wide:x" "opens/Wide, best opens/Wide"; a uninstall id.tinydroid.other.late > /dev/null
# ---- and opens it, seen or not, as on a phone ----
heard() { for k in $(seq 40); do grep -aqF -- "$1" $T/log && return 0; sleep 0.2; done; return 1; }
sheet() { a shell uiautomator dump /sdcard/x.xml > /dev/null; a shell cat /sdcard/x.xml; }
again none; tell none start "only:one"; W1=opens; ok "one that is not seen opens what only it takes" "heard 'second opens only:one'"
again none; n=$(grep -ac 'second opens' $T/log); tell none start "$mail"; for k in $(seq 40); do [ $(grep -ac 'second opens' $T/log) -gt $n ] && break; sleep 0.2; done; ok "and the app for mail" '[ $(grep -ac "second opens" $T/log) = $((n + 1)) ]'
again none; W1=none; for i in "nobody:x" "#Intent;action=android.intent.action.MAIN;category=android.intent.category.LAUNCHER;end"; do n=$(said none | grep -c 'nobody to open'); tell none start "$i"; sleep 1; ok "nobody opens $i" '[ $(said none | grep -c "nobody to open") = $((n + 1)) ]'; done
# (to look for nobody:y reads what all of them take, also the first version, which takes something else)
again none; a install $T/id.tinydroid.other.late-1.apk > /dev/null; tell none start "nobody:y"; sleep 1; a install -r $T/id.tinydroid.other.late-2.apk > /dev/null; tell none start "late:new"; W1=none; ok "one that is not seen and has changed meanwhile opens what it takes now" "heard 'late opens late:new'"; a uninstall id.tinydroid.other.late > /dev/null
again none; ok "and to look for one that opens it does not make anybody seen" '[ "$(said none | tail -1)" = "sees []" ] && ! grep -aq "queries: none DISAGREE" $T/log'
tell none start "https://example.test/x"; ok "a page goes to the browser of the computer" "heard 'url https://example.test/x' && ! grep -aqF 'first opens https' $T/log"
tell none start "#Intent;action=android.intent.action.SEND;type=text/plain;S.android.intent.extra.TEXT=words;end"; sleep 1.5; ok "what is shared goes to the sheet" "sheet | grep -aq 'text=\"Copy text\"'"
a shell input keyevent 4 > /dev/null; sleep 1; tell none start "both:two"; sleep 1.5; sheet > $T/sheet
ok "of two somebody has to choose" "grep -aq 'text=\"Open with\"' $T/sheet && ! grep -aqF 'opens both:two' $T/log"
tap() { python3 -I -c 'import re, sys; b = re.findall(r"""text="Queries"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]""", open(sys.argv[1], errors="replace").read()); x = [int(v) for v in b[-1]] if len(b) == 2 else [0] * 4; print((x[0] + x[2]) // 2, (x[1] + x[3]) // 2)' $T/sheet; }
a shell input tap $(tap) > /dev/null; ok "and the one that was chosen opens" "heard 'opens both:two'"
again own; tell own start "https://example.test/own"; W1=own; ok "but one that an app has itself stays in it, without a question" "heard 'own opens https://example.test/own'"
again none; tells away hides; tells away nobody; sleep 1
ok "to be rid of an app says nothing about whether it is there" '[ "$(said none | grep uninstalls | paste -sd"|" -)" = "uninstalls id.tinydroid.other.hides: -1|uninstalls id.tinydroid.other.nobody: -1" ]'
tells open plain; for k in $(seq 40); do [ "$(a shell pidof id.tinydroid.other.plain)" = 4321 ] && break; sleep 0.2; done
ok "one that is not seen opens all the same" '[ "$(a shell pidof id.tinydroid.other.plain)" = 4321 ]'
ok "an app sees the tests that run in it" 'a shell am instrument -w id.tinydroid.ask.tests/id.tinydroid.queries.Tests | tee -a $T/log | grep -q "seen=true true"'
again every; tell every meta id.tinydroid.other.plain
W1="every meta"; ok "getInstalledPackages and getInstalledApplications include features and meta-data" "heard 'queries: every meta id.tinydroid.other.plain feat=true val=demo aval=demo'"
$ADB kill-server; kill $M; wait $M 2> /dev/null; [ -z "$LOGTO" ] || cat $T/first $T/log > $LOGTO
rm -rf $T; echo "$N ok, $F failed"; [ $F = 0 ]
