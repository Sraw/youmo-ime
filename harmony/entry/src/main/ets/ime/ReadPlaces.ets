// The places of the code row a screen reader finds: each syllable where it is drawn and, the row grown, the whole input.

/** vp of the grown row kept past the code's end, for a tap there. */
export const PAST_END = 48;

/** vp; syllable -1: the whole input. */
export interface ReadPlace {
  left: number;
  wide: number;
  said: string;
  syllable: number;
}

/** [boxes]: where each syllable is drawn, and how wide; [said]: each one's own letters; [width]: the row's. The whole
 *  input is past the code's end or, [lastMiddle] given (syllables beside the code, no room past it), the last letter's
 *  right half, as a tap has it. */
export function readPlaces(boxes: number[][], said: string[], width: number, grown: boolean, lastMiddle?: number): ReadPlace[] {
  const end = lastMiddle ?? Math.max(0, width - PAST_END);
  const places = boxes.map((box: number[], i: number): ReadPlace => ({
    left: box[0], wide: grown ? Math.max(1, Math.min(end - box[0], box[1])) : box[1], syllable: i,
    said: `${said[i]}，第 ${i + 1} 个音节，共 ${boxes.length} 个`
  }));
  if (grown) {
    places.push({ left: end, wide: Math.max(1, width - end), syllable: -1, said: '整句' });
  }
  return places;
}
