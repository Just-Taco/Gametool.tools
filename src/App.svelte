<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import ColorTab from "./lib/tabs/ColorTab.svelte";
  import CrosshairTab from "./lib/tabs/CrosshairTab.svelte";
  import SettingsTab from "./lib/tabs/SettingsTab.svelte";
  import { app, load } from "./lib/store.svelte";

  type TabId = "color" | "crosshair" | "settings";
  let tab: TabId = $state("color");

  const win = getCurrentWindow();

  const tabs: { id: TabId; label: string; icon: string }[] = [
    {
      id: "color",
      label: "Color",
      icon: "M12 3a9 9 0 1 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.6-1.4-.3-.3-.5-.8-.5-1.2 0-1 .8-1.8 1.8-1.8H16a5 5 0 0 0 5-5c0-3.9-4-6.6-9-6.6Z M7.5 12.5h.01 M10 8.5h.01 M14.5 8h.01",
    },
    {
      id: "crosshair",
      label: "Crosshair",
      icon: "M12 3v5 M12 16v5 M3 12h5 M16 12h5 M12 12h.01",
    },
    {
      id: "settings",
      label: "Settings",
      icon: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5v.2a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1Z",
    },
  ];

  load();
</script>

<div class="shell">
  <nav class="glass nav" data-tauri-drag-region>
    <div class="tabs">
      {#each tabs as t (t.id)}
        <button class="tab" class:active={tab === t.id} onclick={() => (tab = t.id)}>
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            {#each t.icon.split(" M") as seg, i (i)}
              <path d={i === 0 ? seg : "M" + seg} />
            {/each}
          </svg>
          {t.label}
        </button>
      {/each}
    </div>

    <div class="nav-spacer" data-tauri-drag-region></div>

    <div class="status">
      <span class="chip" class:on={app.color.enabled}>
        <span class="dot"></span> color
      </span>
      <span class="chip" class:on={app.crosshairEnabled}>
        <span class="dot"></span> crosshair
      </span>
    </div>

    <div class="wctl">
      <button class="wbtn" title="Minimise" onclick={() => win.minimize()}>
        <svg width="12" height="12" viewBox="0 0 12 12"
          ><path d="M2 6h8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg
        >
      </button>
      <button class="wbtn" title="Maximise" onclick={() => win.toggleMaximize()}>
        <svg width="12" height="12" viewBox="0 0 12 12"
          ><rect
            x="2.6"
            y="2.6"
            width="6.8"
            height="6.8"
            rx="1.6"
            stroke="currentColor"
            stroke-width="1.3"
            fill="none"
          /></svg
        >
      </button>
      <button class="wbtn close" title="Close" onclick={() => win.close()}>
        <svg width="12" height="12" viewBox="0 0 12 12"
          ><path
            d="M3 3l6 6M9 3l-6 6"
            stroke="currentColor"
            stroke-width="1.3"
            stroke-linecap="round"
          /></svg
        >
      </button>
    </div>
  </nav>

  <main>
    {#if !app.ready}
      <div class="boot muted">Reading your setup…</div>
    {:else if tab === "color"}
      <ColorTab />
    {:else if tab === "crosshair"}
      <CrosshairTab />
    {:else}
      <SettingsTab />
    {/if}
  </main>
</div>

{#if app.notice}
  <div class="notice">{app.notice}</div>
{/if}

<style>
  .status {
    display: flex;
    gap: 6px;
    margin-right: 6px;
  }

  @media (max-width: 780px) {
    .status {
      display: none;
    }
  }

  .boot {
    display: grid;
    place-items: center;
    height: 60%;
    font-size: 13px;
  }
</style>
