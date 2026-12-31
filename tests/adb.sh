#!/bin/bash
# adb.sh <tinydroid binary> <image>: drive Tinydroid with Google's own adb client. ADB=<client>, APPS=<folder with F-Droid APKs>
# RUN=<command that starts the binary with --data D and more arguments> replaces the plain start, for Wine
BIN=$(realpath "$1"); IMG=$(realpath "$2"); ADB=${ADB:-${TOOLS:-$HOME/tinydroid-tools}/platform-tools/adb}; APPS=${APPS:-${TOOLS:-$HOME/tinydroid-tools}/fdroid}
cd "$(dirname "$0")/.."; export TOOLS=${TOOLS:-$HOME/tinydroid-tools}
export ANDROID_ADB_SERVER_PORT=${ANDROID_ADB_SERVER_PORT:-15037} HOME=${ADBHOME:-/tmp/adbhome} ANDROID_ADB_LOG_PATH=${ADBHOME:-/tmp/adbhome}/log
mkdir -p $HOME
P=${PORT:-6200}; D=$(mktemp -d); N=0; F=0
a() { timeout ${LIMIT:-40} $ADB -s localhost:$P "$@"; }
ok() { N=$((N + 1)); }
no() { F=$((F + 1)); echo "FAILED: $1"; [ -n "$2" ] && echo "$2" | head -${LINES_:-6} | cut -c1-300 | sed 's/^/    /'; }
# is <what> <expected> <command...>: output (without the last end of line) equals; like: matches a regular expression
is() { local w=$1 e=$2 r; shift 2; r=$("$@" 2>&1); if [ "$r" = "$e" ]; then ok; else no "$w" "$r"; fi; }
like() { local w=$1 e=$2 r; shift 2; r=$("$@" 2>&1); if grep -qE -- "$e" <<< "$r"; then ok; else no "$w" "$r"; fi; }
code() { local w=$1 e=$2 r; shift 2; "$@" > $D/out 2>&1; r=$?; if [ $r = $e ]; then ok; else no "$w: exit code $r, not $e" "$(cat $D/out)"; fi; }
# (its own memory: pages of files come and go as Linux likes)
rss() { awk '/^RssAnon/ { print $2 }' /proc/$M/status 2> /dev/null; }
mkdir -p $D/data/data/app
go() {
    if [ -n "$RUN" ]; then $RUN $D/data --adb $P ${ARGS:---script "wait 600000"} >> $D/log 2>&1 & M=$!
    else $BIN --sys $IMG --data $D/data --adb $P --log 4 --script "wait 600000" >> $D/log 2>&1 & M=$!; fi
}
# opened <package>: wait until this app is there
opened() { for i in $(seq 60); do [ "$(a shell pidof $1 2> /dev/null)" = 4321 ] && break; sleep 0.3; done; }
go
$ADB start-server > /dev/null 2>&1
# ---- connecting ----
# garbage on the port first
for i in $(seq 100); do (exec 3<> /dev/tcp/127.0.0.1/$P) 2> /dev/null && break; sleep 0.2; done
(exec 3<> /dev/tcp/127.0.0.1/$P; printf 'GET / HTTP/1.1\r\nHost: localhost\r\n\r\n' >&3; timeout 1 cat <&3 > /dev/null); (exec 3<> /dev/tcp/127.0.0.1/$P; head -c 100000 /dev/urandom >&3) 2> /dev/null
sleep ${BOOT:-3}
like "connect" "connected to localhost:$P" $ADB connect localhost:$P
like "devices" "localhost:$P +device product:tinydroid model:Tinydroid device:tinydroid" $ADB devices -l
is "get-state" "device" a get-state
R0=$(rss)
# ---- shell ----
is "echo" "hello world" a shell echo hello world
is "quotes" 'a  b $HOME "c"' a shell "echo 'a  b \$HOME \"c\"'"
code "exit code" 7 a shell exit 7
code "false" 1 a shell false
code "unknown command" 127 a shell nosuchthing
like "unknown command says so" "/system/bin/sh: nosuchthing: inaccessible or not found" a shell nosuchthing
is "pipe" "3" a shell "printf 'a\nb\nc\n' | wc -l"
is "three programs" "2 x" a shell "printf 'x\ny\nx\n' | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//'"
is "variables" "1-two-3" a shell 'a=1; b=two; echo $a-${b}-$((a + 2))'
is "substitution" "/data/local" a shell 'echo $(dirname /data/local/tmp)'
is "for and if" "1 odd 3 odd" a shell 'for i in 1 2 3; do if [ $((i % 2)) = 1 ]; then echo -n "$i odd "; fi; done | sed "s/ $//"'
is "while read" "<a><b c>" a shell 'printf "a\nb c\n" | while read l; do echo -n "<$l>"; done'
is "and, or" "yes no" a shell 'true && echo -n "yes "; false || echo no'
is "stderr apart" "" bash -c "$ADB -s localhost:$P shell 'ls /nothing' 2> /dev/null"
like "stderr" "No such file or directory" a shell ls /nothing
is "redirection" "one two" a shell 'cd /data/local/tmp; echo one > r.txt; echo two >> r.txt; cat r.txt | tr "\n" " " | sed "s/ $//"; rm r.txt'
is "stdin" "$(seq 1 20000 | md5sum | cut -d' ' -f1)" bash -c "seq 1 20000 | $ADB -s localhost:$P shell md5sum | cut -d' ' -f1"
is "glob" "/system/etc/fonts.xml" a shell 'echo /system/etc/fon*[l]'
is "exec-out keeps bytes" "0a0d0a00ff" bash -c "$ADB -s localhost:$P exec-out \"printf '\\\\n\\\\r\\\\n\\\\000\\\\377'\" | od -An -tx1 | tr -d ' \n'"
is "getprop" "30" a shell getprop ro.build.version.sdk
is "boot completed" "1" a shell getprop sys.boot_completed
like "getprop lists" "\[ro.product.model\]: \[Tinydroid\]" a shell getprop
like "id" "^uid=2000\(shell\)" a shell id
like "uname" "^Linux .*aarch64" a shell uname -a
like "ls -l" "^d.* data$" a shell ls -l /
like "ps" "4321 .*id.tinydroid.home" a shell ps -A
like "df" "/data" a shell df
like "find" "^/system/etc/fonts.xml$" a shell "find /system/etc -maxdepth 1 -name 'fo*s.xml'"
like "grep" "^processor" a shell "cat /proc/cpuinfo | grep -i PROC"
is "terminal" "$(printf 'x\r\n')" bash -c "$ADB -s localhost:$P shell -tt echo x < /dev/null"
is "interactive" "42" bash -c "printf 'cd /data\necho \$((6 * 7))\nexit 0\n' | $ADB -s localhost:$P shell"
# ---- files ----
head -c 20000000 /dev/urandom > $D/big; S=$(md5sum < $D/big | cut -d' ' -f1)
like "push" "1 file pushed" a push $D/big /data/local/tmp/big
is "push: checksum there" "$S" a shell "md5sum -b /data/local/tmp/big"
like "pull" "1 file pulled" a pull /data/local/tmp/big $D/back
is "pull: checksum here" "$S" bash -c "md5sum < $D/back | cut -d' ' -f1"
is "exec-in, exec-out" "$S" bash -c "$ADB -s localhost:$P exec-out cat /data/local/tmp/big | md5sum | cut -d' ' -f1"
mkdir -p $D/dir/sub/deep $D/dir/empty; echo 1 > $D/dir/one; echo 2 > $D/dir/sub/two; echo 3 > "$D/dir/sub/deep/th ree"
like "push a folder" "3 files pushed" a push $D/dir /sdcard/
is "folder there" "1 2 3" a shell 'cat /sdcard/dir/one /sdcard/dir/sub/two "/sdcard/dir/sub/deep/th ree" | xargs'
like "pull a folder" "3 files pulled" a pull /sdcard/dir $D/dir2
is "folder is the same" "" diff -r $D/dir/sub $D/dir2/sub
like "ls over sync" " dir$" a ls /sdcard/
like "push to a place that is read-only" "Read-only file system" a push $D/dir/one /system/x
# what the system keeps is nobody's business, not even that of a shell
echo secret > $D/data/data/system/app-accounts
like "accounts: cat" "Permission denied" a shell "cat /data/system/app-accounts"
like "accounts: pull" "Permission denied" a pull /data/system/app-accounts $D/app-accounts
like "accounts: ls" "Permission denied" a shell "ls -a /data/system"
like "accounts: another place" "Permission denied" a shell "mv /data/system /data/local/tmp/s"
is "accounts: still there" "secret" cat $D/data/data/system/app-accounts; rm $D/data/data/system/app-accounts
code "rm -r" 1 a shell "rm -r /sdcard/dir; ls /sdcard/dir"
a shell rm /data/local/tmp/big
# ---- apps ----
A1=$(ls -d $APPS/org.billthefarmer.editor_*/base.apk); A2=$(ls -d $APPS/com.tananaev.calculator_*/base.apk)
like "install" "^Success" a install $A1
like "install a second one" "^Success" a install -r $A2
sleep 1
like "pm list" "^package:org.billthefarmer.editor$" a shell pm list packages -3
like "pm path" "^package:/data/app/.*\.apk$" a shell pm path com.tananaev.calculator
# who installs from outside is nobody's store, whatever he says
like "install in the name of a store" "^Success \(-i was left out: only an app that installs another one counts as its installer\)$" a install -r -i org.fdroid.fdroid $A2
is "nobody has brought it" "package:com.tananaev.calculator  installer=null" a shell pm list packages -i com.tananaev.calculator
like "nor is it said afterwards" "set-installer: not in Tinydroid" a shell pm set-installer com.tananaev.calculator org.fdroid.fdroid
echo "no app" > $D/no.apk
if [ -n "$PARTS" ]; then
    like "install-multiple" "^Success" a install-multiple $PARTS/base.apk $PARTS/config.arm64_v8a.apk $PARTS/config.in.apk $PARTS/feature.apk
    is "all parts are there" "4" bash -c "$ADB -s localhost:$P shell pm path id.tinydroid.split | grep -c '^package:/data/app/id.tinydroid.split/.*apk'"
    like "a part alone is no app" "INSTALL_FAILED_MISSING_SPLIT" a install -r $PARTS/base.apk
    like "uninstall takes all parts" "^Success" a uninstall id.tinydroid.split
fi
like "install of something else" "INSTALL_PARSE_FAILED" a install $D/no.apk
like "resolve-activity" "^com.tananaev.calculator/" a shell cmd package resolve-activity --brief com.tananaev.calculator
like "am start over a change of apps" "^Starting: Intent .*com.tananaev.calculator" a shell am start -n "$(a shell cmd package resolve-activity --brief com.tananaev.calculator | tail -1)"
# the same connection goes on
for i in $(seq 40); do [ "$(a shell pidof com.tananaev.calculator 2> /dev/null)" = 4321 ] && break; sleep 0.5; done
is "the app runs" "4321" a shell pidof com.tananaev.calculator
sleep ${DRAW:-3}
like "focus" "mCurrentFocus=.*com.tananaev.calculator" a shell dumpsys window
like "activities" "ResumedActivity.*com.tananaev.calculator" a shell dumpsys activity activities
a exec-out screencap -p > $D/a.png
is "screencap" "PNG image data, 720 x 1280, 8-bit/color RGB, non-interlaced" file -b $D/a.png
is "screencap is complete" "720 1280" python3 -I -c "
import zlib, struct, sys
d = open('$D/a.png', 'rb').read(); i = 8; z = b''
while i < len(d):
    n, k = struct.unpack('>I4s', d[i:i + 8]); b = d[i + 8:i + 8 + n]
    assert zlib.crc32(k + b) == struct.unpack('>I', d[i + 8 + n:i + 12 + n])[0]
    if k == b'IHDR': w, h = struct.unpack('>II', b[:8])
    if k == b'IDAT': z += b
    i += 12 + n
assert len(zlib.decompress(z)) == (w * 3 + 1) * h; print(w, h)"
like "screencap to a file" "PNG image" a shell "screencap -p /sdcard/s.png; file /sdcard/s.png"
code "input leaves a released app alone" 1 a shell "input tap 100 900"
like "am start of what is not there" "does not exist" a shell am start -n com.tananaev.calculator/.Nothing
like "logcat -d" "^[0-9-]+ [0-9:.]+ +4321 +[0-9]+ [VDIWEF] " a logcat -d
is "log and logcat" "I/hallo   : a  b" bash -c "$ADB -s localhost:$P shell 'log -t hallo \"a  b\"'; $ADB -s localhost:$P logcat -d -v tag -s hallo:I | tail -1"
(timeout 6 $ADB -s localhost:$P logcat -v raw -s live:V > $D/live 2>&1 &) ; sleep 1.5; a shell "log -t live first; log -t dead other; log -t live second"; sleep 1.5
is "logcat live" "first second" bash -c "grep -v beginning $D/live | xargs"
code "logcat -c" 0 a logcat -c
like "dumpsys meminfo" "TOTAL: +[0-9]{4,}" a shell dumpsys meminfo com.tananaev.calculator
like "dumpsys package" "versionName=" a shell dumpsys package com.tananaev.calculator
is "wm size" "Physical size: 720x1280" a shell wm size
a shell settings put system user_rotation 1; sleep 1
like "turned" "mCurrentRotation=ROTATION_90" a shell dumpsys window
a exec-out screencap -p > $D/a.png
is "screencap, turned" "PNG image data, 1280 x 720, 8-bit/color RGB, non-interlaced" file -b $D/a.png
is "wm size stays" "Physical size: 720x1280" a shell wm size
a shell cmd window set-user-rotation lock 0; sleep 1
like "turned back" "mCurrentRotation=ROTATION_0" a shell dumpsys window
like "settings" "^128$" a shell settings get system screen_brightness
# ---- settings, what apps may do, what providers have, what is on the screen ----
is "settings: put, get, list" "7 7" a shell 'settings put global test 7; echo $(settings get global test) $(settings list global | sed -n s/^test=//p)'
is "content query" "Row: 0 name=test, value=7" a shell "content query --uri content://settings/global --projection name:value --where \"name='test'\""
is "content insert and delete" "there null" a shell 'content insert --uri content://settings/system --bind name:s:test2 --bind value:s:there; a=$(settings get system test2); content delete --uri content://settings/system --where "name=\"test2\""; echo $a $(settings get system test2)'
is "appops" "CAMERA: ignore" a shell 'appops set com.tananaev.calculator CAMERA ignore; appops get com.tananaev.calculator CAMERA'
like "dumpsys dbinfo" "^Applications Database Info:|^\*\* Database info" a shell dumpsys dbinfo com.tananaev.calculator
like "home" "^Starting: " a shell am start -a android.intent.action.MAIN -c android.intent.category.HOME
for i in $(seq 40); do [ "$(a shell pidof id.tinydroid.home 2> /dev/null)" = 4321 ] && break; sleep 0.5; done
is "back home" "4321" a shell pidof id.tinydroid.home
like "monkey" "Events injected: 1" a shell monkey -p org.billthefarmer.editor 1
for i in $(seq 40); do [ "$(a shell pidof org.billthefarmer.editor 2> /dev/null)" = 4321 ] && break; sleep 0.5; done
is "monkey opened it" "4321" a shell pidof org.billthefarmer.editor
like "uninstall" "^Success" a uninstall org.billthefarmer.editor
for i in $(seq 40); do [ "$(a shell pidof id.tinydroid.home 2> /dev/null)" = 4321 ] && break; sleep 0.5; done
is "gone" "" a shell "pm list packages org.billthefarmer; ls -d /data/user/0/org.billthefarmer.editor 2> /dev/null"
like "uninstall of what is not there" "Failure" a uninstall org.nothing
is "settings stay" "7 Deleted 1 rows null" a shell 'echo $(settings get global test) $(settings delete global test) $(settings get global test)'
is "appops stay" "CAMERA: ignore Reset all modes for: user 0, package com.tananaev.calculator No operations. Default mode: allow" a shell 'echo $(appops get com.tananaev.calculator CAMERA) $(appops reset com.tananaev.calculator; appops get com.tananaev.calculator CAMERA)'
# ---- apps that are tested from outside ----
for x in suite outside; do [ -f target/$x.apk ] && [ -z "$(find tests/$x tests/apk.sh -newer target/$x.apk -type f)" ] || bash tests/apk.sh tests/$x target/$x.apk > /dev/null; a install target/$x.apk > /dev/null; done
is "pm list instrumentation" "instrumentation:id.tinydroid.outside/id.tinydroid.outside.Outside (target=id.tinydroid.suite) instrumentation:id.tinydroid.suite/id.tinydroid.suite.Instrument (target=id.tinydroid.suite)" bash -c "$ADB -s localhost:$P shell pm list instrumentation | sort | xargs -d '\n'"
like "am instrument of what is not there" "INSTRUMENTATION_FAILED: id.tinydroid.suite/id.tinydroid.suite.Nothing" a shell am instrument -w id.tinydroid.suite/.Nothing
LINES_=40 like "am instrument: fingers, keys, eyes, a shell" "^6 ok, 0 failed" a shell am instrument -w -e word "'one two'" id.tinydroid.suite/.Instrument
like "am instrument: tests in an app of their own" "^INSTRUMENTATION_RESULT: results=id.tinydroid.outside looks at id.tinydroid.suite.Instrument.Screen of id.tinydroid.suite, own class true, own archive true, archives apart true" a shell am instrument -w -r id.tinydroid.outside
opened id.tinydroid.home
is "home after the tests" "4321" a shell pidof id.tinydroid.home
is "half a message while the app changes" "4321 4321 4321 ended" python3 -I tests/adb.py halves $P
opened id.tinydroid.home
like "forward to a socket nobody has" "^[0-9]*$" a forward tcp:0 localabstract:nothing
# ---- there is no root ----
is "root" "adbd cannot run as root in production builds" a root
is "unroot" "adbd not running as root" a unroot
is "who a shell is" "2000 shell shell u:r:shell:s0" a shell 'echo $(id -u) $(whoami) $USER $(id -Z)'
like "su" "/system/bin/sh: su: inaccessible or not found" a shell 'su -c id'
like "stop needs root" "must be root" a shell stop
is "setprop" "one  two" a shell "setprop debug.attempt 'zero'; setprop debug.attempt 'one  two'; setprop persist.log.attempt three; getprop debug.attempt"
like "setprop of what never changes" "failed to set property" a shell setprop ro.product.model other
like "setprop of what is not the shell's" "failed to set property" a shell setprop gsm.operator.numeric 51010
like "setprop of a name that is none" "invalid character" a shell "setprop 'a b' c"
a shell am start -n "$(a shell cmd package resolve-activity --brief com.tananaev.calculator | tail -1)" > /dev/null; opened com.tananaev.calculator
is "what was set stays in the next app" "one two three" a shell 'echo $(getprop debug.attempt) $(getprop persist.log.attempt)'
# ---- a big file must not take memory ----
if [ -z "$RUN" ]; then
    # a small one goes first: a device at rest has given back the pages of files that any transfer needs, and they are not what this is about
    head -c 1000000 /dev/zero > $D/little; for i in 1 2 3; do a push $D/little /data/local/tmp/huge; a pull /data/local/tmp/huge $D/little; done > /dev/null 2>&1
    head -c 100000000 /dev/zero | tr '\0' 'x' > $D/huge; R1=$(rss); X=$R1
    a push $D/huge /data/local/tmp/huge > /dev/null 2>&1 & while kill -0 $! 2> /dev/null; do r=$(rss); [ "${r:-0}" -gt $X ] && X=$r; sleep 0.02; done
    a pull /data/local/tmp/huge $D/huge2 > /dev/null 2>&1 & while kill -0 $! 2> /dev/null; do r=$(rss); [ "${r:-0}" -gt $X ] && X=$r; sleep 0.02; done
    cmp -s $D/huge $D/huge2 && ok || no "100 MB there and back"
    [ $((X - R1)) -le 1200 ] && ok || no "100 MB took $((X - R1)) KiB more"
    echo "memory: $R1 KiB before 100 MB went there and back, at most $X KiB on the way"
    a shell rm /data/local/tmp/huge
fi
like "still there" "localhost:$P[[:space:]]+device" $ADB devices
# ---- a new start ----
if [ -z "$RUN" ]; then
    kill $M; wait $M 2> /dev/null; go
    for i in $(seq 60); do $ADB connect localhost:$P 2> /dev/null | grep -q "connected to" && [ "$(a shell pidof id.tinydroid.home 2> /dev/null)" = 4321 ] && break; sleep 0.3; done
    is "what begins with persist. stays, and the rest does not" "[] [three]" a shell 'echo "[$(getprop debug.attempt)] [$(getprop persist.log.attempt)]"'
fi
$ADB disconnect localhost:$P > /dev/null; [ -n "$KEEP" ] || $ADB kill-server
kill $M 2> /dev/null; wait $M 2> /dev/null
grep -E "panicked|SIGSEGV" $D/log | head -5; cp $D/log /tmp/adb.log; cp $D/a.png /tmp/adb.png 2> /dev/null; rm -rf $D
# ---- what a program may do to apps, and the tools of developers: with an app of our own, on a new device ----
if [ -z "$RUN" ]; then r=$(ADB=$ADB PORT=$((P + 100)) python3 tests/adb.py "$BIN" "$IMG"); [[ "$r" =~ [0-9]+\ ok,\ [0-9]+\ failed$ ]] || r+=$'\n0 ok, 1 failed'; echo "$r" | sed '$d'; r=$(tail -1 <<< "$r"); N=$((N + $(cut -d' ' -f1 <<< "$r"))); F=$((F + $(cut -d' ' -f3 <<< "$r"))); fi
echo "adb: $N ok, $F failed"; [ $F = 0 ]
