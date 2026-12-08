// What 生僻字屏蔽's page says and how it saves, as Android's RareCharsFragment; the groups, cells and changes are the
// engine's.

// the app's file key, as PHRASES
export const RARE_CHARS = 'rare_chars';

// libyoumo_ohos.so's, apart so this file loads where the library does not (unit tests)
export interface RareGroupItem {
  level: string;
  total: number;
  held: number;
  unread: number;
  undrawn: number;
}

export interface RareRowItem {
  cell: number;
  title: string;
  level: string;
  count: number;
}

export interface RareFoundItem {
  kind: string;
  text: string;
  level: string;
  rows: RareRowItem[];
}

const NAMES: Record<string, string> = { 'L3': '三级字', 'TRAD': '繁体字', 'OUT': '其它表外字', 'EXT': '扩展区' };
const ABOUT: Record<string, string> = {
  'L3': '多见于人名、地名，平时很少打',
  'TRAD': '简体字对应的繁体写法',
  'OUT': '规范字表以外的异体字、日文汉字等',
  'EXT': '古字、方言字，多数手机显示不了'
};

export function grouped(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+$)/g, ',');
}

export function rareName(level: string): string {
  return NAMES[level] ?? level;
}

export function rareAbout(level: string): string {
  return ABOUT[level] ?? '';
}

export function rareHeld(held: number): string {
  return `已屏蔽 ${grouped(held)} 个字`;
}

export function rareNote(on: boolean, held: number): string {
  return on ? `${rareHeld(held)} · 候选、联想里都不出现 · 改动在离开本页后，下次打开键盘时生效` :
    '关 · 改动在离开本页后，下次打开键盘时生效';
}

// a group's list's notes; [viewOnly]: it may change but the switch is off
export function rareNotes(g: RareGroupItem, viewOnly: boolean): string {
  const notes: string[] = [];
  if (g.unread > 0) {
    notes.push(`另有 ${grouped(g.unread)} 个字没有读音数据，随本组一起屏蔽 / 放行`);
  }
  if (g.undrawn > 0) {
    notes.push(`${grouped(g.undrawn)} 个本机显示不了`);
  }
  if (viewOnly) {
    notes.push('开关关着：只能看');
  }
  return notes.join('\n');
}

// what a search with no rows says
export function rareFoundSaid(query: string, f: RareFoundItem): string {
  switch (f.kind) {
    case 'common':
      return `${f.text}：常用字，不能屏蔽`;
    case 'notOurs':
      return `${f.text}：不是这里管的字`;
    case 'noCell':
      return `${f.text} 不单列（没有读音数据，或本输入法打不出），随「${rareName(f.level)}」一起屏蔽 / 放行`;
    default:
      return f.rows.length === 0 ? `没有读 ${query.trim()} 的字` : '';
  }
}

// a step's, of more cells than the one under the finger; '' where none changed
export function rareChanged(before: number, after: number): string {
  return after > before ? rareHeld(after - before) : after < before ? `已放行 ${grouped(before - after)} 个字` : '';
}

// where a letter's row is, the nearest before it where the group has none, else the first
export function rareLetterAt(rows: RareRowItem[], letter: string): number {
  let at = -1;
  for (let i = 0; i < rows.length; i++) {
    if (rows[i].cell < 0 && (at < 0 || rows[i].title <= letter)) {
      at = i;
    }
  }
  return at;
}

// DragRange: the cells from the one long-pressed to the finger show the opposite of its state, those left as they were
export class RareDrag {
  readonly target: boolean;
  private readonly start: number;
  private from: number;
  private to: number;

  constructor(start: number, held: boolean) {
    this.start = start;
    this.from = start;
    this.to = start;
    this.target = !held;
  }

  moveTo(position: number): void {
    this.from = Math.min(this.start, position);
    this.to = Math.max(this.start, position);
  }

  covers(position: number): boolean {
    return position >= this.from && position <= this.to;
  }

  // the cells it changes
  changes(rows: RareRowItem[], held: (cell: number) => boolean): number[] {
    return rows.slice(this.from, this.to + 1).map((r: RareRowItem) => r.cell)
      .filter((cell: number) => cell >= 0 && held(cell) !== this.target);
  }
}

export interface RareFile {
  rareChars: string;
  rareCharsOk: boolean;
}

export interface RareStore {
  read(): RareFile;
  put(key: string, value: string): Promise<void>;
}

// the page's doors a save needs
export interface RareEdited {
  changes(): number;
  updated(file: string): string;
  saved(file: string, sent: number): void;
}

// The page left: its changes laid over the file as it is then, taken off the page once written. One at a time, as a
// second would send the first's again; with none under way the file is written before this returns, for the page under
// it to read. What does not read is not written over, and the changes stay for the next time.
export class RareSaves {
  private running: Promise<void> | undefined = undefined;

  save(store: RareStore, page: RareEdited): Promise<void> {
    const before = this.running;
    const next = before === undefined ? this.now(store, page) : before.catch(() => {}).then(() => this.now(store, page));
    this.running = next;
    const ended = (): void => {
      if (this.running === next) {
        this.running = undefined;
      }
    };
    next.then(ended, ended);
    return next;
  }

  private async now(store: RareStore, page: RareEdited): Promise<void> {
    const sent = page.changes();
    if (sent === 0) {
      return;
    }
    const file = store.read();
    if (!file.rareCharsOk) {
      throw new Error('读不出生僻字屏蔽的设置');
    }
    const text = page.updated(file.rareChars);
    await store.put(RARE_CHARS, text);
    page.saved(text, sent);
  }
}
