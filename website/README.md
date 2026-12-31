# The website

The landing page and the documentation of Tinydroid as static HTML. The pages are drawn once, when the site is built. A visitor gets finished HTML, one style sheet and a small script for the search, the menu and the copy buttons. Without JavaScript everything can be read.

You need Node.js 24.

    npm ci --ignore-scripts
    npm run dev        # http://localhost:5173/tinydroid/, follows changes
    npm run build      # the whole site in dist/
    npm run check      # links, titles, structured data, weight, options and numbers against the source
    npm run preview    # dist/ as a host would serve it

With `SITE_URL=http://localhost:4173` in front of `build`, `check` and `preview`, the site is at the root of its address, as on a domain of its own.

## Where the text comes from

- `../docs/*.md`, `../docs/releases/*.md`, `../CONTRIBUTING.md` and `../SECURITY.md` are read when the site is built. Nothing is copied: change them there.
- `content/*.md` has the pages that exist only here: getting started, the API reference, and the page for AI agents.
- `src/lib/pages.mjs` lists all pages with their titles and descriptions.
- `src/components/Home.svelte` and `src/lib/faq.mjs` are the landing page. Its numbers are in `src/lib/facts.mjs`, each with the line of the document that it comes from.
- `headers.mjs` has the headers for both hosts. After a change, bring `vercel.json` up to date. The check compares them.

## The address

`site.config.mjs` is the only place that knows the address of the site. It takes the variable `SITE_URL`, then the production domain that Vercel tells a build (`VERCEL_PROJECT_PRODUCTION_URL`), then `https://zhinea.github.io/tinydroid`.

## Vercel

`vercel.json` holds the commands, the folder, the headers and the addresses. It lets only `main` be built, and `ignore-build.mjs` skips a build when nothing changed that the site is made of. The version of Node.js is in `package.json`. What is left to do by hand, in this order:

1. Add New, Project, and import the repository `zhinea/tinydroid`.
2. Set **Root Directory** to `website`.
3. Leave everything under "Build and Output Settings" alone: the file has it.
4. Deploy. Without an earlier deployment to compare with, it always builds.
5. If the build says that the documents are not there: in Settings, Build and Deployment, Root Directory, turn on "Include files outside the root directory in the Build Step". The build reads `../docs`.
6. If the build says that Vercel did not tell the domain: in Settings, Environment Variables, turn on "Automatically expose System Environment Variables". `ignore-build.mjs` needs them too, or every push is built.
7. If you add a domain, put `SITE_URL` with its address, such as `https://tinydroid.example`, into the environment variables for Production, and deploy again.

## Cloudflare Workers

`wrangler.jsonc` serves `dist` as static files, without a Worker script. `dist/_headers` has the headers. In the dashboard:

1. Workers & Pages, Create, import the repository.
2. Root directory: `website`. Build command: `npm ci --ignore-scripts && npm run build`. Deploy command: as it is suggested.
3. Build variables: `SITE_URL` with the address of the site (without it the build stops, because Cloudflare does not tell it) and `NODE_VERSION` with `24`.

Both hosts have to clone the whole repository, not only this folder.

## Packages

Four, with exact versions. All are tools for building; nothing of them is a part of the program Tinydroid, and no code of theirs runs in the browser.

| Package | What for | License |
|---|---|---|
| `svelte` | templates of the pages | MIT |
| `@sveltejs/vite-plugin-svelte` | Svelte in Vite | MIT |
| `vite` | server for development, styles and script | MIT |
| `marked` | markdown | MIT |

With what they need themselves, `package-lock.json` has 62 entries, and 33 of them are installed on every system; the others are for one system each. Their licenses are MIT, ISC, BSD-3-Clause, Apache-2.0 and MPL-2.0 (`lightningcss`). Install scripts are off, in `.npmrc` and in the commands above. `npm run check` fails if there is a fifth direct package or a 63rd entry.
