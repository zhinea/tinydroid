#!/usr/bin/env python3
"""memory-compare.py old[,old2] new[,new2]: what tests/perf/memory.py has measured of two versions (folders with results.json), means of the rounds, as a table in Markdown; those that differ most come first"""
import json, statistics as s, sys
A, B = ([{r['name']: r for r in json.load(open(d + '/results.json')) if not r.get('missing')} for d in x.split(',')] for x in sys.argv[1:3])
K = dict(rss='used', rss_max='peak', rest_rss='at rest', private='used, own', private_max='peak, own', rest_private='at rest, own', cpu='cpu s', first='first s', disk='wrote', pictures='pictures')
N = [n for n in A[0] if all(n in r for r in A + B)]
m = lambda R, n, k: s.mean(r[n].get(k, 0) for r in R)
print('| mean of', len(N), 'apps | old | new | down / up |\n|---|---|---|---|')
for k, t in K.items(): print(f'| {t} | ' + ' | '.join(' and '.join(f'{s.mean(r[n].get(k, 0) for n in N):.2f}' for r in R) for R in (A, B)) + f' | {sum(m(B, n, k) < m(A, n, k) for n in N)} / {sum(m(B, n, k) > m(A, n, k) for n in N)} |')
for t, R in (('old', A), ('new', B)): print(f'\n{t}: above 50 MB at some moment: ' + '; '.join(', '.join(f"{n} {r[n]['rss_max']:.0f}" for n in N if r[n]['rss_max'] >= 50) for r in R)); print(f'{t}: ended or crashed: ', [(n, r[n]['exit'], r[n]['crash'][:80]) for r in R for n in N if r[n]['exit'] or r[n]['crash']])
c = ['rss', 'rss_max', 'rest_rss', 'private', 'private_max', 'rest_private']
print('\n| | ' + ' | '.join(K[k] for k in c) + ' |\n|' + '---|' * (len(c) + 1))
for n in sorted(N, key=lambda n: m(B, n, 'private') - m(A, n, 'private')): print(f'| {n} | ' + ' | '.join(f'{m(A, n, k):.1f} → {m(B, n, k):.1f}' for k in c) + ' |')
