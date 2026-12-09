// The input methods by Android's names, and their settings: an engine option is kept by its settings schema key, each a
// preference of its own, so writing one never writes another back.
import { preferences } from '@kit.ArkData';

export const PINYIN = 'engine-pinyin';
// pinyin's nine keys, the engine's name for them: no input method of the user's list
export const NINE = 'engine-t9';
export const ENGLISH = 'keyboard-us';
export const SHUANGPIN = 'engine-shuangpin';
export const WUBI = 'engine-wubi';
export const CANGJIE = 'engine-cangjie';
export const ZIRANMA = 'engine-ziranma';
export const ERBI = 'engine-erbi';
export const STROKE = 'engine-stroke';
export const WUBI_PINYIN = 'engine-wubipinyin';

// its page, as the keyboard asks the app for it
export const METHODS_PAGE = 'pages/InputMethods';
export const HOME_PAGE = 'pages/Index';
export const PHRASES_PAGE = 'pages/QuickPhrases';
export const CLIPBOARD_PAGE = 'pages/Clipboard';
export const THEMES_PAGE = 'pages/Themes';
export const SETTINGS_PAGE = 'pages/Settings';
// those the keyboard opens the app on
export const KEYBOARD_PAGES: string[] = [METHODS_PAGE, HOME_PAGE, PHRASES_PAGE, CLIPBOARD_PAGE, THEMES_PAGE, SETTINGS_PAGE];

// Android's im_* names, in its order
export const INPUT_METHODS: string[][] = [[PINYIN, '拼音'], [SHUANGPIN, '双拼'], [WUBI, '五笔'], [CANGJIE, '仓颉'], [ZIRANMA, '自然码'],
  [ERBI, '二笔'], [WUBI_PINYIN, '五笔拼音'], [STROKE, '笔画'], [ENGLISH, '英文']];

// the user's input methods, in order, as a JSON list of names
export const ENABLED_METHODS = 'input_methods';
const INSTALLED: string[] = [PINYIN, ENGLISH];

/** The list [json] keeps, names this version does not have left out; as installed where it keeps none. */
export function methodsOf(json: string): string[] {
  let parsed: Object | null = null;
  try {
    parsed = JSON.parse(json) as Object | null;
  } catch (e) {
    return INSTALLED;
  }
  const list = !Array.isArray(parsed) ? [] : (parsed as Object[]).map((m: Object) => String(m))
    .filter((m: string, i: number, all: string[]) => INPUT_METHODS.some((k: string[]) => k[0] === m) && all.indexOf(m) === i);
  return list.length > 0 ? list : INSTALLED;
}

/** Those 添加 offers: InputMethodCatalog.addOrder, 五笔 first. */
export function addable(enabled: string[]): string[] {
  const left = INPUT_METHODS.map((m: string[]) => m[0]).filter((m: string) => !enabled.includes(m));
  return left.filter((m: string) => m === WUBI).concat(left.filter((m: string) => m !== WUBI));
}

/** [enabled] with [im] one place up. */
export function movedUp(enabled: string[], im: string): string[] {
  const at = enabled.indexOf(im);
  if (at <= 0) {
    return enabled;
  }
  const list = enabled.slice();
  list.splice(at - 1, 2, im, enabled[at - 1]);
  return list;
}

/** [enabled] without [im]; the last one stays, as a keyboard types with something. */
export function removed(enabled: string[], im: string): string[] {
  return enabled.length > 1 ? enabled.filter((m: string) => m !== im) : enabled;
}

export function nameOf(im: string): string {
  return INPUT_METHODS.find((m: string[]) => m[0] === im)?.[1] ?? im;
}

// Android's word_remembered, and word_remembered_mine for 笔画, whose code no one typed
export function rememberedText(im: string, text: string, code: string): string {
  return isTable(im) ? `记住了『${text}』：${nameOf(im)} ${code}` : `记住了『${text}』，成了你的词`;
}

/** A setting of the engine's: its values by the engine's names, the first Android's default. */
export interface EngineOption {
  key: string;
  values: string[];
}

const ON_FIRST: string[] = ['True', 'False'];
const OFF_FIRST: string[] = ['False', 'True'];

export const ENGLISH_SUGGEST: EngineOption = { key: 'EnglishSuggest', values: ON_FIRST };
export const SHUANGPIN_SCHEME: EngineOption = { key: 'ShuangpinProfile', values: ['Xiaohe', 'Ziranma', 'MS', 'Shoudao', 'Luan17'] };
export const SHUANGPIN_KEYS_SHOWN: EngineOption = { key: 'ShuangpinKeysShown', values: OFF_FIRST };
// ShuangpinNames, as Android's page lists them
export const SCHEMES: string[][] = [['Ziranma', '自然码'], ['MS', '微软'], ['Xiaohe', '小鹤'], ['Shoudao', '首道'], ['Luan17', '乱序17']];
// 五笔 and 五笔拼音 share it
export const WUBI_VERSION: EngineOption = { key: 'WubiVersion', values: ['86', '98'] };

/** A table's settings. */
export class TableSettings {
  readonly im: string;
  // what its keys show: 五笔's letters, 键名 or all its roots; 仓颉's roots or letters
  readonly labels: EngineOption | undefined;
  readonly autoSelect: EngineOption;
  readonly hint: EngineOption;
  readonly order: EngineOption;
  readonly offerWords: EngineOption;

  constructor(im: string, group: string, labels: string[], hint: string[]) {
    this.im = im;
    this.labels = labels.length > 0 ? { key: `${group}/KeyLabels`, values: labels } : undefined;
    this.autoSelect = { key: `${group}/AutoSelect`, values: ON_FIRST };
    this.hint = { key: `${group}/Hint`, values: hint };
    // Freq and Fast alike order by use
    this.order = { key: `${group}/OrderPolicy`, values: ['No', 'Freq', 'Fast'] };
    this.offerWords = { key: `${group}/OfferWords`, values: ON_FIRST };
  }

  options(): EngineOption[] {
    return [this.labels, this.autoSelect, this.hint, this.order, this.offerWords]
      .filter((o: EngineOption | undefined) => o !== undefined) as EngineOption[];
  }
}

export const KEY_LABELS: string[][] = [['None', '字母'], ['Names', '键名（王土大木工…）'], ['Roots', '全部字根']];
const WUBI_LABELS: string[] = KEY_LABELS.map((l: string[]) => l[0]);
export const TABLE_SETTINGS: TableSettings[] = [
  new TableSettings(WUBI, 'Wubi', WUBI_LABELS, ON_FIRST), new TableSettings(CANGJIE, 'Cangjie', ['Names', 'None'], OFF_FIRST),
  new TableSettings(ZIRANMA, 'Ziranma', [], ON_FIRST), new TableSettings(ERBI, 'Erbi', [], OFF_FIRST),
  new TableSettings(WUBI_PINYIN, 'WubiPinyin', WUBI_LABELS, ON_FIRST)
];

export const STROKE_ORDER: EngineOption = { key: 'Stroke/OrderPolicy', values: ['Freq', 'Fast', 'No'] };
export const STROKE_OFFERS: EngineOption = { key: 'Stroke/OfferWords', values: ON_FIRST };

export function isTable(im: string): boolean {
  return TABLE_SETTINGS.some((t: TableSettings) => t.im === im);
}

export const ENGINE_OPTIONS: EngineOption[] = [ENGLISH_SUGGEST, SHUANGPIN_SCHEME, SHUANGPIN_KEYS_SHOWN, WUBI_VERSION, STROKE_ORDER,
  STROKE_OFFERS]
  .concat(...TABLE_SETTINGS.map((t: TableSettings) => t.options()));

// where the app keeps an engine option
export function storedAs(o: EngineOption): string {
  return `engine/${o.key}`;
}

/** The engine options set apart from their defaults, each its key and value. */
export function optionsOf(app: (key: string, fallback: preferences.ValueType) => preferences.ValueType): string[][] {
  return ENGINE_OPTIONS.map((o: EngineOption) => [o.key, String(app(storedAs(o), o.values[0]))])
    .filter((v: string[], i: number) => ENGINE_OPTIONS[i].values.indexOf(v[1]) > 0);
}

export function optionIn(options: string[][], o: EngineOption): string {
  return options.find((v: string[]) => v[0] === o.key)?.[1] ?? o.values[0];
}
