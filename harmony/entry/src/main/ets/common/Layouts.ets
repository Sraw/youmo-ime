// The user's own layouts: each a file of the data directory the app writes, read by the keyboard where it is chosen; what
// the keyboard draws, with no engine's library, so unit tests load it. The 布局 page's rules and texts, and an input method's
// 键盘, are the engine's (LayoutPage).
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import type { LayoutUse, UserLayout } from 'libyoumo_ohos.so';
import { noFile } from './Files';
import { SEMICOLON_SCHEMES } from './InputMethods';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// AppPrefs' keys; the keyboards' values are KEYBOARDS' and Custom
export const PINYIN_KEYBOARD = 'pinyin_keyboard';
export const PINYIN_LAYOUT = 'pinyin_keyboard_layout';
export const SHUANGPIN_KEYBOARD = 'shuangpin_keyboard';
export const SHUANGPIN_LAYOUT = 'shuangpin_keyboard_layout';
export const ENGLISH_KEYBOARD = 'english_keyboard';
export const ENGLISH_LAYOUT = 'english_keyboard_layout';
// the 码表's one choice before each had its own, '' the full keyboard: one not chosen for since is still on it
export const TABLE_LAYOUT = 'table_keyboard_layout';
// each 码表 by its input method, and what the settings and OfferedLayouts call it
export const TABLES: Map<string, string> = new Map([
  ['engine-wubi', 'wubi'], ['engine-cangjie', 'cangjie'], ['engine-ziranma', 'ziranma'], ['engine-erbi', 'erbi'],
  ['engine-wubipinyin', 'wubipinyin']
]);
export const TABLE_IMS: string[] = Array.from(TABLES.keys());

export function tableKeyboardKey(im: string): string {
  return `${TABLES.get(im)}_keyboard`;
}

export function tableLayoutKey(im: string): string {
  return `${tableKeyboardKey(im)}_layout`;
}

export const TABLE_KEYS: string[] = TABLE_IMS.map(tableKeyboardKey).concat(TABLE_IMS.map(tableLayoutKey));
export const NUMBER_LAYOUT = 'number_keyboard_layout';
export const SYMBOLS_LAYOUT = 'symbols_panel_layout';
export const LAYOUTS_OFFERED = 'keyboard_layouts_offered';
// the layouts' files' generation: one changed is read again
export const LAYOUTS_GEN = 'layouts_gen';
export const FULL = 'Full';
export const NINE_KEYS = 'NineKeys';
export const CUSTOM = 'Custom';

// CustomLayoutFiles'
const MAX_ID = 32;

// the slot every 码表 shared, still a line of [LAYOUTS_OFFERED]
const TABLE = 'table';
// what a layout is chosen for, as OfferedLayouts stores them: the 布局 page offers these alone (ffi-ohos's boards::SLOTS)
export const SLOTS: string[] = ['pinyin', 'shuangpin', 'english'].concat(TABLE_IMS);
// 双拼's scheme with a keyboard of its own: a layout chosen for 双拼 waits for another
export const OWN_KEYBOARD = 'Luan17';
// the family of a layout made from 乱序17
const LUAN17 = 'luan17';
// the panels by family
export const PANELS: string[] = ['number', 'symbols'];

export type LayoutReader = (text: string) => UserLayout | null;

// as a backup has them
export const LAYOUTS_DIR = 'layouts';

// the data directory's files
export interface LayoutFiles {
  read(name: string): string;
  write(name: string, text: string): void;
  remove(name: string): void;
  // [dir]'s, itself when none is given; none where [dir] is not there
  list(dir?: string): string[];
  // a file made and deleted; throws where the directory takes none
  probe(): void;
}

// what the settings hold of them
export interface LayoutChoice {
  pinyinKeyboard: string;
  pinyinLayout: string;
  shuangpinKeyboard: string;
  shuangpinLayout: string;
  // 双拼's scheme, by the engine's name
  readonly scheme: string;
  englishKeyboard: string;
  englishLayout: string;
  tableLayout: string;
  // by the input method, '' where never chosen
  tableKeyboards: Record<string, string>;
  tableLayouts: Record<string, string>;
  numberLayout: string;
  symbolsLayout: string;
  layoutsOffered: string;
}

export type LayoutWrite = [string, preferences.ValueType];

export function validId(id: string): boolean {
  return id.length <= MAX_ID && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(id);
}

// only of a validId: nothing in it to leave the directory with
export function layoutFile(id: string): string {
  if (!validId(id)) {
    throw new Error(`not a layout id: ${id}`);
  }
  return `${LAYOUTS_DIR}/${id}.xml`;
}

// a file's layout, undefined in [layout] where it does not read: shown so, and only deleted
export class LayoutEntry {
  readonly id: string;
  readonly text: string;
  readonly layout: UserLayout | undefined;
  // the file itself could not be read, for now: what is in it may be good
  readonly waits: boolean;

  constructor(id: string, text: string, layout: UserLayout | undefined, waits: boolean = false) {
    this.id = id;
    this.text = text;
    this.layout = layout;
    this.waits = waits;
  }

  get name(): string {
    return this.layout?.name ?? this.id;
  }

  // a file of another id is not this layout
  static of(id: string, text: string, read: LayoutReader): LayoutEntry {
    let layout: UserLayout | null = null;
    try {
      layout = read(text);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'layout %{public}s: %{public}s', id, (e as Error).message);
    }
    return new LayoutEntry(id, text, layout !== null && layout.id === id ? layout : undefined);
  }
}

// every layout by name; throws while the directory cannot be listed, told apart from none
export function layoutsIn(files: LayoutFiles, read: LayoutReader): LayoutEntry[] {
  const out: LayoutEntry[] = [];
  files.list(LAYOUTS_DIR).forEach((file: string) => {
    const name = `${LAYOUTS_DIR}/${file}`;
    if (file.endsWith('.xml.tmp')) {
      return;
    }
    const id = /^(.*)\.xml$/.exec(file)?.[1] ?? '';
    if (!validId(id)) {
      return;
    }
    try {
      out.push(LayoutEntry.of(id, files.read(name), read));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'layout %{public}s: %{public}s', id, (e as Error).message);
      out.push(new LayoutEntry(id, '', undefined, true));
    }
  });
  const order = (a: string, b: string): number => a < b ? -1 : a > b ? 1 : 0;
  return out.sort((a: LayoutEntry, b: LayoutEntry) => order(a.name, b.name) || order(a.id, b.id));
}

// the saves a process that stopped midway left; the layouts page's, in the app that writes them, where none is being written
// now: the keyboard's process would take one from under a save
export function sweepLayouts(files: LayoutFiles): void {
  files.list(LAYOUTS_DIR).filter((file: string) => file.endsWith('.xml.tmp'))
    .forEach((file: string) => files.remove(`${LAYOUTS_DIR}/${file}`));
}

// the 布局 page's settings (layout_page::KEYS) as stored, those not set left out
export function layoutSettings(c: LayoutChoice): Record<string, string> {
  const all: Record<string, string> = {};
  const set: string[][] = [
    [PINYIN_KEYBOARD, c.pinyinKeyboard], [SHUANGPIN_KEYBOARD, c.shuangpinKeyboard], [ENGLISH_KEYBOARD, c.englishKeyboard],
    [PINYIN_LAYOUT, c.pinyinLayout], [SHUANGPIN_LAYOUT, c.shuangpinLayout], [ENGLISH_LAYOUT, c.englishLayout], [TABLE_LAYOUT, c.tableLayout],
    [LAYOUTS_OFFERED, c.layoutsOffered], [NUMBER_LAYOUT, c.numberLayout], [SYMBOLS_LAYOUT, c.symbolsLayout]
  ];
  TABLE_IMS.forEach((im: string) => set.push([tableKeyboardKey(im), c.tableKeyboards[im] ?? ''], [tableLayoutKey(im), c.tableLayouts[im] ?? '']));
  set.filter((kv: string[]) => kv[1].length > 0).forEach((kv: string[]) => all[kv[0]] = kv[1]);
  return all;
}

// a 码表 no keyboard was chosen for by itself: on the one they shared
function shares(c: LayoutChoice, slot: string): boolean {
  return slot === TABLE || (TABLES.has(slot) && (c.tableKeyboards[slot] ?? '').length === 0);
}

export function keyboardOf(c: LayoutChoice, slot: string): string {
  return shares(c, slot) ? (c.tableLayout.length > 0 ? CUSTOM : FULL) : TABLES.has(slot) ? c.tableKeyboards[slot] : slot === 'english' ? c.englishKeyboard : slot === 'shuangpin' ? c.shuangpinKeyboard : c.pinyinKeyboard;
}

// the layout [slot] chose, '' for a keyboard of the app's
export function layoutOf(c: LayoutChoice, slot: string): string {
  return keyboardOf(c, slot) !== CUSTOM ? '' : slot === 'english' ? c.englishLayout :
    slot === 'shuangpin' ? c.shuangpinLayout : shares(c, slot) ? c.tableLayout : TABLES.has(slot) ? c.tableLayouts[slot] ?? '' : c.pinyinLayout;
}

function waits(c: LayoutChoice, slot: string): boolean {
  return slot === 'shuangpin' && c.scheme === OWN_KEYBOARD;
}

// 乱序17's, chosen for 双拼 under another scheme, waits for 乱序17
function waitsFor17(slot: string, l: UserLayout | undefined): boolean {
  return slot === 'shuangpin' && l !== undefined && l.family === LUAN17 && l.problems.length === 0;
}

// as the engine's library judged it (ImKeyboards), for 双拼's scheme
function useOf(c: LayoutChoice, slot: string, l: UserLayout | undefined): LayoutUse | undefined {
  const uses = (l?.uses ?? []).filter((u: LayoutUse) => u.slot === slot);
  return uses.find((u: LayoutUse) => u.scheme === c.scheme) ??
    uses.find((u: LayoutUse) => u.scheme === (SEMICOLON_SCHEMES.has(c.scheme) ? 'MS' : ''));
}

export function usable(c: LayoutChoice, slot: string, l: UserLayout | undefined): boolean {
  return useOf(c, slot, l)?.usable ?? false;
}

// what is drawn in a layout's place where it cannot be, and stored once it is deleted
export function baseOf(c: LayoutChoice, slot: string, l: UserLayout | undefined): string {
  return useOf(c, slot, l)?.back ?? FULL;
}

export function panelLayout(c: LayoutChoice, panel: string): string {
  return panel === 'number' ? c.numberLayout : c.symbolsLayout;
}

export function panelDraws(panel: string, l: UserLayout | undefined): boolean {
  return l !== undefined && l.family === panel && l.problems.length === 0;
}

// the keyboard's layouts as chosen, each read once while its file is as it was
export class ChosenLayouts {
  private readonly reader: LayoutReader;
  private gen: number = -1;
  private readonly kept: Map<string, LayoutEntry> = new Map();
  // of the files before this generation, for one that does not read now
  private readonly before: Map<string, LayoutEntry> = new Map();
  // what each typed on, a layout of the user's as the app's keyboard it stands for
  pinyinKeyboard: string = FULL;
  shuangpinKeyboard: string = FULL;
  englishKeyboard: string = FULL;
  // drawn in place of the app's board: pinyin's, 双拼's, English's letters (a password's too), the panels'
  pinyin: LayoutEntry | undefined = undefined;
  shuangpin: LayoutEntry | undefined = undefined;
  english: LayoutEntry | undefined = undefined;
  // each 码表's, by its input method
  readonly tables: Map<string, LayoutEntry> = new Map();
  private readonly tableKeyboards: Map<string, string> = new Map();
  number: LayoutEntry | undefined = undefined;
  symbols: LayoutEntry | undefined = undefined;

  constructor(reader: LayoutReader) {
    this.reader = reader;
  }

  // true where another layout is drawn than before
  choose(c: LayoutChoice, gen: number, files: LayoutFiles): boolean {
    if (gen !== this.gen) {
      this.kept.forEach((e: LayoutEntry, id: string) => this.before.set(id, e));
      this.kept.clear();
      this.gen = gen;
    }
    const was = this.all();
    const pinyin = this.entry(layoutOf(c, 'pinyin'), files);
    this.pinyin = usable(c, 'pinyin', pinyin?.layout) ? pinyin : undefined;
    const shuangpin = this.entry(layoutOf(c, 'shuangpin'), files);
    this.shuangpin = usable(c, 'shuangpin', shuangpin?.layout) ? shuangpin : undefined;
    const english = this.entry(layoutOf(c, 'english'), files);
    this.english = usable(c, 'english', english?.layout) ? english : undefined;
    const typed = (slot: string, chosen: string, drawn: LayoutEntry | undefined, l: UserLayout | undefined): string =>
      chosen !== CUSTOM ? chosen : drawn?.layout?.typedAs ?? baseOf(c, slot, l);
    this.pinyinKeyboard = typed('pinyin', c.pinyinKeyboard, this.pinyin, pinyin?.layout);
    this.shuangpinKeyboard = typed('shuangpin', c.shuangpinKeyboard, this.shuangpin, shuangpin?.layout);
    this.englishKeyboard = typed('english', c.englishKeyboard, this.english, english?.layout);
    TABLE_IMS.forEach((im: string) => {
      const table = this.entry(layoutOf(c, im), files);
      this.tables.delete(im);
      if (table !== undefined && usable(c, im, table.layout)) {
        this.tables.set(im, table);
      }
      this.tableKeyboards.set(im, typed(im, keyboardOf(c, im), this.tables.get(im), table?.layout));
    });
    const panel = (p: string): LayoutEntry | undefined => {
      const e = this.entry(panelLayout(c, p), files);
      return panelDraws(p, e?.layout) ? e : undefined;
    };
    this.number = panel('number');
    this.symbols = panel('symbols');
    return this.all()
      .some((e: LayoutEntry | undefined, i: number) => e !== was[i]);
  }

  private entry(id: string, files: LayoutFiles): LayoutEntry | undefined {
    if (!validId(id)) {
      return undefined;
    }
    const kept = this.kept.get(id);
    if (kept !== undefined) {
      return kept;
    }
    const before = this.before.get(id);
    try {
      const text = files.read(layoutFile(id));
      const read = before?.text === text ? before : LayoutEntry.of(id, text, this.reader);
      this.kept.set(id, read);
      return read;
    } catch (e) {
      // gone: the app's is drawn; not readable for now: the last read, and read again at the next field
      if (noFile(e as Error, () => files.probe())) {
        this.before.delete(id);
        return undefined;
      }
      return before;
    }
  }

  private all(): (LayoutEntry | undefined)[] {
    return [this.pinyin, this.shuangpin, this.english, this.number, this.symbols].concat(TABLE_IMS.map((im: string) => this.tables.get(im)));
  }

  /** What [im] types on where it is a 码表, as [pinyinKeyboard]. */
  tableKeyboard(im: string): string {
    return this.tableKeyboards.get(im) ?? FULL;
  }

  get nine(): boolean {
    return this.pinyinKeyboard === NINE_KEYS;
  }

  // [slot]'s layout's own groups of the letters, for the engine; none where it types as the app's
  ownKeys(slot: string): string[] {
    return (slot === 'shuangpin' ? this.shuangpin : this.tables.get(slot) ?? (TABLES.has(slot) ? undefined : this.pinyin))?.layout?.ownKeys ?? [];
  }

  // the one drawn for [board] (shownBoard's), [slot]'s input method typed with; '' for one that takes none
  drawn(board: string, slot: string): LayoutEntry | undefined {
    if (board === 'Number') {
      return this.number;
    }
    if (board === 'Symbol') {
      return this.symbols;
    }
    const letters = slot === 'english' ? this.english : slot === 'shuangpin' ? this.shuangpin : slot === 'pinyin' ? this.pinyin : this.tables.get(slot);
    const family = board === 'Text' ? 'letters' : board === 'Luan17' ? 'luan17' : board === 'ZhuyinFull' ? 'zhuyin' : board === 'ZhuyinNine' ? 'zhuyin-nine' :
      board.endsWith('Nine') ? 'nine' : /^(Pinyin|Shuangpin|Table)1[48]$/.test(board) ? 'grouped' : '';
    return family !== '' && letters?.layout?.family === family ? letters : undefined;
  }
}

export function keyboardPuts(slot: string, keyboard: string, id: string): LayoutWrite[] {
  const keys = TABLES.has(slot) ? [tableLayoutKey(slot), tableKeyboardKey(slot)] : slot === 'english' ? [ENGLISH_LAYOUT, ENGLISH_KEYBOARD] :
    slot === 'shuangpin' ? [SHUANGPIN_LAYOUT, SHUANGPIN_KEYBOARD] : [PINYIN_LAYOUT, PINYIN_KEYBOARD];
  // the layout first: 'Custom' is never there without it
  const layout: LayoutWrite[] = keyboard === CUSTOM ? [[keys[0], id]] : [];
  return layout.concat([[keys[1], keyboard]]);
}

// the input methods on layout [id] that go back to a keyboard of the app's: all once it is deleted ([by] undefined), or
// those that cannot type on [by] replacing it
export function goingBack(c: LayoutChoice, id: string, by: UserLayout | undefined): string[] {
  return SLOTS.filter((s: string) => layoutOf(c, s) === id && !usable(c, s, by) && (by === undefined || (!waits(c, s) && !waitsFor17(s, by))));
}

// 双拼's scheme chosen, [c] with it: a layout it cannot type on goes back to its base, stored so that it stays there after
// another scheme; one not drawn is left
export function afterScheme(c: LayoutChoice, all: LayoutEntry[]): LayoutWrite[] {
  const l = all.find((e: LayoutEntry) => e.id === layoutOf(c, 'shuangpin'))?.layout;
  return l === undefined || l.problems.length > 0 || goingBack(c, l.id, l).indexOf('shuangpin') < 0 ? [] :
    keyboardPuts('shuangpin', baseOf(c, 'shuangpin', l), '');
}
