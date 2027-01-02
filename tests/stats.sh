#!/bin/bash
# stats.sh <tinydroid binary> <image>: statistics are sent only by a Tinydroid that has a key, only after it has said so, never when they are off, once a day, and they say nothing else than docs/privacy.md.
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); N=0; F=0; P=$T/d/data/system/prefs; TALLY=$T/d/data/system/tally
mkdir -p $T/d/data/app $T/d/data/system $T/p/src $T/p/jni; : > $T/got; : > $P
# the server has a certificate that only this image trusts
cp -al $I $T/i 2> /dev/null || { rm -rf $T/i; cp -a $I $T/i; }; openssl req -x509 -newkey rsa:2048 -nodes -keyout $T/key.pem -out $T/cert.pem -days 2 -subj /CN=stats.test -addext subjectAltName=IP:10.0.2.2 2> $T/openssl.log
cp $T/cert.pem $T/i/system/etc/security/cacerts/$(openssl x509 -in $T/cert.pem -noout -subject_hash_old).0; I=$T/i
python3 - $T > /dev/null 2> $T/server <<'S' &
import http.server, json, ssl, sys
T = sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(s):
        m = json.loads(s.rfile.read(int(s.headers['Content-Length'])))
        with open(T + '/got', 'a') as f: f.write(json.dumps([s.path, dict(s.headers), m]) + '\n')
        a = json.dumps({'results': {e['uuid']: {'result': 'ok'} for e in m['batch']}}).encode()
        s.send_response(int(open(T + '/say').read())); s.send_header('Content-Length', str(len(a))); s.end_headers(); s.wfile.write(a)
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(T + '/cert.pem', T + '/key.pem')
h = http.server.HTTPServer(('127.0.0.1', 0), H); h.socket = c.wrap_socket(h.socket, server_side=True); open(T + '/port', 'w').write(str(h.server_port)); h.serve_forever()
S
W=$!; trap 'kill $W; [ $F = 0 ] && rm -r $T' EXIT; echo 200 > $T/say; until [ -s $T/port ]; do sleep 0.1; done; KEY="https://10.0.2.2:$(cat $T/port) phc_test"
# ---- an app that crashes in many ways, always with something that is nobody's business, and the same one while somebody is still making it ----
cat > $T/p/src/Layar.java <<'J'
package org.example.crash;
import android.opengl.*;
import java.util.Arrays;
public class Layar extends android.app.Activity {
    static native void fall(int how);
    @Override protected void onCreate(android.os.Bundle b) {
        super.onCreate(b);
        android.util.Log.i("Layar", "sees " + (new java.io.File("/data/system/tally").exists() || Arrays.asList(new java.io.File("/data/system").list()).contains("tally")));
        try { crash(getIntent().getStringExtra("how")); } catch (Exception e) { throw new RuntimeException("https://secret.example/", e); }
    }
    static void crash(String how) throws Exception {
        if (how.equals("java")) throw new IllegalStateException("secret"); if (how.equals("none")) return;
        // places that it has made up itself, and one that exists (whoever asks for them first has nothing else afterwards)
        ArithmeticException e = new ArithmeticException("secret"); e.getStackTrace();
        e.setStackTrace(new StackTraceElement[] { new StackTraceElement("secret.Link", "secret", "secret", 1), new StackTraceElement("org.example.crash.Layar", "secret", "secret", 2), new StackTraceElement("org.example.crash.Layar", "crash", "secret", 77) });
        if (how.equals("trace")) throw e;
        // a number that no list has: that is a panic of ours
        java.lang.reflect.Method w = android.os.MessageQueue.class.getDeclaredMethod("nativeWake", long.class); w.setAccessible(true);
        if (how.equals("panic")) w.invoke(null, 99999L);
        // it says so itself, in its own words
        Class<?> c = Class.forName("android.app.ApplicationErrorReport$ParcelableCrashInfo");
        if (how.equals("itself")) { Class.forName("android.app.IActivityManager").getMethod("handleApplicationCrash", android.os.IBinder.class, c).invoke(android.app.ActivityManager.class.getMethod("getService").invoke(null), null, c.getConstructor(Throwable.class).newInstance(e)); System.exit(10); }
        // a game
        if (how.equals("gl")) {
            EGLDisplay d = EGL14.eglGetDisplay(0); EGLConfig[] g = new EGLConfig[1]; int[] n = new int[2]; EGL14.eglInitialize(d, n, 0, n, 1);
            EGL14.eglChooseConfig(d, new int[] { EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT, EGL14.EGL_NONE }, 0, g, 0, 1, n, 0);
            EGLSurface s = EGL14.eglCreatePbufferSurface(d, g[0], new int[] { EGL14.EGL_WIDTH, 8, EGL14.EGL_HEIGHT, 8, EGL14.EGL_NONE }, 0);
            EGL14.eglMakeCurrent(d, s, s, EGL14.eglCreateContext(d, g[0], EGL14.EGL_NO_CONTEXT, new int[] { EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE }, 0)); GLES20.glFinish(); throw e;
        }
        System.loadLibrary("crash"); fall(Integer.parseInt(how));
    }
}
J
echo 'void abort(void), exit(int); void Java_org_example_crash_Layar_fall(void *e, void *c, int how) { if (how == 1) exit(3); if (how == 2) abort(); *(volatile int *)0 = 0; }' > $T/p/jni/crash.c
echo '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="org.example.crash" android:versionCode="1" android:versionName="1.2 (beta)"><uses-sdk android:minSdkVersion="26" android:targetSdkVersion="30" /><application android:label="Zsecret"><activity android:name=".Layar"><intent-filter><action android:name="android.intent.action.MAIN" /><category android:name="android.intent.category.LAUNCHER" /></intent-filter></activity></application></manifest>' > $T/p/AndroidManifest.xml
cp -r $T/p $T/q; rm -r $T/q/jni; sed -i 's/org\.example\.crash/org.example.draft/g' $T/q/src/Layar.java $T/q/AndroidManifest.xml
RELEASE=1 SYS=$I bash tests/apk.sh $T/p $T/crash.apk > $T/crash.log 2>&1 & A=$!; bash tests/apk.sh $T/q $T/draft.apk > $T/draft.log 2>&1 & A="$A $!"
# ---- what has come to the server: message number $1, and one of the functions below ----
cat > $T/look.py <<'E'
import json, os, re, sys, time
T, ID, V, n, what = sys.argv[1:]
got = [json.loads(l) for l in open(T + '/got')]; path, head, m = got[int(n)]; first, *crash = m['batch']
def clean(s, n): return ' '.join(re.sub(r'[^A-Za-z0-9._$:<>+-]', ' ', s).split())[:n].strip()
def line(f, k): return next(l[len(k):].strip(' \t:"\n') for l in open(f) if l.startswith(k))
# this computer, and what is in every event. (Processors for ARM64 do not say a name)
ARM = os.uname().machine in ('aarch64', 'arm64')
MAC = sys.platform == 'darwin'
if MAC:
    import subprocess
    said = lambda k: subprocess.check_output(['/usr/sbin/sysctl', '-n', k], text=True).strip()
    PC = {'os': 'macOS ' + said('kern.osproductversion'), 'pc_ram_gb': round(int(said('hw.memsize')) / (1 << 30)), 'cpu': '' if ARM else clean(said('machdep.cpu.brand_string'), 64), 'threads': os.cpu_count(), 'arch': 'arm64' if ARM else 'x86_64'}
else: PC = {'os': line('/etc/os-release', 'ID=') + ' ' + line('/etc/os-release', 'VERSION_ID='), 'pc_ram_gb': round(int(line('/proc/meminfo', 'MemTotal').split()[0]) / (1 << 20)), 'cpu': '' if ARM else clean(line('/proc/cpuinfo', 'model name'), 64), 'threads': os.cpu_count(), 'arch': 'arm64' if ARM else os.uname().machine}
ALL = {'version': V, 'system': 'macos' if MAC else 'linux', '$ip': '0.0.0.0', '$geoip_disable': True}
def ms(e): return int(e['uuid'].replace('-', '')[:12], 16)
def noon_of(day): return time.strftime('%Y-%m-%dT12:00:00Z', time.gmtime(day * 86400))
def message():
    h = {k.lower(): v for k, v in head.items()}
    assert path == '/i/v1/analytics/events' and h['authorization'] == 'Bearer phc_test' and h['user-agent'] == h['posthog-sdk-info'] == 'tinydroid/' + V, h
    assert set(h) <= {'authorization', 'content-type', 'user-agent', 'posthog-sdk-info', 'posthog-request-id', 'posthog-attempt', 'posthog-request-timestamp', 'host', 'connection', 'accept-encoding', 'content-length'}, h
    assert set(m) == {'created_at', 'batch'}, m
    for e in m['batch']:
        assert set(e) == {'event', 'uuid', 'distinct_id', 'timestamp', 'options', 'properties'} and e['options'] == {'process_person_profile': False}, e
        assert re.fullmatch('[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}', e['uuid']), e
def day():
    p = dict(first['properties']); fps = p.pop('fps', 1)
    assert first['event'] == 'day' and first['distinct_id'] == ID and abs(ms(first) / 1000 - time.time()) < 600, first
    assert 5 < p.pop('ram_mb') < 500 and p.pop('crashes') == 11 and 0 < fps < 200 and p == {**ALL, **PC}, (p, PC)
def crashes():
    want = {('org.example.crash', k): 1 for k in ['java.lang.ArithmeticException', 'SIGSEGV', 'SIGABRT', 'exit 3', 'panic', 'unknown']}; want['org.example.crash', 'java.lang.IllegalStateException'] = 2; want['tinydroid', 'panic'] = 1
    assert {(c['properties']['app'], c['properties']['kind']): c['properties']['times'] for c in crash if c['event'] == 'crash'} == want and len(crash) == len(want), crash
def fields():
    for c in crash: p = dict(c['properties']); assert p.pop('app_version') == {'org.example.crash': '1.2 beta', 'tinydroid': V}[p.pop('app')] and [type(p.pop(k)) for k in ('kind', 'at', 'times')] == [str, str, int] and p == {**ALL, **PC}, (c, PC)
def places():
    at = {(c['properties']['app'], c['properties']['kind']): c['properties']['at'] for c in crash}; own, lib = 'org.example.crash', r'libcrash\.so\+0x[0-9a-f]+( libcrash\.so\+0x[0-9a-f]+)*'
    for k, r in {(own, 'java.lang.IllegalStateException'): r'org\.example\.crash\.Layar\.crash:12 org\.example\.crash\.Layar\.onCreate:9 android\.app\.Activity\.performCreate:\d+', (own, 'java.lang.ArithmeticException'): r'org\.example\.crash\.Layar\.crash:77',
        (own, 'SIGSEGV'): lib, (own, 'SIGABRT'): lib, (own, 'exit 3'): lib, (own, 'panic'): r'core\.src\.[a-z0-9_.]+\.rs:\d+', (own, 'unknown'): '', ('tinydroid', 'panic'): r'host\.src\.main\.rs:\d+'}.items(): assert re.fullmatch(r, at[k]), (k, at[k])
def nobody():
    who = [c['distinct_id'] for c in crash] + [c['distinct_id'] for c in got[0][2]['batch'][1:]]
    assert len(set(who)) == len(who) == 2 * len(crash) and all(re.fullmatch('[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}', w) for w in who) and ID not in json.dumps(crash), who
def noon():
    for c in crash: assert c['timestamp'] in (noon_of(time.time() // 86400), noon_of(time.time() // 86400 - 1)) and time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(ms(c) / 1000)) == c['timestamp'] and ms(c) % 1000 == 0, c
def card():
    p = first['properties']; game, own = crash
    assert (p['fps'], p['gpu'], p['os'], p['pc_ram_gb'], p['threads']) == (60, 'A card 3060', 'linux 1', 16, 8), first
    assert game['properties'] == {**ALL, 'version': '0.1', 'app': 'org.example.game', 'app_version': '7', 'kind': 'SIGSEGV', 'at': 'libgame.so+0x10', 'times': 3, 'os': 'linux 1', 'pc_ram_gb': 16, 'cpu': 'A processor', 'threads': 8, 'arch': 'x86_64', 'gpu': 'A card 3060'}, game
    assert game['timestamp'] == noon_of(20000) and own['timestamp'] == noon_of(20001) and own['properties']['app'] == 'tinydroid' and 'gpu' not in own['properties'], own
globals()[what]()
E
look() { python3 -I $T/look.py $T $ID $(sed -n 's/^version = "\(.*\)"/\1/p' host/Cargo.toml | head -1) $@; }
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; tail -5 $T/log | cut -c1-200; tail -1 $T/got | cut -c1-600; fi; }
run() { $B --sys $I --data $T/d --net --locale en-US --log 4 "$@" > $T/log 2>&1; }
home() { run "${@:2}" --script "until tinydroid.home 20000; $1"; }
# (the script is over when the app is)
crash() { run --open "/data/app/$1.apk intent:#Intent;component=org.example.$1/.Layar;S.how=$2;end" --script "wait 15000" "${@:3}"; }
got() { wc -l < $T/got; }
told() { grep -q 'views: .*"Tinydroid sends statistics"' $T/log; }
# the middle of the view that has this in its line
at() { grep "views: .*$1" $T/log | tail -1 | sed -E 's/.* ([0-9]+),([0-9]+) ([0-9]+)x([0-9]+) .*/\1 \2 \3 \4/' | awk '{ print $1 + $3 / 2, $2 + $4 / 2 }'; }
url() { [ "$(grep -o 'Other("url .*' $T/log)" = 'Other("url https://github.com/zhinea/tinydroid/blob/main/docs/privacy.md")' ]; }
SEEN="until tinydroid.home 5000; wait 300"
# ---- who is told, and what the notice does ----
home "wait 1000; views"; ok "without a key nobody is told" "! told && ! grep -q ^stats $P"
export TINYDROID_STATS=$KEY
home "wait 1000; views" --no-stats; ok "nor with --no-stats" "! told && ! grep -q ^stats $P"
home "wait 1000; views" --no-telemetry; ok "nor with --no-telemetry" "! told && ! grep -q ^stats $P"
echo 9000 0 0 0 > $TALLY; home "$SEEN; views"; ok "the home screen says it" "told"; LINK=$(at 'What is sent, and how') OK=$(at '#button1 "OK"')
home "$SEEN; tap $LINK; wait 2000; views"; ok "the link opens the page about it, in the browser of this computer" "url"
ok "that is no answer: the notice is still there, and nothing was written down or sent" "told && ! grep -q ^stats $P && [ $(got) = 0 ] && [ \"\$(cat $TALLY)\" = '9000 0 0 0' ]"; rm -f $TALLY
home "$SEEN; key 4; wait 300"; ok "whoever has closed it was told" "grep -qxE 'stats=[0-9a-f-]{36}' $P && grep -qx stats-told=2 $P"
: > $P; home "$SEEN; tap $OK; wait 300"; ok "OK closes it, too" "grep -qxE 'stats=[0-9a-f-]{36}' $P && grep -qx stats-told=2 $P && [ $(got) = 0 ]"
# (the first one says that there are keys)
: > $P; home "$SEEN; key 66; key 66; wait 300"; ok "and so does Enter, which is not for the link" "grep -qx stats-told=2 $P && ! grep -q 'Other(.url' $T/log"
# ---- and who was asked by 0.11.4, which has promised numbers without names ----
wait $A; mv $T/crash.apk $T/draft.apk $T/d/data/app/ || cat $T/crash.log $T/draft.log
echo stats=0 > $P; rm -f $TALLY; crash crash java; home "wait 2000; views"; ok "whoever has said no then is not told and not counted" "! told && [ \"\$(grep ^stats $P)\" = stats=0 ] && [ ! -e $TALLY ] && [ $(got) = 0 ]"
ID=5f0c1a52-7d1e-4c22-8333-444455556666; echo stats=$ID > $P; crash crash java; ok "whoever has said yes has the numbers written down, and nothing else" "[[ \"\$(cat $TALLY)\" =~ ^[1-9][0-9]*\ [0-9]+\ [0-9]+\ 1$ ]]"
home "$SEEN; wait 2000; views; tap $OK; wait 300"; ok "but is told now, and until then nothing is sent" "told && [ $(got) = 0 ]"; ok "and keeps the number" "grep -qx stats=$ID $P && grep -qx stats-told=2 $P"
# ---- what is written down about a crash ----
for i in java java trace panic itself 0 1 2; do crash crash $i; done; ok "no app sees the file" "[ -s $TALLY ] && grep -q 'Layar: sees false' $T/log"
cp $TALLY $T/before; crash crash java --no-stats; crash crash java --no-telemetry; ok "with --no-stats and --no-telemetry nothing is counted" "cmp $TALLY $T/before"
crash draft java; ok "an app under development is counted, and nothing more" "[ \"\$(tail -n +3 $TALLY)\" = \"\$(tail -n +3 $T/before)\" ] && [ \$(head -1 $TALLY | cut -d' ' -f4) = 10 ]"
# (a command without what belongs to it: a mistake of ours, and it ends the program)
(home until) 2> /dev/null; ok "neither a message nor a name that is nobody's business is in the file" "[ \$(wc -l < $TALLY) = 10 ] && ! grep -qiE 'secret|draft' $TALLY"
# ---- what is sent ----
echo 503 > $T/say; home "wait 2500"; ok "a server that is busy" "[ $(got) = 1 ] && ! grep -q ^stats-sent $P && [ \$(wc -l < $TALLY) = 10 ]"
echo 200 > $T/say; home "wait 2500"; ok "one message, and nothing waits any more" "[ $(got) = 2 ] && grep -q ^stats-sent $P && [ \$(wc -l < $TALLY) = 2 ]"
home "wait 2500"; ok "and no other one on this day" "[ $(got) = 2 ]"
ok "the message has nothing around it that is not in privacy.md" "look 1 message"; ok "a day has these properties and no others" "look 1 day"
ok "the same crash is one event, and says how often" "look 1 crashes"; ok "a crash has these properties and no others" "look 1 fields"; ok "it says where in the code" "look 1 places"
ok "it carries a number of its own" "look 1 nobody"; ok "and of its time nothing but the day" "look 1 noon"; ok "nothing else has got out" "! grep -qiE 'secret|draft' $T/got"
sed -i s/^stats-sent=.*/stats-sent=1/ $P; home "wait 2500" --no-stats; ok "--no-stats sends nothing" "[ $(got) = 2 ]"
printf '9000 600 10000000000 4\nlinux 1\t16\tA processor\t8\tx86_64\tA card 3060\n20000\t3\t0.1\torg.example.game\t7\tSIGSEGV\tlibgame.so+0x10\tA card 3060\n20001\t1\t0.1\ttinydroid\t0.1\tpanic\tcore.src.lib.rs:1\t\n' > $TALLY
home "wait 2500"; ok "the next day has a message, too, and names the graphics card if a game has used it" "[ $(got) = 3 ] && look 2 card"
# the log has it with its maker and its driver. (Mesa's software driver is one, too)
crash crash gl --gl gpu; G=$(sed -n 's/.*the graphics card draws: \(.*\) ([^()]*), .*/\1/p' $T/log | head -1 | tr -c 'A-Za-z0-9._$:<>+\n-' ' ' | xargs)
if [ -n "$G" ]; then ok "the card has the name that its driver gives it" "[ \"\$(sed -n 2p $TALLY | cut -f6), \$(tail -1 $TALLY | cut -f8)\" = \"$G, $G\" ]"; else echo "no driver for a graphics card here: its name was not tried"; fi
# ---- the settings, on a screen that shows all of them at once (they are the second one on the home screen) ----
rows() { home "wait 300; tap 276 693; wait 700; $1" --size 720x8000; }
rows views; ROW=$(at '(Send statistics)') LINK=$(at 'What is sent, and how'); rows "tap $LINK; tap $ROW; wait 300"; ok "the settings have the link" "url"
ok "off there, and what waits is gone" "[ \"\$(grep ^stats $P)\" = stats=0 ] && [ ! -e $TALLY ]"
rows "tap $ROW; wait 300"; ok "on again there, with another number" "grep -qxE 'stats=[0-9a-f-]{36}' $P && ! grep -q $ID $P && grep -qx stats-told=2 $P"
# ---- the Windows program, on GitHub's computers, if it and Wine are there: a process that breaks leaves the last word to the one after it ----
. tools/dev/env.sh; [ "$GITHUB_ACTIONS" ] && [ -f "$EXE" ] && [ -d "$WSYS/system" ] && command -v "$WINE" > /dev/null || { echo "not a computer of GitHub, or no Windows program, no image for it or no Wine here: not tried under Wine"; EXE=; }
if [ -n "$EXE" ]; then
  export DISPLAY=${DISPLAY:-:77} TINYDROID_GL=cpu; mkdir -p $T/w/data/app $T/w/data/system; cp $T/d/data/app/crash.apk $T/w/data/app/; printf "stats=$ID\nstats-told=2\n" > $T/w/data/system/prefs
  # breaks once in this way, and is there again
  breaks() { : > $T/w/tinydroid.log; T=60 bash tools/dev/win.sh $T/w --net --no-adb --open "/data/app/crash.apk intent:#Intent;component=org.example.crash/.Layar;S.how=none;end" --prop debug.crash=$1,1 > $T/log 2>&1 &
    for i in $(seq 200); do [ "$(grep -ac '^---- .*: /data/app/crash.apk' $T/w/tinydroid.log)" = 2 ] && [ "$(cut -d' ' -f4 $T/w/data/system/tally 2> /dev/null | head -1)" = $2 ] && break; sleep 0.2; done; sleep 1; pkill -9 -f "Z:$T/w( |\$)"; wait $! 2> /dev/null; }
  how() { sed -n "$1" $T/w/data/system/tally | cut -f$2 | tr '\t' '|' | sed -E 's/0x[0-9a-f]+$/0x/; s/:[0-9]+$/:/' | xargs; }
  breaks address 1; breaks panic 2; ok "Wine: how the program has broken, and in which app" "[ \"\$(how '3,9p' 2,4-7)\" = '1|org.example.crash|1.2 beta|SIGSEGV|tinydroid+0x 1|org.example.crash|1.2 beta|panic|host.src.win.check.rs:' ]"
  ok "Wine: and on what kind of computer" "[[ \"\$(how 2p 1,4,5)\" =~ ^Windows\ 10\.0\.[0-9]+\|$(getconf _NPROCESSORS_ONLN)\|x86_64$ ]]"
fi
echo "stats: $N ok, $F failed"; [ $F = 0 ]
