import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ApplyReport,
  Caps,
  ColorPreset,
  ColorSettings,
  Crosshair,
  CrosshairPreset,
  General,
  MonitorInfo,
  Snapshot,
} from "./types";
import { DEFAULT_CROSSHAIR, NEUTRAL_COLOR } from "./types";

export const app = $state({
  ready: false,
  color: { ...NEUTRAL_COLOR } as ColorSettings,
  crosshair: { ...DEFAULT_CROSSHAIR } as Crosshair,
  crosshairEnabled: false,
  general: {
    apply_color_on_start: true,
    crosshair_on_start: false,
    reset_color_on_exit: true,
    minimize_to_tray: true,
    hotkey_crosshair: "Alt+X",
    hotkey_color: "Alt+C",
  } as General,
  caps: { matrix: false, version: "" } as Caps,
  monitors: [] as MonitorInfo[],
  crosshairPresets: [] as CrosshairPreset[],
  colorPresets: [] as ColorPreset[],
  notice: "",
});

let noticeTimer: ReturnType<typeof setTimeout> | undefined;
export function notify(text: string, ms = 3200) {
  app.notice = text;
  clearTimeout(noticeTimer);
  if (text) noticeTimer = setTimeout(() => (app.notice = ""), ms);
}

export async function load() {
  const snap = await invoke<Snapshot>("get_state");
  app.color = snap.config.color;
  app.crosshair = snap.config.crosshair;
  app.general = snap.config.general;
  app.crosshairPresets = snap.config.crosshair_presets;
  app.colorPresets = snap.config.color_presets;
  app.crosshairEnabled = snap.crosshair_enabled;
  app.caps = snap.caps;
  app.monitors = snap.monitors;
  app.ready = true;

  // Tray menu and global hotkeys change state behind the UI's back.
  await listen<boolean>("crosshair-toggled", (e) => (app.crosshairEnabled = e.payload));
  await listen<boolean>("color-toggled", (e) => (app.color.enabled = e.payload));
}

// Sliders fire far faster than a gamma ramp needs to be rewritten. Coalesce to
// one call per animation frame and keep the last value.
function rafThrottle<T>(fn: (value: T) => void) {
  let queued: T | undefined;
  let scheduled = false;
  return (value: T) => {
    queued = value;
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(() => {
      scheduled = false;
      if (queued !== undefined) fn(queued);
    });
  };
}

const pushColor = rafThrottle<ColorSettings>(async (settings) => {
  const report = await invoke<ApplyReport>("apply_color", { settings });
  if (report.message) notify(report.message, 6000);
});

export function applyColor() {
  pushColor({ ...$state.snapshot(app.color) });
}

export async function resetColor() {
  const fresh = { ...NEUTRAL_COLOR };
  app.color = fresh;
  await invoke<ApplyReport>("reset_color");
  notify("Colour reset to neutral");
}

const pushCrosshair = rafThrottle<Crosshair>((cfg) => {
  invoke("set_crosshair", { cfg });
});

export function applyCrosshair() {
  pushCrosshair({ ...$state.snapshot(app.crosshair) } as Crosshair);
}

export async function setCrosshairEnabled(enabled: boolean) {
  app.crosshairEnabled = enabled;
  await invoke("set_crosshair_enabled", { enabled });
}

export async function saveCrosshairPreset(name: string) {
  app.crosshairPresets = await invoke("save_crosshair_preset", { name });
  notify(`Saved "${name}"`);
}

export async function deleteCrosshairPreset(name: string) {
  app.crosshairPresets = await invoke("delete_crosshair_preset", { name });
}

export function loadCrosshairPreset(preset: CrosshairPreset) {
  app.crosshair = { ...preset.crosshair };
  applyCrosshair();
  notify(`Loaded "${preset.name}"`);
}

export async function saveColorPreset(name: string) {
  app.colorPresets = await invoke("save_color_preset", { name });
  notify(`Saved "${name}"`);
}

export async function deleteColorPreset(name: string) {
  app.colorPresets = await invoke("delete_color_preset", { name });
}

export function loadColorPreset(preset: ColorPreset) {
  app.color = { ...preset.color };
  applyColor();
  notify(`Loaded "${preset.name}"`);
}

export async function exportCrosshair(): Promise<string> {
  return invoke<string>("export_crosshair");
}

export async function importCrosshair(code: string) {
  app.crosshair = await invoke<Crosshair>("import_crosshair", { code });
  notify("Crosshair imported");
}

export async function saveGeneral() {
  await invoke("set_general", { general: { ...$state.snapshot(app.general) } });
}

export async function quit() {
  await invoke("quit_app");
}
