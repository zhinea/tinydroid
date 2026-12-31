#!/usr/bin/env python3
# lang.py: do the texts in the code and the languages in core/lang/ belong together? It needs Python and nothing else.
# Wrong is: a translation that no code asks for (any more), a text that stands there twice, places such as {0} that are not the same on both sides or in the call, and a text that the code
# puts together instead of naming it. A text without a translation is wrong in the languages that have to be complete; the others show it in English, so there it is only counted.
import os, re, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
COMPLETE = ['id']
wrong = []
texts = {}   # what the code asks for, and where
page = set()   # those in a page, between quotes
plain = lambda s: re.sub(r'\\(.)', r'\1', s)
places = lambda s: {p.split('|')[0] for p in re.findall(r'\{([^}]*)\}', s)}

def given(s, i):
    """how many things stand behind the text in a call, up to its closing bracket"""
    n = deep = 0
    while True:
        c = s[i]
        if c == '"': i = re.compile(r'"(?:[^"\\]|\\.)*"').match(s, i).end(); continue
        if c == "'" and (m := re.compile(r"'(?:[^'\\]|\\.)'").match(s, i)): i = m.end(); continue
        if c in ')]}' and deep == 0: return n
        deep += (c in '([{') - (c in ')]}'); n += c == ',' and deep == 0; i += 1

for top in ['java/tinydroid', 'apps/home/src', 'core/src', 'host/src']:
    for d, _, names in os.walk(top):
        for f in sorted(names):
            at = os.path.join(d, f)
            if at.endswith('.html'):
                for t in re.findall(r'\[\[([^\[\]]+)\]\]', open(at, encoding='utf-8').read()):
                    if t != 'en': texts.setdefault(t, at); page.add(t)
            # (lang.rs is what looks for them)
            if not at.endswith(('.java', '.rs')) or at == 'core/src/lang.rs': continue
            s = open(at, encoding='utf-8').read()
            for m in re.finditer(r'(?<![\w.])(?:Sys\.)?(?:tr!?|en|new Fault)\(\s*(?:"((?:[^"\\]|\\.)*)")?', s):
                line = f'{at}:{s.count(chr(10), 0, m.start()) + 1}'
                if m[1] is None:
                    # (whoever takes a text to hand it on calls it `en`, and in Rust something else may be called tr)
                    if not re.match(r'(String )?en\b', s[m.end():]) and (at.endswith('.java') or '!' in m[0]): wrong.append(f'{line}: a text that is not written there: {s[m.start():m.end() + 40]!r}')
                    continue
                t = plain(m[1])
                texts.setdefault(t, line)
                # (in Rust a text may be asked for first and filled later)
                n = given(s, m.end())
                if n != len(places(t)) and not (n == 0 and re.search(r'fill\($', s[:m.start()])): wrong.append(f'{line}: {n} for the places of {t!r}')

for f in sorted(os.listdir('core/lang')):
    name, at, there, rule = f[:-4], 'core/lang/' + f, {}, '1'
    l = open(at, encoding='utf-8').read().split('\n')
    i = 0
    while i < len(l):
        if not l[i] or l[i].startswith('#'): i += 1; continue
        j = i
        while j < len(l) and l[j] and not l[j].startswith('#'): j += 1
        if j - i != 2: wrong.append(f'{at}:{i + 1}: {j - i} lines, not a text and its translation')
        else:
            en, t = l[i:j]
            if en in there: wrong.append(f'{at}:{i + 1}: there already in line {there[en][0]}: {en!r}')
            there[en] = i + 1, t
            if en != en.strip() or t != t.strip(): wrong.append(f'{at}:{i + 1}: a blank at the beginning or the end')
            if en == 'plurals': rule = t
        i = j
    for en, (i, t) in there.items():
        if en == 'plurals': continue
        if en not in texts: wrong.append(f'{at}:{i}: nobody asks for {en!r}'); continue
        if places(en) != places(t): wrong.append(f'{at}:{i}: not the same places: {en!r} {t!r}')
        for p in re.findall(r'\{([^}]*)\}', t):
            if '|' in p and p.count('|') != rule.count('|') + 2: wrong.append(f'{at}:{i}: {p.count("|")} words, and the rule has {rule.count("|") + 2}: {t!r}')
        if en in page and re.search(r'["`<&\\]', t): wrong.append(f'{at}:{i}: this stands in a page, so it can have no quote, <, & or \\: {t!r}')
    missing = [t for t in texts if t not in there]
    if name in COMPLETE: wrong += [f'{texts[t]}: not in {at}: {t!r}' for t in missing]
    print(f'{name}: {len(there) - ("plurals" in there)} of {len(texts)} texts' + (f', missing: {len(missing)}' if missing else ''))
    if '-v' in sys.argv: print(*('  ' + t for t in missing), sep='\n')
print(*wrong, sep='\n', end='\n' if wrong else '')
print(f'{len(wrong)} wrong' if wrong else 'all of them belong together')
sys.exit(bool(wrong))
