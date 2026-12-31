<script>
  import { link, repo } from '../../site.config.mjs';
  import Page from './Page.svelte';
  import Eyes from './Eyes.svelte';
  let { page, data, assets } = $props();
</script>

<Page {page} {data} {assets}>
  <main id="content" class="wrap missing">
    <div class="missing-field">
      <h1>There is nothing at this address</h1>
      <p>The page may have moved, or the link has a mistake.</p>
      <p class="actions">
        <a class="button" href={link('/')}>Start page</a>
        <a class="button quiet" href={link('/docs')}>Documentation</a>
      </p>
      <p class="missing-report">If a link on this site led here, please <a href="{repo}/issues">tell us</a>.</p>
      <Eyes />
    </div>
  </main>
</Page>
