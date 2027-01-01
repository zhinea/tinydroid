#!/bin/bash
# web.sh [more arguments for tinydroid]: what apps expect from a WebView, with the browser that is on this computer (or TINYDROID_BROWSER). Without
# one there is nothing to test. The browser does not run as root with its protection on, so root lends this to the user nobody.
cd "$(dirname "$0")/.."
B=${TINYDROID_BROWSER:-$(command -v google-chrome-stable google-chrome chromium chromium-browser microsoft-edge brave-browser; ls -d /opt/google/chrome/chrome 2>/dev/null)}; B=$(echo "$B" | head -1)
if [ -z "$B" ] && [ "$(uname)" = Darwin ]; then
    for app in "Google Chrome" Chromium "Microsoft Edge" "Brave Browser"; do
        exe="/Applications/$app.app/Contents/MacOS/$app"
        if [ -x "$exe" ]; then B=$exe; break; fi
    done
fi
[ -n "$B" ] || { echo "no browser here, so no web pages"; echo "0 ok, 0 failed"; exit 0; }
[ -f target/web.apk ] && [ -z "$(find tests/web tests/apk.sh -newer target/web.apk -type f)" ] || bash tests/apk.sh tests/web target/web.apk > /dev/null || exit 1
D=$(mktemp -d) || exit 1; mkdir $D/home; R=; [ "$(id -u)" = 0 ] && { chmod 755 $D; chown nobody $D/home; R="runuser -u nobody --"; }
python3 tests/web.py > $D/port & S=$!
trap 'kill "$S" 2>/dev/null || true; rm -rf "$D"' EXIT
while [ ! -s $D/port ]; do kill -0 "$S" 2>/dev/null || exit 1; sleep 0.05; done
TO=$(command -v timeout || command -v gtimeout || true)
with_timeout() {
    local secs=$1; shift
    if [ -n "$TO" ]; then "$TO" "$secs" "$@"; else python3 -c 'import subprocess,sys; sys.exit(subprocess.run(sys.argv[2:], timeout=float(sys.argv[1])).returncode)' "$secs" "$@"; fi
}
run() { $R env HOME=$D/home TINYDROID_BROWSER="$B" with_timeout ${T:-100} "$PWD/target/${P:-debug}/tinydroid" "$PWD/target/web.apk" --sys ${SYS:-image} --data $D/home/root --net --prop debug.port=$(cat $D/port) --log 4 "$@" --script "${SCRIPT:-suite 90000; mem}" >> $D/log 2>&1; }
status=0
expected=1
run "$@" || status=$?
# a browser that has lost its way: no picture comes after the first start, and the page has to ask once more
if [ $# -eq 0 ] && [ "$status" = 0 ]; then
    expected=2
    run --prop debug.web.deaf=1 --prop debug.only=quiet,base,picture || status=$?
fi
awk '/Test: .*FAILED|panick|Crash/ { n = 5; print substr($0, 1, 240); next } n > 0 { n--; print substr($0, 1, 160) }' $D/log
F=$(grep -c 'Test: .*: FAILED' $D/log); echo "$(grep -c 'Test: .*: ok' $D/log) ok, $F failed"; cp $D/log /tmp/web.log
if [ "$status" != 0 ]; then echo "WebView run stopped with status $status" >&2; exit 1; fi
[ "$F" = 0 ] || exit 1
if [ -z "$SCRIPT" ] && [ "$(grep -c 'Test: done, 0 failed' $D/log)" != "$expected" ]; then echo "Incomplete WebView suite" >&2; exit 1; fi
