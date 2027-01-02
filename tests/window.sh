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
mkdir -p $T/d/data/app $T/bin; cp target/suite.apk $T/d/data/app/
# who is asked for a file: nobody chooses one
for x in zenity kdialog; do printf '#!/bin/sh\necho "$@" >> %s/asked\nexit 1\n' $T > $T/bin/$x; chmod +x $T/bin/$x; done; PATH=$T/bin:$PATH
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
kill $P; wait $P 2> /dev/null
# the same without a window, to compare
begin --serve 8093; C=$SECONDS; rest; echo "the same without a window: $(mem $P)"; S=$(awk '/^Rss:/ { print $2 }' /proc/$P/smaps_rollup); kill $P; wait $P 2> /dev/null
ok "a window takes less than 2 MB more ($R KiB, without it $S)" "[ $R -lt $((S + 2048)) ]"

begin --offline --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Touches;end'
ok "an app opens in it" "till 90 'xdotool getwindowname \$(win) 2> /dev/null | grep -q RAM'"; W=$(win); sleep 3
eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
xdotool mousemove --window $W $((WIDTH / 2)) $((HEIGHT / 2)) mousedown 1; sleep 0.3; xdotool mousemove_relative 0 40; sleep 0.3; xdotool mouseup 1
ok "a mouse is a finger" "till 5 'grep -q \"touches: down 0\" $T/log && grep -q \"touches: move 0\" $T/log && grep -q \"touches: up 0\" $T/log'"
xdotool windowfocus --sync $W; xdotool key a
ok "keys of the keyboard" "till 5 'grep -q \"touches: key 29 down\" $T/log && grep -q \"touches: key 29 up\" $T/log'"
xdotool key F11
ok "it fills the screen" "till 10 '[ \$(xdotool getwindowgeometry --shell $W | grep -c -E \"^(WIDTH=1600|HEIGHT=1000)\") = 2 ]'"
xdotool key F11
ok "and goes back" "till 10 '[ \$(xdotool getwindowgeometry --shell $W | grep -c -E \"^(WIDTH=1600|HEIGHT=1000)\") = 0 ]'"; sleep 1
eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
xdotool key ctrl+o
ok "Ctrl+O asks for a file" "till 5 '[ -s $T/asked ]'"
# the fourth button of the bar, there and back
for k in 1 2; do
  xdotool mousemove --window $W $((WIDTH * 7 / 10)) $((HEIGHT - 15)) click 1; A=$WIDTH
  ok "Rotate turns the device ($k)" "till 10 '[ \$(xdotool getwindowgeometry --shell $W | sed -n s/^WIDTH=//p) != $A ]'"; sleep 1
  eval "$(xdotool getwindowgeometry --shell $W | grep -E '^(WIDTH|HEIGHT)=')"
done
# the second button of the bar
xdotool mousemove --window $W $((WIDTH * 3 / 10)) $((HEIGHT - 15)) click 1
ok "Home is another process with the same window" "till 30 'tr \"\\0\" \" \" < /proc/$P/cmdline | grep -q -- \"--fds x11\"' && sleep 4 && [ \"\$(win)\" = $W ] && [ \$(colours $W) -gt 20 ]"
xdotool windowquit $W 2> /dev/null || xdotool key --window $W alt+F4 2> /dev/null
ok "it ends when somebody closes it" "till 10 '! kill -0 $P 2> /dev/null'"
wait $P; E=$?; ok "without an error" "[ $E = 0 ]"
ok "the display has nothing to complain about" "! grep -q 'display: error' $T/log"
env -u DISPLAY $B --sys $I --data $T/d > $T/log 2>&1; E=$?
ok "without a display it says what to do" "[ $E = 2 ] && grep -q -- --serve $T/log"
kill $DESK $SERVER; echo "$N ok, $F failed; the home screen at rest: $((R / 1024)).$((R % 1024 * 10 / 1024)) MB in a window, $((S / 1024)).$((S % 1024 * 10 / 1024)) MB without"; rm -rf $T; [ $F = 0 ]
