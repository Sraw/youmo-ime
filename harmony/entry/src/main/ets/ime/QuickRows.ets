// A folder's rows of 快速输入's list (QuickListPanel.ets); apart from it so it loads where the engine's library does not
// (unit tests)

export interface QuickRow {
  index: number;
  text: string;
}

/**
 * The rows at [places] of the whole list, in their order: those of [known] as they are, the rest by [read] (from, many).
 * A folder's rows mostly follow one another, and each run of them is one read, a call into the engine.
 */
export function rowsAt(places: number[], known: QuickRow[], read: (from: number, many: number) => string[]): QuickRow[] {
  const texts = new Map<number, string>(known.map((r: QuickRow): [number, string] => [r.index, r.text]));
  for (let n = 0; n < places.length;) {
    const from = places[n];
    let many = 0;
    while (places[n + many] === from + many && !texts.has(from + many)) {
      many++;
    }
    if (many > 0) {
      read(from, many).forEach((text: string, i: number) => texts.set(from + i, text));
    }
    n += Math.max(many, 1);
  }
  return places.map((i: number): QuickRow => ({ index: i, text: texts.get(i) ?? '' }));
}
