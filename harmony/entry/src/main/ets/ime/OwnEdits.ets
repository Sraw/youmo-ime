// Which cursor moves are the keyboard's own edits, apart from the field so it is tested.

/**
 * The places the cursor passes through on the keyboard's edits not yet told back, the last where it stays (UTF-16
 * units, as the field tells them). They are reckoned, not read: the field applies an edit after the call returns, so
 * reading the cursor right after gives where it was. A reply that deletes and then inserts moves it twice, and the
 * field tells each move on its own.
 */
const TOLD_WITHIN_MS = 1000;

export class OwnEdits {
  private places: number[] = [];
  private editedAt: number = 0;
  private readonly now: () => number;

  constructor(now: () => number = Date.now) {
    this.now = now;
  }

  /** An edit: `deleted` before the cursor, then `inserted`; from where the last edit leaves it, else from `at()`. */
  edit(at: () => number, deleted: number, inserted: number): void {
    this.expire();
    this.editedAt = this.now();
    const from = this.places.length > 0 ? this.places[this.places.length - 1] : at();
    if (deleted > 0 && inserted > 0) {
      this.places.push(from - deleted);
    }
    this.places.push(from - deleted + inserted);
  }

  forget(): void {
    this.places = [];
  }

  // a field may tell several moves as one, so a place passed twice can be left behind; moves are told at once, so
  // after that only where the cursor stays is still the edits', not a user's move back to a place passed
  private expire(): void {
    if (this.places.length > 1 && this.now() - this.editedAt > TOLD_WITHIN_MS) {
      this.places = this.places.slice(this.places.length - 1);
    }
  }

  /** Whether a move to begin..end is one of the edits'; the places before it are behind it then. */
  own(begin: number, end: number): boolean {
    this.expire();
    const i = begin === end ? this.places.indexOf(begin) : -1;
    if (i < 0) {
      this.places = [];
      return false;
    }
    this.places = this.places.slice(i);
    return true;
  }
}

/** What deleteForwardSync takes for a deletion, and the UTF-16 units it removes. */
export interface Deletion {
  count: number;
  length: number;
}

/**
 * The engine's deletion of `codePoints` before the cursor (it counts code points, as Android's
 * deleteSurroundingTextInCodePoints) for IME Kit's deleteForwardSync, which counts code points too but an emoji
 * sequence (ZWJ, skin tone, flag, keycap, variation selector) as one: measured on the emulator, e + U+0301 goes in two.
 * A count ending inside a sequence takes it whole.
 */
export function deletionOf(before: string, codePoints: number): Deletion {
  const cps: number[] = [];
  for (let i = 0; i < before.length; i++) {
    const c = before.codePointAt(i) as number;
    // a low half first: what is asked for began inside a pair
    if (!(c >= 0xDC00 && c <= 0xDFFF)) {
      cps.push(c);
    }
    if (c > 0xFFFF) {
      i++;
    }
  }
  // each unit's code points, from the start (only the tail counts, so a cut sequence at the start does no harm)
  const units: number[] = [];
  let i = 0;
  while (i < cps.length) {
    let j = i + 1;
    if (regional(cps[i]) && j < cps.length && regional(cps[j])) {
      j++;
    } else {
      while (j < cps.length) {
        if (extends_(cps[j])) {
          j++;
        } else if (cps[j] === 0x200D && j + 1 < cps.length) {
          j += 2;
        } else {
          break;
        }
      }
    }
    units.push(j - i);
    i = j;
  }
  let count = 0;
  let covered = 0;
  let length = 0;
  for (let u = units.length - 1; u >= 0 && covered < codePoints; u--) {
    covered += units[u];
    count++;
  }
  for (let k = cps.length - covered; k < cps.length; k++) {
    length += cps[k] > 0xFFFF ? 2 : 1;
  }
  // fewer before the cursor than the engine thinks: the rest as the engine counts
  const rest = Math.max(0, codePoints - covered);
  return { count: count + rest, length: length + rest };
}

function regional(c: number): boolean {
  return c >= 0x1F1E6 && c <= 0x1F1FF;
}

// variation selectors, skin tones, the keycap mark, tags
function extends_(c: number): boolean {
  return c === 0xFE0E || c === 0xFE0F || (c >= 0x1F3FB && c <= 0x1F3FF) || c === 0x20E3 || (c >= 0xE0020 && c <= 0xE007F);
}
