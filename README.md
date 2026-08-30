# GameTool

Display colour control and a crosshair overlay for Windows.

Built with Rust, Tauri v2 and Svelte 5.

## Features

### Color

- Saturation (0x to 3x)
- Hue shift
- Brightness, contrast, colour temperature
- Tint colour with strength
- Per-channel red / green / blue gain
- Invert
- Gamma
- Stream wash: a colour layer that shows up in every screen capture
- Presets, plus your own saved profiles

No GPU vendor SDK is used, so it works on NVIDIA, AMD and Intel.

### Crosshair

- Arms, T-shape, centre dot, circle
- Size, thickness, gap, colour, opacity, outline
- Position offset and display picker
- Live preview at 1x to 8x
- Presets and `GT1-` share codes
- Rendered at the exact centre of the screen, click-through, always on top

### Settings

- Toggle whether the crosshair appears in screen captures
- Global hotkeys (default `Alt+X` crosshair, `Alt+C` colour)
- Startup and tray behaviour

## What appears in a screen capture

| Feature | Your monitor | Discord screen share | OBS display capture | OBS game capture |
| --- | --- | --- | --- | --- |
| Stream wash | yes | yes | yes | no |
| Crosshair (capture visible on) | yes | yes | yes | no |
| Crosshair (capture visible off) | yes | no | no | no |
| Saturation, hue, contrast, tint | yes | no | yes | no |
| Gamma | yes | no | no | no |

The colour matrix is applied after the desktop is composed. OBS and screenshots
read the desktop after that step, Discord reads it before, so Discord does not
show it.

The stream wash is a normal window instead, so anything that captures your
windows also captures it. It can add a colour cast and darken or lighten, but it
cannot increase saturation.

Gamma is applied at scanout and never appears in any capture.

To get saturation into a Discord share, turn off
`Settings > Voice & Video > Use our latest technology to capture your screen`.
Discord then uses the same capture method as OBS.

Exclusive fullscreen hides all overlays. Run games in borderless or windowed
fullscreen.

## Memory use

Measured on the release build:

| State | Memory |
| --- | --- |
| Window open | 7 MB (app) + ~215 MB (WebView2 UI) |
| Closed to tray, crosshair running | 7 MB, no WebView2 processes |

The crosshair is a Win32 layered window rather than a second WebView, and
closing the window frees the UI instead of hiding it.

## Install

Download the installer from the
[releases page](https://github.com/Just-Taco/Gametool.tools/releases) and run it.

A portable `.exe` is also attached to each release if you prefer not to install.

## Build from source

Requires Node.js, Rust with the MSVC toolchain, Visual Studio Build Tools and
the Windows SDK.

```bash
npm install
npm run tauri dev
```

```bash
npm run tauri build
```

## Project layout

```
src/                     Svelte UI
  lib/store.svelte.ts    shared state and IPC
  lib/preview.ts         crosshair preview canvas
  lib/tabs/              Color, Crosshair, Settings
src-tauri/src/
  color.rs               colour matrix, Magnification API, gamma ramp
  wash.rs                full-screen wash window
  crosshair.rs           crosshair rasteriser and overlay window
  config.rs              settings file, presets, share codes
  lib.rs                 commands, tray icon, global hotkeys
```

## Notes

- The colour matrix affects the whole desktop, including GameTool's own window.
- Windows rejects very extreme gamma ramps. GameTool reports it when that happens.
- Crosshair sizes are in physical pixels, so they look the same at any DPI scale.
