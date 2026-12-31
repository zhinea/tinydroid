// Markdown of the repository as HTML for the site, and as markdown that can be read outside of the repository.
import { Marked } from 'marked';
import { posix } from 'node:path';
import { link, repo, url } from '../../site.config.mjs';
import { bySource } from './pages.mjs';

const escape = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
/** The text of rendered HTML */
export const plain = (html) =>
  html.replace(/<[^>]+>/g, '').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&quot;', '"').replaceAll('&#39;', "'").replaceAll('&amp;', '&');

/** Anchors as GitHub makes them: the documents link to each other with these */
export function slugger() {
  const seen = new Map();
  return (text) => {
    const s = text.trim().toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, '').replaceAll(' ', '-');
    const n = seen.get(s) ?? 0;
    seen.set(s, n + 1);
    return n ? `${s}-${n}` : s;
  };
}

/** The address of a page as markdown */
const md = (p) => url(p.path === '/docs' || p.path === '/docs/releases' ? p.path : `${p.path}.md`);

/** Where a link in the file `from` leads: a page of the site if there is one, else the file on GitHub. `to` makes the address of a page. */
function resolve(href, from, to) {
  if (/^([a-z][a-z+.-]*:|#)/i.test(href)) return href;
  if (href.startsWith('/')) return to === md ? url(href) : link(href);
  const [path, hash] = href.split('#');
  const file = posix.normalize(posix.join(posix.dirname(from), path)).replace(/\/$/, '');
  const tail = hash ? `#${hash}` : '';
  if (file === 'docs/releases') return to({ path: '/docs/releases' }) + tail;
  if (file === 'docs/README.md' || file === 'docs') return to({ path: '/docs' }) + tail;
  const page = bySource.get(file);
  if (page) return to(page) + tail;
  return `${repo}/${path.endsWith('/') ? 'tree' : 'blob'}/main/${file}${tail}`;
}

/** { html, title, toc, sections }: sections are the parts between headings, as plain text for the search */
export function render(text, source) {
  const slug = slugger();
  const toc = [];
  let title = '';
  const marked = new Marked({
    gfm: true,
    renderer: {
      heading({ tokens, depth }) {
        const inner = this.parser.parseInline(tokens);
        const name = plain(inner);
        const id = slug(name);
        if (depth === 1) title ||= name;
        else toc.push({ id, name, depth });
        if (depth === 1) return `<h1 id="${id}">${inner}</h1>\n`;
        return `<h${depth} id="${id}">${inner}<a class="anchor" href="#${id}" aria-label="Link to: ${escape(name)}"></a></h${depth}>\n`;
      },
      link({ href, title: hint, tokens }) {
        return `<a href="${escape(resolve(href, source, (p) => link(p.path)))}"${hint ? ` title="${escape(hint)}"` : ''}>${this.parser.parseInline(tokens)}</a>`;
      },
      // a short name such as --no-game stays on one line
      codespan({ text: code }) {
        return `<code${code.length <= 18 ? ' class="short"' : ''}>${escape(code)}</code>`;
      },
      // long lines and wide tables scroll by themselves, and the keyboard can reach them
      code({ text: code }) {
        return `<div class="code"><pre tabindex="0"><code>${escape(code)}</code></pre></div>\n`;
      },
      table({ header, rows }) {
        const cell = (c, tag) => `<${tag}>${this.parser.parseInline(c.tokens) || ''}</${tag}>`;
        const named = header.some((c) => c.text.trim());
        const head = named ? `<thead><tr>${header.map((c) => (c.text.trim() ? cell(c, 'th scope="col"').replace('</th scope="col">', '</th>') : '<td></td>')).join('')}</tr></thead>` : '';
        const body = rows.map((r) => `<tr>${r.map((c) => cell(c, 'td')).join('')}</tr>`).join('\n');
        const label = toc.at(-1)?.name ?? title;
        return `<div class="table cols-${header.length}" role="region" tabindex="0" aria-label="Table: ${escape(label)}"><table>${head}<tbody>\n${body}\n</tbody></table></div>\n`;
      },
      html({ text: raw }) {
        return escape(raw);
      },
    },
  });
  // a list of the headings at the start is for GitHub: the site has its own beside the text
  const html = marked.parse(text).replace(/^(<h1[^\n]*<\/h1>\n)<ul>\n(<li><a href="#[^\n]*<\/li>\n)+<\/ul>\n/, '$1');
  const sections = html.split(/(?=<h[1-6] id=)/).filter((s) => s.trim()).map((s) => {
    const m = s.match(/^<h\d id="([^"]*)">(.*?)<\/h\d>/s);
    return { id: m?.[1] ?? '', name: plain(m?.[2] ?? title), text: plain(s.slice(m?.[0].length ?? 0).replace(/<\/(td|th|li|p|pre|tr)>/g, ' ')).replace(/\s+/g, ' ').trim() };
  });
  return { html, title, toc, sections };
}

/** The same text for readers of markdown: links lead to the markdown pages of the site, or to GitHub */
export function clean(text, source) {
  let fenced = false;
  return text.split('\n').map((line) => {
    if (/^\s*```/.test(line)) fenced = !fenced;
    if (fenced || /^ {4}(?![-*]|\d+\.)/.test(line)) return line;
    // what stands in backticks stays as it is
    return line.split(/(`[^`]*`)/).map((part, i, parts) => (i % 2 ? part : part.replace(/\]\(([^)\s]+)\)/g, (all, href) => (href.startsWith('#') ? all : `](${resolve(href, source, md)})`)))).join('');
  }).join('\n').trim() + '\n';
}
