<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import Icon from "./lib/Icon.svelte";
  import Toggle from "./lib/Toggle.svelte";
  import Pairing from "./lib/Pairing.svelte";
  import TransferRow from "./lib/TransferRow.svelte";

  const win = getCurrentWindow();

  let ui = $state(null);
  let pairing = $state(null);
  let dragging = $state(false);
  let autostart = $state(false);
  let toast = $state(null);
  let toastTimer;

  let transfers = $derived(ui?.transfers ?? []);
  let active = $derived(transfers.filter((t) => t.status === "sending" || t.status === "queued").length);
  let finished = $derived(transfers.length - active);

  const statusLabel = { online: "Ready", offline: "Not reachable", checking: "Looking…", unknown: "Paired" };

  function showToast(text, kind = "info") {
    toast = { text, kind };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 4000);
  }

  async function refresh() {
    ui = await invoke("get_state");
  }

  function upsertTransfer(t) {
    if (!ui) return;
    const i = ui.transfers.findIndex((x) => x.id === t.id);
    if (i >= 0) ui.transfers[i] = t;
    else ui.transfers = [t, ...ui.transfers];
  }

  async function send(paths) {
    if (!paths?.length) return;
    try {
      await invoke("send_files", { paths });
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function chooseFiles() {
    const picked = await openDialog({ multiple: true, directory: false, title: "Send to phone" });
    if (picked) send(Array.isArray(picked) ? picked : [picked]);
  }

  async function startPairing() {
    try {
      pairing = await invoke("start_pairing");
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function cancelPairing() {
    await invoke("cancel_pairing");
    pairing = null;
  }

  async function unpair() {
    await invoke("unpair");
    await refresh();
  }

  async function setContextMenu(enabled) {
    try {
      await invoke("set_context_menu", { enabled });
      await refresh();
      if (enabled) showToast("Right-click any file → Send to Phone");
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function setAutostart(enabled) {
    try {
      enabled ? await enable() : await disable();
      autostart = await isEnabled();
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  onMount(() => {
    const unlisten = [];
    (async () => {
      await refresh();
      autostart = await isEnabled().catch(() => false);
      unlisten.push(await listen("state", (e) => (ui = e.payload)));
      unlisten.push(await listen("transfer", (e) => upsertTransfer(e.payload)));
      unlisten.push(
        await listen("paired", (e) => {
          pairing = null;
          showToast(`Paired with ${e.payload}`, "success");
          refresh();
        })
      );
      unlisten.push(
        await listen("pairing-failed", (e) => {
          if (pairing) showToast(e.payload, "error");
          pairing = null;
        })
      );
      unlisten.push(
        await getCurrentWebview().onDragDropEvent((e) => {
          const type = e.payload.type;
          if (type === "enter" || type === "over") dragging = true;
          else if (type === "leave") dragging = false;
          else if (type === "drop") {
            dragging = false;
            send(e.payload.paths);
          }
        })
      );
      unlisten.push(
        await win.onFocusChanged(({ payload: focused }) => {
          if (focused && ui?.phone && ui.phoneStatus !== "online") invoke("check_phone");
        })
      );
    })();
    return () => unlisten.forEach((u) => u());
  });
</script>

<div class="flex h-full flex-col">
  <!-- Title bar -->
  <header data-tauri-drag-region class="flex h-11 shrink-0 items-center justify-between pl-4">
    <div data-tauri-drag-region class="pointer-events-none flex items-center gap-2">
      <div class="grid h-6 w-6 place-items-center rounded-[7px] accent-gradient text-white shadow-sm">
        <Icon name="send" size={13} stroke={2.4} />
      </div>
      <span class="text-[13px] font-semibold tracking-tight">QuickSend</span>
    </div>
    <div class="flex h-full">
      <button class="grid h-full w-11 place-items-center hover:bg-[var(--track)]" onclick={() => win.minimize()} aria-label="Minimize">
        <Icon name="minus" size={15} stroke={1.6} />
      </button>
      <button class="grid h-full w-11 place-items-center hover:bg-red-500 hover:text-white" onclick={() => win.hide()} aria-label="Close to tray">
        <Icon name="x" size={15} stroke={1.6} />
      </button>
    </div>
  </header>

  {#if ui}
    <main class="scroll flex flex-1 flex-col gap-3 px-4 pb-4">
      {#if pairing}
        <Pairing {pairing} oncancel={cancelPairing} />
      {:else if !ui.phone}
        <!-- Empty state -->
        <section class="card flex flex-col items-center px-6 py-9 text-center">
          <div class="relative">
            <div class="absolute inset-0 rounded-[28px] accent-gradient opacity-40 blur-2xl"></div>
            <div class="relative grid h-20 w-20 place-items-center rounded-[26px] accent-gradient text-white shadow-lg">
              <Icon name="phone" size={36} stroke={1.8} />
            </div>
          </div>
          <h1 class="mt-6 font-[var(--font-display)] text-[22px] font-bold tracking-tight">
            Send files to your <span class="accent-text">phone</span>
          </h1>
          <p class="mt-2 max-w-[280px] text-[13px] leading-relaxed muted">
            Right-click any file, choose <b class="text-[var(--text)]">Send to Phone</b>, and it's there. No prompts, no cables, no cloud.
          </p>
          <button class="btn btn-primary accent-gradient mt-6 h-11 px-6 text-[14px]" onclick={startPairing}>
            <Icon name="qr" size={17} /> Pair your phone
          </button>
        </section>
      {:else}
        <!-- Phone card -->
        <section class="card flex items-center gap-4 p-4">
          <div class="relative">
            <div class="grid h-14 w-14 place-items-center rounded-[18px] accent-gradient text-white shadow-md">
              <Icon name="phone" size={26} stroke={1.8} />
            </div>
            <span
              class="absolute -right-0.5 -bottom-0.5 h-4 w-4 rounded-full border-[3px] border-[var(--surface-strong)]
                {ui.phoneStatus === 'online' ? 'bg-emerald-500 pulse' : ui.phoneStatus === 'checking' ? 'bg-amber-400' : ui.phoneStatus === 'offline' ? 'bg-zinc-400' : 'bg-[var(--color-accent-2)]'}"
            ></span>
          </div>
          <div class="min-w-0 flex-1">
            <p class="truncate font-[var(--font-display)] text-[16px] font-bold">{ui.phone.name}</p>
            <p class="text-[12px] muted">
              {statusLabel[ui.phoneStatus]}{ui.phone.addr && ui.phoneStatus === "online" ? ` · ${ui.phone.addr.split(":")[0]}` : ""}
            </p>
          </div>
          <button class="btn btn-ghost h-9 w-9 px-0" title="Check connection" onclick={() => invoke("check_phone")}>
            <Icon name="refresh" size={15} class={ui.phoneStatus === "checking" ? "animate-spin" : ""} />
          </button>
        </section>

        <!-- Drop zone -->
        <button
          type="button"
          onclick={chooseFiles}
          class="group relative flex flex-col items-center justify-center overflow-hidden rounded-[20px] border-2 border-dashed px-6 py-8 transition-all duration-200
            {dragging ? 'scale-[1.01] border-[var(--color-accent-2)] bg-[rgb(91_108_255/0.10)]' : 'border-[var(--stroke)] bg-[var(--surface)] hover:border-[rgb(91_108_255/0.45)]'}"
        >
          <div
            class="grid h-12 w-12 place-items-center rounded-2xl transition-transform duration-200 group-hover:-translate-y-0.5
              {dragging ? 'accent-gradient text-white' : 'bg-[var(--surface-strong)] text-[var(--color-accent-2)]'}"
          >
            <Icon name="upload" size={22} />
          </div>
          <p class="mt-3 text-[14px] font-semibold">{dragging ? "Release to send" : "Drop files here"}</p>
          <p class="mt-0.5 text-[12px] muted">or click to choose</p>
        </button>

        <!-- Transfers -->
        {#if transfers.length}
          <section class="card overflow-hidden">
            <div class="flex items-center justify-between px-4 pt-3 pb-1">
              <h3 class="text-[12px] font-semibold tracking-wide uppercase muted">
                {active ? `Sending ${active}` : "Recent"}
              </h3>
              {#if finished}
                <button class="text-[12px] font-semibold text-[var(--color-accent-2)] hover:underline" onclick={() => invoke("clear_finished")}>
                  Clear
                </button>
              {/if}
            </div>
            <div class="divide-y divide-[var(--stroke)] pb-1">
              {#each transfers as t (t.id)}
                <TransferRow {t} />
              {/each}
            </div>
          </section>
        {/if}
      {/if}

      <!-- Settings -->
      {#if !pairing}
        <section class="card mt-auto divide-y divide-[var(--stroke)]">
          <label class="flex items-center gap-3 px-4 py-3">
            <Icon name="mouse" size={17} class="muted" />
            <div class="flex-1">
              <p class="text-[13px] font-semibold">"Send to Phone" in right-click menu</p>
              <p class="text-[11.5px] muted">
                {ui.helperFound ? "On Windows 11: Show more options" : "Build quicksend-shell.exe first"}
              </p>
            </div>
            <Toggle checked={ui.contextMenu} disabled={!ui.helperFound} onchange={setContextMenu} />
          </label>
          <label class="flex items-center gap-3 px-4 py-3">
            <Icon name="power" size={17} class="muted" />
            <div class="flex-1">
              <p class="text-[13px] font-semibold">Start with Windows</p>
              <p class="text-[11.5px] muted">Runs quietly in the tray</p>
            </div>
            <Toggle checked={autostart} onchange={setAutostart} />
          </label>
          {#if ui.phone}
            <div class="flex items-center gap-3 px-4 py-3">
              <Icon name="unlink" size={17} class="muted" />
              <div class="flex-1">
                <p class="text-[13px] font-semibold">Pair a different phone</p>
                <p class="text-[11.5px] muted">This PC: <span class="font-mono">{ui.code}</span> · Phone: <span class="font-mono">{ui.phone.code}</span></p>
              </div>
              <button class="btn btn-ghost h-8 px-3 text-[12px]" onclick={unpair}>Unpair</button>
            </div>
          {/if}
        </section>
      {/if}
    </main>
  {/if}

  {#if toast}
    <div class="pointer-events-none fixed inset-x-0 bottom-4 flex justify-center px-4">
      <div
        class="pointer-events-auto flex max-w-full items-center gap-2 rounded-2xl px-4 py-2.5 text-[12.5px] font-medium text-white shadow-xl backdrop-blur-xl
          {toast.kind === 'error' ? 'bg-red-500/90' : toast.kind === 'success' ? 'bg-emerald-500/90' : 'bg-zinc-900/85'}"
      >
        <Icon name={toast.kind === "error" ? "alert" : "check"} size={15} />
        <span class="truncate">{toast.text}</span>
      </div>
    </div>
  {/if}
</div>
