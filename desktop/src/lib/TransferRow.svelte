<script>
  import Icon from "./Icon.svelte";
  import { bytes, speed, eta, kind } from "./format.js";

  let { t, onopen } = $props();
  let pct = $derived(t.size ? Math.min(100, (t.sent / t.size) * 100) : t.status === "done" ? 100 : 0);
  let moving = $derived(t.status === "sending" || t.status === "receiving");
  let busy = $derived(moving || t.status === "queued" || t.status === "preparing");
  let failed = $derived(t.status === "failed");
  let openable = $derived(t.status === "done");

  let detail = $derived.by(() => {
    if (failed) return t.error;
    if (moving) return [`${bytes(t.sent)} of ${bytes(t.size)}`, speed(t.speed), eta(t)].filter(Boolean).join(" · ");
    if (t.status === "preparing") return `Compressing folder · ${pct.toFixed(0)}%`;
    if (t.status === "queued") return "Waiting";
    return `${t.incoming ? "Received" : "Sent"} · ${bytes(t.size)}`;
  });
</script>

<li class="group flex items-center gap-3 py-2 pr-2 pl-3">
  <button
    type="button"
    disabled={!openable}
    onclick={() => onopen(t.id, false)}
    title={t.path || t.name}
    class="flex min-w-0 flex-1 items-center gap-3 rounded-lg text-left"
  >
    <span class="relative grid h-9 w-9 shrink-0 place-items-center rounded-lg {failed ? 'bg-danger-soft text-danger' : 'bg-raised text-dim'}">
      <Icon name={failed ? "alert" : kind(t.name)} size={17} stroke={1.75} />
      {#if !failed}
        <span class="absolute -right-1 -bottom-1 grid h-4 w-4 place-items-center rounded-full bg-accent text-on-accent ring-2 ring-panel">
          <Icon name={t.incoming ? "down" : "up"} size={10} stroke={3} />
        </span>
      {/if}
    </span>
    <span class="min-w-0 flex-1">
      <span class="block truncate text-[13px] font-medium">{t.name}</span>
      <span class="block truncate text-[12px] tabular-nums {failed ? 'text-danger' : 'text-dim'}">{detail}</span>
      {#if busy}
        <span class="mt-1.5 block h-1 overflow-hidden rounded-full bg-raised">
          <span class="block h-full rounded-full bg-accent transition-[width] duration-200" style="width: {pct}%"></span>
        </span>
      {/if}
    </span>
  </button>

  {#if moving}
    <span class="w-9 text-right text-[12px] font-medium tabular-nums">{pct.toFixed(0)}%</span>
  {:else if openable}
    <button
      class="icon-btn opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
      onclick={() => onopen(t.id, true)}
      title="Show in folder"
      aria-label="Show in folder"
    >
      <Icon name="folder" size={16} stroke={1.75} />
    </button>
  {/if}
</li>
