// The headers of the site. The build writes them into dist/_headers for Cloudflare, `npm run preview` sends them,
// and vercel.json has the same ones in its own form: `npm run check` compares the two.
const security = {
  'Content-Security-Policy':
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), microphone=(), geolocation=()',
};

/** For Cloudflare a star is any text. Vercel wants a regular expression there. */
export const headers = [
  { cloudflare: '/*', vercel: '/(.*)', set: security },
  { cloudflare: '/assets/*', vercel: '/assets/(.*)', set: { 'Cache-Control': 'public, max-age=31536000, immutable' } },
  { cloudflare: '/*.md', vercel: '/(.*)\\.md', set: { 'Content-Type': 'text/markdown; charset=utf-8' } },
  { cloudflare: '/llms.txt', vercel: '/llms.txt', set: { 'Content-Type': 'text/plain; charset=utf-8' } },
  { cloudflare: '/llms-full.txt', vercel: '/llms-full.txt', set: { 'Content-Type': 'text/plain; charset=utf-8' } },
];

export const cloudflare = () =>
  headers.map((h) => `${h.cloudflare}\n${Object.entries(h.set).map(([k, v]) => `  ${k}: ${v}\n`).join('')}`).join('\n');

export const vercel = () =>
  headers.map((h) => ({ source: h.vercel, headers: Object.entries(h.set).map(([key, value]) => ({ key, value })) }));

/** What a path gets, for the preview */
export function headersFor(path) {
  const all = {};
  for (const h of headers) {
    const [head, tail] = h.cloudflare.split('*');
    if (tail === undefined ? path === head : path.startsWith(head) && path.endsWith(tail)) Object.assign(all, h.set);
  }
  return all;
}
