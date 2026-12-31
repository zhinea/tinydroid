// The one place that knows where the site lives. SITE_URL wins, then the production domain of the project on Vercel
// (which is also set in previews, so that canonical links never name the address of a preview), then the default below.
const DEFAULT = 'https://zhinea.github.io/tinydroid';

function address() {
  const { SITE_URL, VERCEL_PROJECT_PRODUCTION_URL, WORKERS_CI } = process.env;
  if (SITE_URL) return SITE_URL;
  if (VERCEL_PROJECT_PRODUCTION_URL) return `https://${VERCEL_PROJECT_PRODUCTION_URL}`;
  // Cloudflare does not tell a build which domain it is for, and the path of the default would be wrong there
  if (WORKERS_CI) throw new Error('Set the build variable SITE_URL to the address of the site, for example https://tinydroid.example');
  // Vercel builds in /vercel, and tells the domain only if the project lets it
  if (process.cwd().startsWith('/vercel/')) throw new Error('Vercel did not tell the domain. Turn on "Automatically expose System Environment Variables" in the settings of the project, or set SITE_URL.');
  return DEFAULT;
}

const at = new URL(address());

/** Scheme and host, without a slash at the end */
export const origin = at.origin;
/** The path below which the site lives: "" at the root of a domain, "/tinydroid" on the default address */
export const base = at.pathname.replace(/\/+$/, '');
export const repo = 'https://github.com/zhinea/tinydroid';
export const releases = `${repo}/releases`;
export const sponsors = 'https://github.com/sponsors/zhinea';

/** A path of the site, such as "/docs/usage", as a link and as a full address */
export const link = (path) => (path === '/' ? `${base}/` : base + path);
export const url = (path) => origin + link(path);
