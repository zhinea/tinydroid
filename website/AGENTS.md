# For agents that work on this website

Read `README.md` first: commands, where each text comes from, and the hosts.

Before you hand anything over, run `npm ci --ignore-scripts`, `npm run build` and `npm run check`. The check has to pass, and it has to be extended when you add something that it cannot see yet.

## Rules

- **No more packages.** Exactly `svelte`, `marked`, `vite` and `@sveltejs/vite-plugin-svelte`, with exact versions, and at most 62 entries in the lock file. No npx, no install scripts, no CDN. If something needs a fifth package, leave it out.
- **Nothing from elsewhere.** No fonts, scripts, pictures, analytics or cookies from other hosts. The security policy in `headers.mjs` forbids it, and inline styles and scripts too.
- **Finished HTML.** Every word of a page is in its HTML. JavaScript in `src/client.js` is handwritten and an extra. Svelte does not run in the browser.
- **Light.** With gzip: 15 KB of JavaScript and 20 KB of styles for a page, 150 KB for the landing page with its pictures.
- **One source.** Do not copy text out of `../docs`. Change the document, or link to it. A new document gets a line in `src/lib/pages.mjs`.
- **Look at it.** After a change of the design, look at the pages at 320, 390, 768, 1280 and 1920 pixels, light and dark.

## Texts

- Write only what the documents or the source say. No invented numbers, quotes, users or ratings. Options are compared with `../host/src/main.rs`.
- Tinydroid is not open source. It is free for personal use and for developers who work alone, and companies need a paid license. If one word is needed: source available.
- 6 MB is an app that waits. Wherever it stands, 25 MB on average for apps in use has to be near.
- Keep the notices: no connection with Google, and none with any token, coin or crypto community.
- Say plainly, and never suggest a way around: one device per computer, no botting, no mass accounts, no cheating, input only into debuggable apps, no Google services, no root.
- No names of commercial apps. Short sentences, no em dashes, no emoji, no superlatives.

## Design

- The colours and shapes are those of `../assets/mascot.svg` and `../assets/banner.svg`. All colours and fonts are variables at the top of `src/style.css`.
- The blue field at the start is a true comparison: field and squares have the areas of 2,962, 25 and 6 MB. If you change its height, its corners or its texts, calculate `--six` and `--used` again, and look whether the text still fits into `--high` at every width. A field that grows is not true any more.
- Pictures of Tinydroid are real screenshots, with their size and a text.
