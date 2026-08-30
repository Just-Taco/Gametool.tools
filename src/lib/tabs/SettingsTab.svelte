<script lang="ts">
  import Switch from "../Switch.svelte";
  import { app, applyCrosshair, notify, quit, saveGeneral } from "../store.svelte";

  let recording: "crosshair" | "color" | null = $state(null);

  /** Turn a keypress into a Tauri accelerator string like "Alt+Shift+X". */
  function record(target: "crosshair" | "color") {
    recording = target;
    const handler = (e: KeyboardEvent) => {
      e.preventDefault();
      if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;

      window.removeEventListener("keydown", handler, true);
      recording = null;
      if (e.key === "Escape") return;

      const mods: string[] = [];
      if (e.ctrlKey) mods.push("Ctrl");
      if (e.altKey) mods.push("Alt");
      if (e.shiftKey) mods.push("Shift");
      if (e.metaKey) mods.push("Super");

      const code = e.code;
      const key = code.startsWith("Key")
        ? code.slice(3)
        : code.startsWith("Digit")
          ? code.slice(5)
          : code;

      const combo = [...mods, key].join("+");
      if (target === "crosshair") app.general.hotkey_crosshair = combo;
      else app.general.hotkey_color = combo;
      saveGeneral();
      notify(`Bound to ${combo}`);
    };
    window.addEventListener("keydown", handler, true);
  }

  function clearHotkey(target: "crosshair" | "color") {
    if (target === "crosshair") app.general.hotkey_crosshair = "";
    else app.general.hotkey_color = "";
    saveGeneral();
  }
</script>

<div class="columns">
  <div class="stack">
  <section class="glass card">
    <h2>Streaming &amp; capture</h2>
    <p class="sub">What your viewers see, versus what only you see.</p>

    <Switch
      bind:checked={app.crosshair.visible_to_capture}
      label="Crosshair visible to capture"
      hint="on = OBS and capture cards see it, off = your monitor only"
      onchange={applyCrosshair}
    />

    <div class="divider"></div>

    <ul class="notes">
      <li>
        <b>Crosshair</b> is a layered desktop window, so <b>Display Capture</b> and
        <b>Window Capture</b> pick it up. OBS <b>Game Capture</b> hooks the game itself and
        will not, no matter what this switch says.
      </li>
      <li>
        <b>Colour matrix</b> (saturation, hue, tint, contrast, temperature) is a
        post-composition pass. Screenshots, OBS display capture and capture cards see it.
        <b>Discord's screen share does not</b> - it reads the desktop before that pass.
      </li>
      <li>
        <b>Stream wash</b> is a real window over every display, so it shows up anywhere
        your other windows do, Discord included. It can add a colour cast and darken or
        lighten, but blending can never raise saturation.
      </li>
      <li>
        <b>Gamma</b> runs at scanout - your monitor changes and no capture ever sees it.
      </li>
      <li>
        Exclusive fullscreen bypasses the desktop compositor and hides every overlay. Run
        the game <b>borderless</b> or <b>windowed fullscreen</b> - the usual advice for
        streaming anyway.
      </li>
    </ul>
  </section>
  <section class="glass card">
    <h2>Startup &amp; behaviour</h2>
    <p class="sub">How GameTool behaves when it opens and closes.</p>
    <div class="stack">
      <Switch
        bind:checked={app.general.apply_color_on_start}
        label="Restore colour profile on launch"
        onchange={saveGeneral}
      />
      <Switch
        bind:checked={app.general.crosshair_on_start}
        label="Load crosshair on launch"
        onchange={saveGeneral}
      />
      <Switch
        bind:checked={app.general.reset_color_on_exit}
        label="Reset colour when GameTool quits"
        hint="stops the desktop staying tinted after you close it"
        onchange={saveGeneral}
      />
      <Switch
        bind:checked={app.general.minimize_to_tray}
        label="Close button parks in the tray"
        hint="frees the UI's memory, keeps the crosshair and colour running"
        onchange={saveGeneral}
      />
    </div>
  </section>
  </div>

  <div class="stack">
  <section class="glass card">
    <h2>Hotkeys</h2>
    <p class="sub">Work anywhere, including inside a game.</p>

    <div class="stack">
      <div class="spread">
        <div>
          <div style="font-size:12.5px;font-weight:550">Toggle crosshair</div>
          <div class="muted tiny">load / unload the overlay</div>
        </div>
        <div class="row" style="gap:6px">
          <button class="btn tiny mono" style="min-width:96px" onclick={() => record("crosshair")}>
            {recording === "crosshair" ? "press keys..." : app.general.hotkey_crosshair || "none"}
          </button>
          <button class="btn ghost tiny" onclick={() => clearHotkey("crosshair")}>✕</button>
        </div>
      </div>

      <div class="spread">
        <div>
          <div style="font-size:12.5px;font-weight:550">Toggle colour profile</div>
          <div class="muted tiny">flip your profile on and off</div>
        </div>
        <div class="row" style="gap:6px">
          <button class="btn tiny mono" style="min-width:96px" onclick={() => record("color")}>
            {recording === "color" ? "press keys..." : app.general.hotkey_color || "none"}
          </button>
          <button class="btn ghost tiny" onclick={() => clearHotkey("color")}>✕</button>
        </div>
      </div>
    </div>
  </section>
  <section class="glass card">
    <h2>About</h2>
    <p class="sub">GameTool {app.caps.version}</p>
    <ul class="notes">
      <li>
        Rust + Tauri v2 + Svelte 5. The UI is one WebView2 instance; the crosshair is a
        native layered window, not a second browser, which is where the memory savings
        come from.
      </li>
      <li>
        Colour: {app.caps.matrix ? "compositor colour matrix active" : "colour matrix unavailable"}.
        Vendor-neutral - no NVIDIA, AMD or Intel SDK involved.
        Displays detected: {app.monitors.length}.
      </li>
      <li>Settings live in a small JSON file under your app-config folder.</li>
    </ul>

    <div class="divider"></div>
    <div class="row">
      <button class="btn" style="flex:1" onclick={quit}>Quit GameTool</button>
    </div>
    <p class="muted tiny" style="margin:10px 0 0">
      Quitting restores your colour settings if the switch above is on.
    </p>
  </section>
  </div>
</div>

<style>
  .notes {
    margin: 0;
    padding-left: 16px;
    display: grid;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
  }

  .notes b {
    color: var(--ink);
    font-weight: 600;
  }
</style>
