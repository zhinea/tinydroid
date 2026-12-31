import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import { base } from './site.config.mjs';
import { headersFor } from './headers.mjs';

const types = { html: 'text/html; charset=utf-8', md: 'text/markdown; charset=utf-8', txt: 'text/plain; charset=utf-8', json: 'application/json', xml: 'application/xml', svg: 'image/svg+xml', png: 'image/png', webp: 'image/webp', js: 'text/javascript', css: 'text/css', webmanifest: 'application/manifest+json' };
const type = (file) => types[file.split('.').pop()] ?? 'application/octet-stream';
/** The path below the address of the site, or null */
const inside = (raw) => {
  const path = decodeURIComponent(raw.split(/[?#]/)[0]);
  if (path === base) return '/';
  return path.startsWith(`${base}/`) ? path.slice(base.length) : null;
};
/** The file in dist for a path, as the hosts look for it: "/docs/usage" is docs/usage.html */
const wanted = (path) => (path === '/' ? 'index.html' : /\.\w+$/.test(path) || path === '/_headers' ? path.slice(1) : `${path.slice(1)}.html`);

/** `npm run dev`: pages are drawn anew at every request, out of the documents as they are now */
const pages = {
  name: 'tinydroid-pages',
  configureServer(server) {
    server.middlewares.use(async (req, res, next) => {
      const path = inside(req.url);
      if (path === null || /^\/(src|node_modules|@)/.test(path)) return next();
      try {
        const { files } = await server.ssrLoadModule('/src/server.js');
        const all = files({ js: `${base}/src/client.js`, css: [`${base}/src/style.css`] });
        const name = wanted(path);
        const page = !/\.\w+$/.test(path);
        if (!all.has(name) && !page) return next();
        res.statusCode = all.has(name) ? 200 : 404;
        const body = all.get(name) ?? all.get('404.html');
        res.setHeader('Content-Type', type(all.has(name) ? name : '404.html'));
        res.end(page ? body.replace('</head>', `<script type="module" src="${base}/@vite/client"></script></head>`) : body);
      } catch (e) {
        server.ssrFixStacktrace(e);
        next(e);
      }
    });
  },
  /** `npm run preview`: dist with clean addresses, the 404 page and the headers, as the hosts serve it */
  configurePreviewServer(server) {
    server.middlewares.use((req, res) => {
      const path = inside(req.url);
      if (path !== null && path !== '/' && /(\/|\.html)$/.test(path)) {
        res.writeHead(308, { Location: base + (path.replace(/(\/index)?\.html$|\/+$/, '') || '/') });
        return res.end();
      }
      const dist = join(server.config.root, 'dist');
      let file = path === null ? '404.html' : wanted(path);
      if (file === '_headers' || !join(dist, file).startsWith(dist) || !statSync(join(dist, file), { throwIfNoEntry: false })?.isFile()) file = '404.html';
      res.writeHead(file === '404.html' ? 404 : 200, { 'Content-Type': type(file), ...headersFor(path ?? '/') });
      res.end(readFileSync(join(dist, file)));
    });
  },
};

export default defineConfig({
  base: `${base}/`,
  appType: 'custom',
  plugins: [svelte({
    configFile: false,
    // code and tables that scroll have to be reachable with the keyboard
    onwarn: (w, next) => w.code === 'a11y_no_noninteractive_tabindex' || next(w),
  }), pages],
  build: { assetsInlineLimit: 0 },
});
