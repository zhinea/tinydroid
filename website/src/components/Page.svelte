<script>
  import { base, link, releases, repo, sponsors, url } from '../../site.config.mjs';
  import GitHubMark from './GitHubMark.svelte';
  import Logo from './Logo.svelte';

  let { page, data, source, assets, children, docs = false } = $props();
  // structured data stands in a script element, where nothing but "<" could end it
  const json = $derived(JSON.stringify(data).replaceAll('<', '\\u003c'));
  const nav = [
    ['/docs', 'Documentation'],
    ['/docs/api', 'API'],
    ['/docs/agents', 'For AI agents'],
  ];
  const canonical = $derived(url(page.path));
</script>

<svelte:head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{page.title}</title>
  <meta name="description" content={page.description} />
  {#if page.path === '/404'}<meta name="robots" content="noindex" />{/if}
  <link rel="canonical" href={canonical} />
  {#if source}<link rel="alternate" type="text/markdown" href={url(`${page.path}.md`)} title="This page as markdown" />{/if}
  <meta property="og:type" content={docs ? 'article' : 'website'} />
  <meta property="og:site_name" content="Tinydroid" />
  <meta property="og:locale" content="en_US" />
  <meta property="og:title" content={page.title} />
  <meta property="og:description" content={page.description} />
  <meta property="og:url" content={canonical} />
  <meta property="og:image" content={url('/social.png')} />
  <meta property="og:image:width" content="1280" />
  <meta property="og:image:height" content="640" />
  <meta property="og:image:alt" content="The mascot of Tinydroid beside its name, on cream with blue shapes" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content={page.title} />
  <meta name="twitter:description" content={page.description} />
  <meta name="twitter:image" content={url('/social.png')} />
  <meta name="theme-color" content="#FFF7EA" media="(prefers-color-scheme: light)" />
  <meta name="theme-color" content="#15120E" media="(prefers-color-scheme: dark)" />
  <meta name="color-scheme" content="light dark" />
  <link rel="icon" href={link('/favicon.svg')} type="image/svg+xml" />
  <link rel="apple-touch-icon" href={link('/icon-180.png')} />
  <link rel="manifest" href={link('/manifest.webmanifest')} />
  {#each assets.css as file}<link rel="stylesheet" href={file} />{/each}
  <script type="module" src={assets.js}></script>
  {@html `<script type="application/ld+json">${json}</script>`}
</svelte:head>

<a class="skip" href="#content">Skip to the content</a>
<header class="top">
  <div class="wrap top-row">
    <a class="home" href={link('/')} aria-label="Tinydroid, start page" aria-current={page.path === '/' ? 'page' : undefined}><Logo /></a>
    <nav class="top-nav" aria-label="Main">
      {#each nav as [path, name]}<a href={link(path)} aria-current={page.path === path ? 'page' : undefined}>{name}</a>{/each}
      <a href={releases}>Download</a>
      <a class="github" href={repo}><GitHubMark />GitHub</a>
    </nav>
    <button class="search-open" type="button" data-search={link('/search.json')} hidden>Search</button>
    <details class="menu">
      <summary>Menu</summary>
      <nav aria-label="Main, small screen">
        {#each nav as [path, name]}<a href={link(path)} aria-current={page.path === path ? 'page' : undefined}>{name}</a>{/each}
        <a href={releases}>Download</a>
        <a class="github" href={repo}><GitHubMark />GitHub</a>
      </nav>
    </details>
  </div>
</header>

{@render children()}

<footer class="foot">
  <div class="wrap foot-grid">
    <div class="foot-notes">
      <p>Tinydroid is not affiliated with any token, coin or crypto community. If anyone uses the name for one, it is not us.</p>
      <p>Android is a trademark of Google LLC. Tinydroid is an independent project and has no connection with Google.</p>
      <p>Tinydroid is under the <a href="{repo}/blob/main/LICENSE">PolyForm Noncommercial License 1.0.0</a>, with <a href="{base}/#license">one more permission</a> for developers who work alone. The source is public.</p>
    </div>
    <nav aria-label="Project">
      <a href={releases}>Releases</a>
      <a href={repo}>Source code</a>
      <a href="{repo}/issues">Report an app</a>
      <a href={sponsors}>GitHub Sponsors</a>
    </nav>
    <nav aria-label="More documentation">
      <a href={link('/docs/getting-started')}>Getting started</a>
      <a href={link('/docs/privacy')}>Privacy</a>
      <a href={link('/docs/security')}>Security</a>
      <a href={link('/llms.txt')}>llms.txt</a>
    </nav>
  </div>
</footer>
