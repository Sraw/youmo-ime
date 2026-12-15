// A tap on a scroll column's padding, the keys' gap around its face, reaches no item: the item in sight beside it, as
// iOS's SlotList.hitTest gives it, not one scrolled out of sight there.

/**
 * The item a tap at [y] (from the list's top, `listTop`) picks: the point clamped into the face in sight
 * (`faceTop`..`faceTop + tall`, the list scrolled by `off`, `show` items to a face), then read as an item; -1 for none,
 * the blank face under a short column (`count` items). In sight means at rest: mid-fling the clamp can read the
 * half-hidden item at the edge, as iOS does.
 */
export function gapItem(y: number, listTop: number, faceTop: number, tall: number, off: number, show: number,
  count: number): number {
  if (count === 0) {
    return -1;
  }
  const along = Math.min(Math.max(y - (faceTop - listTop) + off, off), off + tall - 1);
  const i = Math.floor(along / (tall / show));
  return i >= 0 && i < count ? i : -1;
}
