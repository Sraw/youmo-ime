// The numbers of what is over the app above the keyboard (OverApp); where each goes is ffi-ohos's bar.rs.
import type { window } from '@kit.ArkUI';

// a region told to the system for each letter would be a call a key
const REGION_STEP = 24;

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
