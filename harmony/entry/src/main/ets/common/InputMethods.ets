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
// its 按键 page: a page and, after the ?, which of its categories
export const KEYS_PAGE = 'pages/Settings?keys';
export const KEY_SWIPES_PAGE = 'pages/KeySwipes';
export const VOICE_PAGE = 'pages/VoiceSettings';
export const VOICE_WRITING_PAGE = 'pages/VoiceWriting';
export const VOICE_BOARD_PAGE = 'pages/VoiceBoardSettings';
export const TOOLBAR_PAGE = 'pages/ToolbarButtons';
/** SETTINGS_PAGE's params: a category's own page, scrolled to its end if asked: 按键's 空格和语言键 is the last there. */
export interface CategoryAsk {
  cat: string;
  toEnd?: boolean;
}

// those the keyboard opens the app on
export const KEYBOARD_PAGES: string[] = [METHODS_PAGE, HOME_PAGE, PHRASES_PAGE, CLIPBOARD_PAGE, THEMES_PAGE, SETTINGS_PAGE, KEYS_PAGE,
  KEY_SWIPES_PAGE, VOICE_PAGE, VOICE_WRITING_PAGE, TOOLBAR_PAGE];

// what a page is opened with: VOICE_PAGE for its diagnostics alone (关于 → 诊断)
export interface DiagAsk {
  diag: boolean;
}

// pages/WordList: one of Words.ets's WORD_KINDS
export interface WordListParams {
  kind: string;
}

// pages/LearnedItems: one of Words.ets's ITEM_LISTS
export interface LearnedItemsParams {
  list: string;
}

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

/** [enabled] with [im] dragged to [to]; as it was where [im] is no more. */
export function movedTo(enabled: string[], im: string, to: number): string[] {
  if (!enabled.includes(im)) {
    return enabled;
  }
  const list = enabled.filter((m: string) => m !== im);
  list.splice(to, 0, im);
  return list;
}

/** [enabled] with [im], just removed from [at], there again. */
export function putBack(enabled: string[], im: string, at: number): string[] {
  if (enabled.includes(im)) {
    return enabled;
  }
  const list = enabled.slice();
  list.splice(at, 0, im);
  return list;
}

/** [enabled] without [im]; the last one stays, as a keyboard types with something. */
export function removed(enabled: string[], im: string): string[] {
  return enabled.length > 1 ? enabled.filter((m: string) => m !== im) : enabled;
}

// what each is, a line under its name in 添加 (Android's im_*_about)
const ABOUTS: string[][] = [[PINYIN, '全拼、简拼，整句出字；可换九键、14 键、18 键'],
  [SHUANGPIN, '一个字两个键（小鹤、自然码、微软、首道、乱序17），整句出字'], [WUBI, '字形码，86 版或 98 版'], [CANGJIE, '字形码'],
  [ZIRANMA, '码表式的自然码：每个字按双拼加字形码，按码表出字，没有整句'], [ERBI, '字形码'], [WUBI_PINYIN, '五笔编码和全拼混着打'],
  [STROKE, '按横竖撇点折打字，不会拼音也能用'], [ENGLISH, '一次打一个词，有单词提示和改正']];

export function aboutOf(im: string): string {
  return ABOUTS.find((m: string[]) => m[0] === im)?.[1] ?? '';
}

export function nameOf(im: string): string {
  return INPUT_METHODS.find((m: string[]) => m[0] === im)?.[1] ?? im;
}

/** A setting of the engine's: its values by the engine's names, the first Android's default. */
export interface EngineOption {
  key: string;
  values: string[];
  // what else may be stored: the user's own
  others?: RegExp;
}

const ON_FIRST: string[] = ['True', 'False'];
const OFF_FIRST: string[] = ['False', 'True'];

export const ENGLISH_SUGGEST: EngineOption = { key: 'EnglishSuggest', values: ON_FIRST };
export const ENGLISH_AUTO_SPACE: EngineOption = { key: 'EnglishAutoSpace', values: ON_FIRST };
// own_schemes::is_id
export const SHUANGPIN_SCHEME: EngineOption = {
  key: 'ShuangpinProfile', values: ['Xiaohe', 'Ziranma', 'MS', 'Shoudao', 'Luan17'],
  others: /^(own-[0-9a-f]{8}|ABC|PinyinJiajia|Ziguang|GB Standard|Zhongwenzhixing|Sogou)$/
};
// the schemes that type on `;`: 微软, and the user's as their files were last read (Schemes.schemeRead)
export const SEMICOLON_SCHEMES: Set<string> = new Set(['MS']);
export const SHUANGPIN_KEYS_SHOWN: EngineOption = { key: 'ShuangpinKeysShown', values: OFF_FIRST };
// 五笔 and 五笔拼音 share it
export const WUBI_VERSION: EngineOption = { key: 'WubiVersion', values: ['86', '98'] };

/** A table's settings. */
export class TableSettings {
  readonly im: string;
  // what its keys show: 五笔's letters, 键名 or all its roots; 仓颉's roots or letters
  readonly labels: EngineOption | undefined;
  readonly autoSelect: EngineOption;
  readonly topOnNext: EngineOption;
  // 整句连打, 五笔's and 五笔拼音's
  readonly sentence: EngineOption | undefined;
  readonly hint: EngineOption;
  readonly order: EngineOption;

  constructor(im: string, group: string, labels: string[], hint: string[]) {
    this.im = im;
    this.labels = labels.length > 0 ? { key: `${group}/KeyLabels`, values: labels } : undefined;
    this.autoSelect = { key: `${group}/AutoSelect`, values: ON_FIRST };
    this.topOnNext = { key: `${group}/TopOnNext`, values: ON_FIRST };
    this.sentence = im === WUBI || im === WUBI_PINYIN ? { key: `${group}/Sentence`, values: ['False', 'True'] } : undefined;
    this.hint = { key: `${group}/Hint`, values: hint };
    // 0.7.3's 调频, on no page now: told the engine so it keeps the old firsts of a table it was on for
    this.order = { key: `${group}/OrderPolicy`, values: ['No', 'Freq', 'Fast'] };
  }

  options(): EngineOption[] {
    return [this.labels, this.autoSelect, this.topOnNext, this.sentence, this.hint, this.order]
      .filter((o: EngineOption | undefined) => o !== undefined) as EngineOption[];
  }
}

export const KEY_LABELS: string[][] = [['None', '字母'], ['Names', '键名（王土大木工…）'], ['Roots', '全部字根（键盘高度紧凑时显示键名）']];
const WUBI_LABELS: string[] = KEY_LABELS.map((l: string[]) => l[0]);
export const TABLE_SETTINGS: TableSettings[] = [
  new TableSettings(WUBI, 'Wubi', WUBI_LABELS, ON_FIRST), new TableSettings(CANGJIE, 'Cangjie', ['Names', 'None'], OFF_FIRST),
  new TableSettings(ZIRANMA, 'Ziranma', [], ON_FIRST), new TableSettings(ERBI, 'Erbi', [], OFF_FIRST),
  new TableSettings(WUBI_PINYIN, 'WubiPinyin', WUBI_LABELS, ON_FIRST)
];

// 通用输入: pinyin's config keeps them for every input method (Android's SharedInputFragment)
export const PREDICTION: EngineOption = { key: 'Prediction', values: ON_FIRST };
export const SPACE_PICKS_PREDICTION: EngineOption = { key: 'SpacePicksPrediction', values: OFF_FIRST };
export const EMOJI: EngineOption = { key: 'Emoji', values: ON_FIRST };
export const SYMBOLS: EngineOption = { key: 'Symbols', values: OFF_FIRST };
export const BUILT_IN_PHRASES: EngineOption = { key: 'BuiltInPhrases', values: ON_FIRST };
export const MODEL_LEVEL: EngineOption = { key: 'ModelLevel', values: ['Auto', 'Low', 'Medium', 'High'] };
export const CANDIDATE_READING: EngineOption = { key: 'CandidateReading', values: ['Off', 'Pinyin', 'Zhuyin'] };
// 纠错: Fuzzy/NG_GN is the switch for every slip, not one of 模糊音's pairs
export const TYPOS: EngineOption = { key: 'Fuzzy/NG_GN', values: ON_FIRST };
export const KEY_TWICE: EngineOption = { key: 'Fuzzy/KEY_TWICE', values: OFF_FIRST };
export const KEY_MISSED: EngineOption = { key: 'Fuzzy/KEY_MISSED', values: OFF_FIRST };
export const KEYS_SWAPPED: EngineOption = { key: 'Fuzzy/KEYS_SWAPPED', values: OFF_FIRST };

export interface Correction {
  option: EngineOption;
  title: string;
  summary: string;
}

export const CORRECTIONS: Correction[] = [
  { option: TYPOS, title: '错拼和按偏的键', summary: '按在键的边上、靠着旁边哪个键，也按那个键读；全拼还认 gn 当成 ng 这类错拼' },
  { option: KEY_TWICE, title: '连按了两下的键', summary: '多出来的一下当没按：nnihao → 你好' },
  { option: KEY_MISSED, title: '漏按的键', summary: '少按了一个键也猜得出：zhogguo → 中国' },
  { option: KEYS_SWAPPED, title: '按反的键', summary: '挨着的两个键按反了也读得出：zhidoa → 知道' },
];

export function correctionsSaid(options: string[][]): string {
  const on = CORRECTIONS.filter((c: Correction) => optionIn(options, c.option) === 'True').map((c: Correction) => c.title);
  return on.length === 0 ? '未开启' : on.join('，');
}
export const LATIN_WORDS: EngineOption = { key: 'LatinWords', values: ON_FIRST };
export const CHAIZI: EngineOption = { key: 'Chaizi', values: ON_FIRST };
export const ABBREVIATIONS: EngineOption = { key: 'Abbreviations', values: ON_FIRST };
export const STROKE_SINGLES: EngineOption = { key: 'StrokeSingles', values: ['2', '0', '1', '3', '4', '5'] };
export const SHUANGPIN_UNPAIRED_SLIPS: EngineOption = { key: 'ShuangpinUnpairedSlips', values: OFF_FIRST };
// shown while a 模糊音 pair is on
export const FUZZY_EVEN: EngineOption = { key: 'FuzzyEven', values: OFF_FIRST };
export const STROKE_MODE: EngineOption = { key: 'StrokeMode', values: ['Head', 'PerChar', 'Any'] };
export const TONE_MODE: EngineOption = { key: 'ToneMode', values: ['PerChar', 'Head', 'Any'] };
export const AUX_CODE: EngineOption = { key: 'AuxCode', values: ['Off', 'Ziranma', 'Moran', 'Moqi', 'Hexing', 'Huma', 'Wubi86', 'Wubi98', 'Imported'] };
export const AUX_MODE: EngineOption = { key: 'AuxCodeMode', values: ['Head', 'PerChar', 'Any'] };
// 候选栏显示「形」, and 双拼's last keys as the code without it
export const AUX_BUTTON: EngineOption = { key: 'AuxCodeButton', values: ON_FIRST };
export const AUX_DIRECT: EngineOption = { key: 'AuxCodeDirect', values: OFF_FIRST };
export const AUX_IMPORTED = 'Imported';

export const MODEL_LEVELS: string[][] = [['Low', '低档：只按词频和搭配，最省电'], ['Medium', '中档：每次按键按整句通顺程度重排'],
  ['High', '高档：拿不准时用大模型复核，最准']];
export const READING_STYLES: string[][] = [['Off', '关闭'], ['Pinyin', '拼音'], ['Zhuyin', '注音符号']];
export const STROKE_SINGLE_COUNTS: string[][] = [['0', '关'], ['1', '1'], ['2', '2'], ['3', '3'], ['4', '4'], ['5', '5']];
// each filter's own: strokes, tones, aux letters
export const FILTER_WAYS: string[][] = [['Head', '首字'], ['PerChar', '逐字'], ['Any', '任意字']];
export const AUX_CODES: string[][] = [['Off', '关'], ['Ziranma', '自然码'], ['Moran', '魔然'], ['Moqi', '墨奇码'], ['Hexing', '鹤形'], ['Huma', '虎码首末'],
  ['Wubi86', '五笔 86 前两码'], ['Wubi98', '五笔 98 前两码'], ['Imported', '导入的码表']];

export function isTable(im: string): boolean {
  return TABLE_SETTINGS.some((t: TableSettings) => t.im === im);
}

// 每页候选数, a hardware keyboard's window's: 7 first, the default
export const PAGE_SIZE: EngineOption = { key: 'PageSize', values: ['7', '3', '4', '5', '6', '8', '9', '10'] };

// 0.7.3's 调频 of 笔画, on no page now as the tables'
export const STROKE_ORDER: EngineOption = { key: 'Stroke/OrderPolicy', values: ['Freq', 'Fast', 'No'] };

export const ENGINE_OPTIONS: EngineOption[] = [ENGLISH_SUGGEST, ENGLISH_AUTO_SPACE, SHUANGPIN_SCHEME, SHUANGPIN_KEYS_SHOWN, WUBI_VERSION, STROKE_ORDER,
  PREDICTION, SPACE_PICKS_PREDICTION, EMOJI, SYMBOLS, BUILT_IN_PHRASES, MODEL_LEVEL, CANDIDATE_READING, TYPOS, KEY_TWICE, KEY_MISSED, KEYS_SWAPPED, LATIN_WORDS,
  CHAIZI, ABBREVIATIONS, STROKE_SINGLES, SHUANGPIN_UNPAIRED_SLIPS, STROKE_MODE, TONE_MODE, AUX_CODE, AUX_MODE, AUX_BUTTON,
  AUX_DIRECT, FUZZY_EVEN, PAGE_SIZE]
  .concat(...TABLE_SETTINGS.map((t: TableSettings) => t.options()));

// where the app keeps an engine option
export function storedAs(o: EngineOption): string {
  return `engine/${o.key}`;
}

/** The engine options set apart from their defaults, each its key and value; 顶字 wherever it is kept. */
export function optionsOf(app: (key: string, fallback: preferences.ValueType) => preferences.ValueType): string[][] {
  return ENGINE_OPTIONS.map((o: EngineOption) => [o.key, String(app(storedAs(o), o.values[0]))])
    .filter((v: string[], i: number) => ENGINE_OPTIONS[i].values.indexOf(v[1]) > 0 || ENGINE_OPTIONS[i].others?.test(v[1]) === true ||
      (v[0].endsWith(TOP_ON_NEXT) && app(storedAs(ENGINE_OPTIONS[i]), '') !== ''));
}

const TOP_ON_NEXT = '/TopOnNext';

/** 顶字 as the engine reads it: one never kept follows AutoSelect, which once held both. */
export function topOnNextIn(options: string[][], t: TableSettings): string {
  return options.find((v: string[]) => v[0] === t.topOnNext.key)?.[1] ?? optionIn(options, t.autoSelect);
}

/** Whether [t] is typed in whole sentences: 直接上屏 and 顶字 do nothing then, their values kept. */
export function inSentences(options: string[][], t: TableSettings): boolean {
  return t.sentence !== undefined && optionIn(options, t.sentence) === 'True';
}

/** Whether 顶字 is kept apart from AutoSelect. */
export function topOnNextKept(options: string[][], t: TableSettings): boolean {
  return options.some((v: string[]) => v[0] === t.topOnNext.key);
}

/** What 直接上屏 turned [now] stores, [options] as they are at the change: 顶字 is set as shown first, when never set. */
export function autoSelectPuts(options: string[][], t: TableSettings, now: boolean): string[][] {
  const puts: string[][] = topOnNextKept(options, t) ? [] : [[storedAs(t.topOnNext), topOnNextIn(options, t)]];
  puts.push([storedAs(t.autoSelect), now ? 'True' : 'False']);
  return puts;
}

export function optionIn(options: string[][], o: EngineOption): string {
  return options.find((v: string[]) => v[0] === o.key)?.[1] ?? o.values[0];
}
