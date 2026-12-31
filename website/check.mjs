// Looks at dist/ as a visitor without JavaScript, a search engine and a slow connection would. Run `npm run build` first.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { cloudflare, vercel } from './headers.mjs';
import { base, origin, url } from './site.config.mjs';
import { facts } from './src/lib/facts.mjs';
import { plain, render } from './src/lib/markdown.mjs';
import { all, docs, missing, textOf } from './src/lib/pages.mjs';

process.chdir(import.meta.dirname);
const wrong = [];
const must = (ok, text) => ok || wrong.push(text);
const read = (f) => readFileSync(f, 'utf8');
if (!existsSync('dist/index.html')) {
  console.error('There is no dist/index.html. Run `npm run build` first.');
  process.exit(1);
}
if (!read('dist/index.html').includes(`<link rel="canonical" href="${url('/')}"`)) {
  console.error(`dist/ was built for another address than ${url('/')}. Give the check the same SITE_URL as the build.`);
  process.exit(1);
}
const files = new Set(readdirSync('dist', { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name).slice(5)));

/* ---- packages ---- */
const allowed = { svelte: '5.63.1', marked: '18.4.5', vite: '8.4.6', '@sveltejs/vite-plugin-svelte': '7.4.0' };
const pkg = JSON.parse(read('package.json'));
const direct = { ...pkg.dependencies, ...pkg.devDependencies, ...pkg.optionalDependencies, ...pkg.peerDependencies };
for (const [name, v] of Object.entries(direct)) {
  must(name in allowed, `package.json: ${name} is not one of the packages of this site`);
  must(/^\d+\.\d+\.\d+$/.test(v), `package.json: ${name} has no exact version: ${v}`);
}
must(Object.keys(direct).length <= 4, 'package.json: more than four direct packages');
const locked = Object.entries(JSON.parse(read('package-lock.json')).packages).filter(([k]) => k);
must(locked.length <= 62, `package-lock.json: ${locked.length} packages, 62 are allowed`);
for (const [k, p] of locked) {
  must(p.integrity && p.resolved?.startsWith('https://registry.npmjs.org/'), `package-lock.json: ${k} does not come from the registry with a checksum`);
  must(!p.hasInstallScript || k === 'node_modules/fsevents', `package-lock.json: ${k} has an install script`);
}
must(read('.npmrc').includes('ignore-scripts=true'), '.npmrc: install scripts are not turned off');

/* ---- pages ---- */
const decode = (s) => plain(s.replace(/<[^>]+>/g, ''));
const attrs = (tag) => Object.fromEntries([...tag.matchAll(/([\w:-]+)(?:="([^"]*)")?/g)].slice(1).map((m) => [m[1], decode(m[2] ?? '')]));
const tags = (html, name) => [...html.matchAll(new RegExp(`<${name}(?=[\\s>/])[^>]*>`, 'g'))].map((m) => attrs(m[0]));
const flat = (s) => s.replace(/\s+/g, ' ').trim();
const words = (html) => flat(decode(html.replace(/<(script|style|svg)[\s\S]*?<\/\1>/g, ' ').replace(/<\/?(p|div|td|th|tr|li|ul|ol|pre|h\d|dt|dd|br|table|thead|tbody|span|strong|a|code|em)\b[^>]*>/g, ' ')));
const fileOf = (path) => (path === '/' ? 'index.html' : `${path.slice(1)}.html`);
const gz = (f) => gzipSync(readFileSync(join('dist', f)), { level: 9 }).length;

const pages = new Map([...all, missing].map((p) => [p, read(join('dist', fileOf(p.path)))]));
for (const f of files) if (f.endsWith('.html')) must([...pages.keys()].some((p) => fileOf(p.path) === f), `${f}: a page that the list of pages does not know`);
const ids = new Map([...pages].map(([p, html]) => [fileOf(p.path), new Set([...html.matchAll(/\sid="([^"]*)"/g)].map((m) => decode(m[1])))]));

function follow(href, from) {
  const full = new URL(href, url(from.path));
  if (full.origin !== origin || !(full.pathname === base || full.pathname.startsWith(`${base}/`))) return;
  const path = decodeURIComponent(full.pathname.slice(base.length)) || '/';
  const f = files.has(path.slice(1)) ? path.slice(1) : fileOf(path);
  if (!files.has(f)) return wrong.push(`${from.path}: the link ${href} leads nowhere`);
  if (full.hash && f.endsWith('.html')) must(ids.get(f)?.has(decodeURIComponent(full.hash.slice(1))), `${from.path}: ${href} has no such place in the page`);
}

const titles = new Map();
const texts = new Map();
const sizes = [];
for (const [page, html] of pages) {
  const at = page.path;
  const meta = Object.fromEntries(tags(html, 'meta').filter((m) => m.content !== undefined).map((m) => [m.name ?? m.property, m.content]));
  const links = tags(html, 'link');
  const title = decode(html.match(/<title>([^<]*)<\/title>/)?.[1] ?? '');
  must(title === page.title, `${at}: the title is not in the HTML`);
  must(title.length <= 70, `${at}: the title has ${title.length} characters`);
  must(meta.description === page.description, `${at}: the description is not in the HTML`);
  must(meta.description?.length >= 70 && meta.description.length <= 170, `${at}: the description has ${meta.description?.length} characters`);
  for (const [map, value, name] of [[titles, title, 'title'], [texts, meta.description, 'description']]) {
    must(!map.has(value), `${at}: the same ${name} as ${map.get(value)}`);
    map.set(value, at);
  }
  const canonical = links.filter((l) => l.rel === 'canonical');
  must(canonical.length === 1 && canonical[0].href === url(at), `${at}: canonical is ${canonical.map((c) => c.href)}`);
  must(meta['og:url'] === url(at) && meta['og:title'] === title && meta['og:image'] === url('/social.png') && meta['twitter:card'], `${at}: Open Graph or Twitter tags are not complete`);
  must(html.includes('<html lang="en">') && meta.viewport, `${at}: no language or no viewport`);
  must((html.match(/<h1[\s>]/g) ?? []).length === 1, `${at}: not exactly one h1`);
  for (const t of ['header', 'main', 'footer', 'nav']) must(html.includes(`<${t}`), `${at}: no <${t}>`);
  let level = 1;
  for (const [, n] of html.slice(html.indexOf('<h1')).matchAll(/<h(\d)[\s>]/g)) {
    must(n - level <= 1, `${at}: a heading jumps from h${level} to h${n}`);
    level = +n;
  }
  const list = [...html.matchAll(/\sid="([^"]*)"/g)].map((m) => m[1]);
  must(new Set(list).size === list.length, `${at}: the same id twice: ${list.filter((x, i) => list.indexOf(x) !== i)}`);

  const data = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  must(data.length === 1, `${at}: not exactly one block of structured data`);
  try {
    const graph = JSON.parse(data[0])['@graph'];
    const of = (t) => graph.find((g) => g['@type'] === t);
    if (at === '/') {
      must(of('WebSite') && of('SoftwareApplication'), `${at}: structured data without the site or the program`);
      for (const q of of('FAQPage').mainEntity) must(words(html).includes(flat(q.name)) && words(html).includes(flat(q.acceptedAnswer.text)), `${at}: not on the page, but in its structured data: ${q.name}`);
    } else if (page !== missing) must(of('BreadcrumbList') && (of('TechArticle') || of('CollectionPage')), `${at}: structured data without breadcrumbs or article`);
    must(!/aggregateRating|"review"/.test(data[0]), `${at}: ratings that nobody gave`);
  } catch (e) {
    wrong.push(`${at}: structured data cannot be read: ${e.message}`);
  }

  for (const a of [...tags(html, 'a'), ...links.filter((l) => l.rel !== 'canonical')]) a.href !== undefined ? follow(a.href, page) : wrong.push(`${at}: a link without an address`);
  for (const i of tags(html, 'img')) {
    must(i.alt && i.width && i.height, `${at}: the picture ${i.src} has no text or no size`);
    follow(i.src, page);
  }

  // what a browser loads by itself: only from here, and not much
  const loads = [...tags(html, 'img').map((i) => i.src), ...tags(html, 'script').filter((s) => s.src).map((s) => s.src), ...links.filter((l) => /^(stylesheet|icon|manifest|preload|modulepreload)$/.test(l.rel)).map((l) => l.href)];
  for (const l of loads) must(l.startsWith(`${base}/`) && !l.startsWith('//'), `${at}: loads ${l} from somewhere else`);
  must(!/<(iframe|object|embed|video|audio|style)\b|\sstyle="|\son\w+="|srcset=/.test(html), `${at}: an element or attribute that the security policy or this check does not know`);
  const sum = (ext) => [...new Set(loads)].filter((l) => ext.test(l)).reduce((n, l) => n + gz(l.slice(base.length + 1)), 0);
  const size = { at, html: gz(fileOf(at)), js: sum(/\.js$/), css: sum(/\.css$/), pictures: sum(/\.(webp|png|svg|jpg)$/) };
  size.all = size.html + size.js + size.css + size.pictures;
  sizes.push(size);
  must(size.js <= 15e3, `${at}: ${size.js} bytes of JavaScript, 15,000 are allowed`);
  must(size.css <= 20e3, `${at}: ${size.css} bytes of styles, 20,000 are allowed`);
  if (at === '/') must(size.all <= 150e3, `${at}: ${size.all} bytes, 150,000 are allowed`);

  // the whole text is in the page itself, and the markdown beside it
  if (page.source) {
    const body = words(html);
    const { sections } = render(textOf(page), page.source);
    for (const s of sections) must(body.replaceAll(' ', '').includes(s.text.replaceAll(' ', '')), `${at}: the text below "${s.name}" is not in the HTML`);
    must(sections.length > 0, `${at}: no text`);
    const alt = links.find((l) => l.rel === 'alternate' && l.type === 'text/markdown');
    must(alt?.href === url(`${at}.md`) && files.has(`${at.slice(1)}.md`), `${at}: no markdown beside it`);
    const md = read(join('dist', `${at.slice(1)}.md`));
    must(md.length > textOf(page).length * 0.9, `${at}.md: text is missing`);
    for (const m of md.replace(/```[\s\S]*?```|`[^`\n]*`/g, '').matchAll(/\]\(([^)\s]+)\)/g)) must(/^(https?:|mailto:|#)/.test(m[1]), `${at}.md: ${m[1]} leads nowhere outside of the repository`);
  }
}

// scripts and styles name no other host either
for (const f of files) if (/\.(js|css)$/.test(f)) must(!/(https?:)?\/\/[\w-]+\.\w/.test(read(join('dist', f))), `${f}: names another host`);

/* ---- files for programs ---- */
const map = [...read('dist/sitemap.xml').matchAll(/<loc>([^<]*)<\/loc>/g)].map((m) => m[1]);
must(map.length === all.length && all.every((p) => map.includes(url(p.path))), 'sitemap.xml: not the same pages as the site');
must(/User-agent: \*\nAllow: \/\n/.test(read('dist/robots.txt')) && !/Disallow/.test(read('dist/robots.txt')) && read('dist/robots.txt').includes(url('/sitemap.xml')), 'robots.txt: does not allow everything, or has no sitemap');
const llms = read('dist/llms.txt');
must(/^# Tinydroid\n\n> .+\n/.test(llms), 'llms.txt: does not begin with a title and a summary');
for (const [, l] of llms.matchAll(/\]\(([^)]+)\)/g)) follow(l, all[0]);
for (const p of docs) must(p.parent || llms.includes(url(`${p.path}${p.source ? '.md' : ''}`)), `llms.txt: ${p.path} is missing`);
for (const [, , href] of JSON.parse(read('dist/search.json'))) follow(href, all[0]);
for (const i of JSON.parse(read('dist/manifest.webmanifest')).icons) follow(i.src, all[0]);

/* ---- hosts ---- */
must(read('dist/_headers') === cloudflare(), '_headers: not those of headers.mjs');
must(JSON.stringify(JSON.parse(read('vercel.json')).headers) === JSON.stringify(vercel()), 'vercel.json: other headers than headers.mjs');

/* ---- what the texts say ---- */
const source = read('../host/src/main.rs');
const arms = source.slice(source.indexOf('match a[i - 2].as_str() {'));
const known = new Map(); // option: is it only in development builds
for (const m of arms.slice(0, arms.indexOf('"--help" | "-h"') + 40).matchAll(/^\s*((?:"--?[\w-]+"(?: \| )?)+)( if cfg!\(feature = "trace"\))? =>/gm)) for (const [, o] of m[1].matchAll(/"(--?[\w-]+)"/g)) known.set(o, !!m[2]);
must(known.size > 40, `host/src/main.rs: only ${known.size} options found, the check has to learn how they are written now`);
// between the processes of Tinydroid, not for people
const inner = ['--program', '--adb-fds', '--from', '--died', '--rose', '--pick', '--probe', '--open', '--age', '--fds'];
const api = read('content/api.md');
const table = api.slice(api.indexOf('## Command line'), api.indexOf('### Exit codes'));
const told = new Set([...table.matchAll(/^\|(.*?)(?<!\\)\|/gm)].flatMap((m) => [...m[1].matchAll(/`(--?[\w-]+)/g)].map((x) => x[1])));
for (const o of told) must(known.has(o), `content/api.md: the option ${o} is not in host/src/main.rs`);
for (const [o, dev] of known) must(dev || inner.includes(o) || told.has(o), `content/api.md: the option ${o} of host/src/main.rs is missing`);
for (const o of inner) must(known.has(o), `check.mjs: ${o} does not exist any more`);
for (const f of [...docs.map((p) => p.source).filter((f) => f && !f.startsWith('docs/releases/')), 'website/src/components/Home.svelte'])
  for (const line of read(join('..', f)).split('\n')) {
    const m = line.match(/(?:\.\/|target\/\w+\/|^\s*|`)tinydroid(?:-v<version>)?(?:\.exe)? (.*)/);
    for (const [, o] of (m?.[1].split('`')[0] ?? '').matchAll(/(?:^|\s)(--[a-z][\w-]*)/g)) must(known.has(o), `${f}: the option ${o} is not in host/src/main.rs: ${line.trim()}`);
  }
const scripts = api.slice(api.indexOf('## Scripts'), api.indexOf('## Console'));
for (const [, c] of scripts.matchAll(/^\| `(\w+)/gm)) must(new RegExp(`^\\s*(?:"\\w+" \\| )*"${c}"[^=\\n]*=>`, 'm').test(source), `content/api.md: the script command ${c} is not in host/src/main.rs`);

// the landing page has its numbers from the documents, and its picture is true to scale
for (const [k, f] of Object.entries(facts)) must(flat(read(join('..', f.source)).replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')).includes(f.text), `facts.mjs: "${k}" does not stand in ${f.source} any more, the landing page has to follow`);
const a = facts.apps;
must(a.works + a.limits + a.starts + a.fails === 368, 'facts.mjs: the apps are not 368');
const css = read('src/style.css');
let now = {};
let steps = 0;
for (const [, body] of css.matchAll(/\.hero \{([^}]*--high[^}]*)\}/g)) {
  now = { ...now, ...Object.fromEntries([...body.matchAll(/--([\w-]+): ([\d.]+)/g)].map((m) => [m[1], +m[2]])) };
  const field = 100 * now.high - (4 - Math.PI) * now['round-by'] ** 2;
  const square = (s) => s * s * (1 - (4 - Math.PI) * 0.22 ** 2);
  for (const [s, mb] of [[now.six, facts.tinydroid.mb], [now.used, facts.used.mb]]) must(Math.abs(square(s) / field / (mb / facts.emulator.mb) - 1) < 0.005, `style.css: the square for ${mb} MB is not true to scale at --high ${now.high}`);
  steps++;
}
must(steps >= 4, 'style.css: the sizes of the comparison were not found');

// words that would be wrong or that nobody here writes
for (const f of ['content/getting-started.md', 'content/api.md', 'content/agents.md', 'src/components/Home.svelte', 'src/components/Page.svelte', 'src/components/Doc.svelte', 'src/components/Missing.svelte', 'src/lib/faq.mjs', 'src/lib/pages.mjs', 'src/server.js', 'README.md', 'AGENTS.md']) {
  const t = read(f);
  must(!/—|\p{Extended_Pictographic}/u.test(t), `${f}: an em dash or an emoji`);
  if (f !== 'AGENTS.md') for (const m of t.matchAll(/open[- ]source(?! apps)/gi)) wrong.push(`${f}: Tinydroid is not "open source", at ${t.slice(Math.max(0, m.index - 30), m.index + 30)}`);
}

/* ---- the end ---- */
const kb = (n) => `${(n / 1000).toFixed(1)} KB`.padStart(9);
const biggest = sizes.reduce((x, y) => (y.html > x.html ? y : x));
console.log('gzip                 HTML       JS      CSS  pictures      all');
for (const s of sizes.filter((s) => ['/', '/docs/getting-started', '/docs/api'].includes(s.at) || s === biggest)) console.log(s.at.padEnd(16), ...[s.html, s.js, s.css, s.pictures, s.all].map(kb));
if (wrong.length) {
  console.error(`\n${wrong.length} wrong:\n${wrong.map((w) => `  ${w}`).join('\n')}`);
  process.exit(1);
}
console.log(`\n${pages.size} pages, ${known.size} options in the source, ${locked.length} packages: all right`);
