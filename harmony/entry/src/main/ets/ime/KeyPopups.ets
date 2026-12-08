// A long press's keys laid out and followed by the finger: the ports of Android's PopupKeyboardUi and
// PopupContainerUi (placing), KeyResolving.placesOf and ime-core's PopupFocus. All in px of the page.
import { Box, KeyNode } from './scene/SceneBytes';

// Android's KeyResolving.Places: the row's count, the row's column under the key, the item in focus
export class Places {
  split: number;
  inRow: number;
  focus: number;

  constructor(split: number, inRow: number, focus: number) {
    this.split = split;
    this.inRow = inRow;
    this.focus = focus;
  }
}

// KeyResolver.madeOf then KeyResolving.placesOf, every item kept: a list with no row has none to centre on
export function placesOf(row: number, first: number, focus: number, count: number): Places {
  const f = first >= 0 ? first : (focus < count ? focus : 0);
  if (row === 0) {
    return new Places(0, -1, f);
  }
  const own = focus < row ? focus : Math.floor(row / 2);
  const at = f >= 0 && f < row ? f : (own >= 0 && own < row ? own : Math.floor(row / 2));
  return new Places(row, at, f);
}

export const CANCELLED = -1;
const HYSTERESIS = 0.15;
// less than one: a key's way
const STEP = 0.6;

// ime-core PopupFocus: which item a finger moved from where the popup opened is on, or CANCELLED
export class PopupFocus {
  private readonly rows: number[][];
  private readonly startRow: number;
  private readonly startColumn: number;
  private readonly stepX: number;
  private readonly stepY: number;
  private cancelBelow: number;
  private readonly cancelAt: number;
  private row: number;
  private column: number;
  private x0: number = NaN;
  private y0: number = NaN;

  constructor(rows: number[][], startRow: number, startColumn: number, stepX: number, stepY: number,
    cancelBelow: number, cancelAt: number) {
    this.rows = rows;
    this.startRow = startRow;
    this.startColumn = startColumn;
    this.stepX = stepX;
    this.stepY = stepY;
    this.cancelBelow = cancelBelow;
    this.cancelAt = cancelAt;
    this.row = startRow;
    this.column = startColumn;
  }

  moveTo(x: number, y: number): number {
    if (Number.isNaN(this.x0)) {
      this.x0 = x;
      this.y0 = y;
      // a finger that drifted past the edge while the long press waited is cancelled only going on down from there
      if (!Number.isNaN(this.cancelAt)) {
        this.cancelBelow = Math.max(this.cancelAt - y, HYSTERESIS * this.stepY);
      }
    }
    return this.move(x - this.x0, y - this.y0);
  }

  private move(dx: number, dy: number): number {
    if (dy > this.cancelBelow) {
      return CANCELLED;
    }
    this.row = settle(this.row, this.startRow - dy / this.stepY, this.rows.length);
    const slots = this.rows[this.row];
    this.column = settle(this.column, this.startColumn + dx / this.stepX, slots.length);
    return this.nearest(slots, this.column);
  }

  get focused(): number {
    return this.nearest(this.rows[this.row], this.column);
  }

  // the one toward the first focused on a tie
  private nearest(slots: number[], at: number): number {
    if (slots[at] >= 0) {
      return slots[at];
    }
    let best = -1;
    for (let i = 0; i < slots.length; i++) {
      if (slots[i] < 0) {
        continue;
      }
      if (best < 0 || Math.abs(i - at) < Math.abs(best - at) ||
        (Math.abs(i - at) === Math.abs(best - at) && Math.abs(i - this.startColumn) < Math.abs(best - this.startColumn))) {
        best = i;
      }
    }
    return best < 0 ? CANCELLED : slots[best];
  }
}

// kept at current until past the middle by the slack: a finger on the line between two keys would buzz between them
function settle(current: number, at: number, size: number): number {
  const clamp = (v: number): number => Math.min(Math.max(v, 0), size - 1);
  if (Math.abs(at - current) <= 0.5 + HYSTERESIS) {
    return clamp(current);
  }
  return clamp(Math.round(at));
}

function ownFirst(size: number, own: number): number[] {
  const out = [own];
  for (let i = 0; i < size; i++) {
    if (i !== own) {
      out.push(i);
    }
  }
  return out;
}

// PopupContainerUi.createColumnOrder: centre, right, left
function columnOrder(columns: number, focus: number): number[] {
  const out: number[] = new Array<number>(columns).fill(0);
  let order = 0;
  out[focus] = order++;
  for (let i = 1; i < columns * 2; i++) {
    const sign = i % 2 === 0 ? -1 : 1;
    const next = focus + sign * Math.round(i / 2);
    if (next < 0 || next >= columns) {
      continue;
    }
    out[next] = order++;
  }
  return out;
}

// PopupContainerUi.calcInitialFocusedColumn: by the screen's edge the key's own at that end
function focusColumnOf(columns: number, width: number, outer: Box, trigger: Box): number {
  const middle = Math.floor((columns - 1) / 2);
  const keyLeft = trigger.left + (trigger.right - trigger.left - width) / 2;
  const leftSpace = keyLeft - outer.left;
  const rightSpace = outer.right - (keyLeft + width);
  let best = 0;
  let bestOut = Infinity;
  for (let c = 0; c < columns; c++) {
    const o = Math.max(width * c - leftSpace, width * (columns - c - 1) - rightSpace, 0);
    if (o < bestOut || (o === bestOut && Math.abs(c - middle) < Math.abs(best - middle))) {
      best = c;
      bestOut = o;
    }
  }
  return best;
}

/** PopupKeyboardUi's groups, columns and rows; then, told the keys' width, where they go and in what order. */
export class PopupGrid {
  readonly columns: number;
  private readonly groups: number[][];
  private readonly groupRows: number[];
  readonly rowCount: number;
  private readonly inRow: number;
  private readonly opensOn: number;
  focusColumn: number = 0;
  keyOrders: number[][] = [];
  startRow: number = 0;
  left: number = 0;
  top: number = 0;

  constructor(count: number, split: number, inRow: number, opensOn: number, keyHeight: number, lift: number,
    outer: Box, trigger: Box) {
    this.inRow = inRow;
    this.opensOn = opensOn;
    // a row of the key's own alone (九键's 1) goes in with the rest, which fill their rows
    const ownRow = inRow >= 0 && !(split === 1 && count > 1);
    const at = Math.min(Math.max(ownRow || inRow < 0 ? split : count, 0), count);
    const ranges = [[0, at], [at, count]].filter((r) => r[1] > r[0]);
    this.groups = (ranges.length > 0 ? ranges : [[0, count]]).map((r) => {
      const g: number[] = [];
      for (let i = r[0]; i < r[1]; i++) {
        g.push(i);
      }
      return g;
    });
    // up to 5 a row, rows as even as may be
    let evenly = 0;
    this.groups.slice(ownRow ? 1 : 0).forEach((g) => {
      evenly = Math.max(evenly, Math.ceil(g.length / Math.ceil(g.length / 5)));
    });
    let columns = ownRow ? Math.max(this.groups[0].length, evenly) : evenly;
    const rowsOf = (c: number): number[] => this.groups.map((g) => Math.ceil(g.length / c));
    const sum = (a: number[]): number => a.reduce((x, y) => x + y, 0);
    // rows too tall for the room above the key: wider rows till they fit
    const above = trigger.top - outer.top - lift;
    while (sum(rowsOf(columns)) * keyHeight > above && columns < count) {
      columns++;
    }
    this.columns = columns;
    this.groupRows = rowsOf(columns);
    this.rowCount = sum(this.groupRows);
  }

  place(keyWidth: number, keyHeight: number, lift: number, outer: Box, trigger: Box): void {
    this.focusColumn = focusColumnOf(this.columns, keyWidth, outer, trigger);
    const order = columnOrder(this.columns, this.focusColumn);
    this.keyOrders = [];
    this.groups.forEach((group, g) => {
      // each group round the column in focus, nearest first, its own key first
      const own = group.includes(this.opensOn) ? this.opensOn - group[0] : (g === 0 ? this.inRow : -1);
      const priority = own >= 0 ? ownFirst(group.length, own) : undefined;
      for (let r = 0; r < this.groupRows[g]; r++) {
        const row: number[] = [];
        for (let col = 0; col < this.columns; col++) {
          const at = r * this.columns + order[col];
          const index = group[0] + (priority !== undefined && at < priority.length ? priority[at] : at);
          row.push(index <= group[group.length - 1] ? index : -1);
        }
        this.keyOrders.push(row);
      }
    });
    let start = 0;
    for (let g = 0; g < this.groups.length; g++) {
      if (this.groups[g].includes(this.opensOn)) {
        this.startRow = start;
        break;
      }
      start += this.groupRows[g];
    }
    const width = trigger.right - trigger.left;
    const centred = trigger.left + (width - keyWidth) / 2 - keyWidth * this.focusColumn;
    this.left = Math.min(Math.max(centred, outer.left), outer.right - this.columns * keyWidth);
    this.top = trigger.top - lift - keyHeight * this.rowCount;
  }

  focus(keyWidth: number, keyHeight: number, trigger: Box): PopupFocus {
    const h = trigger.bottom - trigger.top;
    return new PopupFocus(this.keyOrders, this.startRow, this.focusColumn, keyWidth * STEP, keyHeight * STEP, h,
      trigger.bottom - this.top);
  }

  get opened(): number {
    return this.keyOrders[this.startRow][this.focusColumn];
  }
}

// KeyDefaults.TYPING_ROLES and typing(): a key that shows a bubble, unless its preview= says otherwise
const TYPING_ROLES = ['comma', 'period', 'slash', 'at', 'dot', 'domain', 'semicolon', 'star'];

export function bubbles(key: KeyNode): boolean {
  const preview = key.actions.get('preview');
  if (preview === 'on') {
    return true;
  }
  if (preview === 'off') {
    return false;
  }
  return TYPING_ROLES.includes(key.role ?? '') || (key.kind === 'letter' && (key.label ?? '').length > 0);
}
