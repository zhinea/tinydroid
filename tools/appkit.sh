#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
bin=target/release
test -x "$bin/tinydroid" && test -x "$bin/TinyDroidWindow" || {
    echo "Build both executables first. See docs/building.md." >&2
    exit 1
}
if "$bin/TinyDroidWindow" --front; then echo "Tinydroid is open already." >&2; exit 0; fi
# the shape of a phone, as sharp as a window on most screens can show it
case " $* " in *" --size "*|*" --tv "*) ;; *) set -- --size 720x1600 --dpi 280 "$@";; esac
export TINYDROID_ICON="$PWD/assets/mascot.svg"
umask 077
TINYDROID_FRAME=$(mktemp "${TMPDIR:-/tmp}/tinydroid.XXXXXXXX")
export TINYDROID_FRAME
trap 'rm -f "$TINYDROID_FRAME"' EXIT
mkfile -n 16m "$TINYDROID_FRAME"
"$bin/tinydroid" --sys "$PWD/image" --data "$PWD/storage" --serve 8080 "$@" &
server=$!
trap 'kill "$server" 2>/dev/null || true; rm -f "$TINYDROID_FRAME"' EXIT
for i in $(seq 1 60); do
    kill -0 "$server" || exit 1
    if curl -fs --max-time 1 http://127.0.0.1:8080/ | grep -qi tinydroid; then
        kill -0 "$server" || exit 1
        "$bin/TinyDroidWindow"
        exit 0
    fi
    sleep 0.25
done
echo "TinyDroid did not start on port 8080." >&2
exit 1
