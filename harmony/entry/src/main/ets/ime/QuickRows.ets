// A folder's rows of 快速输入's list (QuickListPanel.ets); apart from it so it loads where the engine's library does not
// (unit tests)

export interface QuickRow {
  index: number;
  text: string;
  // its note, or its keyword; '' none
  hint: string;
}

/**
 * The rows at [places] of the whole list, in their order: those of [known] as they are, the rest by [read] (from, many).
 * A folder's rows mostly follow one another, and each run of them is one read, a call into the engine.
 */
export function rowsAt(places: number[], known: QuickRow[], read: (from: number, many: number) => QuickRow[]): QuickRow[] {
  const rows = new Map<number, QuickRow>(known.map((r: QuickRow): [number, QuickRow] => [r.index, r]));
  for (let n = 0; n < places.length;) {
    const from = places[n];
    let many = 0;
    while (places[n + many] === from + many && !rows.has(from + many)) {
      many++;
    }
    if (many > 0) {
      read(from, many).forEach((r: QuickRow) => rows.set(r.index, r));
    }
    n += Math.max(many, 1);
  }
  return places.map((i: number): QuickRow => rows.get(i) ?? { index: i, text: '', hint: '' });
}

/** The first [many] rows of the whole list: those of [known], the first of them, as they are, the rest by [read]. */
export function rowsUpTo(many: number, known: QuickRow[], read: (from: number, many: number) => QuickRow[]): QuickRow[] {
  return known.length >= many ? known.slice(0, many) : known.concat(read(known.length, many - known.length));
}
