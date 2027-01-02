#!/bin/bash
# keys.sh <tinydroid binary> <image>: keys that stand for fingers and for other keys, as whoever sits at the window has chosen it for an app (core/src/keymap.rs), and the layer in which that is done.
B=$(realpath "$1"); I=$(realpath "$2"); cd "$(dirname "$0")/.."; T=$(mktemp -d); K=$T/d/data/system/keys/id.tinydroid.suite; N=0; F=0
ok() { if eval "$2"; then N=$((N + 1)); else F=$((F + 1)); echo "FAILED: $1"; if [ -n "$3" ]; then tail -20 $3; else grep -o 'touches: .*' $T/log | tail -${L:-12}; fi | cut -c1-300; fi; }
mkdir -p $T/d/data/app ${K%/*}; cp target/suite.apk $T/d/data/app/
run() { $B --sys $I --data $T/d --log 4 --locale en-US --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Touches;end' --script "until Touches 20000; wait 200; $1" > $T/log 2>&1; }
# what came of it, one after the other, without the moves in between
came() { grep -o 'touches: .*\.$' $T/log | grep -v ": move" | sed 's/touches: //; s/\.$//' | paste -sd'|'; }
# Ctrl+Shift+F9 opens the layer in which a map is made, and closes it again (E: without the keys that are held for it)
E="board 0 139 4097; board 1 139; wait 500"; Z="board 0 113 4096; board 0 59 4097; board 0 139 4097; board 1 139 4097; board 1 59; board 1 113; wait 300"
# lines that nobody understands do no harm
printf 'tap 51 0.25 0.5\nturbo 51 0.1 0.1\ntap 52 7 x\nswipe 33 0.5 0.75 0.5 0.25\nstick 19 21 20 22 0.25 0.75 0.1\nkey 38 66\ntap 4 0.5 0.5\n' > $K
run "board 0 51; board 0 51; wait 100; board 1 51"
ok "a key is a finger, once, for as long as it is down" "[ \"\$(came)\" = 'down 0: 0@180,640|up 0: 0@180,640' ]"
run "press 500 300 50; board 0 51; release 500 300; board 1 51"
ok "a finger of a key and that of the mouse" "[ \"\$(came)\" = 'down 0: 0@500,300|pointer_down 1: 0@500,300 1@180,640|pointer_up 0: 0@500,300 1@180,640|up 1: 1@180,640' ]"
run "board 0 19; wait 50; board 0 22; wait 50; board 1 19; board 1 22"
ok "a stick" "[ \"\$(came)\" = 'down 0: 0@180,960|up 0: 0@252,960' ] && grep -o 'move 0: .*' $T/log | paste -sd' ' | grep -q '0@180,888\..*0@231,909\..*0@252,960\.'"
run "board 0 33; board 1 33; wait 400"
ok "a swipe" "[ \"\$(came)\" = 'down 0: 0@360,960|up 0: 0@360,320' ] && [ \$(grep -c 'touches: move 0: 0@360' $T/log) -ge 3 ]"
run "board 0 38; board 1 38; board 0 30; board 1 30; key 51"
ok "another key, one without an entry, and one that a program sends" "[ \"\$(came)\" = 'key 66 down|key 66 up|key 30 down|key 30 up|key 51 down|key 51 up' ]"
run "board 0 51; tap 360 1230; board 1 51; board 0 51; board 1 51"
ok "whoever writes text has all keys, and no finger stays" "[ \"\$(came)\" = 'down 0: 0@180,640|pointer_down 1: 0@180,640 1@360,1230|pointer_up 1: 0@180,640 1@360,1230|up 0: 0@180,640|key 51 down|key 51 up' ]"
run "board 0 51; board 0 3; board 1 3; wait 300"
ok "an app that is left has no finger on it" "[ \"\$(came)\" = 'down 0: 0@180,640|up 0: 0@180,640' ]"
run "board 0 51; $E; board 0 51; board 1 51; $E; board 0 51; board 1 51"
ok "nor has one above which the layer opens" "[ \"\$(came)\" = 'down 0: 0@180,640|up 0: 0@180,640|down 0: 0@180,640|up 0: 0@180,640' ]"
run "board 0 51; rotate 1; wait 1000; board 1 51; board 0 51; board 1 51; rotate 0; wait 300"
ok "nor one that is held another way" "came | grep -qE '^down 0: 0@180,640(\|(up|cancel) 0: 0@[0-9,]+)?\|down 0: 0@320,360\|up 0: 0@320,360$'"
mv $K $T/map; for i in $(seq 0 10); do echo "tap $((29 + i)) 0.$((10 + i)) 0.5"; done > $K
run "$(for a in 0 1; do for i in $(seq 29 39); do echo "board $a $i;"; done; done) board 0 29; board 1 29"
ok "ten fingers, and no more" "[ \$(came | grep -o pointer_down | wc -l) = 9 ] && came | grep -qE '\|up 9: 9@137,640\|down 0: 0@72,640\|up 0: 0@72,640$'"
mv $T/map $K; echo off >> $K; run "board 0 51; board 1 51"
ok "a map that is off" "[ \"\$(came)\" = 'key 51 down|key 51 up' ]"

# the middle of what says this on the screen
spot() { grep -a "W views: .* \"$1\" size" $T/log | tail -1 | sed -E 's/.* ([0-9]+),([0-9]+) ([0-9]+)x([0-9]+) .*/\1 \2 \3 \4/' | { read x y w h && echo "$((x + w / 2)) $((y + h / 2))"; }; }
# the panel behind the three dots below the picture (Quick.java): what is chosen there counts, Back and a click beside it close it, and the app hears of none of that
run "quick; views"; A=$(spot "Show FPS"); R=$(spot 90); P=$T/d/data/system/prefs
ok "the quick settings" "[ -n \"$A\" ] && [ -n \"$R\" ] && [ -n \"$(spot 'Open APK')\" ] && [ -n \"$(spot 'Settings')\" ]"
run "quick; tap $A; tap $R; key 4; wait 200; tap 360 900; quick; tap 360 100; wait 200; tap 360 800"
ok "what is chosen there counts, and the app goes on" "grep -qx meter=1 $P && grep -qx fps=90 $P && [ \"\$(came)\" = 'down 0: 0@360,900|up 0: 0@360,900|down 0: 0@360,800|up 0: 0@360,800' ]"
sed -i '/^meter=/d; /^fps=/d' $P
# it is as big as other windows of the computer and not as the picture: so many pixels of the monitor to an inch, whatever one of the device is there. It follows when the window gets another size, and what is closed stays closed
run "quick; views; key 4; wait 200; quick 160 1; views; spread 200 1.5; views; key 4; wait 200; spread 160 1; views"
H=$(grep -a 'W views: .* "Settings" size' $T/log | sed -E 's/.* [0-9]+,[0-9]+ [0-9]+x([0-9]+) .*/\1/' | paste -sd' '); ok "the quick settings do not grow with the picture ($H)" "[ '$H' = '72 36 45' ]"

# the layer in which a map is made: it is above the app, which hears nothing of what is pressed and clicked there
has() { [ "$(paste -sd'|' $K)" = "$1" ]; }
rm $K; run "$E; views; board 0 35; board 1 35; tap 360 900; board 0 33; board 1 33; swipe 360 500 600 500 200; $E; board 0 35; wait 60; board 1 35; wait 100"
ok "a place and a swipe are made in the app" "has 'tap 35 0.5000 0.7031|swipe 33 0.5000 0.3906 0.8333 0.3906' && [ \"\$(came)\" = 'down 0: 0@360,900|up 0: 0@360,900' ]"
S=$(spot Stick); A=$(spot "Another key"); run "$E; tap $S; tap 180 1000; tap $A; board 0 38; board 1 38; board 0 66; board 1 66; $E"
ok "a stick and another key" "has 'tap 35 0.5000 0.7031|swipe 33 0.5000 0.3906 0.8333 0.3906|stick 51 29 47 32 0.2500 0.7813 0.1500|key 38 66'"
M=$(paste -sd'|' $K); run "$E; tap $A; board 0 36; board 1 36; $Z; board 0 36; board 1 36"
ok "Ctrl and Shift close the layer and are not chosen by that" "has '$M' && [ \"\$(came)\" = 'key 36 down|key 36 up' ]"
cp $K $T/map; run "$E; board 0 59; board 1 59; tap 100 400; $Z"
ok "but alone they are keys like others" "has '$M|tap 59 0.1389 0.3125'"; mv $T/map $K
run "$E; key 61; key 61; wait 300; say closes; $E"
ok "a field for text that gets the focus below the layer takes no key away from it" "[ \"\$(grep -oE 'typing [01]|== closes' $T/log | paste -sd' ')\" = '== closes typing 1' ]"
run "$E; board 0 35; board 1 35; tap 100 400; wait 200; views; board 0 4; board 1 4; $E"
ok "a key that is used already is asked about, and Esc leaves it as it is" "grep -q 'G is used already. Replace it?' $T/log && grep -q '^tap 35 0.5000 0.7031$' $K"
R=$(spot Replace); run "$E; board 0 35; board 1 35; tap 100 400; wait 200; tap $R; $E"
ok "and replaced" "grep -q '^tap 35 0.1389 0.3125$' $K && [ \$(grep -c ' 35 ' $K) = 1 ]"
run "$E; tap 100 400; wait 200; views; tap $R; $E"
ok "a circle that is clicked can be deleted" "grep -q 'Delete G?' $T/log && ! grep -q ' 35 ' $K && [ \$(wc -l < $K) = 3 ]"
# the page in the settings: it shows the app, its map is switched off and on again there, and from there the app opens with the layer above it. It counts what counts:
printf 'tap 820 0 0\nkey 42 800\ntap 40 0.5 NaN\ntap 41 1.5 0.5\nkey 42 1000\ntap 3 0.5 0.5\nswipe 4 0 0 1 1\n' >> $K
# (its line is the eleventh that can be chosen in the settings)
page() { $B --sys $I --data $T/d --log 4 --locale en-US --open '/system/app/home.apk intent:#Intent;component=android/tinydroid.Setup;end' --script "until Setup 20000; wait 300; $(printf 'key %d; ' 20 20 20 20 20 20 20 20 20 20 20 66) wait 700; $1" > $T/log 2>&1; }
page views; C=$(grep -a 'W views: .*CheckBox' $T/log | tail -1 | sed -E 's/.* ([0-9]+),([0-9]+) ([0-9]+)x([0-9]+) .*/\1 \2 \3 \4/' | { read x y w h && echo "$((x + w / 2)) $((y + h / 2))"; }); P=$(spot "6 keys")
ok "the page in the settings" "grep -q '\"Suite\" size' $T/log && [ -n \"$C\" ] && [ -n \"$P\" ]"
page "tap $C; views"; ok "a map is switched off" "grep -qx off $K && grep -q '\"Off\" size' $T/log"
page "tap $C; tap $P; wait 300; views"; ok "and on" "! grep -qx off $K && grep -q '\"Copy to another app\" size' $T/log"
page "tap $P; wait 300; tap $(spot Edit); until KeyEditor 20000; wait 300"
ok "from there the app opens, with the layer above it" "grep -q 'Drawn(\"KeyEditor' $T/log"

# A gamepad button and the letter on it are different keys.
rm -f $K
run "$E; board 0 800; board 1 800; tap 360 900; $E; board 0 800; board 0 800; board 1 820; board 0 29; board 1 29"
ok "a gamepad button in the editor, held and then disconnected" "has 'tap 800 0.5000 0.7031' && [ \"\$(came)\" = 'down 0: 0@360,900|up 0: 0@360,900|key 29 down|key 29 up' ]"
run "$E; board 0 800; board 1 800; tap 100 400; wait 250; views; board 0 4; board 1 4; $E; board 0 800; board 1 800"
ok "the binding survives a restart and declining a replacement" "grep -q 'is used already' $T/log && has 'tap 800 0.5000 0.7031' && [ \"\$(came)\" = 'down 0: 0@360,900|up 0: 0@360,900' ]"
echo off >> $K
run "board 0 800; board 1 800; key 29"
ok "a disabled pad sends nothing and a program still sends keys" "[ \"\$(came)\" = 'key 29 down|key 29 up' ]"

# ---- the page of --serve: something that speaks as it does. What a page has said of a key counts until it is gone, and a new one hears whether somebody writes text ----
for i in $(seq 29 38); do echo "tap $i 0.$((i - 19)) 0.5"; done > $K; Q=$(python3 -c 'import socket; print(socket.create_server(("127.0.0.1", 0)).getsockname()[1])')
$B --sys $I --data $T/d --log 4 --locale en-US --no-adb --serve $Q --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Touches;end' > $T/log 2>&1 & M=$!
timeout 100 python3 -B - $Q $T/log > $T/page 2>&1 <<'END'
import socket, sys, time; sys.path.insert(0, 'tests'); from adb import Page
port, log = int(sys.argv[1]), sys.argv[2]
def page():
    for _ in range(100):
        try: return Page(port)
        except OSError: time.sleep(.1)
def came(s, n=1, t=5):
    while t > 0:
        if open(log, errors='replace').read().count(f'touches: {s}.') >= n: return True
        time.sleep(.1); t -= .1
    return False
# whether somebody writes, as the page hears it next
def typing(p):
    try:
        while True:
            k, n = p.get(2); b = p.get(n if n < 126 else int.from_bytes(p.get(2 if n == 126 else 8), 'big'))
            if k & 15 == 1 and b.startswith(b'typing'): return b.decode()
    except socket.timeout: return 'nothing'
    except (EOFError, OSError): return typing(page())
def key(p, a, *l): [p.say(f'k {a} {k} 0') for k in l]
def finger(p, x, y): [p.say(f't {a} {x} {y}') for a in (0, 1)]
p = page()
for _ in range(100):
    key(p, 0, 62); key(p, 1, 62)
    if came('key 62 up', t=.2): break
def says(n, v): print(f'{n}: {v}', flush=True)
key(p, 0, 29); came('down 0: 0@72,640'); q = page(); says('another tab', came('up 0: 0@72,640'))
key(q, 0, 29); says('pressed again', came('down 0: 0@72,640', 2)); q.s.close(); says('closed', came('up 0: 0@72,640', 2))
p = page(); says('a new page', typing(p))
key(p, 0, *range(29, 39)); finger(p, 500, 300); key(p, 1, *range(29, 39)); p.say('w 360 500 0 -200 1'); says('the wheel after eleven fingers', came('down 0: 0@360,500'))
finger(p, 360, 1230); says('a field', typing(p)); p = page(); says('and a new page', typing(p))
key(p, 0, 3); key(p, 1, 3); says('another app', typing(p))
END
kill $M; wait $M 2> /dev/null
ok "a page that is gone holds no key, and a new one knows whether somebody writes" "[ \"\$(sed 's/.*: //' $T/page | paste -sd'|')\" = 'True|True|True|typing 0|True|typing 1|typing 1|typing 0' ]" $T/page

# ---- what the pages say of keys, that of --serve and that of the version for browsers, with the browser that is on this computer and nothing behind them ----
C=${TINYDROID_BROWSER:-$(command -v google-chrome-stable google-chrome chromium chromium-browser microsoft-edge brave-browser | head -1)}
[ -n "$C" ] || echo "no browser here: the pages are not tried"
[ -z "$C" ] || ok "a key of a page is down once and for as long as somebody holds it" "timeout 60 python3 - '$C' $T > $T/pages 2>&1" $T/pages <<'END'
import http.server, subprocess, sys, threading
c, t = sys.argv[1:]; got, end = {}, threading.Event()
# in the place of the device: it keeps what it is told
DEV = """<script>
window.all = [];
window.pad = { mapping: 'standard', connected: true, index: 0, buttons: [{ pressed: false }], axes: [0, 0] };
Object.defineProperty(navigator, 'getGamepads', { value: () => [pad] });
window.WebSocket = class { readyState = 1; constructor() { window.dev = this; } addEventListener() { } send(m) { all.push(m); } };
window.Worker = class { constructor() { window.dev = this; } postMessage(m) { all.push(m.t === 'key' ? `k ${m.a} ${m.code} ${m.meta || 0}` : m.t === 'text' ? 'x ' + m.s : m.t); } };
</script>"""
# and somebody at the keyboard
HAND = """<script>onload = async () => {
  const at = i => document.getElementById(i), web = !!at('type'), c = at(web ? 'screen' : 'c'), f = at(web ? 'type' : 't'), r = [];
  const hears = s => dev.onmessage({ data: web ? { event: s } : s });
  const press = (to, code, key, o) => to.dispatchEvent(new KeyboardEvent('keydown', { code, key, bubbles: true, cancelable: true, ...o }));
  const lift = (to, code, key, o) => to.dispatchEvent(new KeyboardEvent('keyup', { code, key, bubbles: true, cancelable: true, ...o }));
  // it repeats while it is held
  const hold = (to, code, key, o) => { for (const repeat of [false, true, true]) press(to, code, key, { ...o, repeat }); };
  const part = (n, g) => { all.length = 0; g(); r.push(n + ': ' + all.join(', ')); };
  if (!web) {
    // Start sound in the same gesture, even on a browser where opening the device takes time.
    window.AudioContext = class { constructor() { all.push('audio'); } };
    c.setPointerCapture = () => {};
    all.length = 0;
    c.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerId: 1 }));
    c.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, pointerId: 1 }));
    if (all.map(s => s.split(' ').slice(0, 2).join(' ')).join(', ') !== 't 0, audio, sound, t 1') r.push('first touch: ' + all.join(', '));
  }
  c.focus();
  part('a letter', () => { hold(c, 'KeyW', 'w'); lift(c, 'KeyW', 'w'); });
  part('a key without one', () => { hold(c, 'Tab', 'Tab'); lift(c, 'Tab', 'Tab'); });
  part('other keyboards', () => { for (const [code, key] of [['KeyY', 'z'], ['KeyW', '\u0446'], ['KeyM', ',']]) { press(c, code, key); lift(c, code, key); } });
  part('the number pad', () => { hold(c, 'Numpad4', 'ArrowLeft'); lift(c, 'Numpad4', '4'); });
  part('the layer', () => { hold(c, 'F9', 'F9', { ctrlKey: true, shiftKey: true }); lift(c, 'F9', 'F9'); });
  part('Ctrl, and what the browser does with it', () => { press(c, 'ControlLeft', 'Control', { ctrlKey: true }); press(c, 'KeyS', 's', { ctrlKey: true }); lift(c, 'KeyS', 's', { ctrlKey: true }); lift(c, 'ControlLeft', 'Control'); });
  part('somebody clicks elsewhere', () => { press(c, 'Space', ' '); c.blur(); lift(c, 'Space', ' '); c.focus(); });
  part('a key of a Mac', () => { press(c, 'KeyD', 'd'); press(c, 'MetaLeft', 'Meta', { metaKey: true }); lift(c, 'MetaLeft', 'Meta'); });
  part('the keyboard is asked for', () => { at('kb').click(); hold(f, 'Enter', 'Enter'); lift(f, 'Enter', 'Enter'); c.focus(); });
  part('somebody writes', () => { press(c, 'KeyW', 'w'); hears('typing 1'); hold(f, 'KeyW', 'w'); lift(f, 'KeyW', 'w'); hold(f, 'Enter', 'Enter'); lift(f, 'Enter', 'Enter'); });
  // (that of --serve is told, and the other one knows that by itself)
  part('another app', () => { web ? dev.onmessage({ data: { starting: '' } }) : hears('typing 0'); press(c, 'KeyW', 'w'); lift(c, 'KeyW', 'w'); });
  const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
  all.length = 0; c.focus(); await frame(); await frame();
  pad.buttons[0].pressed = true; await frame(); await frame(); c.blur();
  r.push('gamepad: ' + all.join(', '));
  if (!web) {
    const rect = (x, red, n = 1) => {
      const d = new ArrayBuffer(20);
      new Uint16Array(d).set([3, 1, x, 0, n, 1]);
      new Uint32Array(d, 12).set([n, 0xff000000 | red]);
      hears(d);
    };
    all.length = 0;
    rect(0, 1, 3); // a complete picture before the negotiation
    hears('stream 3');
    rect(0, 2); rect(1, 3); hears('frame 1');
    rect(0, 4); hears('frame 2');
    rect(2, 5); // not part of either complete picture
    // Quick settings arrive independently of the picture that is still in pieces.
    const pane = new ArrayBuffer(20);
    new Uint16Array(pane).set([0, 1, 2, 1, 1, 1]);
    new Uint32Array(pane, 12).set([1, 0xff00002a]);
    hears(pane);
    if (at('o').hidden || at('o').getContext('2d').getImageData(0, 0, 1, 1).data[0] !== 42) r.push('missing panel');
    hears(new Uint16Array([0, 1]).buffer);
    if (!at('o').hidden) r.push('panel left open');
    await frame();
    const reds = () => Array.from(c.getContext('2d').getImageData(0, 0, 3, 1).data).filter((_, i) => i % 4 === 0).join();
    if (reds() !== '4,3,1' || all.join() !== 'ok,paint 2') r.push('batch: ' + reds() + ' ' + all);
    hears('frame 3');
    await frame();
    if (reds() !== '4,3,5' || all.join() !== 'ok,paint 2,paint 3') r.push('last: ' + reds() + ' ' + all);
  }
  await fetch(web ? 'web' : 'serve', { method: 'POST', body: r.join('\\n') }); if (!web) location.href = 'web.html';
};</script>"""
WANT = """a letter: k 0 51 0, k 0 51 0, k 0 51 0, k 1 51 0
a key without one: k 0 61 0, k 0 61 0, k 0 61 0, k 1 61 0
other keyboards: k 0 54 0, k 1 54 0, k 0 51 0, k 1 51 0, x ,
the number pad: k 0 21 0, k 0 21 0, k 0 21 0, k 1 21 0
the layer: k 0 139 12289, k 1 139 12289
Ctrl, and what the browser does with it: k 0 113 0, k 1 113 0
somebody clicks elsewhere: k 0 62 0, k 1 62 0
a key of a Mac: k 0 32 0, k 1 32 0
the keyboard is asked for: k 0 66 0, k 0 66 0, k 0 66 0, k 1 66 0
somebody writes: k 0 51 0, k 1 51 0, k 0 66 0, k 0 66 0, k 0 66 0, k 1 66 0
another app: k 0 51 0, k 1 51 0
gamepad: k 0 800 0, k 1 820 0"""
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        f = {'/': 'host/src/serve.html', '/web.html': 'web/www/index.html'}.get(s.path)
        if not f: return s.send_error(404)
        pad = open('web/www/gamepad.js', encoding='utf-8').read()
        html = open(f, encoding='utf-8').read().replace('/* gamepad */', pad).replace('<script src="gamepad.js"></script>', '<script>' + pad + '</script>')
        b = (html.replace('<script>', DEV + '<script>', 1) + HAND).encode()
        s.send_response(200); s.send_header('Content-Type', 'text/html; charset=utf-8'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def do_POST(s):
        got[s.path[1:]] = s.rfile.read(int(s.headers['Content-Length'])).decode(); s.send_response(200); s.send_header('Content-Length', '0'); s.end_headers()
        if s.path == '/web': end.set()
    def log_message(s, *a): pass
w = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=w.serve_forever, daemon=True).start()
p = subprocess.Popen([c, '--headless=new', '--no-sandbox', '--disable-gpu', '--no-first-run', f'--user-data-dir={t}/chrome', f'http://127.0.0.1:{w.server_port}/'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
end.wait(40); p.kill(); p.wait()
for n in ('serve', 'web'):
    for a, b in zip(WANT.split('\n'), got.get(n, '').split('\n') + [''] * 20):
        if a != b: print(f'{n}: "{b}" instead of "{a}"')
sys.exit(any(got.get(n) != WANT for n in ('serve', 'web')))
END

# ---- the window of the Windows program under Wine, on GitHub's computers (EXE; docs/building.md), with its image (tools/dev/winimage.sh) and real keys: what went down comes up, whatever the key stands for by then ----
. tools/dev/env.sh; EXE=$(realpath -m "$EXE"); W=$T/w; G=$W/tinydroid.log
x() { xdotool "$@"; sleep .3; }
# so far from the left and from the lower edge of the window
at() { x mousemove --window $w $1 $((HEIGHT - $2)) click 1; }
window() {
  mkdir -p $W/data/app $W/data/system/keys; cp target/suite.apk $W/data/app/; printf 'tap 51 0.25 0.5\ntap 148 0.5 0.3\ntap 59 0.3 0.7\ntap 60 0.7 0.7\n' > $W/data/system/keys/id.tinydroid.suite
  # (a display that nobody else has)
  Xvfb -displayfd 5 -screen 0 1920x1080x24 5> $T/display > /dev/null 2>&1 & X=$!; for i in $(seq 50); do [ -s $T/display ] && break; sleep .1; done
  local w HEIGHT=0 i n; export DISPLAY=:$(cat $T/display) TINYDROID_GL=cpu
  timeout 60 "$WINE" explorer /desktop=keys,1920x1080 "Z:${EXE//\//\\}" --sys "Z:$WSYS" --data "Z:$W" --log 3 --open '/data/app/suite.apk intent:#Intent;component=id.tinydroid.suite/.Touches;end' > /dev/null 2>&1 & M=$!
  w=$(timeout 40 xdotool search --sync --onlyvisible --class "${EXE##*/}" | tail -1); eval "$(xdotool getwindowgeometry --shell $w | grep HEIGHT)"
  for i in $(seq 50); do at 274 408; grep -aq 'touches: up' $G && break; done; sleep 1; n=$(wc -l < $G)
  # a key of the number pad (83) is another one when it comes up with Shift
  x key Num_Lock; for i in 'down 83' 'down Shift_L' 'up 83' 'up Shift_L' 'down Shift_L' 'down Shift_R' 'up Shift_L' 'up Shift_R'; do x key$i; done
  # a click on the bar, between its buttons, is none on the device, and W goes on
  x keydown w; at 390 25; x keyup w
  # from a field for text, F9 comes up before the layer is there. If the layer closes again after that, the app gets the last click
  at 274 88; x key --delay 0 ctrl+shift+F9; sleep .7; x key ctrl+shift+F9; sleep .7; at 274 408
  xdotool key alt+F4; wait $M 2> /dev/null; kill $X; wait $X 2> /dev/null; tail -n +$((n + 1)) $G | tr -d '\r' > $T/log
}
if [ "$GITHUB_ACTIONS" ] && [ -f "$EXE" ] && [ -d "$WSYS/system" ] && type "$WINE" Xvfb xdotool > /dev/null 2>&1; then window
  ok "in the window of the Windows program, what went down comes up" "[ \"\$(came)\" = 'down 0: 0@270,288|pointer_down 1: 0@270,288 1@162,672|pointer_up 0: 0@270,288 1@162,672|up 1: 1@162,672|down 0: 0@162,672|pointer_down 1: 0@162,672 1@378,672|pointer_up 0: 0@162,672 1@378,672|up 1: 1@378,672|down 0: 0@135,480|up 0: 0@135,480|down 0: 0@270,920|up 0: 0@270,920|down 0: 0@270,600|up 0: 0@270,600' ]"
else echo "not a computer of GitHub, or no Windows program, no image for it, no Wine, Xvfb or xdotool here: its window is not tried"; fi
rm -rf $T; echo "$N ok, $F failed"; [ $F = 0 ]
