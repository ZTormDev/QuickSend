<script>
  import Icon from "./Icon.svelte";

  let { pairing, oncancel } = $props();
  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(pairing.uri);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<div class="card flex flex-col items-center px-6 pt-6 pb-5 text-center">
  <h2 class="font-[var(--font-display)] text-[19px] font-bold">Pair your phone</h2>
  <p class="mt-1 text-[12.5px] muted">Open QuickSend on your phone and scan this code.</p>

  <div class="relative mt-5 rounded-[22px] bg-white p-3 shadow-[0_18px_50px_-20px_rgb(91_108_255/0.7)]">
    <div class="absolute -inset-[2px] -z-10 rounded-[24px] accent-gradient opacity-80 blur-[2px]"></div>
    <div class="h-[220px] w-[220px] [&>svg]:h-full [&>svg]:w-full">
      {@html pairing.qrSvg}
    </div>
  </div>

  <div class="mt-5 flex items-center gap-2 text-[12px] muted">
    <span class="relative flex h-2.5 w-2.5">
      <span class="absolute inline-flex h-full w-full animate-ping rounded-full bg-[var(--color-accent-2)] opacity-60"></span>
      <span class="relative inline-flex h-2.5 w-2.5 rounded-full bg-[var(--color-accent-2)]"></span>
    </span>
    Waiting for your phone on this network…
  </div>

  <p class="mt-3 text-[11.5px] muted">
    Check that your phone shows <span class="font-mono font-semibold text-[var(--text)]">{pairing.code}</span> after scanning.
  </p>

  <div class="mt-5 flex w-full gap-2">
    <button class="btn btn-ghost flex-1" onclick={oncancel}>Cancel</button>
    <button class="btn btn-ghost flex-1" onclick={copy} title="Copy the pairing link (for testing)">
      <Icon name={copied ? "check" : "qr"} size={15} />
      {copied ? "Copied" : "Copy link"}
    </button>
  </div>
</div>
