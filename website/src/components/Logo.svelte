<script>
  import { size, wordmark } from '../lib/wordmark.mjs';
  // the mascot of assets/mascot.svg and the name of assets/banner.svg, as they stand beside each other there
</script>

<svg class="logo" viewBox="0 0 700 176" role="img" aria-label="Tinydroid">
  <g transform="translate(-22 -26)">
    <g class="logo-body">
      <rect x="54" y="140" width="29" height="42" rx="11" transform="rotate(10 68 160)" />
      <rect x="113" y="138" width="29" height="42" rx="11" transform="rotate(-17 127 158)" />
      <rect x="26" y="34" width="148" height="126" rx="43" transform="rotate(-6 100 97)" />
    </g>
    <circle cx="76" cy="96" r="18" fill="#FFF7EA" /><circle cx="82.8" cy="96" r="8.5" fill="#15120E" />
    <circle cx="128" cy="86" r="28" fill="#FFF7EA" /><circle cx="138.5" cy="86" r="13.5" fill="#15120E" />
  </g>
  <path fill="currentColor" transform="translate({700 - size[0]} 48)" d={wordmark} />
</svg>
