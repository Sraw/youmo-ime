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
export const KEY_SWIPES_PAGE = 'pages/KeySwipes';
export const VOICE_PAGE = 'pages/VoiceSettings';

// VOICE_PAGE asked for its diagnostics alone (关于 → 诊断)
export interface DiagAsk {
  diag: boolean;
}
export const VOICE_WRITING_PAGE = 'pages/VoiceWriting';
export const TOOLBAR_PAGE = 'pages/ToolbarButtons';
// those the keyboard opens the app on
export const KEYBOARD_PAGES: string[] = [METHODS_PAGE, HOME_PAGE, PHRASES_PAGE, CLIPBOARD_PAGE, THEMES_PAGE, SETTINGS_PAGE,
  KEY_SWIPES_PAGE, VOICE_PAGE, VOICE_WRITING_PAGE, TOOLBAR_PAGE];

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

// Android's word_remembered, and word_remembered_mine for 笔画, whose code no one typed
export function rememberedText(im: string, text: string, code: string): string {
  return isTable(im) ? `记住了『${text}』：${nameOf(im)} ${code}` : `记住了『${text}』，成了你的词`;
}

// Android's word_offer, word_offer_mine and word_offer_which: the one word asked about, undefined of two
export function offerText(im: string, text: string | undefined, code: string): string {
  if (text === undefined) {
    return '记住哪个？';
  }
  return isTable(im) ? `要记住『${text}』吗？编码 ${code}` : `要记住『${text}』吗？`;
}

// Android's word_offer_said and word_offer_said_mine: its button read out, the code a letter at a time
export function offerSaid(im: string, text: string, code: string): string {
  return isTable(im) ? `可以记住：${text}，${nameOf(im)}编码 ${code.split('').join(' ')}` : `可以记住：${text}，记成你的词`;
}

/** A setting of the engine's: its values by the engine's names, the first Android's default. */
export interface EngineOption {
  key: string;
  values: string[];
}

const ON_FIRST: string[] = ['True', 'False'];
const OFF_FIRST: string[] = ['False', 'True'];

export const ENGLISH_SUGGEST: EngineOption = { key: 'EnglishSuggest', values: ON_FIRST };
export const ENGLISH_AUTO_SPACE: EngineOption = { key: 'EnglishAutoSpace', values: ON_FIRST };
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
  readonly topOnNext: EngineOption;
  readonly hint: EngineOption;
  readonly order: EngineOption;
  readonly offerWords: EngineOption;

  constructor(im: string, group: string, labels: string[], hint: string[]) {
    this.im = im;
    this.labels = labels.length > 0 ? { key: `${group}/KeyLabels`, values: labels } : undefined;
    this.autoSelect = { key: `${group}/AutoSelect`, values: ON_FIRST };
    this.topOnNext = { key: `${group}/TopOnNext`, values: ON_FIRST };
    this.hint = { key: `${group}/Hint`, values: hint };
    // Freq and Fast alike order by use
    this.order = { key: `${group}/OrderPolicy`, values: ['No', 'Freq', 'Fast'] };
    this.offerWords = { key: `${group}/OfferWords`, values: ON_FIRST };
  }

  options(): EngineOption[] {
    return [this.labels, this.autoSelect, this.topOnNext, this.hint, this.order, this.offerWords]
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

// 通用输入: pinyin's config keeps them for every input method (Android's SharedInputFragment)
export const PREDICTION: EngineOption = { key: 'Prediction', values: ON_FIRST };
export const SPACE_PICKS_PREDICTION: EngineOption = { key: 'SpacePicksPrediction', values: OFF_FIRST };
export const EMOJI: EngineOption = { key: 'Emoji', values: ON_FIRST };
export const SYMBOLS: EngineOption = { key: 'Symbols', values: OFF_FIRST };
export const BUILT_IN_PHRASES: EngineOption = { key: 'BuiltInPhrases', values: ON_FIRST };
export const MODEL_LEVEL: EngineOption = { key: 'ModelLevel', values: ['Auto', 'Low', 'Medium', 'High'] };
export const CANDIDATE_READING: EngineOption = { key: 'CandidateReading', values: ['Off', 'Pinyin', 'Zhuyin'] };
// gn for ng is the one pair on by default, so it is the switch for every slip, not one of 模糊音's
export const TYPOS: EngineOption = { key: 'Fuzzy/NG_GN', values: ON_FIRST };
export const LATIN_WORDS: EngineOption = { key: 'LatinWords', values: ON_FIRST };
export const CHAIZI: EngineOption = { key: 'Chaizi', values: ON_FIRST };
export const ABBREVIATIONS: EngineOption = { key: 'Abbreviations', values: ON_FIRST };
export const STROKE_SINGLES: EngineOption = { key: 'StrokeSingles', values: ['2', '0', '1', '3', '4', '5'] };
export const SHUANGPIN_UNPAIRED_SLIPS: EngineOption = { key: 'ShuangpinUnpairedSlips', values: OFF_FIRST };
export const STROKE_MODE: EngineOption = { key: 'StrokeMode', values: ['Head', 'PerChar'] };
export const AUX_CODE: EngineOption = { key: 'AuxCode', values: ['Off', 'Ziranma', 'Imported'] };
export const AUX_IMPORTED = 'Imported';

export const MODEL_LEVELS: string[][] = [['Low', '低档：只按词频和搭配，最省电'], ['Medium', '中档：每次按键按整句通顺程度重排'],
  ['High', '高档：拿不准时用大模型复核，最准']];
export const READING_STYLES: string[][] = [['Off', '关闭'], ['Pinyin', '拼音'], ['Zhuyin', '注音符号']];
export const STROKE_SINGLE_COUNTS: string[][] = [['0', '关'], ['1', '1'], ['2', '2'], ['3', '3'], ['4', '4'], ['5', '5']];
export const STROKE_MODES: string[][] = [['Head', '首字笔顺'], ['PerChar', '逐字（每字一笔）']];
export const AUX_CODES: string[][] = [['Off', '关'], ['Ziranma', '自然码'], ['Imported', '导入的码表']];

export const STROKE_ORDER: EngineOption = { key: 'Stroke/OrderPolicy', values: ['Freq', 'Fast', 'No'] };
export const STROKE_OFFERS: EngineOption = { key: 'Stroke/OfferWords', values: ON_FIRST };

export function isTable(im: string): boolean {
  return TABLE_SETTINGS.some((t: TableSettings) => t.im === im);
}

// 每页候选数, a hardware keyboard's window's: 7 first, the default
export const PAGE_SIZE: EngineOption = { key: 'PageSize', values: ['7', '3', '4', '5', '6', '8', '9', '10'] };

export const ENGINE_OPTIONS: EngineOption[] = [ENGLISH_SUGGEST, ENGLISH_AUTO_SPACE, SHUANGPIN_SCHEME, SHUANGPIN_KEYS_SHOWN, WUBI_VERSION, STROKE_ORDER,
  STROKE_OFFERS, PREDICTION, SPACE_PICKS_PREDICTION, EMOJI, SYMBOLS, BUILT_IN_PHRASES, MODEL_LEVEL, CANDIDATE_READING, TYPOS, LATIN_WORDS,
  CHAIZI, ABBREVIATIONS, STROKE_SINGLES, SHUANGPIN_UNPAIRED_SLIPS, STROKE_MODE, AUX_CODE, PAGE_SIZE]
  .concat(...TABLE_SETTINGS.map((t: TableSettings) => t.options()));

// where the app keeps an engine option
export function storedAs(o: EngineOption): string {
  return `engine/${o.key}`;
}

/** The engine options set apart from their defaults, each its key and value; 顶字 wherever it is kept. */
export function optionsOf(app: (key: string, fallback: preferences.ValueType) => preferences.ValueType): string[][] {
  return ENGINE_OPTIONS.map((o: EngineOption) => [o.key, String(app(storedAs(o), o.values[0]))])
    .filter((v: string[], i: number) => ENGINE_OPTIONS[i].values.indexOf(v[1]) > 0 ||
      (v[0].endsWith(TOP_ON_NEXT) && app(storedAs(ENGINE_OPTIONS[i]), '') !== ''));
}

const TOP_ON_NEXT = '/TopOnNext';

/** 顶字 as the engine reads it: one never kept follows AutoSelect, which once held both. */
export function topOnNextIn(options: string[][], t: TableSettings): string {
  return options.find((v: string[]) => v[0] === t.topOnNext.key)?.[1] ?? optionIn(options, t.autoSelect);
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
