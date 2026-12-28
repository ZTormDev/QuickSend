<script>
  // Same drawing as app-icon.svg, without the tile.
  let { size = 20 } = $props();
</script>

<svg width={size} height={size} viewBox="50 50 156 156" fill="none" stroke-width="28" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d="M70 104H186L146 64" stroke="var(--accent)" />
  <path d="M186 152H70L110 192" stroke="currentColor" />
</svg>
