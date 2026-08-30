<script lang="ts">
  import Slider from "../Slider.svelte";
  import Switch from "../Switch.svelte";
  import { fromHex, toHex } from "../preview";
  import {
    app,
    applyColor,
    deleteColorPreset,
    loadColorPreset,
    resetColor,
    saveColorPreset,
  } from "../store.svelte";
  import type { ColorSettings } from "../types";

  let presetName = $state("");

  const quick: { name: string; values: Partial<ColorSettings> }[] = [
    {
      name: "Neutral",
      values: {
        saturation: 1, brightness: 0, contrast: 1, hue: 0, temperature: 6500,
        tint: [255, 255, 255], tint_strength: 0, red: 1, green: 1, blue: 1, invert: false,
        wash: [255, 255, 255], wash_strength: 0,
      },
    },
    { name: "Competitive", values: { saturation: 1.55, contrast: 1.1, brightness: 0.04 } },
    { name: "Vivid", values: { saturation: 1.9, contrast: 1.12 } },
    { name: "Flat", values: { saturation: 0.65, contrast: 0.95 } },
    { name: "Greyscale", values: { saturation: 0 } },
    { name: "Warm", values: { temperature: 4300 } },
    { name: "Cool", values: { temperature: 8200 } },
  ];

  const washes: { name: string; color: [number, number, number]; strength: number }[] = [
    { name: "Off", color: [255, 255, 255], strength: 0 },
    { name: "Warm", color: [255, 150, 60], strength: 0.16 },
    { name: "Cool", color: [90, 160, 255], strength: 0.16 },
    { name: "Dim", color: [0, 0, 0], strength: 0.25 },
    { name: "Lift", color: [255, 255, 255], strength: 0.12 },
    { name: "Purple", color: [170, 90, 255], strength: 0.18 },
    { name: "Green", color: [60, 255, 140], strength: 0.16 },
  ];

  function applyQuick(values: Partial<ColorSettings>) {
    Object.assign(app.color, values);
    app.color.enabled = true;
    applyColor();
  }
</script>

<div class="columns">
  <div class="stack">
    <section class="glass card">
      <div class="spread" style="align-items:flex-start">
        <div>
          <h2>Colour profile</h2>
          <p class="sub" style="margin-bottom:0">
            A colour matrix applied to the whole desktop. Screenshots, OBS and capture
            cards see it. Discord's screen share does not — use the Stream wash below
            for that.
          </p>
        </div>
        <Switch bind:checked={app.color.enabled} onchange={applyColor} />
      </div>

      <div class="divider"></div>

      <div class="row" style="gap:8px;margin-bottom:12px">
        <h2 style="margin:0">Saturation</h2>
        <span class="chip {app.caps.matrix ? 'on' : ''}">
          <span class="dot"></span>
          {app.caps.matrix ? "OBS + screenshots" : "compositor refused the matrix"}
        </span>
      </div>

      <div class="stack">
        <Slider
          label="Saturation"
          bind:value={app.color.saturation}
          min={0}
          max={3}
          step={0.01}
          digits={2}
          unit="x"
          reset={1}
          onchange={applyColor}
        />
        <Slider
          label="Hue shift"
          bind:value={app.color.hue}
          min={-180}
          max={180}
          step={1}
          unit="°"
          reset={0}
          onchange={applyColor}
        />
      </div>
      <p class="muted tiny" style="margin:10px 0 0">
        0x is greyscale, 1x untouched, above 1x pushes colours apart. True saturation —
        the one thing no overlay can do, because blending can only pull channels
        together.
      </p>
    </section>

    <section class="glass card">
      <h2>Tone</h2>
      <p class="sub">Double-click any label to reset it.</p>
      <div class="stack">
        <Slider
          label="Brightness"
          bind:value={app.color.brightness}
          min={-0.4}
          max={0.4}
          step={0.005}
          digits={3}
          reset={0}
          onchange={applyColor}
        />
        <Slider
          label="Contrast"
          bind:value={app.color.contrast}
          min={0.4}
          max={2.2}
          step={0.01}
          digits={2}
          reset={1}
          onchange={applyColor}
        />
        <Slider
          label="Temperature"
          bind:value={app.color.temperature}
          min={3000}
          max={10000}
          step={50}
          unit="K"
          reset={6500}
          onchange={applyColor}
        />
        <Switch
          bind:checked={app.color.invert}
          label="Invert"
          onchange={applyColor}
        />
      </div>
    </section>
  </div>

  <div class="stack">
    <section class="glass card">
      <h2>Colour cast</h2>
      <p class="sub">Mix a colour into the whole picture, then trim each channel.</p>

      <div class="stack">
        <div class="spread">
          <span style="font-size:12.5px;font-weight:550">Tint</span>
          <input
            type="color"
            value={toHex(app.color.tint)}
            oninput={(e) => {
              app.color.tint = fromHex(e.currentTarget.value);
              if (app.color.tint_strength === 0) app.color.tint_strength = 0.25;
              applyColor();
            }}
          />
        </div>
        <Slider
          label="Tint strength"
          bind:value={app.color.tint_strength}
          min={0}
          max={1}
          step={0.01}
          digits={2}
          reset={0}
          onchange={applyColor}
        />

        <div class="divider" style="margin:4px 0"></div>

        <Slider label="Red" bind:value={app.color.red} min={0} max={2} step={0.01} digits={2} unit="x" reset={1} onchange={applyColor} />
        <Slider label="Green" bind:value={app.color.green} min={0} max={2} step={0.01} digits={2} unit="x" reset={1} onchange={applyColor} />
        <Slider label="Blue" bind:value={app.color.blue} min={0} max={2} step={0.01} digits={2} unit="x" reset={1} onchange={applyColor} />
      </div>

      <div class="divider"></div>
      <button class="btn" style="width:100%" onclick={resetColor}>Reset everything</button>
    </section>

    <section class="glass card">
      <div class="row" style="gap:8px">
        <h2 style="margin:0">Stream wash</h2>
        <span class="chip on"><span class="dot"></span> every capture path</span>
      </div>
      <p class="sub" style="margin-top:4px">
        A real window laid over every display, so Discord's screen share shows it like
        any other window. Pick a colour and how strongly to blend it in.
      </p>

      <div class="stack">
        <div class="spread">
          <span style="font-size:12.5px;font-weight:550">Wash colour</span>
          <input
            type="color"
            value={toHex(app.color.wash)}
            oninput={(e) => {
              app.color.wash = fromHex(e.currentTarget.value);
              if (app.color.wash_strength === 0) app.color.wash_strength = 0.2;
              applyColor();
            }}
          />
        </div>
        <Slider
          label="Wash strength"
          bind:value={app.color.wash_strength}
          min={0}
          max={0.95}
          step={0.01}
          digits={2}
          reset={0}
          onchange={applyColor}
        />
      </div>

      <div class="row" style="flex-wrap:wrap;gap:6px;margin-top:12px">
        {#each washes as w (w.name)}
          <button
            class="btn tiny"
            onclick={() => {
              app.color.wash = w.color;
              app.color.wash_strength = w.strength;
              app.color.enabled = true;
              applyColor();
            }}>{w.name}</button
          >
        {/each}
      </div>

      <p class="muted tiny" style="margin:12px 0 0">
        Blending can only pull the picture toward one colour, so this adds a cast and
        darkens or lightens. It cannot raise saturation — that is what the matrix above
        is for.
      </p>
    </section>

    <section class="glass card">
      <h2>Gamma</h2>
      <p class="sub">
        The one control that is <b>not</b> captured. Gamma is a curve, not a matrix, so it
        has to run at scanout — your monitor changes, your stream keeps the flat picture.
      </p>
      <Slider
        label="Gamma"
        bind:value={app.color.gamma}
        min={0.4}
        max={2.6}
        step={0.01}
        digits={2}
        reset={1}
        onchange={applyColor}
      />
      <p class="muted tiny" style="margin:10px 0 0">
        Useful for lifting dark corners for yourself without washing out the broadcast.
      </p>
    </section>

    <section class="glass card">
      <h2>Presets</h2>
      <p class="sub">Starting points, then your own saved profiles.</p>
      <div class="row" style="flex-wrap:wrap;gap:6px">
        {#each quick as q (q.name)}
          <button class="btn tiny" onclick={() => applyQuick(q.values)}>{q.name}</button>
        {/each}
      </div>

      <div class="divider"></div>

      <div class="row">
        <input
          type="text"
          placeholder="Name this profile"
          bind:value={presetName}
          onkeydown={(e) => {
            if (e.key === "Enter" && presetName.trim()) {
              saveColorPreset(presetName.trim());
              presetName = "";
            }
          }}
        />
        <button
          class="btn primary"
          disabled={!presetName.trim()}
          onclick={() => {
            saveColorPreset(presetName.trim());
            presetName = "";
          }}>Save</button
        >
      </div>

      {#if app.colorPresets.length}
        <div class="preset-list">
          {#each app.colorPresets as preset (preset.name)}
            <div class="preset">
              <button class="preset-name" onclick={() => loadColorPreset(preset)}>
                {preset.name}
              </button>
              <button
                class="btn ghost tiny"
                title="Delete"
                onclick={() => deleteColorPreset(preset.name)}>✕</button
              >
            </div>
          {/each}
        </div>
      {:else}
        <p class="muted tiny" style="margin:12px 0 0">No saved profiles yet.</p>
      {/if}
    </section>
  </div>
</div>

<style>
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
