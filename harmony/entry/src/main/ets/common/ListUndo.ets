// 撤销 on the pages of the user's lists: how long it is offered, and what it puts back in a list saved whole.

// how long 撤销 is offered
const UNDO_SHOWN = 8000;

/** The line that offers 撤销, one at a time: [show] is told what it says, '' for none. */
export class UndoOffer {
  private readonly shown: (said: string) => void;
  private back: () => boolean = () => true;
  private made: number = 0;
  private timer: number = -1;

  constructor(shown: (said: string) => void) {
    this.shown = shown;
  }

  /** [back] takes it back, false where it could not; [stays] till it is done or another takes its place. */
  show(said: string, back: () => boolean, stays: boolean = false): number {
    clearTimeout(this.timer);
    this.back = back;
    this.shown(said);
    const n = ++this.made;
    if (!stays) {
      this.timer = setTimeout(() => this.drop(n), UNDO_SHOWN);
    }
    return n;
  }

  take(): void {
    const n = this.made;
    if (this.back()) {
      this.drop(n);
    }
  }

  /** The offer [n], if it is still the one shown; whichever it is without. */
  drop(n: number = this.made): void {
    if (n === this.made) {
      clearTimeout(this.timer);
      this.back = () => true;
      this.shown('');
    }
  }
}

interface Placed<T> {
  at: number;
  item: T;
  text: string;
}

// by [key], one there twice told apart by its turn
function placed<T>(list: T[], key: (item: T) => string): Map<string, Placed<T>> {
  const out = new Map<string, Placed<T>>();
  const times = new Map<string, number>();
  list.forEach((item: T, at: number) => {
    const k = key(item);
    const n = times.get(k) ?? 0;
    times.set(k, n + 1);
    out.set(`${n}:${k}`, { at: at, item: item, text: JSON.stringify(item) });
  });
  return out;
}

/** [now] with the change of [before] into [after] turned back, and nothing else: what was changed since stays. */
export function turnedBack<T>(before: T[], after: T[], now: T[], key: (item: T) => string): T[] {
  const was = placed(before, key);
  const became = placed(after, key);
  const is = placed(now, key);
  const out: T[] = [];
  is.forEach((p: Placed<T>, id: string) => {
    const old = was.get(id);
    if (became.get(id)?.text !== p.text) {
      out.push(p.item);
    } else if (old !== undefined) {
      out.push(old.item);
    }
  });
  was.forEach((p: Placed<T>, id: string) => {
    if (!became.has(id) && !is.has(id)) {
      out.splice(Math.min(p.at, out.length), 0, p.item);
    }
  });
  return out;
}

/** A page's list, saved whole. */
export interface SavedList<T> {
  list: () => T[];
  // the list as the file has it now; false where that did not read
  reread: () => boolean;
  // shown at once; false where it was not kept, the list before shown again
  save: (list: T[]) => Promise<boolean>;
}

/** The deletions and imports of a page's list, each offered back. */
export class ListUndo<T> {
  private readonly page: SavedList<T>;
  private readonly offer: UndoOffer;
  private readonly key: (item: T) => string;

  constructor(page: SavedList<T>, offer: UndoOffer, key: (item: T) => string) {
    this.page = page;
    this.offer = offer;
    this.key = key;
  }

  async change(next: T[], said: string): Promise<void> {
    const before = this.page.list();
    const saved = this.page.save(next);
    const n = this.offer.show(said, () => this.takeBack(before, next, said));
    if (!await saved) {
      this.offer.drop(n);
    }
  }

  private takeBack(before: T[], after: T[], said: string): boolean {
    if (!this.page.reread()) {
      return false;
    }
    this.page.save(turnedBack(before, after, this.page.list(), this.key)).then((kept: boolean) => {
      if (!kept) {
        this.offer.show(said, () => this.takeBack(before, after, said), true);
      }
    });
    return true;
  }
}

export function goneSaid(n: number): string {
  return `已删掉 ${n} 个`;
}
