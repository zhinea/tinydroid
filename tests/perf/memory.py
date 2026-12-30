#!/usr/bin/env python3
"""Memory of real apps: one command, one table. Run it before every release.

  python3 tests/perf/memory.py [-b target/quick/tinydroid] [-s image] [-o out] [-u 60] [-r 120] [names...]     the home screen and the apps of tools/dev/fdroid.sh
  python3 tests/perf/memory.py -g 1 2 3 4 [-u 20 -r 12]          the apps of tools/dev/apps.sh, by group, and tests/feed ("feed": its scenes)
  python3 tests/perf/memory.py --compare old/results.json new/results.json

With --starts 3 each app is opened that often on the same device, a line for each start (the second one is `package 2`): the first start of an app does work that later ones do not.
With MEMORY_DATA=<folder> an app of these groups begins with a copy of <folder>/<package>, if that is there: what earlier starts have learned counts, too.

Every app is opened on a device of its own (a fresh one, or a copy of prepared data), is there for -u seconds (it opens; the home screen and
our own app are swiped up and down, released apps are only looked at) and then rests for -r seconds. Resident and private memory come from /proc, ten times a second.
"Private" is what is resident without pages of files: Linux can throw those away at any time.
"Most" is what the kernel has noted itself (VmHWM), so nothing is too short for it; "peak" in the .json says what the memory consisted of near it.
The columns: mean and highest value while it is used, what is left at the end of the rest, processor time and pictures while it is
used, and in the second half of the rest processor time, times it went to sleep (and so woke up), and what went to the disk.
Apps come from folders on this computer and are never part of the repository; what is not there is left out. No app sees a network."""
import argparse, collections, glob, json, os, re, shutil, signal, subprocess, sys, tempfile, time

F = os.environ.get('TOOLS', os.path.expanduser('~/tinydroid-tools')) + '/fdroid/'
UP, DOWN = 'swipe 360 950 360 350 160', 'swipe 360 400 360 1000 160'
# name: (APK, or empty for the home screen), and what is special: data to start from, milliseconds until the first swipe, more options
APPS = collections.OrderedDict([
    ('home', dict(apk='', args=[x for n in ('com.tananaev.calculator_11', 'org.fossify.notes_13', 'com.fsck.k9_39049') for x in ('--app', f'{F}{n}/base.apk')])),
    ('k9', dict(apk=F + 'com.fsck.k9_*/base.apk')),
    ('calendar', dict(apk=F + 'org.fossify.calendar_*/base.apk')),
    ('notes', dict(apk=F + 'org.fossify.notes_*/base.apk')),
    ('markor', dict(apk=F + 'net.gsantner.markor_*/base.apk')),
    ('calculator', dict(apk=F + 'com.tananaev.calculator_*/base.apk')),
    ('editor', dict(apk=F + 'org.billthefarmer.editor_*/base.apk')),
    ('2048', dict(apk=F + 'org.andstatus.game2048_*/base.apk')),
])

def groups(names, out):
    """Apps of tools/dev/apps.sh, and the scenes of tests/feed"""
    d, r = os.environ.get('APPS_DIR', os.path.expanduser('~/apps')), collections.OrderedDict()
    for g in names:
        if g == 'feed':
            apk = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))) + '/target/feed/feed.apk'
            for k, n in enumerate(('shimmer', 'compose', 'feed', 'spinner', 'slow', 'photo')):
                r['feed-' + n] = dict(apk=apk, first=3000, pause=300, args=['--size', '480x854', '--dpi', '213', '--open', f'/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.feed/.Feed;S.scene={k};end'], small=True)
        for f in sorted(glob.glob(f'{d}/{g}/*.apk')): r[os.path.basename(f)[:-4]] = dict(apk=f, first=8000, pkg=os.path.basename(f)[:-4], data=os.path.join(os.environ.get('MEMORY_DATA', '/nowhere'), os.path.basename(f)[:-4]))
    return r

def script(a, use, rest, roam=0):
    # somebody who does anything (host/src/roam.rs), without words; `n` of its parts take a while each, and the time decides
    if roam: return '; '.join([f'wait {a.get("first", 8000) // 2}', 'mem opened', f'roam {use * 3} {roam} {a.get("pkg", "")} mute', 'mem used', f'wait {rest * 1000}', 'mem rested', 'cold', 'malloc', 'jit', 'hist 12', 'io', 'wait 1500'])
    first = min(a.get('first', 10000), int(use * 1000 * .6))
    s, t, i = [f'wait {first}', 'mem opened'], first, 0
    pause = a.get('pause', 1000)
    while t + 190 + pause < use * 1000:
        # only our own app is touched, and the home screen: the others are released
        s += [('swipe 240 640 240 200 160' if i % 6 < 4 else 'swipe 240 250 240 700 160') if a.get('small') else (UP if i % 6 < 4 else DOWN) if not a['apk'] else 'wait 190', f'wait {pause}']
        t += 190 + pause; i += 1
    s += [f'wait {max(0, int(use * 1000 - t))}', 'mem used', f'wait {rest * 1000}', 'mem rested', 'cold', 'malloc', 'jit', 'hist 12', 'io', 'wait 1500']
    return '; '.join(s)

def places(log):
    """Where the parts of the program's memory lie, as it says itself (TINYDROID_PLACES)"""
    for l in open(log, errors='replace'):
        if l.startswith('places '):
            w = l.split()[1:]
            return {w[i]: int(w[i + 1], 16) for i in range(0, len(w) - 1, 2)}
    return {}

def parts(pid, log):
    """Resident memory by owner, in KiB: (resident, private)"""
    p = places(log); G = 1 << 30
    out = collections.defaultdict(lambda: [0, 0])
    cur = None
    for l in open(f'/proc/{pid}/smaps', errors='replace'):
        m = re.match(r'([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ (\d+)\s*(.*)', l)
        if m:
            a, n, file = int(m[1], 16), m[5].strip(), int(m[4])
            if n == '[heap]': cur = 'program heap'
            elif p.get('java', 0) <= a < p.get('java', 0) + G and p.get('java') and not n: cur = 'java heap'
            elif p.get('guest') and p['guest'] <= a < p['guest'] + G: cur = 'native: ' + ('own' if not n else 'libraries')
            elif p.get('store') and p['store'] <= a < p['store'] + (1 << 28): cur = 'packed'
            elif 'memfd' in n: cur = 'machine code'
            elif n.startswith('['): cur = 'stack' if 'stack' in n else 'other'
            elif not n: cur = 'other'
            elif n.endswith(('.dex', '.jar')) or '/system/framework' in n: cur = 'framework dex'
            elif n.endswith(('.apk', '.vdex', '.zip')) or '/data/' in n and '.so' not in n: cur = 'files of the app'
            elif '/system/' in n or '/apex/' in n: cur = 'files of the image'
            elif 'tinydroid' in os.path.basename(n) and '.so' not in n: cur = 'program'
            else: cur = 'libraries of the computer'
            continue
        w = l.split()
        if w[0] == 'Rss:': out[cur][0] += int(w[1])
        elif w[0] == 'Anonymous:': out[cur][1] += int(w[1])
    return {k: v for k, v in out.items() if v[0]}

def stat(pid):
    s = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split()
    # only when it went to sleep itself; being pushed aside by others is not its fault
    c = sum(int(l.split()[1]) for l in open(f'/proc/{pid}/status') if l.startswith('voluntary_ctxt'))
    d = {l.split(':')[0]: int(l.split()[1]) for l in open(f'/proc/{pid}/io')}
    # 11: user, 12: system, in hundredths of a second; faults: small and with the disk
    hwm = next((int(l.split()[1]) for l in open(f'/proc/{pid}/status') if l.startswith('VmHWM')), 0)
    return dict(hwm=hwm, read=d['read_bytes'], user=int(s[11]) / 100, sys=int(s[12]) / 100, faults=int(s[7]), ctx=c, disk=d['write_bytes'] - d['cancelled_write_bytes'])

def one(name, a, o):
    apk = (sorted(glob.glob(a['apk'])) or [None])[-1] if a['apk'] else ''
    if apk is None: return [dict(name=name, missing=True)]
    d = tempfile.mkdtemp(prefix=f'memory-{name}-', dir=o.tmp)
    try: return [start(name if k == 1 else f'{name} {k}', a, o, apk, d, k) for k in range(1, o.starts + 1)]
    finally: shutil.rmtree(d, ignore_errors=True)

def start(name, a, o, apk, d, nth):
    data, log = d + '/data', f'{o.out}/{name}.log'
    if nth == 1 and a.get('data') and os.path.isdir(a['data']): subprocess.run(['cp', '-a', a['data'], data], check=True)
    cmd = [o.bin] + ([apk] if apk else []) + ['--sys', o.sys, '--data', data, '--log', '5', '--script', script(a, o.use, o.rest, 0 if a.get('small') else o.roam)] + a.get('args', []) + o.more.split()
    t0 = time.time()
    p = subprocess.Popen(cmd, stdout=open(log, 'w'), stderr=subprocess.STDOUT, env=dict(os.environ, TINYDROID_PLACES='1'))
    S, comp, mid, end, used, prev, high = [], {}, None, None, None, None, 0
    while p.poll() is None:
        t = time.time() - t0
        try:
            w = open(f'/proc/{p.pid}/statm').read().split()
            S.append((t, int(w[1]) * 4, (int(w[1]) - int(w[2])) * 4))
            # what the highest point consists of: looked up again only when it has become clearly higher
            if S[-1][1] > max(high + 1500, 40000): high = S[-1][1]; comp['peak'] = parts(p.pid, log); comp['peak at'] = t
            if used is None and t >= o.use - .5: used = stat(p.pid); comp['used'] = parts(p.pid, log)
            if mid is None and t >= o.use + o.rest / 2: mid = (t, stat(p.pid))
            if end is None and t >= o.use + o.rest - 1: end = (t, stat(p.pid)); comp['rested'] = parts(p.pid, log)
        except (OSError, ValueError, IndexError): pass
        if t > o.use + o.rest + 90: p.kill()
        time.sleep(.03)
    L = open(log, errors='replace').read()
    g = lambda tag, k: next((float(m[1]) for m in [re.search(rf' mem {tag}:.*?{k}', L)] if m), 0)
    use = [s for s in S if s[0] < o.use]; rest = [s for s in S if o.use + o.rest * .5 <= s[0] < o.use + o.rest - 1]
    mean = lambda v, i: sum(x[i] for x in v) / max(1, len(v)) / 1024
    r = dict(name=name, rss=mean(use, 1), private=mean(use, 2), rss_max=max([x[1] for x in use] + [(used or {}).get('hwm', 0)]) / 1024, peak_at=max(use, key=lambda x: x[1])[0] if use else 0, over=mean([(0, max(0, s[1] - 51200), 0) for s in use], 1), read=(used or {}).get('read', 0) / 1048576, disk=(used or {}).get('disk', 0) / 1048576, private_max=max([x[2] for x in use] or [0]) / 1024,
        rest_rss=mean(rest, 1), rest_private=mean(rest, 2), cpu=(used or {}).get('user', 0) + (used or {}).get('sys', 0), faults=(used or {}).get('faults', 0),
        pictures=g('used', r'(\d+) changes of the screen') - g('opened', r'(\d+) changes of the screen'), video=g('used', r'(\d+) video pictures') - g('opened', r'(\d+) video pictures'),
        classes=g('used', r'(\d+) classes'), java=g('used', r'java heap (\d+) KiB') / 1024, parts=comp, exit=p.returncode,
        first=next((float(m[1]) for m in [re.search(r'^\s*([\d.]+) Drawn', L, re.M)] if m), 0), crash=next((m[0][:140] for m in [re.search(r'Crash\(.*|panicked at.*', L)] if m), ''))
    if mid and end and end[0] > mid[0]:
        dt = end[0] - mid[0]
        r.update(rest_cpu=(end[1]['user'] + end[1]['sys'] - mid[1]['user'] - mid[1]['sys']) / dt * 100, rest_wake=(end[1]['ctx'] - mid[1]['ctx']) / dt, rest_disk=(end[1]['disk'] - mid[1]['disk']) / 1024)
    with open(f'{o.out}/{name}.dat', 'w') as f: f.writelines(f'{t:.1f} {a} {b}\n' for t, a, b in S)
    json.dump(r, open(f'{o.out}/{name}.json', 'w'), indent=1)
    return r

HEAD = f"{'app':24} {'RSS mean':>8} {'most':>5} {'private':>8} {'most':>5} | {'at rest':>7} {'priv':>5} {'cpu %':>6} {'wakes/s':>7} {'disk KB':>7} | {'cpu s':>6} {'drawn':>6} {'video':>5} {'first s':>7} {'classes':>7} | {'peak at':>7} {'read MB':>7} {'wrote':>6}"
def line(r):
    if r.get('missing'): return f"{r['name'][-24:]:24} (not on this computer)"
    return f"{r['name'][-24:]:24} {r['rss']:8.1f} {r['rss_max']:5.0f} {r['private']:8.1f} {r['private_max']:5.0f} | {r['rest_rss']:7.1f} {r['rest_private']:5.1f} {r.get('rest_cpu', 0):6.2f} {r.get('rest_wake', 0):7.1f} {r.get('rest_disk', 0):7.0f} | {r['cpu']:6.1f} {r['pictures']:6.0f} {r['video']:5.0f} {r['first']:7.2f} {r['classes']:7.0f} | {r['peak_at']:7.1f} {r['read']:7.1f} {r['disk']:6.1f}" + (f"  exit {r['exit']}" if r['exit'] else '') + (f"  {r['crash']}" if r['crash'] else '')
def consists(R, when):
    keys = collections.Counter()
    for r in R:
        for k, v in r.get('parts', {}).get(when, {}).items(): keys[k] += v[0]
    ks = [k for k, _ in keys.most_common()]
    print(f"\nWhat it consists of ({when}), resident MB (of it private)")
    for r in R:
        p = r.get('parts', {}).get(when)
        if p: print(f"{r['name'][-24:]:24} " + ', '.join(f"{k} {p[k][0] / 1024:.1f}" + (f" ({p[k][1] / 1024:.1f})" if p[k][1] and abs(p[k][0] - p[k][1]) > 64 else '') for k in ks if k in p and p[k][0] >= 200))

def compare(a, b):
    A, B = ({r['name']: r for r in json.load(open(f)) if not r.get('missing')} for f in (a, b))
    print(f"{'app':24} {'RSS mean':>15} {'RSS most':>13} {'private mean':>15} {'rest RSS':>13} {'cpu s':>13} {'drawn':>11} {'video':>11}")
    for n, x in A.items():
        if n in B: y = B[n]; print(f"{n[-24:]:24} " + ' '.join(f"{x[k]:{w}.{d}f} > {y[k]:{w}.{d}f}" for k, w, d in (('rss', 6, 1), ('rss_max', 5, 0), ('private', 6, 1), ('rest_rss', 5, 1), ('cpu', 5, 1), ('pictures', 4, 0), ('video', 4, 0))))

def main():
    p = argparse.ArgumentParser(); R = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    p.add_argument('-b', '--bin', default=R + '/target/quick/tinydroid'); p.add_argument('-s', '--sys', default=os.environ.get('SYS', R + '/image')); p.add_argument('-o', '--out', default='/tmp/memory')
    p.add_argument('-u', '--use', type=int, default=60); p.add_argument('-r', '--rest', type=int, default=120); p.add_argument('-t', '--tmp', default=None)
    p.add_argument('-m', '--more', default='', help='more options for tinydroid'); p.add_argument('-J', '--roam', type=int, default=0, help='not swipes but anything (tests/roam.sh), with this number'); p.add_argument('-g', '--groups', nargs='+', default=[]); p.add_argument('--starts', type=int, default=1); p.add_argument('--compare', nargs=2); p.add_argument('names', nargs='*')
    o = p.parse_args()
    if o.compare: return compare(*o.compare)
    o.bin = os.path.abspath(o.bin); os.makedirs(o.out, exist_ok=True)
    if o.groups: APPS.clear(); APPS.update(groups(o.groups, o.out))
    done = {}
    print(HEAD, flush=True)
    for n in [n for n in APPS if not o.names or any(n == x or x.endswith('*') and n.startswith(x[:-1]) for x in o.names)]: done[n] = one(n, APPS[n], o); print('\n'.join(line(x) for x in done[n]), flush=True)
    R = [x for n in APPS if n in done for x in done[n]]
    json.dump(R, open(o.out + '/results.json', 'w'), indent=1)
    S = [r for r in R if not r.get('missing')]
    consists(S, 'peak'); consists(S, 'used'); consists(S, 'rested')
    over = [r['name'] for r in S if r['rss'] >= 50]
    high = [r['name'] for r in S if r['rss_max'] >= 50]
    if high: print(f"\n{len(high)} of them above 50 MB at some moment: " + ', '.join(high))
    print(f"\n{len(S)} apps, {len(over)} of them above 50 MB on average" + (': ' + ', '.join(over) if over else ''))
    sys.exit(1 if over else 0)
main()
