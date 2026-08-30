<script lang="ts">
  import Slider from "../Slider.svelte";
  import Switch from "../Switch.svelte";
  import { drawCrosshair, fromHex, toHex } from "../preview";
  import {
    app,
    applyCrosshair,
    deleteCrosshairPreset,
    exportCrosshair,
    importCrosshair,
    loadCrosshairPreset,
    notify,
    saveCrosshairPreset,
    setCrosshairEnabled,
  } from "../store.svelte";
  import { DEFAULT_CROSSHAIR, type Crosshair } from "../types";

  let canvas: HTMLCanvasElement | undefined = $state();
  let zoom = $state(4);
  let presetName = $state("");
  let shareCode = $state("");
  let shareInput: HTMLInputElement | undefined = $state();

  const shapes: { name: string; cfg: Partial<Crosshair> }[] = [
    { name: "Classic", cfg: { arms: true, top_arm: true, dot: true, circle: false, size: 7, thickness: 2, gap: 4, dot_size: 2 } },
    { name: "T", cfg: { arms: true, top_arm: false, dot: false, circle: false, size: 8, thickness: 2, gap: 5 } },
    { name: "Dot", cfg: { arms: false, dot: true, circle: false, dot_size: 4 } },
    { name: "Ring", cfg: { arms: false, dot: true, circle: true, dot_size: 2, circle_radius: 12, circle_thickness: 2 } },
    { name: "Sniper", cfg: { arms: true, top_arm: true, dot: false, circle: false, size: 22, thickness: 1, gap: 6 } },
    { name: "Micro", cfg: { arms: true, top_arm: true, dot: false, circle: false, size: 3, thickness: 1, gap: 2 } },
  ];

  // The stage is fluid, so a window resize has to re-fit the backing store.
  let resizes = $state(0);
  $effect(() => {
    const bump = () => resizes++;
    window.addEventListener("resize", bump);
    return () => window.removeEventListener("resize", bump);
  });

  $effect(() => {
    resizes;
    if (!canvas) return;
    const cfg = app.crosshair;
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (w === 0 || h === 0) {
      requestAnimationFrame(() => resizes++);
      return;
    }
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawCrosshair(ctx, cfg, w, h, zoom);
  });

  function applyShape(cfg: Partial<Crosshair>) {
    Object.assign(app.crosshair, cfg);
    applyCrosshair();
  }

  function resetAll() {
    app.crosshair = { ...DEFAULT_CROSSHAIR, monitor: app.crosshair.monitor };
    applyCrosshair();
  }

  async function doExport() {
    shareCode = await exportCrosshair();
    queueMicrotask(() => shareInput?.select());
    try {
      await navigator.clipboard.writeText(shareCode);
      notify("Share code copied to clipboard");
    } catch {
      notify("Share code ready - copy it from the box");
    }
  }

  async function doImport() {
    try {
      await importCrosshair(shareCode);
      shareCode = "";
    } catch (err) {
      notify(String(err), 5000);
    }
  }
</script>

<div class="layout">
  <section class="glass card preview-card">
    <div class="spread">
      <div>
        <h2>Overlay</h2>
        <p class="sub" style="margin-bottom:0">
          Drawn dead centre of your display, click-through, always on top.
        </p>
      </div>
      <Switch
        bind:checked={app.crosshairEnabled}
        onchange={(v) => setCrosshairEnabled(v)}
      />
    </div>

    <div class="stage">
      <canvas bind:this={canvas}></canvas>
      <div class="stage-badge chip {app.crosshairEnabled ? 'on' : ''}">
        <span class="dot"></span>
        {app.crosshairEnabled ? "loaded" : "unloaded"}
      </div>
    </div>

    <div class="spread" style="margin-top:12px">
      <div class="row" style="gap:4px">
        {#each [1, 2, 4, 8] as z (z)}
          <button
            class="btn tiny"
            style={zoom === z ? "background:#fff" : ""}
            onclick={() => (zoom = z)}>{z}x</button
          >
        {/each}
        <span class="muted tiny" style="margin-left:4px">preview zoom</span>
      </div>
      <span class="muted tiny mono">{app.general.hotkey_crosshair} toggles</span>
    </div>

    <div class="divider"></div>

    <h2>Shapes</h2>
    <div class="row" style="flex-wrap:wrap;gap:6px;margin-top:8px">
      {#each shapes as s (s.name)}
        <button class="btn tiny" onclick={() => applyShape(s.cfg)}>{s.name}</button>
      {/each}
      <button class="btn tiny" onclick={resetAll}>Reset</button>
    </div>

    <div class="toggles">
      <Switch bind:checked={app.crosshair.arms} label="Arms" onchange={applyCrosshair} />
      <Switch
        bind:checked={app.crosshair.top_arm}
        label="Top arm"
        hint="off = T shape"
        onchange={applyCrosshair}
      />
      <Switch bind:checked={app.crosshair.dot} label="Centre dot" onchange={applyCrosshair} />
      <Switch bind:checked={app.crosshair.circle} label="Circle" onchange={applyCrosshair} />
    </div>
  </section>

  <div class="stack">
    <section class="glass card">
      <h2>Geometry</h2>
      <p class="sub">Sizes are physical pixels, exactly what lands on screen.</p>
      <div class="stack">
        {#if app.crosshair.arms}
          <Slider label="Arm length" bind:value={app.crosshair.size} min={0} max={60} step={0.5} digits={1} unit=" px" reset={7} onchange={applyCrosshair} />
          <Slider label="Thickness" bind:value={app.crosshair.thickness} min={0.5} max={12} step={0.5} digits={1} unit=" px" reset={2} onchange={applyCrosshair} />
          <Slider label="Gap" bind:value={app.crosshair.gap} min={0} max={40} step={0.5} digits={1} unit=" px" reset={4} onchange={applyCrosshair} />
        {/if}
        {#if app.crosshair.dot}
          <Slider label="Dot size" bind:value={app.crosshair.dot_size} min={0.5} max={16} step={0.5} digits={1} unit=" px" reset={2} onchange={applyCrosshair} />
        {/if}
        {#if app.crosshair.circle}
          <Slider label="Circle radius" bind:value={app.crosshair.circle_radius} min={2} max={80} step={0.5} digits={1} unit=" px" reset={14} onchange={applyCrosshair} />
          <Slider label="Circle thickness" bind:value={app.crosshair.circle_thickness} min={0.5} max={10} step={0.5} digits={1} unit=" px" reset={2} onchange={applyCrosshair} />
        {/if}
        {#if !app.crosshair.arms && !app.crosshair.dot && !app.crosshair.circle}
          <p class="muted tiny" style="margin:0">
            Everything is switched off - turn on arms, the dot or the circle.
          </p>
        {/if}
      </div>
    </section>

    <section class="glass card">
      <h2>Colour</h2>
      <div class="stack" style="margin-top:12px">
        <div class="spread">
          <span style="font-size:12.5px;font-weight:550">Fill</span>
          <input
            type="color"
            value={toHex(app.crosshair.color)}
            oninput={(e) => {
              app.crosshair.color = fromHex(e.currentTarget.value);
              applyCrosshair();
            }}
          />
        </div>
        <Slider label="Opacity" bind:value={app.crosshair.opacity} min={0.05} max={1} step={0.01} digits={2} reset={1} onchange={applyCrosshair} />

        <div class="divider" style="margin:4px 0"></div>

        <Switch
          bind:checked={app.crosshair.outline}
          label="Outline"
          hint="keeps it readable on bright ground"
          onchange={applyCrosshair}
        />
        {#if app.crosshair.outline}
          <div class="spread">
            <span style="font-size:12.5px;font-weight:550">Outline colour</span>
            <input
              type="color"
              value={toHex(app.crosshair.outline_color)}
              oninput={(e) => {
                app.crosshair.outline_color = fromHex(e.currentTarget.value);
                applyCrosshair();
              }}
            />
          </div>
          <Slider label="Outline width" bind:value={app.crosshair.outline_thickness} min={0.5} max={5} step={0.5} digits={1} unit=" px" reset={1} onchange={applyCrosshair} />
          <Slider label="Outline opacity" bind:value={app.crosshair.outline_opacity} min={0} max={1} step={0.01} digits={2} reset={0.65} onchange={applyCrosshair} />
        {/if}
      </div>
    </section>

    <section class="glass card">
      <h2>Placement</h2>
      <p class="sub">Nudge it if your monitor's true centre is off.</p>
      <div class="stack">
        <label class="field">
          <span class="field-label" style="cursor:default">Display</span>
          <select
            value={String(app.crosshair.monitor)}
            onchange={(e) => {
              app.crosshair.monitor = Number(e.currentTarget.value);
              applyCrosshair();
            }}
          >
            <option value="-1">Primary display</option>
            {#each app.monitors as m (m.index)}
              <option value={String(m.index)}>
                {m.name || `Display ${m.index + 1}`} - {m.width}x{m.height}
              </option>
            {/each}
          </select>
        </label>
        <Slider label="Offset X" bind:value={app.crosshair.offset_x} min={-200} max={200} step={1} unit=" px" reset={0} onchange={applyCrosshair} />
        <Slider label="Offset Y" bind:value={app.crosshair.offset_y} min={-200} max={200} step={1} unit=" px" reset={0} onchange={applyCrosshair} />
      </div>
    </section>

    <section class="glass card">
      <h2>Presets</h2>
      <p class="sub">Saved locally, and shareable as a code.</p>
      <div class="row">
        <input
          type="text"
          placeholder="Name this crosshair"
          bind:value={presetName}
          onkeydown={(e) => {
            if (e.key === "Enter" && presetName.trim()) {
              saveCrosshairPreset(presetName.trim());
              presetName = "";
            }
          }}
        />
        <button
          class="btn primary"
          disabled={!presetName.trim()}
          onclick={() => {
            saveCrosshairPreset(presetName.trim());
            presetName = "";
          }}>Save</button
        >
      </div>

      {#if app.crosshairPresets.length}
        <div class="preset-list">
          {#each app.crosshairPresets as preset (preset.name)}
            <div class="preset">
              <button class="preset-name" onclick={() => loadCrosshairPreset(preset)}>
                {preset.name}
              </button>
              <button
                class="btn ghost tiny"
                title="Delete"
                onclick={() => deleteCrosshairPreset(preset.name)}>✕</button
              >
            </div>
          {/each}
        </div>
      {:else}
        <p class="muted tiny" style="margin:12px 0 0">No saved crosshairs yet.</p>
      {/if}

      <div class="divider"></div>

      <div class="row">
        <input
          type="text"
          class="mono"
          placeholder="NMB1-... paste a share code"
          bind:value={shareCode}
          bind:this={shareInput}
        />
        <button class="btn" onclick={doExport}>Copy</button>
        <button class="btn" disabled={!shareCode.trim()} onclick={doImport}>Load</button>
      </div>
    </section>
  </div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }

  @media (max-width: 900px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .preview-card {
    position: sticky;
    top: 0;
  }

  .stage {
    position: relative;
    margin-top: 14px;
    height: 240px;
    border-radius: 14px;
    overflow: hidden;
    border: 1px solid rgba(17, 23, 38, 0.1);
    background:
      radial-gradient(60% 60% at 50% 45%, #3c4356 0%, #232838 55%, #171b26 100%),
      #171b26;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08);
  }

  .stage canvas {
    width: 100%;
    height: 100%;
    display: block;
  }

  .stage-badge {
    position: absolute;
    top: 10px;
    right: 10px;
    background: rgba(255, 255, 255, 0.14);
    border-color: rgba(255, 255, 255, 0.2);
    color: rgba(255, 255, 255, 0.86);
    backdrop-filter: blur(8px);
  }

  .toggles {
    display: grid;
    gap: 10px;
    margin-top: 16px;
  }

  .preset-list {
    display: grid;
    gap: 6px;
    margin-top: 12px;
  }

  .preset {
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(255, 255, 255, 0.5);
    border: 1px solid var(--edge);
    border-radius: 10px;
    padding: 4px 6px 4px 4px;
  }

  .preset-name {
    flex: 1;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 5px 8px;
    border-radius: 8px;
    cursor: pointer;
    font-size: 12.5px;
    font-weight: 550;
  }

  .preset-name:hover {
    background: rgba(255, 255, 255, 0.9);
  }
</style>
