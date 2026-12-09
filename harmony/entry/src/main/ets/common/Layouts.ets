// The user's own layouts, as Android's 布局 page: each a file of the data directory the app writes, read by the keyboard
// where it is chosen. Which input method may be typed on one, what is stored, and the texts, with no engine's library, so
// unit tests load it.
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import type { LayoutUse, UserLayout } from 'libyoumo_ohos.so';
import { noFile } from './Files';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// AppPrefs' keys; the keyboards' values are KEYBOARDS' and Custom
export const PINYIN_KEYBOARD = 'pinyin_keyboard';
export const PINYIN_LAYOUT = 'pinyin_keyboard_layout';
export const SHUANGPIN_KEYBOARD = 'shuangpin_keyboard';
export const SHUANGPIN_LAYOUT = 'shuangpin_keyboard_layout';
export const ENGLISH_KEYBOARD = 'english_keyboard';
export const ENGLISH_LAYOUT = 'english_keyboard_layout';
export const NUMBER_LAYOUT = 'number_keyboard_layout';
export const SYMBOLS_LAYOUT = 'symbols_panel_layout';
export const LAYOUTS_OFFERED = 'keyboard_layouts_offered';
// the layouts' files' generation: one changed is read again
export const LAYOUTS_GEN = 'layouts_gen';
export const FULL = 'Full';
export const NINE_KEYS = 'NineKeys';
export const CUSTOM = 'Custom';

// CustomLayoutFiles'
export const MAX_LAYOUTS = 100;
const MAX_ID = 32;
const OFFERED_HEADER = '@1';

// the input methods the HarmonyOS keyboard has that choose a keyboard, as OfferedLayouts stores them
export const SLOTS: string[] = ['pinyin', 'shuangpin', 'english'];
const SLOT_NAMES: Record<string, string> = { 'pinyin': '拼音', 'shuangpin': '双拼', 'english': '英文' };
const KEYBOARD_NAMES: Record<string, string> = { 'Keys18': '18 键', 'Keys14': '14 键', 'NineKeys': '九键' };
// 双拼's scheme with a keyboard of its own: a layout chosen for 双拼 waits for another
const OWN_KEYBOARD = 'Luan17';
// the panels by family, and what a sentence calls each
export const PANELS: string[] = ['number', 'symbols'];
const PANEL_NAMES: Record<string, string> = { 'number': '数字键盘', 'symbols': '符号面板' };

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
    // this process writes them, and none is being written now
    if (file.endsWith('.xml.tmp')) {
      files.remove(name);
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

function keyboardOf(c: LayoutChoice, slot: string): string {
  return slot === 'english' ? c.englishKeyboard : slot === 'shuangpin' ? c.shuangpinKeyboard : c.pinyinKeyboard;
}

// the layout [slot] chose, '' for a keyboard of the app's
export function layoutOf(c: LayoutChoice, slot: string): string {
  return keyboardOf(c, slot) !== CUSTOM ? '' : slot === 'english' ? c.englishLayout :
    slot === 'shuangpin' ? c.shuangpinLayout : c.pinyinLayout;
}

function waits(c: LayoutChoice, slot: string): boolean {
  return slot === 'shuangpin' && c.scheme === OWN_KEYBOARD;
}

// as the engine's library judged it (ImKeyboards), for 双拼's scheme
function useOf(c: LayoutChoice, slot: string, l: UserLayout | undefined): LayoutUse | undefined {
  const uses = (l?.uses ?? []).filter((u: LayoutUse) => u.slot === slot);
  return uses.find((u: LayoutUse) => u.scheme === c.scheme) ?? uses.find((u: LayoutUse) => u.scheme === '');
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

export function panelPut(panel: string, id: string): LayoutWrite {
  return [panel === 'number' ? NUMBER_LAYOUT : SYMBOLS_LAYOUT, id];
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
    const was = [this.pinyin, this.shuangpin, this.english, this.number, this.symbols];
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
    const panel = (p: string): LayoutEntry | undefined => {
      const e = this.entry(panelLayout(c, p), files);
      return panelDraws(p, e?.layout) ? e : undefined;
    };
    this.number = panel('number');
    this.symbols = panel('symbols');
    return [this.pinyin, this.shuangpin, this.english, this.number, this.symbols]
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

  get nine(): boolean {
    return this.pinyinKeyboard === NINE_KEYS;
  }

  // pinyin's layout's own groups of the letters, for the engine; none where it types as the app's
  get ownKeys(): string[] {
    return this.pinyin?.layout?.ownKeys ?? [];
  }

  // the one drawn for [board] (shownBoard's), [slot]'s input method typed with; '' for one that takes none
  drawn(board: string, slot: string): LayoutEntry | undefined {
    if (board === 'Number') {
      return this.number;
    }
    if (board === 'Symbol') {
      return this.symbols;
    }
    const letters = slot === 'english' ? this.english : slot === 'shuangpin' ? this.shuangpin : slot === 'pinyin' ? this.pinyin : undefined;
    const family = board === 'Text' ? 'letters' : board.endsWith('Nine') ? 'nine' : /^(Pinyin|Shuangpin)1[48]$/.test(board) ? 'grouped' : '';
    // the zhuyin keys are no layout's
    return board !== 'ZhuyinNine' && letters?.layout?.family === family ? letters : undefined;
  }
}

// OfferedLayouts: which layouts each input method's keyboard choice lists, as 用在… turned them on
export class Offered {
  private readonly slots: Map<string, string[]>;
  // the input methods this keyboard does not have, written back as they were
  private readonly unknown: string[];

  constructor(slots: Map<string, string[]>, unknown: string[]) {
    this.slots = slots;
    this.unknown = unknown;
  }

  // nothing stored, or another head: each one's current layout alone
  static of(c: LayoutChoice): Offered {
    const lines = c.layoutsOffered.split('\n');
    const slots: Map<string, string[]> = new Map();
    const unknown: string[] = [];
    if (lines[0].trim() !== OFFERED_HEADER) {
      SLOTS.forEach((s: string) => slots.set(s, [layoutOf(c, s)].filter(validId)));
      return new Offered(slots, unknown);
    }
    lines.slice(1).forEach((line: string) => {
      const words = line.trim().split(' ').filter((w: string) => w.length > 0);
      if (SLOTS.includes(words[0])) {
        slots.set(words[0], Array.from(new Set((slots.get(words[0]) ?? []).concat(words.slice(1).filter(validId)))));
      } else if (words.length > 0) {
        unknown.push(line.trim());
      }
    });
    return new Offered(slots, unknown);
  }

  ids(slot: string): string[] {
    return this.slots.get(slot) ?? [];
  }

  turn(slot: string, id: string, on: boolean): void {
    const rest = this.ids(slot).filter((i: string) => i !== id);
    this.slots.set(slot, on ? (this.ids(slot).includes(id) ? this.ids(slot) : rest.concat([id])) : rest);
  }

  // deleted, or new under an id left behind: on nowhere
  without(id: string): string {
    SLOTS.forEach((s: string) => this.turn(s, id, false));
    return this.text();
  }

  text(): string {
    return [OFFERED_HEADER].concat(SLOTS.filter((s: string) => this.ids(s).length > 0)
      .map((s: string) => `${s} ${this.ids(s).join(' ')}`), this.unknown).join('\n');
  }
}

// the layouts [slot]'s keyboard choice lists: turned on for it, or its current one
export function listedFor(c: LayoutChoice, slot: string, all: LayoutEntry[]): LayoutEntry[] {
  const on = Offered.of(c).ids(slot);
  return waits(c, slot) ? [] :
    all.filter((e: LayoutEntry) => e.id === layoutOf(c, slot) || (on.includes(e.id) && usable(c, slot, e.layout)));
}

// 用在：… under its card, and 用在…'s ticks
export function usedBy(c: LayoutChoice, id: string, l: UserLayout | undefined): string[] {
  const offered = Offered.of(c);
  return SLOTS.filter((s: string) => layoutOf(c, s) === id || (offered.ids(s).includes(id) && usable(c, s, l)));
}

export function keyboardPuts(slot: string, keyboard: string, id: string): LayoutWrite[] {
  const keys = slot === 'english' ? [ENGLISH_LAYOUT, ENGLISH_KEYBOARD] :
    slot === 'shuangpin' ? [SHUANGPIN_LAYOUT, SHUANGPIN_KEYBOARD] : [PINYIN_LAYOUT, PINYIN_KEYBOARD];
  // the layout first: 'Custom' is never there without it
  const layout: LayoutWrite[] = keyboard === CUSTOM ? [[keys[0], id]] : [];
  return layout.concat([[keys[1], keyboard]]);
}

// 用在… confirmed for [l] over [asked] with [ticked] on: one ticked anew is on and used, one left ticked stays as it is,
// one unticked is off, back on its base where it was in use. [ask] (an import's question): only adds
export function afterTicks(c: LayoutChoice, l: UserLayout, asked: string[], ticked: string[], ask: boolean): LayoutWrite[] {
  const before = usedBy(c, l.id, l);
  const offered = Offered.of(c);
  const out: LayoutWrite[] = [];
  asked.forEach((slot: string) => {
    const on = ticked.includes(slot);
    const was = before.includes(slot) && !ask;
    if (on || was) {
      offered.turn(slot, l.id, on);
    }
    if (on && !was) {
      out.push(...keyboardPuts(slot, CUSTOM, l.id));
    } else if (!on && was && layoutOf(c, slot) === l.id) {
      out.push(...keyboardPuts(slot, baseOf(c, slot, l), ''));
    }
  });
  return [[LAYOUTS_OFFERED, offered.text()] as LayoutWrite].concat(out);
}

// the input methods on layout [id] that go back to a keyboard of the app's: all once it is deleted ([by] undefined), or
// those that cannot type on [by] replacing it
export function goingBack(c: LayoutChoice, id: string, by: UserLayout | undefined): string[] {
  return SLOTS.filter((s: string) => layoutOf(c, s) === id && !usable(c, s, by) && (by === undefined || !waits(c, s)));
}

// [was]: the layout as it was, for its base
export function afterDelete(c: LayoutChoice, id: string, was: UserLayout | undefined): LayoutWrite[] {
  const out: LayoutWrite[] = [];
  goingBack(c, id, undefined).forEach((s: string) => out.push(...keyboardPuts(s, baseOf(c, s, was), '')));
  PANELS.filter((p: string) => panelLayout(c, p) === id).forEach((p: string) => out.push(panelPut(p, '')));
  return out.concat([[LAYOUTS_OFFERED, Offered.of(c).without(id)]]);
}

// 双拼's scheme chosen, [c] with it: a layout it cannot type on goes back to its base, stored so that it stays there after
// another scheme; one not drawn is left
export function afterScheme(c: LayoutChoice, all: LayoutEntry[]): LayoutWrite[] {
  const l = all.find((e: LayoutEntry) => e.id === layoutOf(c, 'shuangpin'))?.layout;
  return l === undefined || l.problems.length > 0 || goingBack(c, l.id, l).indexOf('shuangpin') < 0 ? [] :
    keyboardPuts('shuangpin', baseOf(c, 'shuangpin', l), '');
}

// the panels on the layout [by] replaces that it is no board of
function panelsLeft(c: LayoutChoice, by: UserLayout): string[] {
  return PANELS.filter((p: string) => panelLayout(c, p) === by.id && by.family !== p);
}

// once [l] is saved over a layout of its id, or ([anew]) under an id that was left on
export function afterSave(c: LayoutChoice, l: UserLayout, anew: boolean): LayoutWrite[] {
  const out: LayoutWrite[] = [];
  goingBack(c, l.id, l).forEach((s: string) => out.push(...keyboardPuts(s, baseOf(c, s, l), '')));
  panelsLeft(c, l).forEach((p: string) => out.push(panelPut(p, '')));
  return anew ? out.concat([[LAYOUTS_OFFERED, Offered.of(c).without(l.id)]]) : out;
}

export function slotNames(slots: string[]): string {
  return slots.map((s: string) => SLOT_NAMES[s] ?? s).join('、');
}

export function panelName(panel: string): string {
  return PANEL_NAMES[panel] ?? panel;
}

// 「双拼换回 18 键」
function backSaid(c: LayoutChoice, slots: string[], l: UserLayout | undefined): string {
  return slots.map((s: string) => `${SLOT_NAMES[s]}换回 ${KEYBOARD_NAMES[baseOf(c, s, l)] ?? '全键盘'}`).join('、');
}

export function replacedSaid(c: LayoutChoice, by: UserLayout): string {
  const back = goingBack(c, by.id, by);
  const panels = panelsLeft(c, by).map(panelName);
  return back.length + panels.length === 0 ? '' : `这一版${[slotNames(back)].concat(panels).filter((n: string) => n.length > 0).join('、')}用不了，` +
    `导入后${[backSaid(c, back, by)].concat(panels.map((p: string) => `${p}换回内置的`)).filter((n: string) => n.length > 0).join('、')}。`;
}

export function deleteAsked(c: LayoutChoice, e: LayoutEntry): string {
  const panels = PANELS.filter((p: string) => panelLayout(c, p) === e.id);
  if (panels.length > 0) {
    return `删除「${e.name}」吗？${panels.map(panelName).join('、')}正在用它，删掉后换回内置的。`;
  }
  const users = goingBack(c, e.id, undefined);
  return users.length === 0 ? `删除「${e.name}」吗？` :
    `删除「${e.name}」吗？${slotNames(users)}正在用它，删掉后${backSaid(c, users, e.layout)}。`;
}

// the panel a layout is listed under: its family's; one that does not read at all, the one that chose it
export function listedUnder(c: LayoutChoice, e: LayoutEntry): string {
  return PANELS.find((p: string) => e.layout === undefined ? panelLayout(c, p) === e.id : e.layout.family === p) ?? '';
}

// the line under a layout's card
export function usedSaid(c: LayoutChoice, e: LayoutEntry): string {
  const panel = listedUnder(c, e);
  if (panel.length > 0) {
    return panelLayout(c, panel) !== e.id ? '' :
      `用在：${panelName(panel)}${panelDraws(panel, e.layout) ? '' : '（读不出，暂用内置的）'}`;
  }
  const slots = usedBy(c, e.id, e.layout);
  return slots.length === 0 ? '' : `用在：${slotNames(slots)}${drawnSaid(c, slots, e)}`;
}

/** Said after a layout one of [slots] chose that is not drawn: the app's keyboard is, in its place. */
export function drawnSaid(c: LayoutChoice, slots: string[], e: LayoutEntry): string {
  return slots.some((s: string) => layoutOf(c, s) === e.id && !usable(c, s, e.layout) && !waits(c, s)) ?
    `（${e.waits ? '暂时读不出' : '这个版本读不了'}，暂用内置的）` : '';
}

/** Said of a layout whose file gives none. */
export function unreadSaid(e: LayoutEntry | undefined): string {
  return e?.waits === true ? '这个布局的文件暂时读不出，稍后再打开这一页。' : '这个布局的文件读不出，只能删除。';
}

// the line under the app's own [panel] board
export function builtInUsedSaid(c: LayoutChoice, panel: string, all: LayoutEntry[]): string {
  const id = panelLayout(c, panel);
  if (id.length === 0) {
    return `用在：${panelName(panel)}`;
  }
  return all.some((e: LayoutEntry) => e.id === id && listedUnder(c, e) === panel) ? '' :
    `用在：${panelName(panel)}（选的布局不见了，暂用内置的）`;
}

// what no file name may hold made _
export function layoutExportName(name: string): string {
  const safe = name.replace(/[\/\\:]/g, '_').trim().replace(/^\.+|\.+$/g, '');
  return `${safe.length > 0 ? safe : 'layout'}.layout`;
}
