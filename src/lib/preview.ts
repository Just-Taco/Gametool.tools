import type { Crosshair } from "./types";

export const rgb = (c: [number, number, number]) => `rgb(${c[0]},${c[1]},${c[2]})`;

export const toHex = (c: [number, number, number]) =>
  "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

export const fromHex = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

/**
 * Canvas twin of the Rust rasteriser in src-tauri/src/crosshair.rs.
 * Same geometry: arms run from `gap` to `gap + size` out of centre, the outline
 * is every shape grown by `outline_thickness` and painted underneath.
 */
export function drawCrosshair(
  ctx: CanvasRenderingContext2D,
  c: Crosshair,
  width: number,
  height: number,
  zoom: number,
) {
  ctx.clearRect(0, 0, width, height);
  const cx = width / 2;
  const cy = height / 2;

  const pass = (grow: number, color: string, alpha: number) => {
    if (alpha <= 0) return;
    ctx.globalAlpha = alpha;
    ctx.fillStyle = color;
    ctx.strokeStyle = color;
    const g = grow * zoom;

    if (c.arms && c.size > 0 && c.thickness > 0) {
      const t = c.thickness * zoom;
      const len = c.size * zoom;
      const gap = c.gap * zoom;
      ctx.fillRect(cx + gap - g, cy - t / 2 - g, len + 2 * g, t + 2 * g);
      ctx.fillRect(cx - gap - len - g, cy - t / 2 - g, len + 2 * g, t + 2 * g);
      ctx.fillRect(cx - t / 2 - g, cy + gap - g, t + 2 * g, len + 2 * g);
      if (c.top_arm) {
        ctx.fillRect(cx - t / 2 - g, cy - gap - len - g, t + 2 * g, len + 2 * g);
      }
    }
    if (c.dot && c.dot_size > 0) {
      ctx.beginPath();
      ctx.arc(cx, cy, (c.dot_size * zoom) / 2 + g, 0, Math.PI * 2);
      ctx.fill();
    }
    if (c.circle && c.circle_radius > 0 && c.circle_thickness > 0) {
      ctx.beginPath();
      ctx.lineWidth = c.circle_thickness * zoom + 2 * g;
      ctx.arc(cx, cy, c.circle_radius * zoom, 0, Math.PI * 2);
      ctx.stroke();
    }
  };

  if (c.outline && c.outline_thickness > 0) {
    pass(c.outline_thickness, rgb(c.outline_color), c.outline_opacity);
  }
  pass(0, rgb(c.color), c.opacity);
  ctx.globalAlpha = 1;
}
