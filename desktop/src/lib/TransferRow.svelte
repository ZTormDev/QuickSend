<script>
  import Icon from "./Icon.svelte";
  import { bytes, speed, eta, kind } from "./format.js";

  let { t } = $props();
  let pct = $derived(t.size ? Math.min(100, (t.sent / t.size) * 100) : t.status === "done" ? 100 : 0);
  let k = $derived(kind(t.name));
</script>

<div class="flex items-center gap-3 px-3 py-2.5">
  <div
    class="grid h-10 w-10 shrink-0 place-items-center rounded-xl
      {t.status === 'failed' ? 'bg-red-500/12 text-red-500' : 'bg-[var(--surface-strong)] text-[var(--color-accent-2)]'}"
  >
    <Icon name={t.status === "failed" ? "alert" : k} size={19} />
  </div>

  <div class="min-w-0 flex-1">
    <div class="flex items-baseline justify-between gap-2">
      <p class="truncate text-[13px] font-semibold" title={t.path}>{t.name}</p>
      {#if t.status === "done"}
        <span class="flex shrink-0 items-center gap-1 text-[11px] font-semibold text-emerald-500">
          <Icon name="check" size={13} stroke={3} /> Sent
        </span>
      {:else if t.status === "sending"}
        <span class="shrink-0 text-[11px] font-semibold tabular-nums accent-text">{pct.toFixed(0)}%</span>
      {:else if t.status === "preparing"}
        <span class="shrink-0 text-[11px] font-semibold tabular-nums muted">Zipping {pct.toFixed(0)}%</span>
      {:else if t.status === "queued"}
        <span class="shrink-0 text-[11px] muted">Waiting…</span>
      {/if}
    </div>

    {#if t.status === "failed"}
      <p class="truncate text-[11.5px] text-red-500" title={t.error}>{t.error}</p>
    {:else}
      <p class="text-[11.5px] tabular-nums muted">
        {#if t.status === "sending"}
          {bytes(t.sent)} of {bytes(t.size)} · {speed(t.speed)} {eta(t) ? `· ${eta(t)}` : ""}
        {:else if t.status === "preparing"}
          Compressing folder · {bytes(t.sent)} of {bytes(t.size)}
        {:else if t.status === "done"}
          {bytes(t.size)}{t.speed ? ` · avg ${speed(t.speed)}` : ""}
        {:else}
          {bytes(t.size)}
        {/if}
      </p>
    {/if}

    {#if t.status === "sending" || t.status === "queued" || t.status === "preparing"}
      <div class="mt-1.5 h-1.5 overflow-hidden rounded-full bg-[var(--track)]">
        <div class="relative h-full rounded-full accent-gradient transition-[width] duration-200" style="width: {pct}%">
          <div class="absolute inset-0 shimmer"></div>
        </div>
      </div>
    {/if}
  </div>
</div>
