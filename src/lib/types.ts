// Mirrors the serde structs in src-tauri/src. Field names are snake_case
// because that is what serde emits.

export type ColorSettings = {
  enabled: boolean;
  // colour matrix - the compositor applies these, so capture sees them
  saturation: number;
  brightness: number;
  contrast: number;
  hue: number;
  temperature: number;
  tint: [number, number, number];
  tint_strength: number;
  red: number;
  green: number;
  blue: number;
  invert: boolean;
  // overlay wash - a real window, so every capture path sees it
  wash: [number, number, number];
  wash_strength: number;
  // scanout only - your monitor changes, a capture does not
  gamma: number;
};

export type Crosshair = {
  arms: boolean;
  top_arm: boolean;
  dot: boolean;
  circle: boolean;
  size: number;
  thickness: number;
  gap: number;
  dot_size: number;
  circle_radius: number;
  circle_thickness: number;
  color: [number, number, number];
  opacity: number;
  outline: boolean;
  outline_thickness: number;
  outline_color: [number, number, number];
  outline_opacity: number;
  offset_x: number;
  offset_y: number;
  monitor: number;
  visible_to_capture: boolean;
};

export type General = {
  apply_color_on_start: boolean;
  crosshair_on_start: boolean;
  reset_color_on_exit: boolean;
  minimize_to_tray: boolean;
  hotkey_crosshair: string;
  hotkey_color: string;
};

export type CrosshairPreset = { name: string; crosshair: Crosshair };
export type ColorPreset = { name: string; color: ColorSettings };

export type MonitorInfo = {
  index: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  primary: boolean;
};

export type Caps = {
  /// compositor accepted a colour matrix, i.e. capture-visible colour works
  matrix: boolean;
  version: string;
};

export type ApplyReport = {
  matrix_ok: boolean;
  ramp_ok: boolean;
  displays: number;
  message: string;
};

export type AppConfig = {
  color: ColorSettings;
  crosshair: Crosshair;
  crosshair_presets: CrosshairPreset[];
  color_presets: ColorPreset[];
  general: General;
};

export type Snapshot = {
  config: AppConfig;
  crosshair_enabled: boolean;
  caps: Caps;
  monitors: MonitorInfo[];
};

export const NEUTRAL_COLOR: ColorSettings = {
  enabled: false,
  saturation: 1,
  brightness: 0,
  contrast: 1,
  hue: 0,
  temperature: 6500,
  tint: [255, 255, 255],
  tint_strength: 0,
  red: 1,
  green: 1,
  blue: 1,
  invert: false,
  wash: [255, 255, 255],
  wash_strength: 0,
  gamma: 1,
};

export const DEFAULT_CROSSHAIR: Crosshair = {
  arms: true,
  top_arm: true,
  dot: true,
  circle: false,
  size: 7,
  thickness: 2,
  gap: 4,
  dot_size: 2,
  circle_radius: 14,
  circle_thickness: 2,
  color: [0, 255, 140],
  opacity: 1,
  outline: true,
  outline_thickness: 1,
  outline_color: [0, 0, 0],
  outline_opacity: 0.65,
  offset_x: 0,
  offset_y: 0,
  monitor: -1,
  visible_to_capture: true,
};
