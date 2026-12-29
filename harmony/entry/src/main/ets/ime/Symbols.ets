// The symbol panel's categories and symbols: Android's PickerData.Symbol (its short names, 中文/英文/数学), its
// recently used (ime-core's RecentItems, kept as Android's RecentlyUsed keeps them) and which one it opens on (SymbolPanel).
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';

export class SymbolCategory {
  id: string;
  name: string;
  symbols: string[];

  constructor(id: string, name: string, symbols: string[]) {
    this.id = id;
    this.name = name;
    this.symbols = symbols;
  }
}

export const SYMBOLS: SymbolCategory[] = [
  new SymbolCategory('common', '常用', ["，", "。", "？", "！", "、", "：", "；", "……", "——", "·", "“", "”", "‘", "’", "（", "）", "《", "》", "【", "】", "～", "@", "#", "%", "&", "*", "+", "-", "=", "/", ",", ".", "?", "!", ":", ";", "\"", "'", "(", ")", "_", "\\", "|", "<", ">", "[", "]", "{", "}", "^", "$", "¥", "€", "£", "°", "℃", "×", "÷", "√", "±"]),
  new SymbolCategory('chinese', '中文', ["，", "。", "？", "！", "、", "：", "；", "……", "——", "·", "“", "”", "‘", "’", "（", "）", "《", "》", "〈", "〉", "【", "】", "「", "」", "『", "』", "〔", "〕", "〖", "〗", "～", "—", "－", "﹏", "＿", "￥", "＃", "％", "＆", "＊", "＠", "｜", "／", "＼", "々", "〃", "〇", "※", "§", "№"]),
  new SymbolCategory('ascii', '英文', ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")", ",", ".", "'", "\"", "=", "_", "`", ":", ";", "?", "~", "|", "+", "-", "\\", "/", "[", "]", "{", "}", "<", ">", "“", "”", "·", "‘", "’", "¡", "¿", "¥", "€", "£", "¢", "©", "®", "℗", "™", "℠", "°", "§", "№", "†", "‡", "‥", "…", "‰", "※", "‾", "⁄", "‼", "⁇", "⁈", "⁉", "√", "π", "±", "×", "÷", "¶", "∆", "¤", "µ", "‹", "›", "«", "»"]),
  new SymbolCategory('url', '网址', ["www.", "https://", "http://", ".com", ".cn", ".com.cn", ".net", ".org", ".edu.cn", ".gov.cn", ".io", ".ai", ".app", ".dev", ".cc", ".top", ".me", ".tv", ".xyz", ".html", "@qq.com", "@163.com", "@gmail.com", "@outlook.com", "/", ".", ":", "-", "_", "~", "?", "&", "=", "#", "%", "@", "+"]),
  new SymbolCategory('brackets', '括号', ["(", ")", "[", "]", "{", "}", "（", "）", "［", "］", "｛", "｝", "❨", "❩", "❲", "❳", "❴", "❵", "‘", "’", "“", "”", "❛", "❜", "❝", "❞", "<", ">", "〈", "〉", "《", "》", "〔", "〕", "【", "】", "〘", "〙", "「", "」", "『", "』", "︵", "︶", "︷", "︸", "︹", "︺", "︻", "︼", "︽", "︾", "︿", "﹀", "﹁", "﹂"]),
  new SymbolCategory('arrows', '箭头', ["←", "↑", "→", "↓", "↔", "↕", "↖", "↗", "↘", "↙", "↚", "↛", "↜", "↝", "↞", "↟", "↠", "↡", "↢", "↣", "↤", "↥", "↦", "↧", "↨", "↩", "↪", "↫", "↬", "↭", "↮", "↯", "↰", "↱", "↲", "↳", "↴", "↵", "↶", "↷", "↸", "↹", "↺", "↻", "↼", "↽", "↾", "↿", "⇀", "⇁", "⇂", "⇃", "⇄", "⇅", "⇆", "⇇", "⇈", "⇉", "⇊", "⇋", "⇌", "⇍", "⇎", "⇏", "⇐", "⇑", "⇒", "⇓", "⇔", "⇕", "⇖", "⇗", "⇘", "⇙", "⇚", "⇛", "⇜", "⇝", "⇞", "⇟", "⇠", "⇡", "⇢", "⇣"]),
  new SymbolCategory('math', '数学', ["+", "-", "×", "÷", "±", "∓", "=", "≠", "∼", "≅", "<", ">", "≤", "≥", "√", "∛", "≈", "≡", "⁺", "⁻", "⊕", "⊗", "%", "‰", "∀", "∂", "∃", "∅", "∆", "∇", "∈", "∉", "∋", "∌", "∏", "∑", "ℵ", "∝", "∞", "∟", "∠", "∧", "∨", "∣", "∥", "∩", "∪", "∫", "∬", "∮", "∴", "∵", "∶", "∷", "⊂", "⊃", "⊄", "⊅", "⊆", "⊇", "∪", "∩", "ⁿ", "α", "β", "γ", "δ", "ε", "ζ", "η", "θ", "ι", "κ", "λ", "μ", "ν", "ξ", "ο", "π", "ρ", "ς", "σ", "τ", "υ", "φ", "χ", "ψ", "ω", "Α", "Β", "Γ", "Δ", "Ε", "Ζ", "Η", "Θ", "Ι", "Κ", "Λ", "Μ", "Ν", "Ξ", "Ο", "Π", "Ρ", "Σ", "Τ", "Υ", "Φ", "Χ", "Ψ", "Ω"]),
  new SymbolCategory('ordinals', '序号', ["①", "②", "③", "④", "⑤", "⑥", "⑦", "⑧", "⑨", "⑩", "⑴", "⑵", "⑶", "⑷", "⑸", "⑹", "⑺", "⑻", "⑼", "⑽", "❶", "❷", "❸", "❹", "❺", "❻", "❼", "❽", "❾", "❿", "㈠", "㈡", "㈢", "㈣", "㈤", "㈥", "㈦", "㈧", "㈨", "㈩", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "Ⅵ", "Ⅶ", "Ⅷ", "Ⅸ", "Ⅹ", "Ⅺ", "Ⅻ", "Ⅼ", "Ⅽ", "Ⅾ", "Ⅿ", "ⅰ", "ⅱ", "ⅲ", "ⅳ", "ⅴ", "ⅵ", "ⅶ", "ⅷ", "ⅸ", "ⅹ", "ⅺ", "ⅻ", "ⅼ", "ⅽ", "ⅾ", "ⅿ", "¹", "²", "³", "⁴", "₁", "₂", "₃", "₄", "½", "⅓", "⅔", "㊣"]),
  new SymbolCategory('shapes', '图形', ["⚫", "⚪", "●", "○", "■", "□", "⬛", "⬜", "★", "☆", "◆", "◇", "▲", "△", "▶", "▷", "▼", "▽", "◀", "◁", "◐", "◑", "♀", "♂", "♤", "♡", "♧", "♢", "♠", "♥", "♣", "♦", "•", "❖", "✓", "✔", "✕", "✖", "✗", "✘", "✙", "✚", "✛", "✜", "✝", "✞", "✟", "✠", "✡", "✢", "✣", "✤", "✥", "✦", "✧", "✨", "✩", "✪", "✫", "✬", "✭", "✮", "✯", "✰", "✱", "✲", "✳", "✴", "✵", "✶", "✷", "✸", "✹", "✺", "✻", "✼", "✽", "✾", "✿", "❀", "❁", "❂", "❃", "❄", "❅", "❆", "❇", "❈", "❉", "❊", "❋", "❌", "❍", "❎", "❏", "❐", "❑", "❒", "◈", "◉", "◊", "○", "◢", "◣", "◤", "◥", "❢", "❣", "❤", "❥", "❦", "❧"]),
  new SymbolCategory('fullwidth', '全角', ["１", "２", "３", "４", "５", "６", "７", "８", "９", "０", "！", "＠", "＃", "＄", "％", "＾", "＆", "＊", "（", "）", "‘", "’", "＝", "＿", "｀", "：", "；", "？", "〜", "｜", "＋", "―", "＼", "／", "、", "．", "，", "。", "＜", "＞", "ー", "−", "・", "￥", "〒", "々", "仝", "〃", "ゝ", "ゞ", "ヽ", "ヾ"]),
  new SymbolCategory('pinyin', '拼音', ["ā", "á", "ǎ", "à", "ō", "ó", "ǒ", "ò", "ē", "é", "ě", "è", "ī", "í", "ǐ", "ì", "ū", "ú", "ǔ", "ù", "ǖ", "ǘ", "ǚ", "ǜ", "ü", "ê", "ḿ", "ń", "ň", "ǹ"]),
];

// PickerGridAdapter.WIDE: from so many characters (`https://`) a symbol takes two cells of the grid
const WIDE = 8;

export function cellsOf(symbol: string): number {
  return symbol.length >= WIDE ? 2 : 1;
}

// Android's PickerData.RecentlyUsedCategory, first: SymbolPanel.RECENT
export const RECENT = 0;
// the common symbols, where the panel opens with nothing used (PickerWindow.FirstCategory)
const FIRST = 1;
export const RECENT_CATEGORY = new SymbolCategory('recent', '最近', []);
// PickerGridView.Density.Panel's recentLimit, its 4 by 3
const RECENT_LIMIT = 12;
// RecentlyUsed's preferences and the pickers' types in them; the category picked last, as AppPrefs.internal's
const RECENT_STORE = 'picker_recently_used';
const SYMBOL_TYPE = 'symbol';
export const EMOJI_TYPE = 'emoji';
export const EMOTICON_TYPE = 'emoticon';
const TIMES = '.times';
const INTERNAL_STORE = 'internal';
const PICKED = 'symbol_panel_category';
const DOMAIN = 0x5970;
const TAG = 'youmo';

class RecentItem {
  text: string;
  at: number;

  constructor(text: string, at: number) {
    this.text = text;
    this.at = at;
  }
}

// ime-core's RecentItems: oldest first, each with its time; nothing shown or kept while habits are off
export class RecentItems {
  private readonly limit: number;
  private items: RecentItem[] = [];

  constructor(limit: number) {
    this.limit = limit;
  }

  // without times (an older build's), all as of time zero: shifted times would clear the wrong items
  load(stored: string[], at: number[]): void {
    const timed = at.length === stored.length;
    this.items = stored.map((text: string, i: number) => new RecentItem(text, timed ? at[i] : 0));
    this.dropOldest();
  }

  stored(): string[] {
    return this.items.map((i: RecentItem) => i.text);
  }

  storedTimes(): number[] {
    return this.items.map((i: RecentItem) => i.at);
  }

  storedWithTimes(): [string, number][] {
    return this.items.map((i: RecentItem): [string, number] => [i.text, i.at]);
  }

  // newest first
  shown(habits: boolean): string[] {
    return habits ? this.items.map((i: RecentItem) => i.text).reverse() : [];
  }

  // whether anything changed: not while the habits are off
  use(text: string, at: number, habits: boolean): boolean {
    if (!habits) {
      return false;
    }
    this.items = this.items.filter((i: RecentItem) => i.text !== text);
    this.items.push(new RecentItem(text, at));
    this.dropOldest();
    return true;
  }

  // from 0 forgets all
  clearSince(from: number): void {
    this.items = this.items.filter((i: RecentItem) => i.at < from);
  }

  private dropOldest(): void {
    while (this.items.length > this.limit) {
      this.items.shift();
    }
  }
}

// ime-core's SymbolPanel: categories down the side, one shown at a time; [remembered] the last picked across restarts
export class SymbolPanel {
  private readonly categories: number;
  selected: number;
  // a category picked: from then on the panel opens on the one shown last
  private picked: boolean;

  constructor(categories: number, remembered: number | undefined) {
    this.categories = categories;
    const kept = remembered !== undefined && remembered >= 0 && remembered < categories ? remembered : undefined;
    this.selected = kept ?? FIRST;
    this.picked = kept !== undefined;
  }

  // on the category shown last, not the recently used if empty now; till a pick, on the recently used if any, else the first
  open(recentEmpty: boolean): void {
    if (!this.picked) {
      this.selected = recentEmpty ? FIRST : RECENT;
    }
    if (!this.shows(this.selected, recentEmpty)) {
      this.selected = FIRST;
    }
  }

  // the recently used only once something was used
  shows(category: number, recentEmpty: boolean): boolean {
    return category !== RECENT || !recentEmpty;
  }

  select(category: number): void {
    if (category >= 0 && category < this.categories) {
      this.selected = category;
      this.picked = true;
    }
  }
}

/** One preferences file as the store uses it: a string by its key, and strings written and flushed. */
export interface SymbolPrefs {
  get(key: string): string;
  save(values: [string, string][]): void;
}

class PrefsFile implements SymbolPrefs {
  private readonly prefs: preferences.Preferences;

  constructor(prefs: preferences.Preferences) {
    this.prefs = prefs;
  }

  get(key: string): string {
    return this.prefs.getSync(key, '') as string;
  }

  save(values: [string, string][]): void {
    try {
      values.forEach((v: [string, string]) => this.prefs.putSync(v[0], v[1]));
      this.prefs.flush().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'symbols: %{public}s', e.message));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'symbols: %{public}s', (e as Error).message);
    }
  }
}

/** The keyboard's preferences files by name (they are in el2, which is not there before the first unlock). */
export function prefsOf(context: common.Context): (name: string) => SymbolPrefs {
  return (name: string) => new PrefsFile(preferences.getPreferencesSync(context, { name: name }));
}

// Android's RecentlyUsed for a picker, the symbol panel's where not told another, and its category picked last, in the keyboard's preferences; in memory
// alone while they cannot be opened
export class SymbolStore {
  private readonly recentStore: SymbolPrefs | undefined;
  private readonly internal: SymbolPrefs | undefined;
  private readonly type: string;
  readonly recent: RecentItems;
  // the time each clearing of what was learned went back to, and how many of them this store knows of
  private static clears: number[] = [];
  private known: number = SymbolStore.clears.length;
  private pickedId: string = '';

  /**
   * The store on its files, or in memory where they do not open; one in memory before (a failed open's) passes its
   * symbols and category on to the files.
   */
  static open(files: (name: string) => SymbolPrefs, before?: SymbolStore, type: string = SYMBOL_TYPE, limit: number = RECENT_LIMIT): SymbolStore {
    let store: SymbolStore;
    try {
      store = new SymbolStore(files(RECENT_STORE), files(INTERNAL_STORE), type, limit);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'symbols in memory: %{public}s', (e as Error).message);
      store = new SymbolStore(undefined, undefined, type, limit);
    }
    if (before !== undefined && !before.onDisk()) {
      before.dropCleared();
      before.recent.storedWithTimes().forEach((t: [string, number]) => store.useAt(t[0], t[1], true));
      if (before.pickedId.length > 0) {
        store.pick(before.pickedId);
      }
    }
    return store;
  }

  private constructor(recentStore: SymbolPrefs | undefined, internal: SymbolPrefs | undefined, type: string, limit: number) {
    this.type = type;
    this.recent = new RecentItems(limit);
    this.recentStore = recentStore;
    this.internal = internal;
    if (recentStore !== undefined) {
      this.recent.load(listOf<string>(recentStore, type), listOf<number>(recentStore, type + TIMES));
    }
    this.pickedId = internal?.get(PICKED) ?? '';
  }

  onDisk(): boolean {
    return this.recentStore !== undefined;
  }

  /** What was used at [from] (epoch ms; 0: ever) or later forgotten on disk and, as each is next used, in every store open. */
  static clear(files: (name: string) => SymbolPrefs, from: number = 0): void {
    // each panel's limit is its own
    [SYMBOL_TYPE, EMOJI_TYPE, EMOTICON_TYPE].forEach((t: string) =>
      SymbolStore.open(files, undefined, t, Number.MAX_SAFE_INTEGER).clearRecent(from));
    SymbolStore.clears.push(from);
  }

  // a clear took them off the disk: from this copy, which the next pick would write back, too
  private dropCleared(): void {
    const since = SymbolStore.clears.slice(this.known);
    if (since.length > 0) {
      this.known = SymbolStore.clears.length;
      this.clearRecent(Math.min(...since));
    }
  }

  // newest first
  shown(habits: boolean): string[] {
    this.dropCleared();
    return this.recent.shown(habits);
  }

  // RecentlyUsed.insert after PickerGridAdapter.insertRecent: a digit is not kept
  use(text: string, habits: boolean): void {
    this.useAt(text, Date.now(), habits);
  }

  private useAt(text: string, at: number, habits: boolean): void {
    if (Array.from(text).length === 1 && /^[0-9０-９]$/.test(text)) {
      return;
    }
    this.dropCleared();
    if (this.recent.use(text, at, habits)) {
      this.saveRecent();
    }
  }

  // RecentlyUsed.clear: with what was learned
  clearRecent(from: number = 0): void {
    this.recent.clearSince(from);
    this.saveRecent();
  }

  private saveRecent(): void {
    this.recentStore?.save([[this.type, JSON.stringify(this.recent.stored())],
      [this.type + TIMES, JSON.stringify(this.recent.storedTimes())]]);
  }

  picked(): string {
    return this.pickedId;
  }

  pick(id: string): void {
    this.pickedId = id;
    this.internal?.save([[PICKED, id]]);
  }
}

function listOf<T>(store: SymbolPrefs, key: string): T[] {
  try {
    const parsed: Object = JSON.parse(store.get(key) || '[]') as Object;
    return Array.isArray(parsed) ? parsed as T[] : [];
  } catch (e) {
    return [];
  }
}
