// The code row's line (OverApp): where a finger is in it, and what of it fits.

function edgesOf(text: string): number[] {
  const edges: number[] = [0];
  for (const c of text) {
    edges.push(edges[edges.length - 1] + c.length);
  }
  return edges;
}

/** The first character edge of [text] whose rest, "…" before it, is no wider than [room] by [width], its end where none
 *  is: searched by halves, as [nearestEdge]. */
export function startThatFits(text: string, room: number, width: (rest: string) => number): number {
  const edges = edgesOf(text);
  let lo = 0;
  let hi = edges.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (width(`…${text.substring(edges[mid])}`) > room) {
      lo = mid + 1;
    } else {
      hi = mid;
    }
  }
  return edges[lo];
}

/** The character edge of [text] nearest [x], the one before on a tie: a UTF-16 index on a code point's edge. [width]
 *  measures a start of the text, which only grows wider: searched by halves, each measure being a layout of the line. */
export function nearestEdge(text: string, x: number, width: (start: string) => number): number {
  const edges = edgesOf(text);
  let lo = 0;
  let hi = edges.length - 1;
  let before = 0;
  let after = width(text);
  if (x >= after) {
    return edges[hi];
  }
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    const w = width(text.substring(0, edges[mid]));
    if (w <= x) {
      lo = mid;
      before = w;
    } else {
      hi = mid;
      after = w;
    }
  }
  return after - x < x - before ? edges[hi] : edges[lo];
}
