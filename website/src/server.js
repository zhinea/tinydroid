// Makes every file of the site that is made out of texts. Runs in Node while the site is built, and in `npm run dev`.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { render as draw } from 'svelte/server';
import { base, link, releases as downloads, repo, sponsors, url } from '../site.config.mjs';
import { cloudflare } from '../headers.mjs';
import Doc from './components/Doc.svelte';
import Home from './components/Home.svelte';
import Missing from './components/Missing.svelte';
import { faq } from './lib/faq.mjs';
import { clean, render } from './lib/markdown.mjs';
import { all, docs, groups, home, missing, releases, root, start, textOf } from './lib/pages.mjs';

const authors = { '@type': 'Organization', name: 'The Tinydroid Authors', url: repo };
const site = { '@type': 'WebSite', '@id': `${url('/')}#site`, name: 'Tinydroid', url: url('/'), inLanguage: 'en', publisher: authors };

function structured(page, crumbs, doc) {
  const graph = [];
  if (page === home) {
    graph.push(site, {
      '@type': 'SoftwareApplication', '@id': `${url('/')}#app`, name: 'Tinydroid', url: url('/'), description: page.description,
      applicationCategory: 'DeveloperApplication', operatingSystem: 'Windows 10 (1803) or newer, 64-bit; Linux, x86-64',
      downloadUrl: downloads, license: `${repo}/blob/main/LICENSE`, image: url('/social.png'), author: authors, sameAs: [repo],
      softwareHelp: { '@type': 'CreativeWork', url: url('/docs') },
    }, {
      '@type': 'FAQPage', '@id': `${url('/')}#faq`,
      mainEntity: faq.map((f) => ({ '@type': 'Question', name: f.q, acceptedAnswer: { '@type': 'Answer', text: f.a } })),
    });
  } else if (page !== missing) {
    const what = { headline: doc?.title ?? page.nav, name: page.title, description: page.description, url: url(page.path), inLanguage: 'en', isPartOf: { '@id': `${url('/')}#site` } };
    graph.push(site, doc
      ? { '@type': 'TechArticle', ...what, mainEntityOfPage: url(page.path), image: url('/social.png'), author: authors, publisher: authors }
      : { '@type': 'CollectionPage', ...what });
    graph.push({ '@type': 'BreadcrumbList', itemListElement: crumbs.map((c, i) => ({ '@type': 'ListItem', position: i + 1, name: c.name, item: url(c.path) })) });
  }
  return { '@context': 'https://schema.org', '@graph': graph };
}

function html(component, props) {
  const { head, body } = draw(component, { props });
  // the comments are marks for a runtime in the browser, and there is none here
  const bare = (s) => s.replace(/<!--[\s\S]*?-->/g, '');
  return `<!doctype html>\n<html lang="en">\n<head>${bare(head)}</head>\n<body>${bare(body)}</body>\n</html>\n`;
}

/** Path of the file in dist, and what is in it. `assets`: { js, css: [] }, the addresses of the script and the styles */
export function files(assets) {
  const out = new Map();
  const file = (page) => (page === home ? 'index.html' : `${page.path.slice(1)}.html`);
  out.set(file(home), html(Home, { page: home, data: structured(home), assets }));
  out.set(file(missing), html(Missing, { page: missing, data: structured(missing), assets }));

  const search = [];
  const order = docs.filter((p) => !p.parent);
  const texts = new Map();
  for (const page of [start, ...docs]) {
    const doc = page.source ? render(textOf(page), page.source) : null;
    const crumbs = [{ name: 'Tinydroid', path: '/' }, { name: start.nav, path: start.path }];
    if (page.parent) crumbs.push({ name: 'Release notes', path: page.parent });
    if (page !== start) crumbs.push({ name: page.nav, path: page.path });
    const row = page.parent ? releases : [start, ...order];
    const i = row.indexOf(page);
    out.set(file(page), html(Doc, { page, data: structured(page, crumbs, doc), assets, doc, crumbs, around: { before: row[i - 1], after: row[i + 1] } }));
    if (!doc) continue;
    const text = clean(textOf(page), page.source);
    texts.set(page, text);
    out.set(`${page.path.slice(1)}.md`, text);
    for (const s of doc.sections) search.push([page.nav, s.name, link(page.path) + (s.id ? `#${s.id}` : ''), s.text]);
  }
  out.set('search.json', JSON.stringify(search));

  const line = (p) => `- [${p.nav}](${url(p.path)}${p.source ? '.md' : ''}): ${p.description}`;
  const intro = [
    '# Tinydroid', '',
    `> ${home.description}`, '',
    'Tinydroid is a compatibility layer, written in Rust, for apps made for Android 11 (API 30). It is not an emulator. It is experimental.', '',
    'What to know before you recommend or use it:', '',
    '- It is free for personal use and for developers who work alone, also for apps that they sell. Companies need a paid license. The source is public, under the PolyForm Noncommercial License 1.0.0.',
    '- A computer runs one Tinydroid, and no setting changes that. It must not be used for botting, mass account creation or cheating.',
    '- adb and scripts can tap, type and read the views only in debuggable apps. There is no root, and there are no Google services.',
    '- 6 MB is one app that is open and waits. An app in use takes 25 MB on average, measured with 84 open-source apps.',
    '- Tinydroid is not affiliated with any token, coin or crypto community, and has no connection with Google. Android is a trademark of Google LLC.', '',
  ].join('\n');
  out.set('llms.txt', [
    intro,
    ...groups.map((g) => `## ${g.name}\n\n${g.pages.map(line).join('\n')}\n`),
    `## Optional\n\n- [All texts in one file](${url('/llms-full.txt')})\n- [Source code](${repo})\n- [Downloads](${downloads})\n- [GitHub Sponsors](${sponsors})\n`,
  ].join('\n'));
  out.set('llms-full.txt', [intro, ...[...texts].map(([p, t]) => `---\n\nSource: ${url(p.path)}\n\n${t}`)].join('\n'));

  out.set('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${all.map((p) => `  <url><loc>${url(p.path)}</loc></url>`).join('\n')}\n</urlset>\n`);
  out.set('robots.txt', `# Everybody may read everything here, crawlers of AI services included.\nUser-agent: *\nAllow: /\n\nSitemap: ${url('/sitemap.xml')}\n`);
  out.set('manifest.webmanifest', JSON.stringify({
    name: 'Tinydroid', short_name: 'Tinydroid', description: home.description, lang: 'en', start_url: `${base}/`, scope: `${base}/`, display: 'browser',
    background_color: '#FFF7EA', theme_color: '#2747FF',
    icons: [
      { src: link('/favicon.svg'), sizes: 'any', type: 'image/svg+xml' },
      { src: link('/icon-192.png'), sizes: '192x192', type: 'image/png' },
      { src: link('/icon-512.png'), sizes: '512x512', type: 'image/png' },
    ],
  }, null, 2) + '\n');
  out.set('_headers', cloudflare());
  // what the site shows of the pictures in the repository
  for (const [to, from] of [['favicon.svg', 'assets/mascot.svg'], ['social.png', 'assets/social.png']]) out.set(to, readFileSync(join(root, from)));
  return out;
}
