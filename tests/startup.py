#!/usr/bin/env python3
"""startup.py old=<binary>,<image> new=<binary>,<image> [-n 3] [-g 1 2 3 4 5 6] [apps...]: how soon apps show something, and what they write to the disk, for
versions side by side. Each app gets a new device for each version, and is started three times on it; before the first start Linux forgets the files it has in
memory. Each start goes on for -w seconds in all, because what is learned (code, tables about classes, their places) is written in pauses, the code not before 20
seconds. The versions take turns. Medians of -n devices."""
import argparse, collections, glob, json, os, re, shutil, statistics, subprocess, tempfile, time
P = argparse.ArgumentParser(); P.add_argument('v', nargs='+'); P.add_argument('-n', type=int, default=3); P.add_argument('-g', nargs='+', default=list('123456')); P.add_argument('-w', type=float, default=26)
P.add_argument('-o', default='/tmp/start'); o = P.parse_intermixed_args()
V = [x.split('=', 1) for x in o.v if '=' in x]; V = {k: v.split(',') for k, v in V}; want = [x for x in o.v if '=' not in x]; os.makedirs(o.o, exist_ok=True)
APPS = [f for g in o.g for f in sorted(glob.glob(os.path.expanduser(f'~/apps/{g}/*.apk'))) if not want or any(w in f for w in want)]
R = collections.defaultdict(list); T = os.sysconf('SC_CLK_TCK')
def cpu(p): s = open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split(); return (int(s[11]) + int(s[12])) * 1000 / T
def io(p): d = dict(l.split(': ') for l in open(f'/proc/{p}/io').read().splitlines()); return int(d['read_bytes']) / 1e6, (int(d['write_bytes']) - int(d['cancelled_write_bytes'])) / 1e6
def start(apk, v, d, k, log):
    b, s = V[v]; r = {}
    if k == 1: os.sync(); open('/proc/sys/vm/drop_caches', 'w').write('3')
    f = open(log, 'w'); t = time.monotonic()
    p = subprocess.Popen([b, apk, '--sys', s, '--data', d, '--no-adb', '--log', '4', '--script', f'wait {int(o.w * 1000)}'], stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
    while p.poll() is None and time.monotonic() - t < 20:
        m = re.search(r'^\s*([\d.]+) Drawn', open(log, errors='replace').read(), re.M)
        if m: r = dict(first=(time.monotonic() - t) * 1000, work=cpu(p.pid)); r['read1'] = io(p.pid)[0]; break
        time.sleep(.002)
    time.sleep(.5)
    q = (0, 0)
    while p.poll() is None:
        try: q = io(p.pid)
        except (OSError, KeyError, ValueError): pass
        time.sleep(.05)
    t = open(log, errors='replace').read()
    r.update(read=q[0], wrote=q[1], bad=p.returncode or bool(re.search('FATAL|panicked|Crash\\(', t)))
    n = collections.Counter()
    for x in glob.glob(f'{d}/**', recursive=True):
        m = re.match(r'(code|facts|places|classes|warm|schemes)', os.path.basename(x))
        if m and os.path.isfile(x): n[m[1]] += os.stat(x).st_blocks * 512 / 1e6
    r['files'] = dict(n); return r
def device(job):
    apk, v, i = job; n = os.path.basename(apk)[:-4]; d = tempfile.mkdtemp(prefix='start-')
    f = f'{o.o}/{n}.{v}.{i}.json'
    try:
        # (what an earlier run that was cut off has measured is not measured again; another folder begins anew)
        if not os.path.exists(f):
            r = [start(apk, v, d + '/data', k, f'{o.o}/{n}.{v}.{i}.{k}.log') for k in (1, 2, 3)]
            json.dump(r, open(f + '~', 'w')); os.rename(f + '~', f)
        R[n, v].append(json.load(open(f)))
    finally: shutil.rmtree(d, ignore_errors=True)
jobs = [(a, v, i) for i in range(o.n) for a in APPS for v in (list(V) if i % 2 == 0 else list(V)[::-1])]
for j in jobs: device(j)
med = lambda n, v, k, w: statistics.median([d[k - 1].get(w, 0) for d in R[n, v]])
W = [(w, k) for w in ('first', 'work', 'wrote') for k in (1, 2, 3)] + [('read1', 1), ('read', 1)]
S = collections.defaultdict(list)
print('app | ' + ' | '.join(f'{w} {k}' for w, k in W))
for a in APPS:
    n = os.path.basename(a)[:-4]; c = []
    for w, k in W:
        x = [med(n, v, k, w) for v in V]; f = '.0f' if w in ('first', 'work') else '.1f'; S[w, k].append(x); c.append(' → '.join(f'{y:{f}}' for y in x))
    b = [f'{v} start {k + 1}' for v in V for d in R[n, v] for k, r in enumerate(d) if r['bad'] or 'first' not in r]
    print(f'{n} | ' + ' | '.join(c) + (f'  BAD: {b}' if b else ''))
print('mean | ' + ' | '.join(' → '.join(f'{statistics.mean(x[i] for x in S[q]):.1f}' for i in range(len(V))) for q in W))
print('median of new/old | ' + ' | '.join(f'{statistics.median(x[1] / x[0] if x[0] else 1 for x in S[q]):.2f}' for q in W) if len(V) == 2 else '')
for v in V:
    c = collections.Counter(); m = 0
    for (n, w), l in R.items():
        if w == v:
            for d in l: m += 1; c.update(d[2]['files'])
    print(f'files after start 3, {v}, MB each: ' + ', '.join(f'{k} {x / m:.2f}' for k, x in c.most_common()))
