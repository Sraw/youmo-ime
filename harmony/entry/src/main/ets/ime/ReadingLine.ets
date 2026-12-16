// ime-core's ReadingLine: a word's pinyin over its characters as one line, as Android's ReadingSpan and iOS's
// CandidateFace lay it out.

/** The least gap between two syllables, of the readings' size: about a space. */
export const READING_GAP = 0.3;

/**
 * ime-core's ReadingLine.place: [advances] of the characters, [widths] of their readings (0: none), [gap] the least between
 * two, px. The syllables one gap apart all along, each as near the middle of its character as that allows; a line wider
 * than the characters widens the word on both sides alike and stands centred over them. Lefts from the word's left.
 */
export function placeReadings(advances: number[], widths: number[], gap: number): ReadingsPlaced {
  const text = advances.reduce((a: number, b: number) => a + b, 0);
  const lefts: (number | undefined)[] = advances.map((): number | undefined => undefined);
  const wanted: number[] = [];
  let before = 0;
  let at = 0;
  advances.forEach((a: number, i: number) => {
    if (widths[i] > 0) {
      wanted.push(before + a / 2 - at - widths[i] / 2);
      at += widths[i];
    }
    before += a;
  });
  const n = wanted.length;
  if (n === 0) {
    return { width: text, textLeft: 0, lefts: lefts };
  }
  // how far each would have to start from the first's start to stand over its character: a line through those, its
  // slope the gap, fitted by least squares
  const mid = (n - 1) / 2;
  const mean = wanted.reduce((a: number, b: number) => a + b, 0) / n;
  let spread = 0;
  let along = 0;
  wanted.forEach((w: number, k: number) => {
    spread += (k - mid) * (k - mid);
    along += (k - mid) * (w - mean);
  });
  const g = n < 2 ? 0 : Math.max(along / spread, gap);
  const line = at + g * (n - 1);
  const width = Math.max(text, line);
  const textLeft = (width - text) / 2;
  // kept over the word, so a line wider than the characters stands centred
  let x = textLeft + Math.min(Math.max(mean - g * mid, -textLeft), text + textLeft - line);
  advances.forEach((a: number, i: number) => {
    if (widths[i] > 0) {
      lefts[i] = x;
      x += widths[i] + g;
    }
  });
  return { width: width, textLeft: textLeft, lefts: lefts };
}

export interface ReadingsPlaced {
  width: number;
  textLeft: number;
  lefts: (number | undefined)[];
}
