<script>
  import { link, repo } from '../../site.config.mjs';
  import { groups, releases, start } from '../lib/pages.mjs';
  import Page from './Page.svelte';

  let { page, data, assets, doc, around, crumbs } = $props();
  const here = (p) => (p.path === page.path ? 'page' : undefined);
  // a long page with many small headings lists only the big ones
  const toc = $derived(doc ? doc.toc.filter((t) => t.depth === 2 || (t.depth === 3 && doc.toc.length <= 30)) : []);
</script>

{#snippet list()}
  <a class="side-start" href={link('/docs')} aria-current={here(start)}>Overview</a>
  {#each groups as g}
    <p class="side-name">{g.name}</p>
    <ul>
      {#each g.pages as p}
        <li><a href={link(p.path)} aria-current={here(p)}>{p.nav}</a></li>
      {/each}
    </ul>
  {/each}
{/snippet}

<Page {page} {data} {assets} source={page.source} docs>
  <div class="wrap docs">
    <nav class="side" aria-label="Documentation">{@render list()}</nav>
    <main id="content" class="doc">
      <div class="small">
        <details class="side-small">
          <summary>All pages</summary>
          <nav aria-label="Documentation, small screen">{@render list()}</nav>
        </details>
        {#if toc.length > 2}
          <details class="toc-small">
            <summary>On this page</summary>
            <ul>{#each toc as t}<li class="d{t.depth}"><a href="#{t.id}">{t.name}</a></li>{/each}</ul>
          </details>
        {/if}
      </div>
      <nav class="crumbs" aria-label="Breadcrumb">
        <ol>
          {#each crumbs as c, i}
            <li>{#if i < crumbs.length - 1}<a href={link(c.path)}>{c.name}</a>{:else}<span aria-current="page">{c.name}</span>{/if}</li>
          {/each}
        </ol>
      </nav>
      {#if doc}
        <article class="prose">{@html doc.html}</article>
        <p class="doc-source">
          <a href="{repo}/blob/main/{page.source}">{page.source} on GitHub</a>
          <a href={link(`${page.path}.md`)}>This page as markdown</a>
        </p>
      {:else if page.path === '/docs'}
        <article class="prose start">
          <h1 id="documentation">Documentation</h1>
          <p class="lead">New here? <a href={link('/docs/getting-started')}>Getting started</a> goes from the download to an open app in a few steps.</p>
          {#each groups as g}
            <section>
              <h2>{g.name}</h2>
              <dl class="index">
                {#each g.pages as p}
                  <div><dt><a href={link(p.path)}>{p.nav}</a></dt><dd>{p.description}</dd></div>
                {/each}
              </dl>
            </section>
          {/each}
          <section>
            <h2>For programs</h2>
            <p>Every page with a text exists as markdown, too: add <code>.md</code> to its address. <a href={link('/llms.txt')}>llms.txt</a> lists them, and <a href={link('/llms-full.txt')}>llms-full.txt</a> has the texts in one file.</p>
          </section>
        </article>
      {:else}
        <article class="prose start">
          <h1 id="release-notes">Release notes</h1>
          <p class="lead">Not every release has notes of its own. The downloads, and all versions, are on <a href="{repo}/releases">GitHub</a>.</p>
          <ul class="versions">
            {#each releases as r}<li><a href={link(r.path)}>{r.nav}</a></li>{/each}
          </ul>
        </article>
      {/if}
      {#if around.before || around.after}
        <nav class="around" aria-label="Neighbouring pages">
          {#if around.before}<a rel="prev" href={link(around.before.path)}><span>Before</span>{around.before.nav}</a>{/if}
          {#if around.after}<a class="after" rel="next" href={link(around.after.path)}><span>Next</span>{around.after.nav}</a>{/if}
        </nav>
      {/if}
    </main>
    {#if toc.length > 2}
      <nav class="toc" aria-label="On this page">
        <p>On this page</p>
        <ul>{#each toc as t}<li class="d{t.depth}"><a href="#{t.id}">{t.name}</a></li>{/each}</ul>
      </nav>
    {/if}
  </div>
</Page>
