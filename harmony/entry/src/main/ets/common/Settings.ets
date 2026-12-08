// The settings the app's page writes and the keyboard reads, under Android's names and defaults. The keyboard's
// sandbox sees only an app data group, and each process caches preferences, so the keyboard rereads at each field.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { COMMON_WORDS } from './CommonWords';
import { noFile, unlocked } from './Files';
import { ENABLED_METHODS, methodsOf, optionsOf } from './InputMethods';
import {
  CUSTOM, ENGLISH_KEYBOARD, ENGLISH_LAYOUT, FULL, LayoutChoice, LayoutFiles, LAYOUTS_GEN, LAYOUTS_OFFERED, NINE_KEYS, NUMBER_LAYOUT, PINYIN_KEYBOARD,
  PINYIN_LAYOUT, SYMBOLS_LAYOUT
} from './Layouts';
import { PHRASES } from './Phrases';
import { RARE_CHARS } from './RareChars';
import {
  EXPORT_ASKED, EXPORT_DONE, EXPORT_KEPT, exportFailed, exportFound, exportToDo, exportUnsaved, FileMail, IMPORT_ASKED, IMPORT_DONE, IMPORT_TRIED, ImportAsk, importToDo,
  MailFiles
} from './WordFiles';
import { WORD_OPS, WORD_RESULTS, WordMail, WORDS, WORDS_ANSWERED, WORDS_ASKED, WORDS_DONE } from './Words';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// the app data group (AGC) both the app and the extension name; module.json5 and the profile must say the same
export const GROUP = 'group.youmo';
// one file for each process to write: a flush writes back the whole of this process's copy of a file, so a key the
// other process wrote in the same file would be put back to what this one last read
const APP_FILE = 'settings';
const IME_FILE = 'settings-ime';
// preferences' error: the signing profile names no such group
const NO_GROUP = 15501002;
// in a preferences file once its process has put anything there (SeenFiles)
const WRITTEN = 'written';
const SEEN_FILE = 'settings-seen.json';
// the keyboard's own file not loading this many reads in a row is lost, and begun anew: all in it is made again
// (DoneNotes, the lists). The app's is the user's to give up (restart)
const LOST_READS = 3;
const PROBE_FILE = 'unlocked.probe';

// Android's InputFeedbackMode, by its names
export const FOLLOWING_SYSTEM = 'FollowingSystem';
export const ENABLED = 'Enabled';
export const DISABLED = 'Disabled';
export const FEEDBACK_MODES: string[][] = [[FOLLOWING_SYSTEM, '跟随系统设置'], [ENABLED, '启用'], [DISABLED, '禁用']];

// AppPrefs' and ThemePrefs' keys
export const HAPTIC = 'haptic_on_keypress';
export const SOUND = 'sound_on_keypress';
export const FOLLOW_DARK = 'follow_system_dark_mode';
export const NORMAL_THEME = 'normal_mode_theme';
export const LIGHT_THEME = 'light_mode_theme';
export const DARK_THEME = 'dark_mode_theme';
// Android's PinyinKeyboard the HarmonyOS keyboard has, besides the user's layouts: the 26 keys or the nine keys
export const PINYIN_KEYBOARDS: string[][] = [[FULL, '全键盘'], [NINE_KEYS, '九键']];
// the 模糊音 pairs ticked, by the engine's names, as a JSON list
export const FUZZY = 'fuzzy';
// 英文's 句首自动大写
export const ENGLISH_AUTO_CAPS = 'english_auto_caps';
// 用我的输入习惯
export const USE_HABITS = 'learning.use_habits';
// 清空学到的, asked by the app and done by the keyboard (which holds the learning): each request an id of its own,
// done once the keyboard has written the same id back; and when it last cleared. Ids, not times: a clock set back
// would leave a later request looking older than the last one done.
export const CLEAR_ASKED = 'clear_learned_asked';
export const CLEAR_DONE = 'clear_learned_done';
export const CLEARED_AT = 'clear_learned_at';
// the request the keyboard tried and could not do, and why (`<id>|locked`: before the first unlock;
// `<id>|unavailable`: the learning would not open; `<id>|failed`: not written; `<id>|lost` and
// `<id>|export`, an export before it failing: given up, clearGivenUp)
export const CLEAR_NOT = 'clear_learned_not';
export const PHRASES_GEN = 'custom_phrases_gen';
export const COMMON_WORDS_GEN = 'common_words_gen';
export const RARE_CHARS_GEN = 'rare_chars_gen';
export const WORDS_GEN = 'words_gen';
// the keys in the keyboard's file
const IME_KEYS: string[] = [CLEAR_DONE, CLEARED_AT, CLEAR_NOT, WORDS_DONE, WORD_RESULTS, WORDS_ANSWERED, WORDS, WORDS_GEN,
  IMPORT_TRIED, IMPORT_DONE, EXPORT_DONE];

// a large text (preferences are for small values): a file of its own in the data directory, written by one process,
// and its generation in that process's preferences; [key] the preferences key it was before (read while the
// generation is 0, a build before the files)
interface TextFile {
  key: string;
  gen: string;
  file: string;
}

const PHRASES_FILE: TextFile = { key: PHRASES, gen: PHRASES_GEN, file: 'custom_phrases.txt' };
const COMMON_FILE: TextFile = { key: COMMON_WORDS, gen: COMMON_WORDS_GEN, file: 'commonwords.txt' };
const RARE_FILE: TextFile = { key: RARE_CHARS, gen: RARE_CHARS_GEN, file: 'rarechars.txt' };
const WORDS_FILE: TextFile = { key: WORDS, gen: WORDS_GEN, file: 'words.json' };

class TextRead {
  gen: number;
  text: string;

  constructor(gen: number, text: string) {
    this.gen = gen;
    this.text = text;
  }
}

// as InputMethodSettings.FUZZY lists them
export const FUZZY_PAIRS: string[][] = [
  ['V_U', 'u ↔ v'], ['AN_ANG', 'an ↔ ang'], ['EN_ENG', 'en ↔ eng'], ['IAN_IANG', 'ian ↔ iang'],
  ['IN_ING', 'in ↔ ing'], ['U_OU', 'u ↔ ou'], ['UAN_UANG', 'uan ↔ uang'], ['C_CH', 'c ↔ ch'], ['F_H', 'f ↔ h'],
  ['L_N', 'l ↔ n'], ['L_R', 'l ↔ r'], ['S_SH', 's ↔ sh'], ['Z_ZH', 'z ↔ zh']
];

// a built-in theme in the HAP's rawfile/scene, with the variants it has
export class BuiltinTheme {
  readonly name: string;
  readonly label: string;
  readonly light: boolean;
  readonly dark: boolean;

  constructor(name: string, label: string, light: boolean, dark: boolean) {
    this.name = name;
    this.label = label;
    this.light = light;
    this.dark = dark;
  }
}

// Android's built-in themes (BuiltinThemeFiles.FILES) but 动态取色 (monet: no wallpaper colours here)
export const THEMES: BuiltinTheme[] = [
  new BuiltinTheme('pixel', 'Pixel', true, true),
  new BuiltinTheme('material', 'Material', true, true),
  new BuiltinTheme('amoled-black', 'AMOLED 黑', false, true)
];

// a theme setting's value as BuiltinThemeFiles.ref names it: `<name>#light` or `<name>#dark`, the bare name for a
// theme with one variant
export class ThemeChoice {
  readonly name: string;
  readonly dark: boolean;

  constructor(name: string, dark: boolean) {
    this.name = name;
    this.dark = dark;
  }

  static of(value: string, fallback: ThemeChoice): ThemeChoice {
    const at = value.lastIndexOf('#');
    const name = at < 0 ? value : value.substring(0, at);
    const variant = at < 0 ? '' : value.substring(at + 1);
    const theme = THEMES.find((t: BuiltinTheme) => t.name === name);
    if (theme === undefined) {
      return fallback;
    }
    // Android's bare name for a one-variant theme; with its variant's suffix it is read too
    if (variant === '' && theme.light !== theme.dark) {
      return new ThemeChoice(name, theme.dark);
    }
    if (variant !== 'light' && variant !== 'dark') {
      return fallback;
    }
    const dark = variant === 'dark';
    return (dark ? theme.dark : theme.light) ? new ThemeChoice(name, dark) : fallback;
  }

  value(): string {
    const theme = THEMES.find((t: BuiltinTheme) => t.name === this.name);
    const paired = theme === undefined || (theme.light && theme.dark);
    return paired ? `${this.name}#${this.dark ? 'dark' : 'light'}` : this.name;
  }

  label(): string {
    const theme = THEMES.find((t: BuiltinTheme) => t.name === this.name);
    const both = theme !== undefined && theme.light && theme.dark;
    return (theme?.label ?? this.name) + (both ? (this.dark ? ' · 深色' : ' · 浅色') : '');
  }
}

// every theme setting's choices: each built-in theme's variants
export function themeChoices(light: boolean, dark: boolean): ThemeChoice[] {
  const all: ThemeChoice[] = [];
  THEMES.forEach((t: BuiltinTheme) => {
    if (light && t.light) {
      all.push(new ThemeChoice(t.name, false));
    }
    if (dark && t.dark) {
      all.push(new ThemeChoice(t.name, true));
    }
  });
  return all;
}

// ThemePrefs' defaults (the release build's): Pixel, ThemeManager.DefaultTheme its dark one
const DEFAULT_NORMAL = new ThemeChoice('pixel', true);
const DEFAULT_LIGHT = new ThemeChoice('pixel', false);
const DEFAULT_DARK = new ThemeChoice('pixel', true);

export type Getter = (key: string, fallback: preferences.ValueType) => preferences.ValueType;

// one read of the settings, every value its default where it is missing or not one of its choices
export class Settings implements WordMail, FileMail, LayoutChoice {
  haptic: string = FOLLOWING_SYSTEM;
  sound: string = FOLLOWING_SYSTEM;
  followDark: boolean = true;
  pinyinKeyboard: string = FULL;
  // the user's layouts (Layouts.ets)
  pinyinLayout: string = '';
  englishKeyboard: string = FULL;
  englishLayout: string = '';
  numberLayout: string = '';
  symbolsLayout: string = '';
  layoutsOffered: string = '';
  layoutsGen: number = 0;
  normalTheme: ThemeChoice = DEFAULT_NORMAL;
  lightTheme: ThemeChoice = DEFAULT_LIGHT;
  darkTheme: ThemeChoice = DEFAULT_DARK;
  fuzzy: string[] = [];
  // the engine's other settings apart from their defaults (InputMethods.ets)
  options: string[][] = [];
  methods: string[] = methodsOf('');
  englishAutoCaps: boolean = true;
  // off until read: what cannot be told must not be learned from
  useHabits: boolean = false;
  // the custom phrase file's text; empty for none
  phrases: string = '';
  phrasesGen: number = 0;
  // the common words file's text
  commonWords: string = '';
  commonWordsGen: number = 0;
  // 生僻字屏蔽's file's text
  rareChars: string = '';
  rareCharsGen: number = 0;
  // the word library's mailbox (Words.ets), each as its JSON or id
  wordOps: string = '';
  wordsAsked: string = '';
  wordsDone: number = 0;
  wordResults: string = '';
  wordsAnswered: string = '';
  words: string = '';
  wordsGen: number = 0;
  // the word library's files (WordFiles.ets)
  importAsked: string = '';
  importTried: number = 0;
  importDone: string = '';
  exportAsked: number = 0;
  exportKept: string = '';
  exportDone: string = '';
  clearAsked: string = '';
  clearDone: string = '';
  clearedAt: number = 0;
  clearNot: string = '';
  // whether the app's file, and the keyboard's, were read: a page saving whole values over what it read refuses
  // while its file was not (Android's readable), as defaults are not what the file holds
  appOk: boolean = false;
  imeOk: boolean = false;
  // whether the phrases' own file was read too
  phrasesOk: boolean = false;
  // the phrases' file is not there though its generation says it was written (removed from outside): not readable,
  // and nothing to read again, so the phrase page offers to start it anew
  phrasesGone: boolean = false;
  // the same of the common words' and the rare characters'
  commonWordsOk: boolean = false;
  commonWordsGone: boolean = false;
  rareCharsOk: boolean = false;
  rareCharsGone: boolean = false;

  // ThemeManager.activeTheme: the light or dark one by the system's mode while following it, else the one theme
  themeFor(systemDark: boolean): ThemeChoice {
    return this.followDark ? (systemDark ? this.darkTheme : this.lightTheme) : this.normalTheme;
  }

  // the engine's settings by the schema's keys, all that are not its defaults
  engineOptions(): string[][] {
    return this.fuzzy.map((p: string) => [`Fuzzy/${p}`, 'True']).concat(this.options);
  }

  // [app]: the app's file, [ime]: the keyboard's
  static from(app: Getter, ime: Getter): Settings {
    const s = new Settings();
    const mode = (key: string): string => {
      const v = app(key, FOLLOWING_SYSTEM);
      return v === ENABLED || v === DISABLED ? v : FOLLOWING_SYSTEM;
    };
    const text = (get: Getter, key: string): string => {
      const v = get(key, '');
      return typeof v === 'string' ? v : '';
    };
    const time = (get: Getter, key: string): number => {
      const v = get(key, 0);
      return typeof v === 'number' ? v : 0;
    };
    s.haptic = mode(HAPTIC);
    s.sound = mode(SOUND);
    s.followDark = app(FOLLOW_DARK, true) !== false;
    const keyboard = (key: string, choices: string[]): string => choices.find((k: string) => k === text(app, key)) ?? FULL;
    s.pinyinKeyboard = keyboard(PINYIN_KEYBOARD, [NINE_KEYS, CUSTOM]);
    s.pinyinLayout = text(app, PINYIN_LAYOUT);
    s.englishKeyboard = keyboard(ENGLISH_KEYBOARD, [CUSTOM]);
    s.englishLayout = text(app, ENGLISH_LAYOUT);
    s.numberLayout = text(app, NUMBER_LAYOUT);
    s.symbolsLayout = text(app, SYMBOLS_LAYOUT);
    s.layoutsOffered = text(app, LAYOUTS_OFFERED);
    s.layoutsGen = time(app, LAYOUTS_GEN);
    s.normalTheme = ThemeChoice.of(text(app, NORMAL_THEME), DEFAULT_NORMAL);
    s.lightTheme = ThemeChoice.of(text(app, LIGHT_THEME), DEFAULT_LIGHT);
    s.darkTheme = ThemeChoice.of(text(app, DARK_THEME), DEFAULT_DARK);
    s.fuzzy = fuzzyOf(text(app, FUZZY));
    s.options = optionsOf(app);
    s.methods = methodsOf(text(app, ENABLED_METHODS));
    s.englishAutoCaps = app(ENGLISH_AUTO_CAPS, true) !== false;
    s.useHabits = app(USE_HABITS, true) !== false;
    s.phrases = text(app, PHRASES);
    s.phrasesGen = time(app, PHRASES_GEN);
    s.commonWordsGen = time(app, COMMON_WORDS_GEN);
    s.rareCharsGen = time(app, RARE_CHARS_GEN);
    s.wordOps = text(app, WORD_OPS);
    s.wordsAsked = text(app, WORDS_ASKED);
    s.wordsDone = time(ime, WORDS_DONE);
    s.wordResults = text(ime, WORD_RESULTS);
    s.wordsAnswered = text(ime, WORDS_ANSWERED);
    s.words = text(ime, WORDS);
    s.wordsGen = time(ime, WORDS_GEN);
    s.importAsked = text(app, IMPORT_ASKED);
    s.importTried = time(ime, IMPORT_TRIED);
    s.importDone = text(ime, IMPORT_DONE);
    s.exportAsked = time(app, EXPORT_ASKED);
    s.exportKept = text(app, EXPORT_KEPT);
    s.exportDone = text(ime, EXPORT_DONE);
    // a test build before ids stored the request's time
    const asked = app(CLEAR_ASKED, '');
    s.clearAsked = typeof asked === 'number' ? String(asked) : typeof asked === 'string' ? asked : '';
    s.clearDone = text(ime, CLEAR_DONE);
    s.clearedAt = time(ime, CLEARED_AT);
    s.clearNot = text(ime, CLEAR_NOT);
    return s;
  }
}

// the keyboard's settings after [read], [last] those before: one that did not read is not the user's settings, so the
// last read stay (no phrases dropped, no ops redone), but 用我的输入习惯, which is then off
export function settingsAfter(last: Settings, read: Settings): Settings {
  const s = (read.appOk && read.imeOk) || !last.appOk ? read : last;
  s.useHabits = read.useHabits;
  if (!s.phrasesOk && last.phrasesOk) {
    s.phrases = last.phrases;
    s.phrasesOk = true;
  }
  if (!s.commonWordsOk && last.commonWordsOk) {
    s.commonWords = last.commonWords;
    s.commonWordsOk = true;
  }
  if (!s.rareCharsOk && last.rareCharsOk) {
    s.rareChars = last.rareChars;
    s.rareCharsOk = true;
  }
  return s;
}

// the pairs ticked in FUZZY_PAIRS' order, names it does not have left out
export function fuzzyOf(json: string): string[] {
  let parsed: Object = [];
  try {
    parsed = JSON.parse(json.length > 0 ? json : '[]') as Object;
  } catch (e) {
    return [];
  }
  if (!Array.isArray(parsed)) {
    return [];
  }
  const ticked = parsed as Object[];
  return FUZZY_PAIRS.map((p: string[]) => p[0]).filter((name: string) => ticked.includes(name));
}

// the pairs ticked with [name] on or off, undefined when that is how it is already
export function fuzzyToggled(fuzzy: string[], name: string, on: boolean): string[] | undefined {
  if (fuzzy.includes(name) === on) {
    return undefined;
  }
  const ticked = fuzzy.filter((f: string) => f !== name);
  if (on) {
    ticked.push(name);
  }
  return FUZZY_PAIRS.map((p: string[]) => p[0]).filter((n: string) => ticked.includes(n));
}

// a new 清空学到的 request's id: [salt] (Math.random()) keeps two in the same millisecond, or a clock set back onto
// an earlier one, apart; [gen] the generation of the keyboard's lists the app had read, [all] 全部清空
export function clearRequest(now: number, salt: number, gen: number, all: boolean): string {
  return `${now}-${Math.floor(salt * 1e9)}-${gen}${all ? '-all' : ''}`;
}

export function clearsAll(request: string): boolean {
  return request.endsWith('-all');
}

// the import still waiting that a clear drops, as it would take what it brings: a plain one leaves imported words
function importDropped(s: Settings, all: boolean): ImportAsk | undefined {
  const waiting = importToDo(s);
  return waiting !== undefined && (all || waiting.words < 0) ? waiting : undefined;
}

// what a clear does to the files still waiting, for its dialog
export function clearNotes(s: Settings, all: boolean): string[] {
  const out: string[] = [];
  if (exportToDo(s)) {
    out.push('还有一份导出没做：会先导出再清，导出没成就不清。');
  }
  if (exportFailed(s)) {
    out.push(exportUnsaved(s) === undefined ? '上次导出没成，没有存下来：现在清掉就找不回来了。' :
      '重新导出没成，没存走的还是以前那份：那以后的词现在清掉就找不回来了。');
  }
  const dropped = importDropped(s, all);
  if (dropped !== undefined) {
    out.push(`${dropped.name} 还没导入，清空后不再导入。`);
  }
  return out;
}

// what the app writes to ask for a clear, in order; nothing where either file did not read, nor for 全部清空 before the
// keyboard has listed the words it takes (Android counts them first too). It drops the requests still queued, which it
// would undo: the keyboard clears before it does those asked after. The lists are asked for as they are then.
// [dropExport]: the export ready or failed is given up, as the user was shown it; [dropUnsaved]: the one kept before it
export function clearAsk(s: Settings, all: boolean, now: number, salt: number, dropExport: boolean,
  dropUnsaved: boolean): [string, preferences.ValueType][] {
  if (!s.appOk || !s.imeOk || (all && s.wordsGen === 0)) {
    return [];
  }
  const out: [string, preferences.ValueType][] = all ? [[WORD_OPS, '']] : [];
  if (importDropped(s, all) !== undefined) {
    out.push([IMPORT_ASKED, '']);
  }
  if (dropExport) {
    out.push([EXPORT_ASKED, 0]);
  }
  if (dropUnsaved) {
    out.push([EXPORT_KEPT, '']);
  }
  out.push([WORDS_ASKED, `${now}`], [CLEAR_ASKED, clearRequest(now, salt, s.wordsGen, all)]);
  return out;
}

// the request a field's start clears for, '' for none: one not yet done
export function clearToDo(s: Settings): string {
  return s.clearAsked.length > 0 && s.clearAsked !== s.clearDone ? s.clearAsked : '';
}

// the request not done and not to be tried again: the user is told [why] and can ask again
export function clearGivenUp(s: Settings, why: string): [string, preferences.ValueType][] {
  const request = clearToDo(s);
  if (request.length === 0) {
    return [];
  }
  s.clearDone = request;
  s.clearNot = `${request}|${why}`;
  return [[CLEAR_NOT, s.clearNot], [CLEAR_DONE, request]];
}

// a field's start clearing what was learned where asked: what the keyboard's file is then to hold (nothing where it
// did not clear, so the request stays for a later field), already set in [s]
export function clearLearnedFor(s: Settings, keeps: () => boolean, clear: (all: boolean) => boolean,
  now: number): [string, preferences.ValueType][] {
  const request = clearToDo(s);
  if (request.length === 0) {
    return [];
  }
  // the keyboard's lists older than those the app had read when it asked: the keyboard's file was lost, its done mark
  // with it, so this may be a request done long ago. Not cleared; the page says to ask again. Told only once what
  // was done is read again (DoneNotes), as by an engine that keeps
  if (keeps() && s.wordsGen < Number(request.split('-')[2] ?? 0)) {
    return clearGivenUp(s, 'lost');
  }
  // an engine not keeping what it learns is in memory alone (before the first unlock): cleared there it would come
  // back at the next open. Clearing false: the learning would not open; a throw: the record could not be written. Each
  // way the request stays, tried again at the next field, and the settings page says which
  let cleared = false;
  let why = 'locked';
  if (keeps()) {
    try {
      cleared = clear(clearsAll(request));
      why = 'unavailable';
    } catch (e) {
      why = 'failed';
    }
  }
  if (!cleared) {
    const not = `${request}|${why}`;
    if (not === s.clearNot) {
      return [];
    }
    s.clearNot = not;
    return [[CLEAR_NOT, not]];
  }
  s.clearDone = request;
  s.clearedAt = now;
  // the lists made before it, while it could not be done, are not what is left
  s.wordsAnswered = '';
  return [[CLEARED_AT, now], [CLEAR_DONE, request], [WORDS_ANSWERED, '']];
}

// Android's learning_clear_learned_message and learning_clear_all_message, of what the HarmonyOS keyboard has
export function clearMessage(all: boolean): string {
  const when = '学到的东西由键盘来清，下次打开键盘时清。';
  return all ? '回到刚装好，清掉：\n· 各处学到的顺序、改选和次数，前后搭配和学到的联想\n· 英文的次数和排序，符号面板的「最近」\n' +
    '· 你的词、手动加的词、导入的词\n· 固定、往后排、屏蔽、不再联想\n\n留下：\n· 自定义短语（到「自定义短语」里删）\n· 常用词（到「常用词」里删）\n\n' + when :
    '清掉：\n· 各处学到的顺序、改选和使用次数，只上屏过一次的记录\n· 前后搭配和学到的联想\n· 英文的次数和排序\n· 符号面板的「最近」\n\n' +
      '留下：\n· 手动加的词、固定、往后排、屏蔽、不再联想\n· 你的词（次数清零，仍是你的词）\n· 导入的词（回到没用过的样子）\n\n' + when;
}

// 清空学到的's summary on the settings page
export function clearStatus(s: Settings, shared: boolean): string {
  if (!shared) {
    return '这个安装包没有应用数据组，键盘收不到清空请求';
  }
  if (s.clearAsked.length > 0 && s.clearAsked !== s.clearDone) {
    if (s.clearNot === `${s.clearAsked}|failed`) {
      return '没清掉：学到的词写不进去，下次打开键盘时再试';
    }
    if (s.clearNot === `${s.clearAsked}|locked`) {
      return '现在还清不了：先解锁手机，下次打开键盘时再试';
    }
    if (s.clearNot === `${s.clearAsked}|unavailable`) {
      return '没清掉：学到的词现在打不开，下次打开键盘时再试';
    }
    return clearsAll(s.clearAsked) ? '下次打开键盘时全部清空' : '下次打开键盘时清空';
  }
  if (s.clearAsked.length > 0 && s.clearNot === `${s.clearAsked}|lost`) {
    return '没清掉：键盘的记录丢了，要清就再点一次';
  }
  if (s.clearAsked.length > 0 && s.clearNot === `${s.clearAsked}|export`) {
    return '导出没成，所以什么都没清：可以重新导出，或者再点一次清空';
  }
  return s.clearedAt > 0 ? `已清空（${new Date(s.clearedAt).toLocaleString()}）` : '学到的顺序和次数；你的词、固定、屏蔽都留下';
}

// one process's preferences files, as @kit.ArkData's: they throw as it does
export interface PrefsFiles {
  // the file's keys: as this process left them, or ([fresh]) as any process last flushed them
  getter(file: string, group: string | undefined, fresh: boolean): Getter;
  // the key put into this process's copy at once, then the whole copy flushed to the file
  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void>;
}

export class SystemPrefs implements PrefsFiles {
  private readonly context: common.Context;

  constructor(context: common.Context) {
    this.context = context;
  }

  private static options(file: string, group: string | undefined): preferences.Options {
    return group === undefined ? { name: file } : { name: file, dataGroupId: group };
  }

  getter(file: string, group: string | undefined, fresh: boolean): Getter {
    if (fresh) {
      preferences.removePreferencesFromCacheSync(this.context, SystemPrefs.options(file, group));
    }
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    return (key: string, fallback: preferences.ValueType) => p.getSync(key, fallback);
  }

  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void> {
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    p.putSync(key, value);
    return p.flush();
  }
}

// the data directory's files (TextFile's), as @kit.CoreFileKit's: they throw as it does
export interface DataFiles extends MailFiles, LayoutFiles {
  // the directory found: [grouped] the data group's, false this process's own (the other process does not see it)
  find(grouped: boolean | undefined): Promise<void>;
  // the file's text; throws where it does not read (not there, the directory not found yet)
  read(name: string): string;
  // the whole text into a temporary file then renamed over the file, so a read has the old text or the new
  write(name: string, text: string): void;
  // whether the directory is found, so read and write can work
  ready(): boolean;
  // the directory to be found again
  lose(): void;
}

export class SystemData implements DataFiles {
  private readonly context: common.Context;
  private dir: string | undefined = undefined;
  private finding: Promise<void> | undefined = undefined;

  constructor(context: common.Context) {
    this.context = context;
  }

  find(grouped: boolean | undefined): Promise<void> {
    if (this.dir !== undefined) {
      return Promise.resolve();
    }
    if (grouped === false) {
      this.dir = this.context.filesDir;
      return Promise.resolve();
    }
    // only an asynchronous one; a failure (before the first unlock) is tried again at the next find
    if (this.finding === undefined) {
      this.finding = this.context.getGroupDir(GROUP).then((dir: string) => {
        if (dir.length === 0) {
          throw new Error('no data group directory');
        }
        this.dir = dir;
      }).finally(() => {
        this.finding = undefined;
      });
    }
    return this.finding;
  }

  list(): string[] {
    return fs.listFileSync(this.path('.'));
  }

  remove(name: string): void {
    const path = this.path(name);
    if (fs.accessSync(path)) {
      fs.unlinkSync(path);
    }
  }

  path(name: string): string {
    if (this.dir === undefined) {
      throw new Error('the data directory is not found yet');
    }
    return `${this.dir}/${name}`;
  }

  ready(): boolean {
    return this.dir !== undefined;
  }

  lose(): void {
    this.dir = undefined;
  }

  read(name: string): string {
    return fs.readTextSync(this.path(name));
  }

  probe(): void {
    const path = this.path(PROBE_FILE);
    fs.closeSync(fs.openSync(path, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY));
    try {
      fs.unlinkSync(path);
    } catch (e) {
      // the other process, probing too, deleted it
      hilog.debug(DOMAIN, TAG, 'probe: %{public}s', (e as Error).message);
    }
  }

  write(name: string, text: string): void {
    const path = this.path(name);
    const temp = `${path}.tmp`;
    const f = fs.openSync(temp, fs.OpenMode.CREATE | fs.OpenMode.TRUNC | fs.OpenMode.WRITE_ONLY);
    try {
      fs.writeSync(f.fd, text);
      fs.fsyncSync(f.fd);
    } finally {
      fs.closeSync(f);
    }
    fs.renameSync(temp, path);
  }
}

// the preferences files this process once read with something in them, noted in its own sandbox: preferences that fail
// to load read as empty, they do not throw, so one of these that reads empty was not read
export class SeenFiles {
  private readonly files: DataFiles;
  private seen: string[] | undefined = undefined;
  // the note reads, but is no list: written anew
  private broken: boolean = false;
  private readonly putting: Set<string> = new Set();

  // [files] this process's own (DataFiles.find false)
  constructor(files: DataFiles) {
    this.files = files;
  }

  // undefined where the note is there but does not read, or it cannot be told yet whether it is there
  private load(): string[] | undefined {
    if (this.seen === undefined) {
      let text = '[]';
      try {
        text = this.files.read(SEEN_FILE);
      } catch (e) {
        if (!noFile(e as Error, () => this.files.probe())) {
          return undefined;
        }
      }
      try {
        this.seen = JSON.parse(text) as string[];
      } catch (e) {
        this.broken = true;
      }
    }
    return this.seen;
  }

  // false while the note could not be read, so an empty preferences file says nothing (before the first unlock)
  get known(): boolean {
    return this.load() !== undefined || this.broken;
  }

  // the process's own directory is open
  get unlocked(): boolean {
    return unlocked(() => this.files.probe());
  }

  // true also where that cannot be told
  has(file: string): boolean {
    return this.load()?.includes(file) ?? true;
  }

  // [file]'s mark put by this process: not seen until [flushed], as one killed before would leave a good file without it
  markPut(file: string, flushed: Promise<void>): Promise<void> {
    this.putting.add(file);
    return flushed.then(() => {
      this.putting.delete(file);
      this.add(file);
    });
  }

  // one not written is tried again at the next read
  add(file: string): void {
    if (!this.known) {
      return;
    }
    const seen = this.seen ?? [];
    if (seen.includes(file) || this.putting.has(file)) {
      return;
    }
    try {
      const all = seen.concat([file]);
      this.files.write(SEEN_FILE, JSON.stringify(all));
      this.seen = all;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings seen: %{public}s', (e as Error).message);
    }
  }
}

export enum Writer { APP, KEYBOARD }

// the settings' preferences, in the app data group when the build has one: each process writes its own file and
// reads the other's afresh
export class SettingsStore {
  private readonly files: PrefsFiles;
  private readonly writer: Writer;
  private readonly data: DataFiles;
  private readonly seen: SeenFiles;
  // reads in a row the keyboard's own file did not load
  private misses: number = 0;
  // this process's copy of its own file was taken while that could be empty for want of the first unlock
  private early: boolean = false;
  // each TextFile's text as last read or written here, by its generation: an unchanged one is not read again
  private readonly texts: Map<string, TextRead> = new Map();
  // whether the group's files open, undefined until known
  private grouped: boolean | undefined = undefined;

  constructor(files: PrefsFiles, writer: Writer, data: DataFiles, seen: SeenFiles) {
    this.files = files;
    this.writer = writer;
    this.data = data;
    this.seen = seen;
  }

  // one data directory for the process: found once, not again for each page's store
  private static systemData: SystemData | undefined = undefined;
  private static systemSeen: SeenFiles | undefined = undefined;

  static of(context: common.Context, writer: Writer): SettingsStore {
    if (SettingsStore.systemData === undefined) {
      SettingsStore.systemData = new SystemData(context);
    }
    if (SettingsStore.systemSeen === undefined) {
      const own = new SystemData(context);
      own.find(false);
      SettingsStore.systemSeen = new SeenFiles(own);
    }
    return new SettingsStore(new SystemPrefs(context), writer, SettingsStore.systemData, SettingsStore.systemSeen);
  }

  // for the files that are neither process's settings (WordFiles.ets); theirs to throw while [dataReady] is false
  get mailFiles(): MailFiles {
    return this.data;
  }

  // for the user's layouts (Layouts.ets): theirs to throw while [dataReady] is false
  get dataFiles(): DataFiles {
    return this.data;
  }

  // the data directory found: until then its files neither read nor write
  get dataReady(): boolean {
    return this.data.ready();
  }

  // false: the build has no data group, so the keyboard does not see what is written here
  get shared(): boolean {
    return this.probe() !== false;
  }

  // a build said to have no data group, asked again: true where that is not so (any more), the directory and the settings
  // then to be found and read again
  regroup(): boolean {
    if (this.grouped !== false) {
      return false;
    }
    this.grouped = undefined;
    if (this.probe() === false) {
      return false;
    }
    this.data.lose();
    this.texts.clear();
    return true;
  }

  // a profile without the group is final but for [regroup], once told after the first unlock (before it the same error may
  // mean another thing); any other failure (the group's directory not open yet) is tried again at the next read
  private probe(): boolean | undefined {
    if (this.grouped === undefined) {
      try {
        this.mine(GROUP);
        this.grouped = true;
      } catch (e) {
        const no = this.noGroup(e as Error);
        hilog.warn(DOMAIN, TAG, 'settings: %{public}s: %{public}s %{public}s', no ? 'no data group' : 'not yet',
          String((e as BusinessError).code), (e as Error).message);
        if (no) {
          this.grouped = false;
        }
      }
    }
    return this.grouped;
  }

  private noGroup(e: Error): boolean {
    // the emulator's preferences throw it with the code as a string
    if (Number((e as BusinessError).code) !== NO_GROUP || !this.seen.unlocked) {
      return false;
    }
    // [e] may be from just before the unlock
    try {
      this.mine(GROUP);
      return false;
    } catch (again) {
      return Number((again as BusinessError).code) === NO_GROUP;
    }
  }

  // this process's own file as it is here, but for a copy taken too early
  private mine(group: string | undefined): Getter {
    const known = this.seen.known;
    const get = this.files.getter(this.own(), group, known && this.early);
    this.early = !known;
    return get;
  }

  private own(): string {
    return this.writer === Writer.APP ? APP_FILE : IME_FILE;
  }

  // the other process's file as it last flushed it, this process's own as it is here (dropping that copy could
  // read back the file before a flush of this process's still on its way, and the next put would write that)
  read(): Settings {
    const grouped = this.probe();
    if (grouped === undefined) {
      return new Settings();
    }
    const group = grouped ? GROUP : undefined;
    const app = this.file(APP_FILE, group);
    if (app === undefined) {
      return new Settings();
    }
    const ime = this.file(IME_FILE, group);
    const s = Settings.from(app, ime ?? ((key: string, fallback: preferences.ValueType) => fallback));
    const phrases = this.text(PHRASES_FILE, s.phrasesGen, s.phrases);
    s.phrases = phrases ?? '';
    s.appOk = true;
    s.phrasesOk = phrases !== undefined;
    s.phrasesGone = phrases === undefined && this.gone(PHRASES_FILE);
    const common = this.text(COMMON_FILE, s.commonWordsGen, '');
    s.commonWords = common ?? '';
    s.commonWordsOk = common !== undefined;
    s.commonWordsGone = common === undefined && this.gone(COMMON_FILE);
    const rare = this.text(RARE_FILE, s.rareCharsGen, '');
    s.rareChars = rare ?? '';
    s.rareCharsOk = rare !== undefined;
    s.rareCharsGone = rare === undefined && this.gone(RARE_FILE);
    // the lists are the keyboard's file's: not read, that file is not. The keyboard does not read those it writes
    const words = this.writer === Writer.APP ? this.text(WORDS_FILE, s.wordsGen, s.words) : '';
    s.words = words ?? '';
    s.imeOk = ime !== undefined && words !== undefined;
    this.migrate().catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
    return s;
  }

  // [file]'s text at generation [gen] (0: [old], its preferences key's); undefined where it does not read, which
  // is not kept, so the next read tries again
  private text(file: TextFile, gen: number, old: string): string | undefined {
    if (gen === 0) {
      return old;
    }
    const last = this.texts.get(file.file);
    if (last !== undefined && last.gen === gen) {
      return last.text;
    }
    try {
      const text = this.data.read(file.file);
      this.texts.set(file.file, new TextRead(gen, text));
      return text;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s: %{public}s', file.file, (e as Error).message);
      return undefined;
    }
  }

  // whether [file] is not there at all, rather than not readable for now
  private gone(file: TextFile): boolean {
    try {
      this.data.read(file.file);
      return false;
    } catch (e) {
      return noFile(e as Error, () => this.data.probe());
    }
  }

  // the file of [key], PHRASES, COMMON_WORDS or RARE_CHARS, written anew, empty, where it is gone: refused where it is there, or
  // does not read for another reason, so nothing of the user's is written over
  restartText(key: string): Promise<void> {
    if (!this.gone(key === PHRASES ? PHRASES_FILE : key === COMMON_WORDS ? COMMON_FILE : RARE_FILE)) {
      return Promise.reject(new Error('the file is there'));
    }
    return this.put(key, '');
  }

  // this process's large text still in its preferences (a build before the files) moved into its file, once the
  // data directory is found; a move cut short is done again, the generation set clearing the key alone
  migrate(): Promise<void> {
    const grouped = this.probe();
    if (grouped === undefined) {
      return Promise.resolve();
    }
    return this.data.find(grouped).then(() => {
      const mine = this.writer === Writer.APP ? PHRASES_FILE : WORDS_FILE;
      const own = this.mine(grouped ? GROUP : undefined);
      const old = own(mine.key, '');
      if (typeof old !== 'string' || old.length === 0) {
        return Promise.resolve();
      }
      const gen = own(mine.gen, 0);
      return typeof gen === 'number' && gen > 0 ? this.files.put(this.own(), grouped ? GROUP : undefined, mine.key, '') :
        this.put(mine.key, old);
    });
  }

  private static id(name: string, group: string | undefined): string {
    return `${group ?? ''}/${name}`;
  }

  // whether [get] has [name]'s keys, not those of a file that did not load. Asked before any other key is read: once
  // loaded it stays so, where a load that failed is tried again at each key. [known]: SeenFiles.known before [get] was made
  private loaded(name: string, group: string | undefined, get: Getter, known: boolean): boolean {
    const id = SettingsStore.id(name, group);
    if (get(WRITTEN, false) === true) {
      if (name === this.own()) {
        this.early = false;
      }
      this.seen.add(id);
      return true;
    }
    return known && !this.seen.has(id);
  }

  // undefined when it does not read (the other process flushing it, say), told apart from one that is empty
  private file(name: string, group: string | undefined): Getter | undefined {
    const mine = name === this.own();
    try {
      const known = this.seen.known;
      let get = mine ? this.mine(group) : this.files.getter(name, group, true);
      let ok = this.loaded(name, group, get, known);
      if (!ok && mine) {
        // nothing of this process's is on its way into it (put refuses), so its copy can go
        get = this.files.getter(name, group, true);
        ok = this.loaded(name, group, get, known);
      }
      if (mine && this.writer === Writer.KEYBOARD) {
        this.misses = ok ? 0 : known || this.seen.unlocked ? this.misses + 1 : this.misses;
      }
      if (ok || (mine && this.lost())) {
        return get;
      }
      hilog.error(DOMAIN, TAG, 'settings: %{public}s reads empty', name);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s: %{public}s', name, (e as Error).message);
    }
    return undefined;
  }

  private lost(): boolean {
    return this.misses >= LOST_READS;
  }

  // the app's file begun anew where it does not load, as the user said: the habits off, the files of its texts and an
  // export not saved as they are
  restart(): Promise<void> {
    const grouped = this.probe();
    if (this.writer !== Writer.APP || grouped === undefined || !this.seen.unlocked) {
      return Promise.reject(new Error('the settings cannot be opened yet'));
    }
    const group = grouped ? GROUP : undefined;
    return this.data.find(grouped).then(() => {
      if (this.file(APP_FILE, group) !== undefined) {
        return;
      }
      const gen = (file: TextFile): number => this.gone(file) ? 0 : Date.now();
      const anew: [string, preferences.ValueType][] = [[USE_HABITS, false], [PHRASES_GEN, gen(PHRASES_FILE)],
        [COMMON_WORDS_GEN, gen(COMMON_FILE)], [LAYOUTS_GEN, Date.now()], [RARE_CHARS_GEN, gen(RARE_FILE)],
        ...exportFound(this.data.list(), String(this.file(IME_FILE, group)?.(EXPORT_DONE, '') ?? '')), [WRITTEN, true]];
      return Promise.all(anew.map((w: [string, preferences.ValueType]) => this.files.put(APP_FILE, group, w[0], w[1])))
        .then(() => {});
    });
  }

  // into this process's own file, written through for the other process's next read; refused where that file did not
  // load, as a flush would write the empty copy over it
  put(key: string, value: preferences.ValueType): Promise<void> {
    if (IME_KEYS.includes(key) !== (this.writer === Writer.KEYBOARD)) {
      return Promise.reject(new Error(`${key} is the other process's to write`));
    }
    const grouped = this.probe();
    if (grouped === undefined) {
      return Promise.reject(new Error('the settings cannot be opened yet'));
    }
    const group = grouped ? GROUP : undefined;
    try {
      const known = this.seen.known;
      const own = this.mine(group);
      if (!this.loaded(this.own(), group, own, known) && !this.lost()) {
        return Promise.reject(new Error('没能读出设置'));
      }
      if (own(WRITTEN, false) !== true) {
        this.seen.markPut(SettingsStore.id(this.own(), group), this.files.put(this.own(), group, WRITTEN, true))
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: %{public}s', e.message));
      }
      const file = [PHRASES_FILE, COMMON_FILE, RARE_FILE, WORDS_FILE].find((f: TextFile) => f.key === key);
      return file === undefined ? this.files.put(this.own(), group, key, value) :
        this.putText(file, typeof value === 'string' ? value : String(value), group);
    } catch (e) {
      return Promise.reject(e);
    }
  }

  // the file first, then its generation: a read never has a generation whose file is not there yet; the old key
  // emptied (a build before the files)
  private putText(file: TextFile, text: string, group: string | undefined): Promise<void> {
    this.data.write(file.file, text);
    const own = this.files.getter(this.own(), group, false);
    const last = own(file.gen, 0);
    const gen = Math.max((typeof last === 'number' ? last : 0) + 1, Date.now());
    this.texts.set(file.file, new TextRead(gen, text));
    const flushed: Promise<void>[] = [this.files.put(this.own(), group, file.gen, gen)];
    const old = own(file.key, '');
    if (typeof old === 'string' && old.length > 0) {
      flushed.push(this.files.put(this.own(), group, file.key, ''));
    }
    return Promise.all(flushed).then(() => {});
  }
}
