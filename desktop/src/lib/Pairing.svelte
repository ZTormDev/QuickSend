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

<section class="flex flex-1 flex-col items-center justify-center text-center">
  <h1 class="text-[22px] font-semibold tracking-tight">Scan with your phone</h1>
  <p class="mt-1.5 max-w-[290px] text-[13px] text-dim">
    Open QuickSend on your phone, tap <b class="font-medium text-ink">Scan QR code</b> and point it here.
  </p>

  <!-- Always white: scanners need the contrast. -->
  <div class="mt-6 rounded-xl border border-line bg-white p-3">
    <div class="h-[224px] w-[224px] [&>svg]:h-full [&>svg]:w-full">
      {@html pairing.qrSvg}
    </div>
  </div>

  <p class="mt-6 text-[13px] text-dim">Your phone should show this code</p>
  <p class="mt-0.5 font-mono text-[20px] font-semibold tracking-wide">{pairing.code}</p>

  <div class="mt-7 flex gap-2">
    <button class="btn btn-secondary" onclick={copy} title="Copy the pairing link (for testing)">
      {#if copied}<Icon name="check" size={15} />{/if}
      {copied ? "Copied" : "Copy link"}
    </button>
    <button class="btn btn-secondary" onclick={oncancel}>Cancel</button>
  </div>
</section>
