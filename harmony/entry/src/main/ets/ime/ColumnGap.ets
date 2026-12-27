// A tap on a scroll column's padding, the keys' gap around its face, reaches no item: the item in sight beside it, as
// iOS's SlotList.hitTest gives it, not one scrolled out of sight there.

/** Whether a tap at [y] (from the list's top, `listTop`) is off the face (`faceTop`..`faceTop + tall`), in the gap. */
export function inGap(y: number, listTop: number, faceTop: number, tall: number): boolean {
  const at = y - (faceTop - listTop);
  return at < 0 || at >= tall;
}

/**
 * The item a tap at [y] (from the list's top, `listTop`) picks: one in the gap is taken to the middle of the first or
 * last item of the face in sight (`faceTop`..`faceTop + tall`, the list scrolled by `off`, `show` items to a face), as
 * items laid out on whole pixels rest a little off their place; -1 for none, the blank face under a short column
 * (`count` items). In sight means at rest: mid-fling it can be the half-hidden item at the edge, as iOS does.
 */
export function gapItem(y: number, listTop: number, faceTop: number, tall: number, off: number, show: number,
  count: number): number {
  if (count === 0) {
    return -1;
  }
  const item = tall / show;
  const at = y - (faceTop - listTop);
  const along = (inGap(y, listTop, faceTop, tall) ? (at < 0 ? item / 2 : tall - item / 2) : at) + off;
  const i = Math.floor(along / item);
  return i >= 0 && i < count ? i : -1;
}

/** Where each column came to rest, past its list's going (another board, a panel over the keys): a list made anew
 *  starts there. By the column and the list it shows; one of no name (the syllables) keeps none. */
export class ColumnPlaces {
  private readonly places: Map<string, number> = new Map();

  rested(side: number, list: string | undefined, item: number): void {
    if (list !== undefined && list.length > 0) {
      this.places.set(`${side}:${list}`, item);
    }
  }

  first(side: number, list: string | undefined): number {
    return this.places.get(`${side}:${list ?? ''}`) ?? 0;
  }

  /** Another field: every column from its first item. */
  toStart(): void {
    this.places.clear();
  }
}
