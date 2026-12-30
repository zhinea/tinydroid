#!/bin/bash
# resize.sh <tinydroid binary> <image>: the device takes the size of its window (Machine::resize), and what becomes of apps that want it held one way
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0; A=target/resize.apk
[ -f $A ] && [ -z "$(find tests/resize tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/resize $A > $T/apk 2>&1 || { cat $T/apk; exit 1; }
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; grep -E "Window:|the window has" $T/log | tail -12; fi; }
run() { $B --sys $I --data $T/d --size 480x854 --dpi 213 --log 4 --locale en-US $A --script "until window 20000; wait 300; $1; wait 400" > $T/log 2>&1; }
# what it has drawn last, and the sizes of the device, one after the other
last() { grep -o 'Window: .*' $T/log | tail -1 | cut -c9-; }
sizes() { grep -o 'the device [0-9x]* with [0-9]*' $T/log | sed 's/the device //; s/ with /@/' | paste -sd' '; }
any="tap 100 60"; upright="tap 100 420"; lying="tap 100 800"
run "resize 600 854 213 stays; wait 300; resize 700 854 213 stays; wait 300; resize 900 700 213 stays"
ok "as big as its window" "[ \"\$(sizes)\" = '600x854@213 700x854@213 900x700@213' ] && last | grep -q '^900x700 213 lies'"
ok "its picture comes with the first one of the app, and not with whatever changes next" "! grep -qE 'picture after ([0-9]{4,}|[789][0-9]{2}) ms' $T/log"
run "resize 600 854 213 stays; wait 300; resize 620 854 213 stays; wait 300; resize 640 854 213 stays"
ok "an app is not made again for a few pixels" "last | grep -q '^640x854 213 stands, made [12]$'"
run "$lying; wait 500; resize 1000 560 213 stays; wait 300; $any"
ok "an app turns the window and turns it back" "[ \"\$(sizes)\" = 1000x560@213 ] && last | grep -q '^560x1000 213 stands'"
run "resize 1100 700 213 stays; wait 300; tap 100 600; wait 300; resize 500 700 213 stays; wait 300; tap 100 60"
ok "one that has to lie is a part of a window that stands, until that is over" "[ \"\$(sizes)\" = '1100x700@213 500x281@124' ] && last | grep -q '^500x700 213 stands'"
run "resize 1100 700 213 stays; wait 300; tap 100 350; wait 500; resize 1200 800 213 stays; wait 300; resize 500 900 213 stays"
ok "one that has to stand is a part of a window that lies, and all of one that stands" "[ \"\$(sizes)\" = '1100x700@213 450x800@200 500x900@213' ]"
run "rotate; wait 500; resize 900 500 213 stays; wait 300; resize 500 900 213 stays; wait 300; resize 960 500 213 stays"
ok "whoever turns it and then gives the window another shape has that one" "[ \"\$(sizes)\" = '900x500@213 500x900@213 960x500@213' ] && last | grep -q '^960x500 213 lies'"
run "resize 600 600 213 stays"
ok "a square" "[ \"\$(sizes)\" = 599x600@213 ]"
# a shape that somebody has chosen: the most of the window that has it, held as it was made until an app or somebody turns it, whatever the window does
run "resize 1000 800 213 stays; wait 300; shape 20:9; wait 300; resize 445 990 213 stays; wait 300; resize 1920 1080 213 stays; wait 300; rotate; wait 300; resize 1600 900 213 stays"
ok "a phone" "[ \"\$(sizes)\" = '1000x800@213 445x990@197 486x1080@216 1600x720@320' ] && grep -q '^ *[0-9.]* I Window: 360x800 160 stands' $T/log && last | grep -q '^1600x720 320 lies' && grep -q '^shape=20:9$' $T/d/data/system/prefs"
run "resize 1920 1080 213 stays; wait 300; shape 16:10; wait 300; rotate; wait 300; resize 700 1200 213 stays; wait 300; $lying"
ok "a tablet lies until it is turned, and an app that wants to lie has it as it was made" "[ \"\$(sizes)\" = '1920x1080@213 700x1120@140' ] && grep -q 'Window: 1728x1080 216 lies' $T/log && last | grep -q '^1120x700 140 lies'"
run "resize 900 700 213 stays; wait 300; shape 4:3; wait 300; resize 640 480 213 stays; wait 300; shape window; wait 300; resize 500 700 213 stays"
ok "and the shape of the window again" "[ \"\$(sizes)\" = '900x700@213 640x480@96 500x700@213' ] && last | grep -q '^500x700 213 stands' && ! grep -q '^shape=' $T/d/data/system/prefs"
rm -rf $T; echo "$N right, $F wrong"; [ $F = 0 ]
