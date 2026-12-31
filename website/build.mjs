// Makes the whole site in dist/: Vite builds the styles, the script and the pictures, then the pages are drawn once, here,
// and written down as HTML. Nothing has to run in the browser to read them.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { build } from 'vite';
import { link, url } from './site.config.mjs';

const here = import.meta.dirname;
process.chdir(here);
if (!existsSync('../docs/usage.md')) {
  console.error('The documents of the repository are not there. The build reads ../docs, so it needs the whole repository and not only the folder website.');
  process.exit(1);
}
const dist = join(here, 'dist');
const ssr = join(here, '.ssr');
for (const d of [dist, ssr]) rmSync(d, { recursive: true, force: true });

await build({ logLevel: 'warn', build: { outDir: dist, manifest: 'manifest.json', rolldownOptions: { input: 'src/client.js' } } });
await build({ logLevel: 'warn', build: { outDir: ssr, ssr: 'src/server.js', ssrEmitAssets: true, copyPublicDir: false } });

const manifest = JSON.parse(readFileSync(join(dist, 'manifest.json'), 'utf8'));
rmSync(join(dist, 'manifest.json'));
const entry = manifest['src/client.js'];
for (const f of readdirSync(join(ssr, 'assets'))) if (!/\.(js|css)$/.test(f)) copyFileSync(join(ssr, 'assets', f), join(dist, 'assets', f));

const { files } = await import(pathToFileURL(join(ssr, 'server.js')));
const all = files({ js: link(`/${entry.file}`), css: entry.css.map((f) => link(`/${f}`)) });
for (const [name, body] of all) {
  mkdirSync(dirname(join(dist, name)), { recursive: true });
  writeFileSync(join(dist, name), body);
}
rmSync(ssr, { recursive: true });
console.log(`${[...all.keys()].filter((f) => f.endsWith('.html')).length} pages in dist/ for ${url('/')}`);
