#!/bin/bash
# window.sh <tinydroid binary> <image>: the window on Linux (host/src/unix/window.rs) on a display that nobody sees: it opens, shows the device, hears mouse and keyboard, stays when another app
# comes, fills the screen, and saves when it is closed. And what it costs: the memory of the home screen in it, a while after the last picture. Needs Xvfb, openbox, xdotool and xprop.
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0
for x in Xvfb openbox xdotool xprop xwd; do command -v $x > /dev/null || { echo "$x is missing"; exit 1; }; done
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; tail -15 $T/log | cut -c1-300; fi; }
# until something is so, for so many seconds at most
till() { local e=$((SECONDS + $1)); until eval "$2"; do [ $SECONDS -lt $e ] || return 1; sleep 0.2; done; }
export DISPLAY=:93; Xvfb $DISPLAY -screen 0 1600x1000x24 -nolisten tcp > /dev/null 2>&1 & SERVER=$!
till 10 '[ -S /tmp/.X11-unix/X93 ]'; sleep 0.5; openbox > /dev/null 2>&1 & DESK=$!; sleep 1
mkdir -p $T/d/data/app; cp target/suite.apk $T/d/data/app/
win() { xdotool search --class tinydroid 2> /dev/null | tail -1; }
# how many colours the window shows
colours() { xwd -silent -id $1 2> /dev/null | python3 -c 'import sys; d = sys.stdin.buffer.read()[4000:]; print(len({d[i:i + 3] for i in range(0, len(d) - 4, 4)}))'; }
begin() { $B --sys $I --data $T/d --log 4 --locale en-US --no-stats "$@" > $T/log 2>&1 & P=$!; }

# (both are measured as long after they have started)
begin --offline; C=$SECONDS
ok "it opens" "till 60 '[ -n \"\$(win)\" ]'"; W=$(win)
ok "it shows the home screen" "till 90 '[ \$(colours $W) -gt 20 ]'"
ok "its title says how much memory it takes" "till 10 'xdotool getwindowname $W | grep -qE \"^Tinydroid, [0-9]+ MB RAM\"'"
rest() { local s=$((C + 45 - SECONDS)); [ $s -le 0 ] || sleep $s; }
rest
mem() { awk '/^(Rss|Pss|Private_Dirty):/ { printf "%s %.1f MB  ", $1, $2 / 1024 }' /proc/$1/smaps_rollup; }
echo "the home screen in a window, at rest: $(mem $P)"
R=$(awk '/^Rss:/ { print $2 }' /proc/$P/smaps_rollup)
# the panel behind the three dots: while it is open nothing moves, and once it is closed its memory is free again, as soon as what is not needed is packed
dots() { xdotool mousemove --window $W $((WIDTH - 32)) $((HEIGHT - 20)) click 1; sleep 2; xdotool windowfocus --sync $W; }
own() { awk '/^Private_(Clean|Dirty):/ { n += $2 } END { print n }' /proc/$P/smaps_rollup; }
# so many ms of work in five seconds
work() { local a b; a=$(awk '{ print $14 + $15 }' /proc/$P/stat); sleep 5; b=$(awk '{ print $14 + $15 }' /proc/$P/stat); echo $(((b - a) * 1000 / $(getconf CLK_TCK))); }
eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
xdotool mousemove --window $W $((WIDTH / 2)) $((HEIGHT / 2)); sleep 3; M0=$(own); C0=$(work); K0=$(colours $W)
dots; sleep 3; M1=$(own); C1=$(work); K1=$(colours $W)
xdotool mousemove --window $W $((WIDTH - 32)) $((HEIGHT - 20)) click 1; sleep 15; A=$SECONDS; till 75 '[ $(own) -lt $((M0 + 1024)) ]'; M2=$(own); A=$((SECONDS - A + 15)); C2=$(work)
echo "the quick settings, KiB of its own and ms of work in 5 seconds: before $M0 and $C0, open $M1 and $C1, closed $M2 after $A s and $C2 (colours: $K0, $K1)"
ok "the quick settings cost nothing once they are closed" "[ $M2 -lt $((M0 + 1200)) ] && [ $C2 -le $((C0 + 50)) ]"
ok "and do no work while they are open" "[ $K1 != $K0 ] && [ $C1 -le $((C0 + 50)) ]"
kill $P; wait $P 2> /dev/null
# the same without a window, to compare
begin --serve 8093; C=$SECONDS; rest; echo "the same without a window: $(mem $P)"; S=$(awk '/^Rss:/ { print $2 }' /proc/$P/smaps_rollup); kill $P; wait $P 2> /dev/null
ok "a window takes less than 2 MB more ($R KiB, without it $S)" "[ $R -lt $((S + 2048)) ]"

# (3: with what the system says about apps that start)
begin --offline --log 3 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Touches;end'
ok "an app opens in it" "till 90 'xdotool getwindowname \$(win) 2> /dev/null | grep -q RAM'"; W=$(win); sleep 3
eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
xdotool mousemove --window $W $((WIDTH / 2)) $((HEIGHT / 2)) mousedown 1; sleep 0.3; xdotool mousemove_relative 0 40; sleep 0.3; xdotool mouseup 1
ok "a mouse is a finger" "till 5 'grep -q \"touches: down 0\" $T/log && grep -q \"touches: move 0\" $T/log && grep -q \"touches: up 0\" $T/log'"
xdotool windowfocus --sync $W; xdotool key a
ok "keys of the keyboard" "till 5 'grep -q \"touches: key 29 down\" $T/log && grep -q \"touches: key 29 up\" $T/log'"
# Native input, not the script's board command: letters must stay key events when Ctrl is held in an editor.
xdotool mousemove --window $W $((WIDTH / 2)) $((HEIGHT - 80)) click 1; sleep 0.3
xdotool type 'alpha beta'
ok "ordinary letters are still committed as text" "till 5 'grep -q \"editor: alpha beta$\" $T/log'"
xdotool key ctrl+shift+Left; xdotool type 'gamma'
ok "Ctrl+Shift+Left selects a word" "till 5 'grep -q \"editor: alpha gamma$\" $T/log'"
xdotool key ctrl+a; xdotool type 'replacement'
ok "Ctrl+A reaches the focused Android editor" "till 5 'grep -q \"editor: replacement$\" $T/log'"
xdotool key F11
ok "it fills the screen" "till 10 '[ \$(xdotool getwindowgeometry --shell $W | grep -c -E \"^(WIDTH=1600|HEIGHT=1000)\") = 2 ]'"
xdotool key F11
ok "and goes back" "till 10 '[ \$(xdotool getwindowgeometry --shell $W | grep -c -E \"^(WIDTH=1600|HEIGHT=1000)\") = 0 ]'"; sleep 1
eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
# the button on the right opens the panel above the app, which hears nothing until the one on the left has closed it
dots; xdotool key c; sleep 1; xdotool mousemove --window $W 32 $((HEIGHT - 20)) click 1; sleep 1; xdotool key d
ok "the quick settings open above the app and close again" "till 10 'grep -q \"touches: key 32 down\" $T/log' && ! grep -q 'touches: key 31 down' $T/log"
# their last line opens the settings, and from there Back leads to the app as well
dots; for i in 1 2 3 4 5 6 7 8; do xdotool key Down; sleep .2; done; xdotool key Return
ok "the settings open above the app" "till 20 'grep -q \"START .*tinydroid.Setup\" $T/log' && sleep 3 && ! tr '\\0' ' ' < /proc/$P/cmdline | grep -q -- '--fds x11'"
xdotool mousemove --window $W 32 $((HEIGHT - 20)) click 1; sleep 2; xdotool windowfocus --sync $W; xdotool key b
ok "and Back leads to it again" "till 10 'grep -q \"touches: key 30 down\" $T/log'"
# Home is beside it
xdotool mousemove --window $W 96 $((HEIGHT - 20)) click 1
ok "Home is another process with the same window" "till 30 'tr \"\\0\" \" \" < /proc/$P/cmdline | grep -q -- \"--fds x11\"' && sleep 4 && [ \"\$(win)\" = $W ] && [ \$(colours $W) -gt 20 ]"
xdotool windowquit $W 2> /dev/null || xdotool key --window $W alt+F4 2> /dev/null
ok "it ends when somebody closes it" "till 10 '! kill -0 $P 2> /dev/null'"
wait $P; E=$?; ok "without an error" "[ $E = 0 ]"
ok "the display has nothing to complain about" "! grep -q 'display: error' $T/log"
env -u DISPLAY $B --sys $I --data $T/d > $T/log 2>&1; E=$?
ok "without a display it says what to do" "[ $E = 2 ] && grep -q -- --serve $T/log"
kill $DESK $SERVER; echo "$N ok, $F failed; the home screen at rest: $((R / 1024)).$((R % 1024 * 10 / 1024)) MB in a window, $((S / 1024)).$((S % 1024 * 10 / 1024)) MB without"; rm -rf $T; [ $F = 0 ]
