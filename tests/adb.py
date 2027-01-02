"""adb.py <tinydroid binary> <image> [part...]: Tinydroid as the tools of somebody who writes an app see it, with the real adb: what a program may do to an
app under development and to no other, what a shell may see, connections in both directions, and what Android Studio, Gradle, Flutter and React Native
send. The app is tests/dev, built three times: under development, released, and tests for it that somebody else has signed. ADB=<client>, PORT, KEEP=1: the log stays.
adb.py halves <port>: a message that comes in two halves, which the real adb does only once in a while"""
import contextlib, hashlib, os, re, select, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time, zipfile
import xml.etree.ElementTree as XML

def halves(port):
    """Between the two halves the device goes over to another app. The command has to run in the new process; a connection that cannot go on there has to end."""
    s = socket.create_connection(('127.0.0.1', port))
    s.settimeout(20)
    def message(c, a, b, d=b''): return struct.pack('<4sIIIII', c, a, b, len(d), sum(d) & 0xffffffff, struct.unpack('<I', c)[0] ^ 0xffffffff) + d
    def exactly(n):
        d = b''
        while len(d) < n:
            x = s.recv(n - len(d))
            if not x: raise EOFError
            d += x
        return d
    def get():
        c, a, b, n, _, _ = struct.unpack('<4sIIIII', exactly(24))
        return c, a, b, exactly(n)
    def shell(number, command): return message(b'OPEN', number, 0, b'shell:' + command.encode() + b'\0')
    def answers(*numbers):
        out = {n: b'' for n in numbers}
        left = set(numbers)
        while left:
            c, a, b, d = get()
            if b not in left: continue
            if c == b'WRTE': out[b] += d; s.sendall(message(b'OKAY', b, a))
            if c == b'CLSE': left.remove(b)
        return [out[n].decode().strip() for n in numbers]

    s.sendall(message(b'CNXN', 0x01000001, 4096, b'host::\0'))
    get()
    home = 'am start -a android.intent.action.MAIN -c android.intent.category.HOME'
    app = 'am start -n com.tananaev.calculator/.MainActivity'
    n, said = 1, []
    # in the middle of the header, right behind it, in the middle of the command
    for go, there, cut in [(app, 'com.tananaev.calculator', 10), (home, 'id.tinydroid.home', 24), (app, 'com.tananaev.calculator', 40)]:
        m = shell(n + 1, 'pidof ' + there)
        s.sendall(shell(n, go) + m[:cut])
        time.sleep(2)
        s.sendall(m[cut:])
        said.append(answers(n, n + 1)[1])
        n += 2
    # too much to be handed over
    s.sendall(shell(n, home) + shell(n + 1, 'echo ' + 'x' * 9000)[:8000])
    try:
        while True: get()
    except EOFError: said.append('ended')
    except socket.timeout: said.append('nobody answers')
    print(*said)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEV, REL, HOME = 'id.tinydroid.dev', 'id.tinydroid.rel', 'id.tinydroid.home'
def build():
    """The app, the same as people get it, and tests for it that are signed by somebody else"""
    src, out = f'{HERE}/tests/dev', {}
    newest = max(os.path.getmtime(p) for p in [f'{HERE}/tests/apk.sh', __file__, *(os.path.join(d, f) for d, _, l in os.walk(src) for f in l)])
    for n, env, change in (('dev', {}, lambda m: m), ('rel', {'RELEASE': '1'}, lambda m: m.replace(f'"{DEV}"', f'"{REL}"')), ('other', {'KEY': f'{HERE}/target/other.keystore'}, lambda m: m.replace(f'package="{DEV}"', 'package="id.tinydroid.other"'))):
        out[n] = a = f'{HERE}/target/{n}.apk'
        if os.path.exists(a) and os.path.getmtime(a) > newest: continue
        d = tempfile.mkdtemp(); shutil.copytree(src, f'{d}/a'); m = f'{d}/a/AndroidManifest.xml'; t = change(open(m).read()); open(m, 'w').write(t)
        r = subprocess.run(['bash', f'{HERE}/tests/apk.sh', f'{d}/a', a], env=os.environ | env, capture_output=True, text=True); shutil.rmtree(d)
        if r.returncode: sys.exit(f'{n}.apk: not built\n{r.stdout}{r.stderr}')
    return out

class Device:
    def __init__(self, bin, img, port, adb):
        self.dir = tempfile.mkdtemp(); self.n = self.bad = 0; self.name = f'localhost:{port}'; self.adb = adb; self.log = open(f'{self.dir}/log', 'wb')
        self.env = os.environ | {'ANDROID_ADB_SERVER_PORT': str(port + 8000), 'HOME': f'{self.dir}/home', 'ANDROID_ADB_LOG_PATH': f'{self.dir}/adb.log'}; os.mkdir(f'{self.dir}/home')
        self.args = [bin, '--sys', img, '--data', f'{self.dir}/data', '--adb', str(port), '--net', '--locale', 'en-US', '--log', '4']; self.port = port
        self.go()
    def go(self, *more):
        self.p = subprocess.Popen([*self.args, *more, '--script', 'wait 900000'], stdout=self.log, stderr=self.log, stdin=subprocess.DEVNULL)
        for _ in range(100):
            if 'connected to' in self.a('connect', self.name, dev=False)[1]: break
            time.sleep(.1)
        self.front(HOME)
    @contextlib.contextmanager
    def away(self):
        """A computer has one device: while something starts one of its own, this one is not there"""
        self.p.terminate(); self.p.wait()
        try: yield
        finally: self.go()
    def raw(self, *a, dev=True, t=40, **k): return subprocess.run([self.adb, *(['-s', self.name] if dev else []), *a], env=self.env, timeout=t, stdin=k.pop('stdin', subprocess.DEVNULL if 'input' not in k else None), stdout=subprocess.PIPE, **k)
    def a(self, *a, dev=True, **k):
        """Exit code, and everything that was said"""
        try: r = self.raw(*a, dev=dev, stderr=subprocess.STDOUT, **k)
        except subprocess.TimeoutExpired as e: return -1, 'nothing for so long: ' + (e.stdout or b'').decode(errors='replace')
        return r.returncode, r.stdout.decode(errors='replace').replace('\r\n', '\n').rstrip('\n')
    def sh(self, c, **k): return self.a('shell', c, **k)
    def out(self, c, **k): return self.sh(c, **k)[1]
    def ok(self, what, good, said=''):
        self.n += 1
        if not good: self.bad += 1; print(f'FAILED: {what}\n    ' + '\n    '.join(str(said).split('\n')[:14])[:1500], flush=True)
        return good
    def eq(self, what, a, b): return self.ok(what, a == b, f'{a!r}\nnot {b!r}')
    def like(self, what, rx, s): return self.ok(what, re.search(rx, s, re.M), s)
    def says(self, what, code, rx, *a):
        """This command, its exit code and what it says"""
        c, s = self.a(*a); return self.ok(what, c == code and re.search(rx, s, re.M), f'exit code {c}, not {code}:\n{s}' if c != code else s)
    def until(self, f, t=12):
        end = time.time() + t
        while True:
            v = f()
            if v or time.time() > end: return v
            time.sleep(.1)
    def front(self, pkg): return self.until(lambda: self.out(f'pidof {pkg}') == '4321' and re.search(f'{re.escape(pkg)}|android/tinydroid', self.out('dumpsys window | grep mCurrentFocus')), 15)
    def open(self, pkg, *extra, cls='id.tinydroid.dev.Main'):
        s = self.out(f'am start -S -n {pkg}/{cls} ' + ' '.join(extra)); return self.front(pkg) or self.ok(f'{pkg} opens', False, s + '\n' + self.out('pidof ' + pkg + '; dumpsys window | grep mCurrentFocus; logcat -d | tail -9'))
    def heard(self, rx, t=12):
        """What the app has said"""
        self.last = ''
        def look(): self.last = self.out('logcat -d -v raw -s Dev'); return re.search(rx, self.last, re.M)
        return self.until(look, t)
    def hears(self, what, rx, t=12): m = self.heard(rx, t); self.ok(what, m, self.last); return m
    def picture(self):
        """Width, height, and the colour of a point"""
        b = self.raw('exec-out', 'screencap').stdout; w, h = struct.unpack('<II', b[:8]); return w, h, lambda x, y: tuple(b[16 + (y * w + x) * 4:][:3])
    def service(self, name, d=b''):
        """A service of the device, spoken to through the adb server as ddmlib does it"""
        with socket.create_connection(('127.0.0.1', int(self.env['ANDROID_ADB_SERVER_PORT'])), 20) as s:
            for m in (b'host:transport:' + self.name.encode(), name):
                s.sendall(b'%04x' % len(m) + m); r = s.recv(4)
                if r != b'OKAY': return f'{r} {s.recv(999)}'
            s.sendall(d); o = b''
            while (b := s.recv(4096)): o += b
            return o.decode(errors='replace').rstrip('\n')
    def end(self):
        self.a('disconnect', dev=False); self.a('kill-server', dev=False); self.p.send_signal(signal.SIGTERM); self.p.wait(); self.log.close(); t = open(f'{self.dir}/log', errors='replace').read()
        for l in [l for l in t.split('\n') if re.search('panicked|SIGSEGV', l)][:5]: print(l)
        shutil.copy(f'{self.dir}/log', '/tmp/adb-dev.log'); shutil.rmtree(self.dir)

NOT = f'{re.escape(REL)} is not debuggable. Tinydroid automates only apps under development.$'
class Page:
    """The screen as a browser gets it from --serve: a web socket"""
    def __init__(self, port):
        self.s = socket.create_connection(('127.0.0.1', port), 10); h = f'127.0.0.1:{port}'; b = b''
        self.s.sendall(f'GET /ws HTTP/1.1\r\nHost: {h}\r\nOrigin: http://{h}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n'.encode())
        while not b.endswith(b'\r\n\r\n'): b += self.get(1)
    def get(self, n):
        d = b''
        while len(d) < n:
            x = self.s.recv(n - len(d))
            if not x: raise EOFError
            d += x
        return d
    def say(self, t): b = t.encode(); self.s.sendall(bytes([0x81, 0x80 | len(b), 0, 0, 0, 0]) + b)
    def picture(self, t):
        """How long the next one takes, at most this many seconds"""
        a = time.time(); seen = False
        while (left := a + t - time.time()) > 0 and select.select([self.s], [], [], left)[0]:
            k, n = self.get(2); b = self.get(n if n < 126 else int.from_bytes(self.get(2 if n == 126 else 8), 'big'))
            # (its first piece begins with the width of the screen, sound with 0)
            if k & 15 == 2: seen = b[:2] != b'\0\0'
            if k & 15 != 1 and k & 128 and seen: self.say('ok'); return time.time() - a
        return t
    def shows(self, x, y, want, t=8):
        """Does somebody at the page see this colour there within so many seconds?"""
        end, m = time.time() + t, b''
        while (left := end - time.time()) > 0 and select.select([self.s], [], [], left)[0]:
            k, n = self.get(2); b = self.get(n if n < 126 else int.from_bytes(self.get(2 if n == 126 else 8), 'big'))
            if k & 15 not in (0, 2): continue
            m += b
            if not k & 128: continue
            b, m = m, b''
            if b[:2] == b'\0\0': continue
            # where the piece lies, then its rows as runs: a number and one colour, or with the highest bit a number and that many colours
            self.say('ok'); _, _, l, u, w, h = struct.unpack('<6H', b[:12]); d = memoryview(b[12:]).cast('I'); i = 0
            for r in range(u, u + h):
                q = l
                while q < l + w:
                    n = d[i] & 0xffff if d[i] >> 31 else d[i]
                    if r == y and q <= x < q + n and d[i + 1 + (x - q if d[i] >> 31 else 0)].to_bytes(4, 'little')[:3] == bytes(want): return True
                    i += 1 + (n if d[i] >> 31 else 1); q += n
        return False
def quiet(d):
    """A device at rest sleeps, and nobody has to wait until something else would have moved: not whoever sends a command, after which nothing more comes, and no finger on the page"""
    with d.away():
        d.go('--serve', str(d.port + 1)); d.open(DEV, '--es do still'); d.hears('a page at rest', '^still$')
        p = Page(d.port + 1); l = {'a command': [], 'a finger on the page': []}
        while p.picture(1) < 1: pass
        def took(what, f): a = time.time(); f(); l[what].append(round(time.time() - a, 2)); p.picture(.3)
        # (it takes some seconds until there is nothing left that it looks after)
        for _ in range(3):
            time.sleep(5); took('a command', lambda: d.service(b'shell:dumpsys window'))
            time.sleep(5); [took('a finger on the page', lambda: (p.say(f't {a} 300 600'), p.picture(3))) for a in (0, 1)]
        for k, v in l.items(): d.ok(f'at rest: {k}', max(v) < .4, v)
        p.s.close(); d.p.terminate(); d.p.wait()
def hands(d):
    """What a program does to an app"""
    asks = lambda: re.search('mCurrentFocus=.*tinydroid.Ask', d.out('dumpsys window'))
    d.says('input on the home screen', 0, '^$', 'shell', 'input keyevent WAKEUP')
    d.says('uiautomator on the home screen', 0, 'dumped to: /sdcard/window_dump.xml', 'shell', 'uiautomator dump')
    d.open(DEV)
    d.says('input: tap', 0, '^$', 'shell', 'input tap 200 200'); d.hears('the button hears it', '^pressed 1$')
    d.says('input: a finger in steps', 0, '^$', 'shell', 'input motionevent DOWN 200 200; input motionevent UP 200 200'); d.hears('and that', '^pressed 2$')
    d.says('cmd input', 0, '^$', 'shell', 'cmd input tap 200 200'); d.hears('and that, too', '^pressed 3$')
    d.sh('input tap 200 540; input text a%sb'); d.says('uiautomator dump', 0, 'dumped to', 'shell', 'uiautomator dump /sdcard/x.xml')
    t = {x.get('text'): x for x in XML.fromstring(d.out('cat /sdcard/x.xml')).iter('node')}
    d.ok('what is on the screen', {'pressed 3', 'a b'} <= set(t) and t['pressed 3'].get('package') == DEV, list(t))
    d.like('its views', 'android.widget.EditText', d.out('dumpsys activity top'))
    d.says('monkey: events', 0, '^Events injected: 60$', 'shell', f'monkey -p {DEV} -s 7 --throttle 5 60')
    d.sh('am start -n %s/id.tinydroid.dev.Main --es do ask' % DEV); d.ok('the question is there', d.until(asks), d.out('dumpsys window'))
    d.out('uiautomator dump /sdcard/x.xml'); b = [x.get('bounds') for x in XML.fromstring(d.out('cat /sdcard/x.xml')).iter('node') if x.get('text', '').upper() == 'ALLOW']
    x = [int(v) for v in re.findall(r'\d+', b[0])] if b else [0] * 4; d.says('a question above an app under development', 0, '^$', 'shell', f'input tap {(x[0] + x[2]) // 2} {(x[1] + x[3]) // 2}'); d.hears('and its answer', '^allowed true$')
    # what comes while the device goes over to another app is not lost
    d.sh('input keyevent HOME'); d.says('a command between two apps', 0, '^Starting: ', 'shell', f'am start -n {REL}/id.tinydroid.dev.Main'); d.ok('and it is done', d.front(REL), d.out('dumpsys window'))
    # the same app, as people get it
    d.open(REL)
    for n, c in {'tap': 'input tap 200 200', 'a key': 'input keyevent 3', 'text': 'input text a', 'swipe': 'input swipe 200 900 200 200 100', 'a finger in steps': 'input motionevent DOWN 200 200', 'another way': 'cmd input tap 200 200', 'by its path': '/system/bin/input tap 200 200'}.items(): d.says(f'released: {n}', 1, '^input: ' + NOT, 'shell', c)
    d.says('released: uiautomator', 1, '^uiautomator: ' + NOT, 'shell', 'uiautomator dump /sdcard/y.xml'); d.says('released: nothing was written', 1, 'No such file', 'shell', 'ls /sdcard/y.xml')
    d.says('released: monkey', 1, '^monkey: ' + NOT, 'shell', f'monkey -p {REL} 50')
    s = d.out('dumpsys activity top'); d.ok('released: its views', 'android.widget' not in s and 'DecorView' not in s and re.search(NOT, s, re.M), s)
    d.sh('am start -n %s/id.tinydroid.dev.Main --es do ask' % REL); d.ok('released: the question is there', d.until(asks), d.out('dumpsys window'))
    d.says('released: a program allows nothing', 1, '^input: ' + NOT, 'shell', 'input tap 610 723')
    # nothing that can be set changes that
    for c in ('setprop ro.debuggable 1', f'setprop debug.{REL} 1', 'settings put global adb_enabled 1', f'am set-debug-app {REL}', f'pm grant {REL} android.permission.INJECT_EVENTS'): d.sh(c)
    d.says('released: whatever was set', 1, '^input: ' + NOT, 'shell', 'input tap 200 200'); s = d.out('logcat -d -v raw -s Dev'); d.ok('released: it has heard nothing', 'pressed' not in s and 'allowed true' not in s, s)
    # to open and to look is allowed
    d.says('monkey that only opens an app', 0, '^Events injected: 1$', 'shell', f'monkey -p {REL} -c android.intent.category.LAUNCHER 1'); d.eq('released: a picture', d.picture()[:2], (720, 1280))
def scripts(d):
    """The commands of --script"""
    with d.away(): scripted(d)
def scripted(d):
    def run(apk, s): r = subprocess.run([*d.args[:3], '--data', d.dir + '/script', '--no-adb', apk, '--script', s], capture_output=True, text=True, timeout=60); return r.returncode, r.stdout + r.stderr
    c, s = run(APK['dev'], 'until Main 9000; wait 300; tap 200 200; wait 300; key 4; wait 200; mem'); d.ok('a script taps', c == 0 and 'Dev: pressed 1' in s, s[-900:])
    for x in ('tap 200 200', 'press 200 200 10', 'release 1 1', 'swipe 1 1 2 2 100', 'key 4', 'text a', 'hold 4 10', 'open 200 200', 'finger 1 1 1 2 2 1 1', 'roam 3 1', 'views'):
        c, s = run(APK['rel'], f'until Main 9000; wait 100; {x}; say still there; mem'); w = x.split()[0]; d.ok(f'released: script, {w}', c == 1 and re.search(f'^error: {w}: {NOT}', s, re.M) and 'mem :' not in s and 'pressed' not in s, s[-900:])

def instrument(d):
    """`am instrument`, as Gradle and Android Studio run it"""
    T = 'id.tinydroid.dev.Tests'; run = lambda o, p=DEV: d.sh(f'am instrument -w {o} {p}/{T}')
    def results(s):
        """What ddmlib makes of the raw form: a name for each test, and how it ended"""
        o, k = {}, {}
        for l in s.split('\n'):
            m = re.match(r'INSTRUMENTATION_STATUS: (\w+)=(.*)', l)
            if m: k[m[1]] = m[2]
            m = re.match(r'INSTRUMENTATION_STATUS_CODE: (-?\d+)$', l)
            if m: o[k.get('test')] = int(m[1]); k = {}
        return o
    c, s = run('-r -e package id.tinydroid.dev --no-window-animation'); good = dict.fromkeys(('tap', 'tree', 'keys', 'shell', 'picture'), 0) | {'wrong': -2}
    d.eq('instrument -r: every test and how it ended', (c, results(s)), (0, good)); d.like('instrument -r: how many', '^INSTRUMENTATION_STATUS: numtests=6$', s); d.like('instrument -r: the end', r'\AINSTRUMENTATION_STATUS: class=(.|\n)*^INSTRUMENTATION_CODE: -1\Z', s); d.like('instrument -r: the trace of a failure', '^INSTRUMENTATION_STATUS: stack=java.lang.AssertionError: expected:<two> but was:<one>\n\tat ', s)
    c, s = run(''); d.like('instrument: for people', r'^id.tinydroid.dev.Tests:\.+\nError in wrong:\njava.lang.AssertionError(.|\n)*^Tests run: 6,  Failures: 1$', s)
    d.like('instrument: one test', '^OK \\(1 tests\\)$', run(f'-e class {T}#tap')[1])
    # one app at a time: whoever asks for another one while tests run hears that it does not come, and the tests go on
    ONE = 'Tinydroid runs one app at a time'; fine = '^OK \\(1 tests\\)$'; d.front(HOME)
    for t in ('alone', 'away'): d.like(f'tests without a screen open another app: {t}', f'^Error in {t}:\njava.lang.IllegalStateException: {ONE}', run(f'-e class {T}#{t}')[1]); d.front(HOME)
    d.like('tests with a screen open another app, and keep it', fine, run(f'-e class {T}#another')[1]); d.front(HOME)
    p = subprocess.Popen([d.adb, '-s', d.name, 'shell', f'am instrument -w -e class {T}#waits {DEV}/{T}'], env=d.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True); d.front(DEV)
    for c in (f'am start -n {REL}/id.tinydroid.dev.Main', f'am start -W -n {REL}/id.tinydroid.dev.Main', f'monkey -p {REL} 1'): d.says(f'while tests run: {c}', 1, rf'\A(Starting: .*\n)?Error: Activity not started. {ONE}', 'shell', c)
    d.ok('their screen is still there', d.front(DEV), d.out('dumpsys window'))
    d.says('while tests run: home', 0, '^Starting: ', 'shell', 'am start -a android.intent.action.MAIN -c android.intent.category.HOME'); d.ok('and their screen is away', d.until(lambda: 'mCurrentFocus=null' in d.out('dumpsys window')), d.out('dumpsys window'))
    d.says('while tests run: their own app', 0, '^Starting: ', 'shell', f'am start -n {DEV}/id.tinydroid.dev.Main'); d.front(DEV); d.sh('input tap 200 200')
    try: s = p.communicate(timeout=90)[0]
    except subprocess.TimeoutExpired: p.kill(); s = 'no end'
    d.like('and they come to their end', fine, s); d.front(HOME)
    # the same as a protocol buffer: (number, value) for each field
    def fields(b):
        o, i = [], 0
        def num():
            nonlocal i; v = n = 0
            while True:
                v |= (b[i] & 127) << n; n += 7; i += 1
                if b[i - 1] < 128: return v
        while i < len(b):
            t = num(); v = num(); 
            if t & 7 == 2: v, i = b[i:i + v], i + v
            else: assert t & 7 == 0
            o.append((t >> 3, v))
        return o
    zig = lambda v: v >> 1 ^ -(v & 1); entries = lambda b: {dict(fields(e))[1].decode(): dict(fields(e)).get(2) or zig(dict(fields(e)).get(3, 0)) for _, e in fields(b)}
    b = d.raw('exec-out', f'am instrument -w -m {DEV}/{T}').stdout; got, last = {}, None
    try:
        for n, v in fields(b):
            v = dict(fields(v))
            if n == 1: got[entries(v[4])['test'].decode()] = zig(v.get(3, 0))
            else: last = (v.get(1, 0), zig(v.get(3, 0)), b'Tests run: 6' in entries(v[4])['stream'])
    except (KeyError, IndexError, AssertionError) as e: got = f'{e!r} in {b[:300]}'
    d.eq('instrument -m', (got, last), (good, (0, -1, True)))
    # tests of an app as people get it, by whoever made it: they run, but have no hands
    c, s = run('-r', REL); d.eq('released: its tests run, and use nothing', results(s), good | dict.fromkeys(('tap', 'tree', 'keys'), -2)); d.eq('released: and hear why', s.count('java.lang.SecurityException: ' + NOT.replace('\\', '')[:-1]), 6)
    # by somebody else
    no = f'Permission Denial: starting instrumentation ComponentInfo{{id.tinydroid.other/{T}}} from pid=\\d+, uid=\\d+ not allowed because package id.tinydroid.other does not have a signature matching the target {DEV}'.replace('{', '\\{').replace('}', '\\}')
    d.says('tests that somebody else has signed', 255, f'^INSTRUMENTATION_STATUS: Error={no}\nINSTRUMENTATION_STATUS: id=ActivityManagerService\nINSTRUMENTATION_STATUS_CODE: -1\n(.|\n)*^java.lang.SecurityException: {no}$', 'shell', f'am instrument -w -r id.tinydroid.other/{T}')
    # nor by a way round `am instrument`
    A = f'{d.dir}/way/data/app'; os.makedirs(A); shutil.copy(APK['dev'], A); shutil.copy(APK['other'], A); run = lambda o: (lambda r: r.stdout + r.stderr)(subprocess.run([*d.args[:3], '--data', f'{d.dir}/way', '--no-adb', '--open', o, '--script', 'wait 1500'], capture_output=True, text=True, timeout=60))
    with d.away(): run(''); s = run(f'/data/app/dev.apk intent:#Intent;action=tinydroid.instrument;component=id.tinydroid.other/{T};end')
    d.ok('tests that somebody else has signed, another way', 'I instrument: ' not in s and 'does not have a signature matching' in s and 'Dev: open' in s, s[-1500:])
    d.says('tests that are not there', 1, f'^INSTRUMENTATION_FAILED: {DEV}/{DEV}.None$|^android.util.AndroidException: INSTRUMENTATION_FAILED: {DEV}/{DEV}.None$', 'shell', f'am instrument -w {DEV}/.None')

def shell(d):
    """An ordinary shell: what it sees of apps and of the system, and `run-as`"""
    no = lambda what, c: d.says(f'closed: {what}', 1, 'Permission denied', 'shell', c)
    d.open(DEV); d.open(REL); d.eq('nobody is root', d.out('id -u; ls /system/bin/su /system/xbin/su /sbin/su 2>/dev/null; which su; getenforce'), '2000\nEnforcing')
    for p in (DEV, REL): no('the folder of an app', f'ls /data/data/{p}'); no('by its other name', f'ls /data/user/0/{p}/files'); no('to write there', f'echo x > /data/data/{p}/x'); no('to go there', f'cd /data/data/{p} || exit 1')
    for p in ('/data', '/data/data', '/data/user/0', '/data/app', '/data/system', '/data/system/apps', '/data/cache', '/data/misc', '/data/local', '/data/property', '/data/../data/system'): no(p, f'ls {p}')
    for c in ('cat /data/system/packages.xml', 'cp -r /data/system /sdcard/s', 'find /data/system', 'mkdir /data/x', 'rm -r /data/system/apps', 'touch /data/app/x', f'mv /data/data/{REL} /sdcard/r', 'cat /proc/self/fd/9', 'cat /proc/4321/maps', 'sed -i s/a/b/ /data/system/prefs'): no(c, c)
    d.like('closed: pull', 'Permission denied', d.a('pull', f'/data/data/{REL}', d.dir)[1]); d.like('closed: push', 'Permission denied', d.a('push', APK['dev'], f'/data/data/{REL}/x')[1]); d.eq('closed: nothing was written', d.out('ls /sdcard/s /sdcard/r 2>/dev/null'), '')
    d.says('the apps themselves can be read', 0, '^[1-9][0-9]*$', 'shell', f'wc -c < $(pm path {REL} | cut -d: -f2)'); d.says('and pulled', 0, '1 file pulled', 'pull', d.out(f'pm path {REL}').split(':')[1], f'{d.dir}/x.apk')
    d.eq('chmod', d.out('cd /data/local/tmp; echo a > r; for m in 640 u+x,g-r -x a=r; do chmod $m r; stat -c %a r; done; [ -r r ] && [ ! -w r ] && echo fixed; mkdir -p k/l; echo a > k/l/m; chmod -R go=,u=rwX k; stat -c %a k k/l k/l/m; rm -rf r k; chmod u+y . 2>&1').split('\n'), ['640', '700', '600', '444', 'fixed', '700', '700', '600', "chmod: bad mode 'u+y'"])
    d.says('a place for everybody', 0, '^a$', 'shell', 'mkdir -p /data/local/tmp/q; echo a > /data/local/tmp/q/a; cat /data/local/tmp/q/a; rm -r /data/local/tmp/q')
    d.like('what runs', f'^u0_a85 +4321 .*{REL}$', d.out('ps -A')); d.like('and its state', '^Name:', d.out('cat /proc/4321/status'))
    # run-as
    d.eq('run-as: who and where', d.out(f'run-as {DEV} id -u; run-as {DEV} pwd'), f'10085\n/data/user/0/{DEV}')
    d.eq('run-as: files', d.out(f"run-as {DEV} sh -c 'echo one > files/a; cat files/a; ls /data/data/{DEV}/files'"), 'one\na'); d.says('run-as: input', 0, '^3$', 'shell', f"printf 'a\nb\nc\n' | run-as {DEV} sh -c 'cat > files/b; wc -l < files/b'")
    d.eq('run-as: a shell that reads commands', d.a('shell', f'run-as {DEV}', input=b'id -u\ncat files/a\nexit 3\n'), (3, '10085\none'))
    d.eq('run-as: at a terminal, and back', ' '.join(re.findall('u\\d+', d.raw('shell', '-tt', input=f'echo u$(id -u)\nrun-as {DEV}\necho u$(id -u)\nexit\necho u$(id -u)\nexit\n'.encode()).stdout.decode())), 'u2000 u10085 u2000')
    d.says('run-as: over when it is over', 1, 'Permission denied', 'shell', f'run-as {DEV} true; cat /data/data/{DEV}/files/a'); d.says('run-as: not another app', 1, 'Permission denied', 'shell', f'run-as {DEV} ls /data/data/{REL}')
    d.says('run-as: a released app', 1, f'^run-as: package not debuggable: {REL}$', 'shell', f'run-as {REL} ls'); d.says('run-as: the home screen', 1, f'^run-as: package not debuggable: {HOME}$', 'shell', f'run-as {HOME} ls'); d.says('run-as: nobody', 1, '^run-as: unknown package: no.such$', 'shell', 'run-as no.such ls')
    # a program of our own is the same user
    if shutil.which('clang') and shutil.which('ld.lld'):
        c = f'{d.dir}/p.c'; open(c, 'w').write('int open(const char *, int, ...); int getuid(void); int printf(const char *, ...); int main(int n, char **a) { for (int i = 1; i < n; i++) printf("%d ", open(a[i], 0) >= 0); printf("%d\\n", getuid()); return 0; } extern void exit(int); void _start(void) { __asm__("mov x0, sp\\n b go"); } void go(long *s) { exit(main(*s, (char **) (s + 1))); }')
        L = f'{d.args[2]}/system/lib64/libc.so'; r = subprocess.run(['clang', '--target=aarch64-linux-android30', '-O2', '-fPIC', '-pie', '-Wl,-e,_start,--dynamic-linker=/system/bin/linker64', '-nostdlib', '-fuse-ld=lld', '-o', f'{d.dir}/p', c, L], capture_output=True, text=True)
        d.eq('a program is built', r.returncode, 0) if r.returncode else None
        d.a('push', f'{d.dir}/p', '/data/local/tmp/p'); f = f'/data/data/{DEV}/files/a /data/data/{REL} /data/system/prefs /system/build.prop /data/local/tmp/p /system/etc/fonts.xml'
        d.eq('a program sees no more', d.out(f'chmod 755 /data/local/tmp/p; /data/local/tmp/p {f}').split(), '0 0 0'.split() + d.out(f'for i in /system/build.prop /data/local/tmp/p /system/etc/fonts.xml; do cat $i > /dev/null 2>&1 && echo 1 || echo 0; done').split() + ['2000'])
        d.like('nor with run-as', '^1 0 0 . 1 1 10085$', d.out(f'run-as {DEV} /data/local/tmp/p {f}'))

def installer(d):
    """Who has installed an app is what has happened, and not what somebody says"""
    def said(pkg): d.open(pkg, '--es do installer'); m = d.heard('^installer (.*)$'); return m and m[1]
    for who in ('com.example.store', HOME, REL): d.says(f'pm install -i {who}', 0, '^Success', 'install', '-r', '-i', who, APK['dev']); d.eq(f'installed "by" {who}', said(DEV), 'null')
    d.says('pm set-installer', 1, 'set-installer', 'shell', f'pm set-installer {DEV} {REL}'); d.eq('set-installer has no effect', said(DEV), 'null')
    # an app that brings another one
    d.a('uninstall', REL); d.a('push', APK['rel'], '/data/local/tmp/x.apk'); d.open(DEV, '--es do bring --es file /data/local/tmp/x.apk'); d.hears('somebody is asked', '^status -1$')
    def press(t):
        d.out('uiautomator dump /sdcard/x.xml'); b = [x.get('bounds') for x in XML.fromstring(d.out('cat /sdcard/x.xml')).iter('node') if x.get('text', '').lower() == t.lower()]
        if not b: return False
        x = [int(v) for v in re.findall(r'\d+', b[0])]; d.out(f'input tap {(x[0] + x[2]) // 2} {(x[1] + x[3]) // 2}'); return True
    d.ok('and says yes', d.until(lambda: press('Install')), d.out('cat /sdcard/x.xml')); d.hears('it is installed', '^status 0$')
    d.like('pm list packages -i', f'^package:{REL}  installer={DEV}$', d.out('pm list packages -i')); d.eq('the app that was brought knows by whom', said(REL), DEV)
    d.a('uninstall', DEV); d.eq('a store that is gone is none', said(REL), 'null')
    # a released app that wants to bring one: that is for a person to allow
    d.open(REL, '--es do bring --es file /data/local/tmp/x.apk'); d.hears('released: somebody is asked', '^status -1$'); d.says('released: a program does not say yes', 1, '^input: ' + NOT, 'shell', 'input tap 600 700'); d.a('install', '-r', APK['dev'])

def pictures(d):
    """Windows that nobody may take a picture of are black, and what lies above them is not"""
    M, G, B = (255, 0, 255), (0, 255, 0), (0, 0, 0)
    d.open(DEV, cls='id.tinydroid.dev.Main\\$Secret'); time.sleep(.5); w, h, at = d.picture(); d.eq('screencap: a secret window', [at(x, y) for x, y in ((360, 640), (100, 1200), (700, 400))], [B] * 3)
    why = lambda: d.out('logcat -d -v raw -s screencap'); d.like('logcat says why it is black', r'Main\$Secret.* forbids pictures', why())
    d.sh('screencap -p /sdcard/s.png; screencap /sdcard/s.raw'); b = d.raw('exec-out', 'cat /sdcard/s.raw').stdout; d.ok('screencap to a file, too', len(b) == 16 + w * h * 4 and bytes(M) not in b[16 + w * 4 * 400:][:w * 4 * 200], len(b))
    d.sh('input keyevent BACK'); d.ok('it is not secret any more', d.until(lambda: d.picture()[2](360, 640) == M, 5), d.picture()[2](360, 640))
    d.out('logcat -c'); d.picture(); d.eq('and nothing is said about it', why(), '')
    d.open(DEV, '--ez dialog true', cls='id.tinydroid.dev.Main\\$Secret'); d.ok('a dialog above it', d.until(lambda: (lambda at: at(360, 640) == G and at(100, 1200) == B)(d.picture()[2]), 5), [d.picture()[2](*p) for p in ((360, 640), (100, 1200))])
    f = f'{d.dir}/s.png'
    with d.away(): r = subprocess.run([*d.args[:3], '--data', d.dir + '/script', '--no-adb', APK['dev'], '--app', APK['rel'], '--open', '/data/app/base.apk intent:#Intent;component=id.tinydroid.dev/.Main%24Secret;end', '--script', f'wait 1500; shot {f}'], capture_output=True, text=True, timeout=60)
    import zlib; b = open(f, 'rb').read() if os.path.exists(f) else b''; i, z = 8, b''
    while i < len(b): n = int.from_bytes(b[i:i + 4], 'big'); z += b[i + 8:i + 8 + n] if b[i + 4:i + 8] == b'IDAT' else b''; i += 12 + n
    z = zlib.decompress(z) if z else b''; n = len(z) // h if z else 0; d.ok('the script command shot, too', z and z[n * 600 + 1:n * 601] == b'\0\0\0\xff' * w, (r.returncode, r.stdout[-400:], r.stderr[-400:])); d.like('it says why, too', r'Main\$Secret.* forbids pictures', r.stdout)
    with d.away():
        d.go('--serve', str(d.port + 1)); d.open(DEV, cls='id.tinydroid.dev.Main\\$Secret'); p = Page(d.port + 1); d.ok('whoever sits at the page sees the secret window', p.shows(360, 640, M)); d.eq('while it is black for screencap', d.picture()[2](360, 640), B); p.s.close(); d.p.terminate(); d.p.wait()

def network(d):
    """Where the computer is for an app, `adb reverse` and `adb forward`"""
    import http.server, socketserver
    big = os.urandom(3 << 20); md5 = lambda b: f'{len(b)} {hashlib.md5(b).hexdigest()}'
    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(s): b = big if s.path == '/big' else s.path.encode(); s.send_response(200); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
        def log_message(s, *a): pass
    class Echo(socketserver.BaseRequestHandler):
        def handle(s):
            while (b := s.request.recv(65536)): s.request.sendall(b)
    class Tcp(socketserver.ThreadingTCPServer): daemon_threads = True; allow_reuse_address = True; request_queue_size = 32
    web, echo = Tcp(('127.0.0.1', 0), Page), Tcp(('127.0.0.1', 0), Echo); W, E = web.server_address[1], echo.server_address[1]
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); udp.bind(('127.0.0.1', 0)); U = udp.getsockname()[1]
    def pong():
        while True: b, a = udp.recvfrom(99); udp.sendto(b'pong ' + b, a)
    for f in (web.serve_forever, echo.serve_forever, pong): threading.Thread(target=f, daemon=True).start()
    n = [0]
    def asks(what, *a):
        """One more thing that the app is to do; its mark"""
        n[0] += 1; d.out(f'am start -n {DEV}/id.tinydroid.dev.Main --es tag t{n[0]} --es do {what} ' + ' '.join(a)); return f't{n[0]}'
    def gets(what, url, b): t = asks('get', '--es url', f"'{url}'"); d.hears(what, f'^got {t} {md5(b)}$')
    d.open(DEV); gets('the computer is 10.0.2.2', f'http://10.0.2.2:{W}/a', b'/a'); gets('a lot from there', f'http://10.0.2.2:{W}/big', big)
    asks('udp', f'--es host 10.0.2.2 --ei port {U}'); d.hears('datagrams', '^udp pong ping from 10.0.2.2$')
    for h in ('127.0.0.1', 'localhost'): asks('get', f'--es url http://{h}:{W}/a'); d.hears(f'{h} is the device', '^get: java.net.ConnectException: Failed to connect to .*' + h); d.out('logcat -c')
    # adb reverse, as Metro and Flutter want it
    d.says('reverse --list: nothing', 0, r'\A\Z', 'reverse', '--list'); d.says('reverse', 0, r'\A(8081)?\Z', 'reverse', 'tcp:8081', f'tcp:{W}'); d.says('reverse --list', 0, f'^\\S+ tcp:8081 tcp:{W}$', 'reverse', '--list')
    gets('reverse: a page', 'http://localhost:8081/b', b'/b'); gets('reverse: by the number', 'http://127.0.0.1:8081/c', b'/c'); gets('reverse: a lot', 'http://localhost:8081/big', big)
    l = [asks('get', "--es url 'http://localhost:8081/big'") for _ in range(6)]; [d.hears('reverse: several at once', f'^got {t} {md5(big)}$') for t in l]
    d.says('reverse --no-rebind', 1, 'cannot rebind existing socket', 'reverse', '--no-rebind', 'tcp:8081', f'tcp:{E}'); d.says('reverse: another place', 0, '', 'reverse', 'tcp:8081', f'tcp:{E}')
    t = asks('send', '--ei port 8081 --ei n 3000000'); d.hears('reverse: a lot in both directions', f'^back {t} the same$')
    c, p = d.a('reverse', 'tcp:0', f'tcp:{W}'); d.ok('reverse: a free port', c == 0 and p.isdigit() and int(p) > 1023, p); gets('and it is there', f'http://localhost:{p}/d', b'/d')
    d.open(DEV); gets('reverse: after a change of the app', f'http://localhost:{p}/e', b'/e'); d.eq('reverse --list: both', len(d.a('reverse', '--list')[1].split('\n')), 2)
    asks('serve', '--ei port 8090'); d.hears('a port of the app', '^serves 8090$'); d.says('reverse: a port that is taken', 1, 'cannot bind listener: Address already in use', 'reverse', 'tcp:8090', f'tcp:{W}')
    d.says('reverse --remove', 0, r'\A\Z', 'reverse', '--remove', f'tcp:{p}'); d.says('reverse --remove: it is gone', 1, f"listener 'tcp:{p}' not found", 'reverse', '--remove', f'tcp:{p}'); d.out('logcat -c'); asks('get', f'--es url http://127.0.0.1:{p}/a'); d.hears('and refuses', '^get: java.net.ConnectException')
    q = socket.create_server(('127.0.0.1', 0)); D = q.getsockname()[1]; q.close(); d.a('reverse', 'tcp:8082', f'tcp:{D}'); d.out('logcat -c'); asks('get', '--es url http://127.0.0.1:8082/a'); d.hears('reverse: nobody on the computer', '^get: java')
    d.says('reverse --remove-all', 0, r'\A\Z', 'reverse', '--remove-all'); d.eq('nothing is left', d.a('reverse', '--list'), (0, ''))
    # adb forward to a server in the app
    def talk(port, b):
        with socket.create_connection(('127.0.0.1', port), 10) as s:
            threading.Thread(target=lambda: s.sendall(b), daemon=True).start(); r = b''; s.settimeout(10)
            try:
                while len(r) < len(b) and (x := s.recv(65536)): r += x
            except OSError as e: return f'{e!r} after {len(r)}'
            return r == b
    asks('serve'); N = d.hears('a server in the app', '^serves (\\d+)$')[1]; c, P = d.a('forward', 'tcp:0', f'tcp:{N}'); d.ok('forward: a free port', c == 0 and P.isdigit(), P); P = int(P)
    d.like('forward --list', f'^{d.name} tcp:{P} tcp:{N}$', d.a('forward', '--list')[1]); d.eq('forward: a little', talk(P, b'x'), True)
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(5) as x: d.eq('forward: a lot in both directions, five at once', list(x.map(lambda k: talk(P, big[k * 7:]), range(5))), [True] * 5)
    d.until(lambda: len(re.findall('^over$', d.out('logcat -d -v raw -s Dev'), re.M)) == 6); d.eq('the server sees the ends', len(re.findall('^over$', d.out('logcat -d -v raw -s Dev'), re.M)), 6)
    # what somebody sends just before he closes arrives
    with socket.create_connection(('127.0.0.1', P)) as s: s.sendall(big[:200000])
    d.ok('one who only sends', d.until(lambda: len(re.findall('^over$', d.out('logcat -d -v raw -s Dev'), re.M)) == 7))
    d.says('forward --no-rebind', 1, 'cannot rebind existing socket', 'forward', '--no-rebind', f'tcp:{P}', 'tcp:1'); d.out(f'am force-stop {DEV}'); d.front(HOME)
    with socket.create_connection(('127.0.0.1', P), 5) as s:
        s.settimeout(5); r = None
        try: r = s.recv(9)
        except OSError as e: r = b'' if isinstance(e, ConnectionResetError) else repr(e)
        d.eq('forward: nobody is there', r, b'')
    d.open(DEV); asks('serve', f'--ei port {N}'); d.hears('the server is back', f'^serves {N}$'); d.eq('forward: after a change of the app', talk(P, big[:100000]), True)
    asks('local', '--es name dev.sock'); d.hears('a local server', '^serves dev.sock$'); c, L = d.a('forward', 'tcp:0', 'localabstract:dev.sock'); d.eq('forward: a local socket', talk(int(L), big[:300000]), True)
    d.says('forward --remove', 0, r'\A\Z', 'forward', '--remove', f'tcp:{L}'); d.says('forward --remove-all', 0, r'\A\Z', 'forward', '--remove-all'); d.eq('forward --list: nothing', d.a('forward', '--list')[1], '')
    # when adb goes, so do its listeners
    d.a('reverse', 'tcp:8081', f'tcp:{W}'); d.a('disconnect', d.name, dev=False); d.until(lambda: 'connected to' in d.a('connect', d.name, dev=False)[1]); d.eq('reverse: gone with the connection', d.a('reverse', '--list'), (0, ''))

def streams(d):
    """`adb logcat` that was there before the app goes on in the process of the app, and what Flutter does with that"""
    @contextlib.contextmanager
    def reads(name, *a):
        """This command and what it has said so far"""
        f = f'{d.dir}/{name}'
        with open(f, 'wb') as o: p = subprocess.Popen([d.adb, '-s', d.name, *a], env=d.env, stdin=subprocess.DEVNULL, stdout=o, stderr=o)
        try: yield p, lambda: open(f, encoding='utf-8', errors='replace').read().replace('\r\n', '\n')
        finally: p.kill(); p.wait()
    def sees(what, r, rx, many=1): d.ok(what, d.until(lambda: len(re.findall(rx, r[1](), re.M)) == many) and r[0].poll() is None, f'exit code {r[0].poll()}\n{r[1]()[-1200:]}')
    d.out(f'am force-stop {DEV}'); d.front(HOME); d.out('logcat -c; log -t Dev old')
    with reads('plain', 'logcat', '-s', 'Dev:V') as plain, reads('flutter', 'shell', '-x', 'logcat', '-v', 'time', '-T', "'01-01 00:00:00.000'") as flutter, reads('tail', 'logcat', '-v', 'raw', '-T', '1', '-s', 'Dev') as tail, reads('some', 'logcat', '-v', 'raw', '-m', '4', '-s', 'Dev') as some, reads('grep', 'shell', 'logcat -v raw -s Dev | cat') as piped:
        for r, n in ((plain, 'logcat'), (flutter, 'as Flutter'), (tail, '-T 1'), (some, '-m 4'), (piped, 'with a pipe')): sees(f'{n}: what was there before', r, r'\bold$')
        d.out('log -t Dev before'); d.open(DEV, '--es do serve')
        for r, n in ((plain, 'logcat'), (flutter, 'as Flutter'), (tail, '-T 1')): sees(f'{n}: goes on in the next app', r, rf'\bopen {DEV}$'); sees(f'{n}: nothing is missing or there twice', r, r'\b(old|before)$', 2)
        d.ok('-m 4: ends when it has had enough, over both processes', d.until(lambda: some[0].poll() == 0) and re.fullmatch(rf'old\nbefore\nopen {DEV}\nserves \d+\n', some[1]()), some[1]())
        # (a filter in the device has no place in the next process: that one says so by its end)
        d.ok('with a pipe: it ends', d.until(lambda: piped[0].poll() is not None), piped[1]())
        # a port that the app names in its log, forwarded and used
        if d.ok('the port is in the log', d.until(lambda: re.search(r'serves (\d+)$', flutter[1](), re.M)), flutter[1]()[-600:]):
            N = re.search(r'serves (\d+)$', flutter[1](), re.M)[1]; c, P = d.a('forward', 'tcp:0', f'tcp:{N}'); d.ok('it can be forwarded', c == 0 and P.isdigit(), P)
            with socket.create_connection(('127.0.0.1', int(P)), 10) as s: s.settimeout(10); s.sendall(b'hello'); d.eq('and answers', s.recv(5, socket.MSG_WAITALL), b'hello')
            d.a('forward', '--remove', f'tcp:{P}')
        d.out(f'am force-stop {DEV}'); d.front(HOME); d.open(DEV)
        for r, n in ((plain, 'logcat'), (flutter, 'as Flutter')): sees(f'{n}: home and into an app again', r, rf'\bopen {DEV}$', 2)
        d.eq('the log begins once', plain[1]().count('beginning of main'), 1)
    # the filter that the shell had exported goes with the reader over the change of the app
    d.out(f'am force-stop {DEV}'); d.front(HOME); d.out("logcat -c; log -t Dev old")
    with reads('envtags', 'shell', 'export ANDROID_LOG_TAGS="Dev:I *:S"; logcat -v tag') as env1:
        sees('env filter: the chosen line before the app', env1, r'\bold$')
        d.out('log -t Quiet noise')
        sees('env filter: and only that, another tag stays out', env1, r'\bold$')
        d.open(DEV)
        sees('env filter: the app of the next process', env1, rf'\bopen {DEV}$')
        d.out('log -t Quiet again'); d.out('log -t Dev late')
        sees('env filter: the app side keeps the same words', env1, r'\blate$')
        d.ok('env filter: no line of another tag crossed, on either side', env1[0].poll() is None and 'noise' not in env1[1]() and 'again' not in env1[1](), env1[1]()[-600:])
        d.out(f'am force-stop {DEV}'); d.front(HOME)

def tools(d):
    """What Android Studio, Gradle, Flutter and React Native send, word for word, and what they look for in the answers"""
    A = f'{DEV}/id.tinydroid.dev.Main'
    # Android Studio and Gradle (ddmlib): what device is it?
    p = dict(re.findall(r'^\[(.*?)\]: \[(.*)\]$', d.out('getprop'), re.M)); d.eq('getprop', [p.get(k) for k in ('ro.build.version.sdk', 'ro.product.cpu.abi', 'ro.product.cpu.abilist', 'ro.build.version.codename', 'dev.bootcomplete', 'sys.boot_completed', 'ro.debuggable', 'ro.sf.lcd_density')], ['30', 'arm64-v8a', 'arm64-v8a', 'REL', '1', '1', '0', '320'])
    d.eq('big games are not kept away by little memory', d.out('pm has-feature android.hardware.ram.low').strip(), 'false')
    d.eq('there is no SIM card, and no telephone', (p.get('gsm.sim.state') == 'READY', d.out('pm has-feature android.hardware.telephony').strip()), (False, 'false'))
    d.like('features', '^abb_exec$', d.a('features')[1]); d.says('users', 0, r'\A0\Z', 'shell', 'am get-current-user'); d.like('cmd -l', '^  package$', d.out('cmd -l'))
    # Run: a session, each step by a command of its own
    size = os.path.getsize(APK['dev']); d.a('uninstall', DEV)
    def session(run):
        c, s = run('install-create', '-r', '-t', '--user', 'current', '--full', '--dont-kill', '--skip-verification', '-S', str(size)); m = re.fullmatch(r'Success: created install session \[(\d+)\]', s)
        if not d.ok('install-create', c == 0 and m, s): return
        d.eq('install-write', run('install-write', '-S', str(size), m[1], '0_dev', '-', input=open(APK['dev'], 'rb').read()), (0, f'Success: streamed {size} bytes')); d.eq('install-commit', run('install-commit', m[1]), (0, 'Success')); d.like('install-commit again', '^Failure \\[', run('install-commit', m[1])[1])
    session(lambda *a, **k: d.a('shell', 'cmd package ' + ' '.join(a), **k)); session(lambda *a, **k: d.a('shell', 'pm ' + ' '.join(a), **k)); session(lambda *a, **k: d.a('exec-in' if 'write' in a[0] else 'exec-out', 'cmd package ' + ' '.join(a), **k) if 'write' not in a[0] else (0, d.service(b'exec:cmd package ' + ' '.join(a).encode(), k['input'])))
    session(lambda *a, **k: (0, d.service(b'abb_exec:' + b'\0'.join(x.encode() for x in ('package', *a)), k.get('input', b''))))
    d.a('push', APK['dev'], '/data/local/tmp/dev.apk'); d.says('pm install of a file', 0, r'\ASuccess\Z', 'shell', 'pm install -r -t "/data/local/tmp/dev.apk"'); d.out('rm "/data/local/tmp/dev.apk"')
    d.says('an app that somebody else has signed', 1, r'Failure \[INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package id.tinydroid.dev signatures do not match', 'install', '-r', other_dev())
    # an update whose signature does not cover the file, and one signed only the old way, may not replace the app
    for name, apk in (('tampered', tampered_dev()), ('only signed the old way', old_dev()), ('with a signing block entry twice', twice_dev()), ('with another public key than in its certificate', key_dev())):
        d.says(f'an update that is {name}', 1, r'Failure \[INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package id.tinydroid.dev signatures do not match.*Uninstall the old one first', 'install', '-r', apk)
    d.says('the app that was there is still there', 0, '^Success$', 'install', '-r', APK['dev'])
    d.like('list of packages', f'^package:{DEV}$', d.out(f'pm list packages --user 0 {DEV}')); d.like('path', f'^package:/data/app/.*apk$', d.out(f'pm path --user 0 {DEV}')); d.says('no path', 1, r'\A\Z', 'shell', 'pm path no.such')
    d.out(f'am force-stop {DEV}'); d.front(HOME); d.like('am start', '^Starting: Intent { act=android.intent.action.MAIN cat=\\[android.intent.category.LAUNCHER\\] flg=0x10000000 cmp=id.tinydroid.dev/.Main }$', d.out(f'am start -n "{A}" -a android.intent.action.MAIN -c android.intent.category.LAUNCHER')); d.front(DEV)
    d.eq('pidof', (d.sh(f'pidof {DEV}'), d.sh(f'pidof -s {DEV}'), d.sh('pidof no.such')), ((0, '4321'), (0, '4321'), (1, ''))); d.says('an activity that is not there', 1, '^Error: Activity class {id.tinydroid.dev/id.tinydroid.dev.None} does not exist.$', 'shell', f'am start -n {DEV}/.None')
    # a debugger: there is none, and nobody waits for one
    d.says('am start -D', 0, 'Warning: Tinydroid has no debugger \\(JDWP\\)', 'shell', f'am start -D -S -n {A}'); d.ok('it opens all the same', d.front(DEV)); d.says('am set-debug-app', 0, 'no debugger \\(JDWP\\)', 'shell', f'am set-debug-app -w {DEV}'); d.says('adb jdwp', 0, r'\ATinydroid has no debugger \(JDWP\)\Z', 'jdwp')
    # how long a start takes, in another process and in this one
    for how, first in (('COLD', f'am force-stop {DEV}; sleep 0.5'), ('COLD', 'true'), ('HOT', 'true')):
        if first != 'true': d.out(first); d.front(HOME)
        s = d.out(f'am start -W {"-S " if how == "COLD" else ""}-n {A}'); m = re.search(r'^Status: ok\nLaunchState: (\w+)\nActivity: id.tinydroid.dev/.Main\nTotalTime: (\d+)\nWaitTime: \d+\nComplete$', s, re.M); d.ok(f'am start -W: {how}', m and m[1] == how and 0 < int(m[2]) < 9000, s)
    # logcat, as each of them reads it
    d.out("log -p w -t Tag1 'first line\nsecond'; log -t flutter 'The Dart VM service is listening on http://127.0.0.1:40000/abc=/'"); D, T = r'\d\d-\d\d', r'\d\d:\d\d:\d\d\.\d{3}'
    for v, rx in {'threadtime': rf'^{D} {T}  4321 +\d+ W Tag1    : second$', 'time': rf'^{D} {T} W/Tag1    \( 4321\): first line$', 'long': rf'^\[ {D} {T}  4321: *\d+ W/Tag1     \]\nfirst line\nsecond\n$', 'long -v epoch': rf'^\[ +\d{{10}}\.\d{{3}}  4321: *\d+ W/Tag1     \]$', 'brief': r'^W/Tag1    \( 4321\): second$', 'threadtime,year,zone,uid': rf'^\d{{4}}-{D} {T} [+-]\d{{4}} 10085  4321 +\d+ W Tag1    : second$', 'tag,usec': '^W/Tag1    : second$', 'process': r'^W\( 4321\) second  \(Tag1\)$', 'color': '^\x1b\\[38;5;166m.*second\x1b\\[0m$'}.items(): d.like(f'logcat -v {v}', rx, d.out(f"logcat -d -v {v} -s Tag1") + '\n')
    d.like('Flutter waits for this', r'I/flutter \( 4321\): The Dart VM service is listening on http://127.0.0.1:40000/abc=/$', d.a('shell', '-x', "logcat -v time -d -T '01-01 00:00:00.000'")[1]); d.like('logcat --pid', 'flutter', d.a('logcat', '-d', '--pid=4321', '-b', 'main,system,crash')[1]); d.eq('logcat: a log that is empty', d.a('logcat', '-d', '-b', 'events')[1], ''); d.says('logcat: no such format', 1, 'Invalid parameter "x" to -v', 'logcat', '-d', '-v', 'x')
    # Flutter
    d.eq('a mark beside the app', d.out(f'echo -n 0123abcd > /data/local/tmp/sky.{DEV}.sha1; cat /data/local/tmp/sky.{DEV}.sha1'), '0123abcd'); d.like('flutter run', '^Starting: ', d.out(f'am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -f 0x20000000 --ez enable-dart-profiling true --ez enable-checked-mode true --ez verify-entry-points true {A}')); d.like('flutter: memory', '^ +TOTAL ', d.out(f'dumpsys meminfo {DEV} -d')); d.says('flutter: a folder of the app', 0, '^cache$', 'shell', f'run-as {DEV} ls')
    # React Native
    d.eq('run-android', (d.a('reverse', 'tcp:8081', 'tcp:8081')[0], d.a('reverse', '--remove-all')[0]), (0, 0)); d.says('the menu for developers', 0, r'\A\Z', 'shell', 'input keyevent 82'); d.says('reload', 0, r'\A\Z', 'shell', 'input text "RR"')
    # an app in parts: a base, and later one that is added
    r = subprocess.run(['bash', f'{HERE}/tests/split/build.sh', f'{d.dir}/parts'], capture_output=True, text=True); S = f'{d.dir}/parts/'; d.says('install-multiple', 0, '^Success$', 'install-multiple', *(S + x for x in ('base.apk', 'config.arm64_v8a.apk', 'config.in.apk'))); d.says('one more part', 0, '^Success$', 'install-multiple', '-p', 'id.tinydroid.split', S + 'feature.apk'); d.eq('all of them are there', len(d.out('pm path id.tinydroid.split').split('\n')), 4)
    d.says('uninstall', 0, r'\ASuccess\Z', 'uninstall', 'id.tinydroid.split'); d.says('uninstall again', 1, '^Failure \\[DELETE_FAILED_INTERNAL_ERROR\\]$', 'uninstall', 'id.tinydroid.split')

PARTS = (quiet, hands, scripts, instrument, shell, installer, pictures, network, streams, tools)
def other_dev():
    """The app under its own name, signed with another key"""
    o = f'{HERE}/target/dev2.apk'; b = os.environ.get('TOOLS') or os.path.expanduser('~/tinydroid-tools')
    subprocess.run(['java', '-jar', f'{b}/android-15/lib/apksigner.jar', 'sign', '--ks', f'{HERE}/target/other.keystore', '--ks-pass', 'pass:android', '--out', o, APK['dev']], capture_output=True, check=True); return o
def tampered_dev():
    """The app with one byte changed after it was signed"""
    o = f'{HERE}/target/dev-tampered.apk'; b = bytearray(open(APK['dev'], 'rb').read()); i = zipfile.ZipFile(APK['dev']).getinfo('classes.dex'); n, e = struct.unpack_from('<HH', b, i.header_offset + 26); b[i.header_offset + 30 + n + e + 100] ^= 1; open(o, 'wb').write(b); return o
def block(b):
    eocd = b.rfind(b'PK\x05\x06'); cd = struct.unpack_from('<I', b, eocd + 16)[0]; size = struct.unpack_from('<Q', b, cd - 24)[0]; at = cd - size - 8
    o, found = at + 8, None
    while o + 12 <= cd - 24:
        n, id = struct.unpack_from('<QI', b, o)
        if id == 0xf05368c0: return eocd, cd, at, o, 8 + n
        if id == 0x7109871a: found = eocd, cd, at, o, 8 + n
        o += 8 + n
    if found: return found
    raise ValueError('no signing block entry')
def twice_dev():
    """The app with its signing block entry in the block twice; what is signed does not cover the block"""
    o = f'{HERE}/target/dev-twice.apk'; b = bytearray(open(APK['dev'], 'rb').read()); eocd, cd, at, entry, n = block(b)
    b[cd - 24:cd - 24] = b[entry:entry + n]
    for q in (at, cd + n - 24): struct.pack_into('<Q', b, q, struct.unpack_from('<Q', b, q)[0] + n)
    struct.pack_into('<I', b, eocd + n + 16, cd + n); open(o, 'wb').write(b); return o
def key_dev():
    """The app with one byte of the signer's public key changed; the signature still checks against the certificate"""
    o = f'{HERE}/target/dev-key.apk'; b = bytearray(open(APK['dev'], 'rb').read()); _, _, _, entry, _ = block(b)
    def part(q):
        n = struct.unpack_from('<I', b, q)[0]; return q + 4, n
    q, _ = part(entry + 12); q, _ = part(q)  # the sequence, then the first signer
    q, n = part(q); q += n  # its signed data
    if struct.unpack_from('<I', b, entry + 8)[0] == 0xf05368c0: q += 8  # the oldest and newest Android of a v3 signer
    q, n = part(q); q += n  # its signatures
    q, n = part(q); b[q + n - 1] ^= 1  # its public key
    open(o, 'wb').write(b); return o
def old_dev():
    """The app signed only with the scheme of Android before 7, by the same key"""
    o = f'{HERE}/target/dev-v1.apk'; b = os.environ.get('TOOLS') or os.path.expanduser('~/tinydroid-tools')
    subprocess.run(['java', '-jar', f'{b}/android-15/lib/apksigner.jar', 'sign', '--ks', f'{b}/debug.keystore', '--ks-pass', 'pass:android', '--v1-signing-enabled', 'true', '--v2-signing-enabled', 'false', '--v3-signing-enabled', 'false', '--out', o, APK['dev']], capture_output=True, check=True); return o
if __name__ == '__main__':
    if sys.argv[1] == 'halves': halves(int(sys.argv[2])); sys.exit()
    APK = build(); d = Device(os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), int(os.environ.get('PORT', 6300)), os.environ.get('ADB') or shutil.which('adb') or os.path.expanduser('~/tinydroid-tools/platform-tools/adb'))
    try:
        for n in ('dev', 'rel', 'other'): d.says(f'install {n}', 0, '^Success$', 'install', '-r', APK[n])
        for f in PARTS:
            if sys.argv[3:] and f.__name__ not in sys.argv[3:]: continue
            t = time.time(); f(d); print(f'{f.__name__}: {time.time() - t:.0f} s', flush=True)
    finally: d.end()
    print(f'{d.n - d.bad} ok, {d.bad} failed'); sys.exit(d.bad > 0)
