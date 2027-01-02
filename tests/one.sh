#!/bin/bash
# one.sh [linux] [web] [wine]: a computer has one device (host/src/one.rs). A second start ends with code 3, whatever its folder, its name and its arguments are, and whichever namespaces it
# is in; none starts in a container or a virtual machine (host/src/real.rs); nobody slips in while the device goes over to another app; one that was killed makes room at once; and what scripts
# start waits for its turn. web: two tabs of the version for browsers, with the browser that is on this computer. wine: the same with the Windows program, on a computer of GitHub, if there
# is one (EXE; docs/building.md) and its image (tools/dev/winimage.sh).
# From outside: BIN or P, SYS, O (logs)
cd "$(dirname "$0")/.."; [ -n "$P" ] && BIN=${BIN:-$PWD/target/$P/tinydroid}; . tools/dev/env.sh; B=$(realpath "$BIN"); SYS=$(realpath "$SYS"); T=$(mktemp -d); O=$(realpath -m "${O:-target/one}"); N=0; F=0
trap 'pkill -9 -f "$T/"; rm -rf "$T"' EXIT; mkdir -p "$O"; rm -f "$O"/*.log
H=$(realpath -m target/hello.apk); [ -f $H ] && [ -z "$(find tests/hello -newer $H -type f)" ] || bash tests/apk.sh tests/hello $H > $O/apk.log 2>&1 || { tail -5 $O/apk.log; exit 1; }
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1${3:+: $(tail -3 "$3" 2> /dev/null | tr '\r\n' '  ' | cut -c1-300)}"; fi; }
now() { echo $(($(date +%s%N) / 1000000)); }
# wait until something is so, for so many s
till() { local e=$(($(now) + $1 * 1000)); shift; until eval "$1"; do [ $(now) -gt $e ] && return 1; sleep .05; done; }
# one attempt after the other for as long as there is a file $T/try: with which codes do they end?
others() { local i; for i in $(seq $1); do while [ -e $T/try ]; do "${@:2}" > $T/other$i.log 2>&1; echo $? >> $T/codes; done & done; }
only3() { [ "$(sort -u $T/codes)" = 3 ] && [ $(wc -l < $T/codes) -ge $1 ]; }

t_linux() {
  # a device that stays, with a folder of its own
  dev() { local d=$1; shift; "$B" --sys $SYS --data $T/$d --no-adb --serve 0 "$@" > $O/$d.log 2>&1 & }
  up() { till ${2:-10} "grep -qs localhost $O/$1.log"; }
  # which folder, which program, which arguments
  again() { local n=$1 d=$2 b=$3; shift 3; timeout 20 "$b" --sys $SYS --data $T/$d --no-adb --serve 0 "$@" > $O/$n.log 2>&1; echo $? > $T/$n.code; }
  dev a; local a=$! r n s= l=(); ok "a device starts" "up a" $O/a.log
  cp "$B" "$T/something else"
  again same a "$B" & l+=($!); again folder b "$B" & l+=($!); again copy c "$T/something else" & l+=($!); again after d "$B" --age 5 --fds 3,4 --adb-fds 5 & l+=($!); TINYDROID_DATA=$T/a again names e "$B" & l+=($!); wait ${l[@]}
  for n in same folder copy after names; do ok "a second start: $n" "[ \$(cat $T/$n.code) = 3 ]" $O/$n.log; done
  ok "and it touches nothing" "[ -z \"\$(ls -d $T/[bcde] 2> /dev/null)\" ]"
  "$B" --program < /dev/null > $O/program.log 2>&1; ok "nobody else starts a program of an app" "[ $? = 3 ]" $O/program.log
  ok "the first one goes on" "kill -0 $a"
  kill -9 $a; dev b; r=$!; ok "one that was killed makes room at once" "up b 3 && kill -0 $r" $O/b.log; wait $a 2> /dev/null; kill -9 $r; wait $r 2> /dev/null
  # somebody has the locks and passes on the open file, marked as if those whom he starts had opened it; and then he leaves the one that cannot be passed on to them
  ok "passing it on does not help" "timeout 60 python3 - '$B' '$SYS' '$T' > $O/wrapper.log 2>&1" $O/wrapper.log <<'END'
import atexit, fcntl, os, subprocess, sys, time
b, image, t = sys.argv[1:]; every = []; atexit.register(lambda: [p.kill() for p in every])
def start(n, args=None, **k): p = subprocess.Popen([b, *(args or ['--sys', image, '--data', f'{t}/{n}', '--no-adb', '--serve', '0'])], stdin=subprocess.DEVNULL, **k); every.append(p); return p
mac = sys.platform == 'darwin'; s, z = (os.open(n, os.O_RDWR) for n in (('/dev/null', '/dev/zero') if mac else ('/dev/full', '/dev/full'))); fcntl.flock(s, fcntl.LOCK_EX | fcntl.LOCK_NB); fcntl.lockf(z, fcntl.LOCK_EX | fcntl.LOCK_NB)
has = dict(pass_fds=[s]); marked = has if mac else dict(preexec_fn=lambda: fcntl.fcntl(s, fcntl.F_SETOWN, os.getpid()), **has)
l = [start(f'w{i}', **has) for i in range(3)] + [start('w3', **marked), start('w', args=['--program'], **has)]
assert [p.wait(20) for p in l] == [3] * 5, 'it was enough to have it'
fcntl.lockf(z, fcntl.LOCK_UN); one = start('w5', **marked); time.sleep(1.5); assert one.poll() is None, 'the one that has both is the device'
two = start('w6', **marked); assert two.wait(9) == 3, 'two of them'
time.sleep(.5); assert one.poll() is None, 'none of them'; one.kill(); one.wait(); os.close(s)
# many at the same moment
for i in range(3):
    l = [start(f'm{i}{k}') for k in range(6)]; time.sleep(2.2); r = [p.poll() for p in l]; [p.kill() for p in l]; [p.wait() for p in l]
    assert sorted(r, key=str) == [3] * 5 + [None], f'at the same moment: {r}'
END
  spaces
  # from the home screen to an app and back, while others try. (Where the app opens too late for this script a round is lost, so there are some more)
  mkdir -p $T/f/data/app; cp $H $T/f/data/app/; for n in $(seq 28); do s+="app id.tinydroid.hello; until hello 2000; key 3; until home 2000; "; done
  touch $T/try; timeout 100 "$B" --sys $SYS --data $T/f --no-adb --log 5 --script "until home 9000; ${s}say over; wait 4000" > $O/changes.log 2>&1 & a=$!
  till 5 "grep -q Drawn $O/changes.log"; others 4 timeout 5 "$B" --sys $SYS --data $T/g --no-adb --serve 0
  till 90 "grep -q '^== over' $O/changes.log || ! kill -0 $a"; rm $T/try; wait $a; r=$?; wait; n=$(grep -cE '^ *[0-9.]+ (Home|Open)' $O/changes.log)
  ok "fifty changes of the app ($n)" "[ $r = 0 ] && [ $n -ge 50 ]" $O/changes.log
  ok "and nobody got in between" "only3 20"
  # what scripts start
  for n in 1 2 3; do timeout 30 "$B" --sys $SYS --data $T/s$n --no-adb --log 5 --script "say in; wait 700; say out" >> $O/turns.log 2>&1 & done; wait
  ok "scripts take turns" "[ \"\$(sed -n 's/^== //p' $O/turns.log | paste -sd' ' -)\" = 'in out in out in out' ]" $O/turns.log
}

# in namespaces, which have networks, users and mounts of their own; and in containers and virtual machines, where none starts
spaces() {
  local n r a=(--sys $SYS --no-adb --serve 0); try() { "$@" > $O/$n.log 2>&1; r=$?; }
  none() { ok "$1" "[ $r = 3 ] && grep -q 'in a virtual machine, an emulator or a container' $O/$n.log && [ ! -e $T/$n ]" $O/$n.log; }
  if unshare -Urnm true 2> /dev/null; then
    # one in there is the device like any other; and it ends when it cannot see any more whether it is the only one
    timeout 40 unshare -Urnm sh -c '"$@" & p=$!; sleep 4; mount --bind /dev/zero /dev/full; wait $p' - "$B" "${a[@]}" --data $T/n1 > $O/n1.log 2>&1 & local p=$!
    ok "a device in a namespace" "up n1" $O/n1.log; n=n2; try timeout 20 "$B" "${a[@]}" --data $T/n2; ok "it keeps away one outside" "[ $r = 3 ]" $O/n2.log
    wait $p; r=$?; ok "and ends when it cannot be sure any more" "[ $r = 3 ] && grep -q 'the only one on this computer' $O/n1.log" $O/n1.log
    n=n3; try timeout 20 unshare -Urm sh -c 'mount --bind /dev/zero /dev/full; exec "$@"' - "$B" "${a[@]}" --data $T/n3; ok "none starts with something else in that place" "[ $r = 3 ] && grep -q 'the only one on this computer' $O/n3.log" $O/n3.log
    n=n4; try timeout 20 unshare -Urm sh -c 'mount -t tmpfs none /dev; : > /dev/full; exec "$@"' - "$B" "${a[@]}" --data $T/n4; ok "nor with a file there" "[ $r = 3 ] && grep -q 'the only one on this computer' $O/n4.log" $O/n4.log
    # the list of mounts of another process in place of its own, and a node that says this process has been the device before
    n=n8; try timeout 20 unshare -Urm sh -c 'mount --bind /proc/$PPID/mountinfo /proc/$$/mountinfo; exec python3 -c "import fcntl, os, sys; s = os.open(\"/dev/full\", os.O_RDWR); fcntl.fcntl(s, fcntl.F_SETOWN, os.getpid()); os.set_inheritable(s, True); os.execv(sys.argv[1], sys.argv[1:])" "$@"' - "$B" "${a[@]}" --data $T/n8
    ok "nor for somebody who pretends to be the next app" "[ $r = 3 ] && grep -q 'the only one on this computer' $O/n8.log" $O/n8.log
    dev n5; p=$!; up n5; n=n6; try timeout 20 unshare -Urn "$B" "${a[@]}" --data $T/n6; ok "one outside keeps away one with a network of its own" "[ $r = 3 ]" $O/n6.log; kill -9 $p; wait $p 2> /dev/null
    n=n7; try timeout 20 unshare -Urpf "$B" "${a[@]}" --data $T/n7; none "none starts with processes of its own"; n=n9; try timeout 20 unshare -UrC "$B" "${a[@]}" --data $T/n9; none "nor with groups of its own"
  else echo "no namespaces for users here: not tried"; fi
  if timeout 10 docker info > /dev/null 2>&1; then
    # (an image with nothing in it, and what the program needs from this computer)
    tar c -T /dev/null | docker import - tinydroid-one > /dev/null; box() { timeout 40 docker run --rm --init -v /usr:/usr:ro -v /lib:/lib:ro -v /lib64:/lib64:ro -v "$B:/tinydroid:ro" -v "$SYS:/image:ro" "$@"; }
    n=c1; try box tinydroid-one /tinydroid --sys /image --data /d --no-adb --serve 0; none "none starts in a container"
    n=c2; try box -v /dev/full:/dev/full --privileged --pid host --cgroupns host -e GITHUB_ACTIONS=true tinydroid-one /tinydroid --sys /image --data /d --no-adb --serve 0; none "nor in one that shares all of that with the computer"
    docker rmi tinydroid-one > /dev/null
  else echo "no Docker here: not tried"; fi
  # (GitHub's computers are virtual, and nothing but these tests may start a device there)
  if [ "$GITHUB_ACTIONS" ]; then n=v1; try timeout 20 env -u GITHUB_ACTIONS "$B" "${a[@]}" --data $T/v1; none "none starts in a virtual machine"; else echo "no virtual machine here: not tried"; fi
}

# two tabs, and one from an address without protection. The page asks the web server for a file as soon as it is the device: that shows who goes on, and when
t_web() {
  local c=${TINYDROID_BROWSER:-$(command -v google-chrome-stable google-chrome chromium chromium-browser microsoft-edge brave-browser | head -1)}; [ -n "$c" ] || { echo "no browser here: two tabs are not tried"; return; }
  ok "a second tab waits until the first one is closed" "timeout 40 python3 - '$c' $T > $O/web.log 2>&1" $O/web.log <<'END'
import http.server, socketserver, subprocess, sys, threading
c, t = sys.argv[1:]; seen, end = [], threading.Event()
PAGE = '''<!doctype html><script>
const wait = ms => new Promise(r => setTimeout(r, ms)), tab = u => { const f = document.createElement('iframe'); f.src = u; document.body.append(f); return f; }, says = f => f.contentDocument.getElementById('w1').textContent;
onload = async () => {
  tab('http://tinydroid.test:' + location.port + '/index.html'); const a = tab('index.html'); await wait(1500);
  const b = tab('index.html'); await wait(1500); await fetch('two' + (says(b) && says(b) !== says(a) ? '' : '-silent')); a.remove(); await wait(20000); await fetch('end');
};
</script><body>'''
class H(http.server.SimpleHTTPRequestHandler):
    def __init__(s, *a): super().__init__(*a, directory='web/www')
    def do_GET(s):
        p = s.path.split('?')[0][1:]
        if p in ('x.pack', 'two', 'two-silent', 'end'): seen.append(p + ('' if '127.0.0.1' in s.headers['Host'] else ' without protection'))
        if p == 'end' or seen.count('x.pack') > 1: end.set()
        b = {'': PAGE, 'packs.json': '{"apps": {}, "packs": [{"file": "x.pack", "size": 1}]}', 'two': '', 'two-silent': '', 'end': ''}.get(p)
        if b is None: return super().do_GET() if p in ('index.html', 'device.js') else s.send_error(404)
        s.send_response(200); s.send_header('Content-Type', 'text/html' if p == '' else 'application/json'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b.encode())
    def log_message(s, *a): pass
class S(socketserver.ThreadingMixIn, http.server.HTTPServer): daemon_threads = True
w = S(('127.0.0.1', 0), H); threading.Thread(target=w.serve_forever, daemon=True).start()
p = subprocess.Popen([c, '--headless=new', '--no-sandbox', '--disable-gpu', '--no-first-run', f'--user-data-dir={t}/chrome', '--host-resolver-rules=MAP tinydroid.test 127.0.0.1', f'http://127.0.0.1:{w.server_port}/'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
end.wait(35); p.kill(); p.wait(); print(seen); sys.exit(seen != ['x.pack', 'two', 'x.pack'])
END
}

t_wine() {
  [ "$GITHUB_ACTIONS" ] && [ -f "$EXE" ] && [ -d "$WSYS/system" ] && command -v "$WINE" > /dev/null || { echo "not a computer of GitHub, or no Windows program, no image for it or no Wine here: not tried under Wine"; return; }
  export DISPLAY=${DISPLAY:-:77} TINYDROID_GL=cpu ADB=${ADB:-$TOOLS/platform-tools/adb}; [ -x "$ADB" ] || ADB=$(command -v adb)
  local a e how p=$((20000 + RANDOM % 9000)) n r l c=${CHANGES:-12} EXE=$(realpath "$EXE") i=$T/more.apk; e="$T/something else.exe"; cp "$EXE" "$e"; cp $H $i
  # which program, which folder, which arguments: its code. Without --serve it has a window
  w() { local e=$1 d=$2; shift 2; EXE=$e T=${S:-100} bash tools/dev/win.sh $T/$d "$@"; }
  adb() { HOME=$T/adb ANDROID_ADB_SERVER_PORT=15048 timeout 20 $ADB "$@" 2>&1; }; mkdir $T/adb
  # so many processes, one after the other, have begun with this folder (and this app)
  starts() { grep -ac "^---- .*$2" $T/$1/tinydroid.log 2> /dev/null; }
  app() { adb -s 127.0.0.1:$p shell pidof id.tinydroid.$1 | grep -q 4321; }
  # ask for an app: does the device take it? (The home screen is there a moment before it knows all apps)
  go() { local o=$(adb -s 127.0.0.1:$p shell am start "$@"); echo "$o" >> $O/am.log; [[ $o == Starting* && $o != *rror* ]]; }
  mkdir -p $T/w/data/app $T/v/data/app; cp $H $T/w/data/app/hello.apk; cp $H $T/v/data/app/hello.apk
  (unset GITHUB_ACTIONS; w "$EXE" x0 --serve 0) > $O/x0.log 2>&1; r=$?; ok "Wine: none starts there but for these tests" "[ $r = 3 ] && grep -q '(Wine)' $O/x0.log && [ ! -e $T/x0 ]" $O/x0.log
  w "$EXE" w --adb $p > $O/w.log 2>&1 & a=$!
  ok "Wine: a window comes" "till 60 '[ \"\$(starts w)\" = 1 ] && adb connect 127.0.0.1:$p | grep -q connected.to && app home'" $O/w.log
  # those without a window end with 3; those with one bring the one that is there to the front, and give it what they were to open
  l=(); r=(); w "$EXE" x1 --serve 0 > $O/x1.log 2>&1 & l+=($!); w "$e" x2 --serve 0 --from 1 --rose 00000001000000010000000000000000000000000000000000000000 > $O/x2.log 2>&1 & l+=($!)
  w "$EXE" x3 > $O/x3.log 2>&1 & l+=($!); w "$e" x4 $i > $O/x4.log 2>&1 & l+=($!); for n in ${l[@]}; do wait $n; r+=($?); done
  ok "Wine: a second start (${r[*]})" "[ '${r[*]}' = '3 3 0 0' ] && [ -z \"\$(ls -d $T/x? 2> /dev/null)\" ]" $O/x1.log
  # one in a box, where the names are others, would have this lock. (Wine makes one of Linux from it; Python may print its own code when it fails, so it is a whole line that counts)
  byte() { python3 -c "import fcntl, sys, time; f = open(sys.argv[1], 'r+b'); fcntl.lockf(f, fcntl.LOCK_EX | fcntl.LOCK_NB, 1, 0x70000000 << 32); print('got it', flush=True); time.sleep(float(sys.argv[2]))" "${WINEPREFIX:-$HOME/.wine}/drive_c/windows/system32/shell32.dll" $1 2>&1; }
  ok "Wine: a file of the system is locked as well" "! byte 0 | grep -qx 'got it'"
  ok "Wine: what it was to open goes to the first one, which opens it" "till 20 '[ -f $T/w/data/app/more.apk ] && app hello'" $T/w/tinydroid.log
  # changes of the app, while others try
  HOME=$T/adb ANDROID_ADB_SERVER_PORT=15048 $ADB -s 127.0.0.1:$p logcat -v raw -s Turn > $O/logcat.log 2>&1 & l=$!
  touch $T/try; : > $T/codes; S=20 others 3 w "$EXE" y --serve 0; r=$(starts w)
  for n in $(seq $c); do
    if [ $((n % 2)) = 0 ]; then e=hello; how="-n id.tinydroid.hello/.MainActivity"; else e=home; how="-a android.intent.action.MAIN -c android.intent.category.HOME"; fi
    till 20 "go $how" && till 20 "[ \$(starts w) -ge $((r + n)) ] && app $e" || break; adb -s 127.0.0.1:$p shell log -t Turn $n
  done
  ok "Wine: one adb logcat has seen all of them" "till 5 '[ \"\$(tr -d \"\\\\r\" < $O/logcat.log | xargs)\" = \"$(seq $c | xargs)\" ]' && kill -0 $l" $O/logcat.log; kill $l
  rm $T/try; wait $(jobs -p | grep -v "^$a$")
  ok "Wine: $c changes of the app" "[ \$(starts w) = $((r + c)) ]" $T/w/tinydroid.log; ok "Wine: and nobody got in between ($(sort $T/codes | uniq -c | tr -s ' \n' ' '))" "only3 5"
  ok "Wine: and the file is still locked" "! byte 0 | grep -qx 'got it'"
  adb kill-server; pkill -9 -f "Z:$T/w( |\$)"; wait $a 2> /dev/null; cp $T/w/tinydroid.log $O/w-device.log
  # (the device that was just ended may need a moment until it lets go of it. And whoever has it keeps it until the new one has given up, which takes seconds on a computer with too much to do)
  till 5 "byte 0 | grep -qx 'got it'"; byte 200 > $O/byte.log 2> /dev/null & l=$!; till 20 "grep -qx 'got it' $O/byte.log"; w "$EXE" x5 --serve 0 > $O/x5.log 2>&1; r=$?; ok "Wine: who has that lock keeps others away" "[ $r = 3 ] && [ ! -e $T/x5 ]" $O/x5.log; pkill -P $l; wait $l
  # an app that breaks: the next process has the claim from one that could not say anything any more
  w "$EXE" v --no-adb --open /data/app/hello.apk --prop debug.crash=address,3 > $O/v.log 2>&1 & a=$!
  ok "Wine: one that was killed makes room" "till 30 '[ \"\$(starts v)\" = 1 ]'" $O/v.log
  touch $T/try; : > $T/codes; S=20 others 2 w "$EXE" y --serve 0; ok "Wine: an app that breaks is there again" "till 40 '[ \"\$(starts v hello.apk)\" = 2 ]'" $T/v/tinydroid.log; sleep 3; rm $T/try
  wait $(jobs -p | grep -v "^$a$"); ok "Wine: and nobody got in between ($(sort $T/codes | uniq -c | tr -s ' \n' ' '))" "only3 2"; cp $T/v/tinydroid.log $O/v-device.log
}

# (each of the three has a claim of its own: they run side by side, and one that does not get to its end has failed)
if [ $# = 0 ]; then
  for n in linux web wine; do O=$O/$n bash tests/one.sh $n > $T/$n.out 2>&1 & done; wait; grep -hv '^one: ' $T/*.out
  read N F <<< "$(awk '/^one: / { n += $2; f += $4; k++ } END { print n + 0, f + 3 - k }' $T/*.out)"
else for n in "$@"; do t_$n; done; fi
echo "one: $N ok, $F failed"; [ $F = 0 ]
