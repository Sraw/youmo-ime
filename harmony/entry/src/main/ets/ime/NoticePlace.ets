// The numbers of what is over the app above the keyboard (OverApp); where each goes is ffi-ohos's bar.rs.
import type { window } from '@kit.ArkUI';

// a region told to the system for each letter would be a call a key
const REGION_STEP = 24;
// pet_host.rs's CELL_DP
const HIT_CELL = 4;

/** The code strip holds a label alone (the pack's status, a prompt), no code typed: it makes way for the notice. The
 *  notice going up for it would take its buttons from under a finger. */
export function labelAlone(status: string, aux: string, code: string): boolean {
  return status.length > 0 || code.length === 0 && aux.length > 0;
}

/** The strip's region at [top]: [wide] vp by steps, within the [most] px of the bar; [inset] where the keyboard begins. */
export function stripRegion(density: number, inset: number, top: number, wide: number, high: number, most: number): window.Rect {
  const px = Math.round(Math.ceil(wide / REGION_STEP) * REGION_STEP * density);
  return { left: inset, top: top, width: Math.min(px, most), height: Math.round(high * density) };
}

/** The notice's region, [x] to [high] vp in the band over the keyboard; the panel's top cuts it. */
export function noticeRegion(density: number, inset: number, x: number, y: number, wide: number, high: number): window.Rect {
  const top = Math.round(y * density);
  return {
    left: inset + Math.round(x * density), top: Math.max(0, top),
    width: Math.round(wide * density), height: Math.max(0, top + Math.round(high * density) - Math.max(0, top))
  };
}

/** The side of the cells a pet's touches go by, px: whole ones, as Rust's pet_host makes them. */
export function hitCell(density: number): number {
  return Math.max(1, Math.round(HIT_CELL * density));
}

/** The part of a pet's box [size] px wide that it draws on, each side 0 to 1: left, top, right, bottom; [drawn] in [cell]s. */
export function drawnPart(drawn: (x: number, y: number) => boolean, size: number, cell: number): number[] {
  const n = Math.ceil(size / cell);
  let left = n;
  let top = n;
  let right = 0;
  let bottom = 0;
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      if (drawn((x + 0.5) * cell, (y + 0.5) * cell)) {
        left = Math.min(left, x);
        top = Math.min(top, y);
        right = Math.max(right, x + 1);
        bottom = Math.max(bottom, y + 1);
      }
    }
  }
  return right === 0 ? [0, 0, 1, 1] : [left, top, right, bottom].map((c: number) => Math.min(1, c * cell / size));
}

/** [part] of the box, px of the panel. */
export function drawnRegion(part: number[], left: number, top: number, wide: number, high: number): window.Rect {
  const x = Math.floor(left + part[0] * wide);
  const y = Math.floor(top + part[1] * high);
  return { left: x, top: y, width: Math.ceil(left + part[2] * wide) - x, height: Math.ceil(top + part[3] * high) - y };
}
