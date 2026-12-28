<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import Toggle from "./lib/Toggle.svelte";
  import Pairing from "./lib/Pairing.svelte";
  import TransferRow from "./lib/TransferRow.svelte";

  const win = getCurrentWindow();
  const linux = navigator.userAgent.includes("Linux");

  let ui = $state(null);
  let pairing = $state(null);
  let dragging = $state(false);
  let autostart = $state(false);
  let toast = $state(null);
  let toastTimer;

  let transfers = $derived(ui?.transfers ?? []);
  let finished = $derived(transfers.some((t) => t.status === "done" || t.status === "failed"));
  let filter = $state("all");
  let shown = $derived(filter === "all" ? transfers : transfers.filter((t) => t.incoming === (filter === "received")));
  let settings = $state(false);

  const statusLabel = {
    online: "Connected",
    offline: "Not on this network",
    checking: "Looking for your phone…",
    unknown: "Paired, connects when needed",
  };
  const filters = [
    ["all", "All"],
    ["sent", "Sent"],
    ["received", "Received"],
  ];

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

  async function openInbox() {
    await invoke("open_inbox").catch((e) => showToast(String(e), "error"));
  }

  async function openTransfer(id, reveal) {
    await invoke("open_transfer", { id, reveal }).catch((e) => showToast(String(e), "error"));
  }

  async function startPairing() {
    settings = false;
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
    settings = false;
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
          if (focused && ui?.phone) invoke("check_phone");
        })
      );
    })();
    // Keep the connection warm (and the status true) while the window is in use.
    const poll = setInterval(() => {
      if (ui?.phoneStatus === "online" && document.hasFocus()) invoke("check_phone");
    }, 15000);
    unlisten.push(() => clearInterval(poll));
    return () => unlisten.forEach((u) => u());
  });
</script>

<div class="flex h-full flex-col">
  <header data-tauri-drag-region class="flex h-12 shrink-0 items-center gap-1 pr-2 pl-4">
    {#if settings}
      <button class="icon-btn -ml-2" onclick={() => (settings = false)} aria-label="Back">
        <Icon name="back" size={17} />
      </button>
      <span class="pointer-events-none text-[14px] font-semibold">Settings</span>
    {:else}
      <span class="pointer-events-none flex items-center gap-2 text-[14px] font-semibold tracking-tight">
        <Logo size={20} /> QuickSend
      </span>
    {/if}
    <span class="pointer-events-none flex-1"></span>
    {#if !settings && !pairing}
      <button class="icon-btn" onclick={() => (settings = true)} aria-label="Settings" title="Settings">
        <Icon name="settings" size={17} stroke={1.75} />
      </button>
    {/if}
    <button class="icon-btn" onclick={() => win.minimize()} aria-label="Minimize"><Icon name="minus" size={16} stroke={1.75} /></button>
    <button class="icon-btn" onclick={() => win.hide()} aria-label="Close to tray"><Icon name="x" size={16} stroke={1.75} /></button>
  </header>

  {#if ui}
    <main class="flex min-h-0 flex-1 flex-col px-4 pb-4">
      {#if pairing}
        <Pairing {pairing} oncancel={cancelPairing} />
      {:else if settings}
        <div class="scroll flex flex-1 flex-col gap-4 pt-1">
          <section class="panel divide-y divide-line">
            <div class="flex items-center gap-4 px-4 py-3.5">
              <div class="flex-1">
                <p class="text-[13px] font-medium">"Send to Phone" in the right-click menu</p>
                <p class="text-[12px] text-dim">
                  {!ui.helperFound ? "Build quicksend-shell first" : linux ? "In Dolphin, for files and folders" : "On Windows 11: Show more options"}
                </p>
              </div>
              <Toggle label="Right-click menu" checked={ui.contextMenu} disabled={!ui.helperFound} onchange={setContextMenu} />
            </div>
            <div class="flex items-center gap-4 px-4 py-3.5">
              <div class="flex-1">
                <p class="text-[13px] font-medium">Start when you log in</p>
                <p class="text-[12px] text-dim">Your phone can only send files while QuickSend is running</p>
              </div>
              <Toggle label="Start when you log in" checked={autostart} onchange={setAutostart} />
            </div>
            <div class="flex items-center gap-4 px-4 py-3.5">
              <div class="min-w-0 flex-1">
                <p class="text-[13px] font-medium">Received files</p>
                <p class="truncate text-[12px] text-dim" title={ui.inboxDir}>{ui.inboxDir}</p>
              </div>
              <button class="btn btn-secondary h-8" onclick={openInbox}>Open</button>
            </div>
          </section>

          {#if ui.phone}
            <section class="panel px-4 py-3.5">
              <div class="flex items-center gap-4">
                <div class="min-w-0 flex-1">
                  <p class="truncate text-[13px] font-medium">{ui.phone.name}</p>
                  <p class="text-[12px] text-dim">Pairing a different phone replaces this one</p>
                </div>
                <button class="btn btn-secondary h-8 text-danger" onclick={unpair}>Unpair</button>
              </div>
              <dl class="mt-3 grid grid-cols-2 gap-3 border-t border-line pt-3 text-[12px]">
                <div><dt class="text-dim">Phone code</dt><dd class="font-mono text-[13px] font-medium">{ui.phone.code}</dd></div>
                <div><dt class="text-dim">This computer</dt><dd class="font-mono text-[13px] font-medium">{ui.code}</dd></div>
              </dl>
            </section>
          {/if}
        </div>
      {:else if !ui.phone}
        <section class="flex flex-1 flex-col items-center justify-center pb-10 text-center">
          <Logo size={72} />
          <h1 class="mt-7 text-[24px] leading-tight font-semibold tracking-tight">Move files between<br />your phone and computer</h1>
          <p class="mt-3 max-w-[290px] text-[13px] leading-relaxed text-dim">
            Directly over your Wi-Fi and encrypted. Nothing is uploaded to the internet.
          </p>
          <button class="btn btn-primary mt-7 h-10 px-5" onclick={startPairing}><Icon name="qr" size={16} /> Pair your phone</button>
        </section>
      {:else}
        <section class="flex items-center gap-3 pt-2 pb-4">
          <div class="min-w-0 flex-1">
            <h1 class="truncate text-[22px] leading-tight font-semibold tracking-tight">{ui.phone.name}</h1>
            <p class="mt-1 flex items-center gap-2 text-[13px] text-dim">
              <span class="h-2 w-2 rounded-full {ui.phoneStatus === 'online' ? 'bg-accent' : 'border-[1.5px] border-dim'}"></span>
              {statusLabel[ui.phoneStatus]}
            </p>
          </div>
          <button class="icon-btn" title="Check connection" aria-label="Check connection" onclick={() => invoke("check_phone")}>
            <Icon name="refresh" size={16} class={ui.phoneStatus === "checking" ? "animate-spin" : ""} />
          </button>
        </section>

        <button
          type="button"
          onclick={chooseFiles}
          class="flex shrink-0 flex-col items-center justify-center rounded-xl border border-dashed py-7 transition-colors duration-150
            {dragging ? 'border-accent bg-soft' : 'border-dim/50 bg-panel hover:border-accent'}"
        >
          <span class="text-[15px] font-medium">{dragging ? "Release to send" : "Drop files or folders to send"}</span>
          <span class="mt-0.5 text-[13px] text-dim">or <span class="font-medium text-accent">choose files</span></span>
        </button>

        <section class="mt-5 flex min-h-0 flex-1 flex-col">
          <div class="flex h-8 items-center gap-1">
            {#each filters as [id, label] (id)}
              <button
                class="h-7 rounded-md px-2.5 text-[13px] font-medium {filter === id ? 'bg-raised' : 'text-dim hover:text-ink'}"
                aria-pressed={filter === id}
                onclick={() => (filter = id)}>{label}</button
              >
            {/each}
            <span class="flex-1"></span>
            {#if finished}
              <button class="h-7 rounded-md px-2 text-[13px] text-dim hover:text-ink" onclick={() => invoke("clear_finished")}>Clear</button>
            {/if}
          </div>
          {#if shown.length}
            <ul class="panel scroll mt-2 min-h-0 divide-y divide-line">
              {#each shown as t (t.id)}
                <TransferRow {t} onopen={openTransfer} />
              {/each}
            </ul>
          {:else}
            <p class="flex flex-1 items-center justify-center px-8 text-center text-[13px] text-dim">
              {filter === "received" ? "Files your phone sends will show up here." : filter === "sent" ? "Files you send will show up here." : "Files you send and receive will show up here."}
            </p>
          {/if}
        </section>

        <button class="btn btn-secondary mt-3 shrink-0" onclick={openInbox}>
          <Icon name="folder" size={16} stroke={1.75} /> Open received files
        </button>
      {/if}
    </main>
  {/if}

  {#if toast}
    <div class="pointer-events-none fixed inset-x-0 bottom-4 flex justify-center px-4" role="status">
      <div
        class="flex max-w-full items-center gap-2 rounded-lg px-3.5 py-2.5 text-[13px] font-medium shadow-lg
          {toast.kind === 'error' ? 'bg-danger-soft text-danger' : 'bg-ink text-bg'}"
      >
        <Icon name={toast.kind === "error" ? "alert" : "check"} size={15} />
        <span class="truncate">{toast.text}</span>
      </div>
    </div>
  {/if}
</div>
