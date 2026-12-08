// The settings the app's page writes and the keyboard reads, under Android's names and defaults. The keyboard's
// sandbox sees only an app data group, and each process caches preferences, so the keyboard rereads at each field.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PHRASES } from './Phrases';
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
// @kit.CoreFileKit's "no such file or directory"
export const NO_FILE = 13900002;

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
// Android's PinyinKeyboard the HarmonyOS keyboard has: the 26 keys or the nine keys
export const PINYIN_KEYBOARD = 'pinyin_keyboard';
export const FULL = 'Full';
export const NINE_KEYS = 'NineKeys';
export const PINYIN_KEYBOARDS: string[][] = [[FULL, '全键盘'], [NINE_KEYS, '九键']];
// the 模糊音 pairs ticked, by the engine's names, as a JSON list
export const FUZZY = 'fuzzy';
// 清空学到的, asked by the app and done by the keyboard (which holds the learning): each request an id of its own,
// done once the keyboard has written the same id back; and when it last cleared. Ids, not times: a clock set back
// would leave a later request looking older than the last one done.
export const CLEAR_ASKED = 'clear_learned_asked';
export const CLEAR_DONE = 'clear_learned_done';
export const CLEARED_AT = 'clear_learned_at';
// the request the keyboard tried and could not do, and why (`<id>|locked`: before the first unlock;
// `<id>|unavailable`: the learning would not open; `<id>|failed`: not written)
export const CLEAR_NOT = 'clear_learned_not';
export const PHRASES_GEN = 'custom_phrases_gen';
export const WORDS_GEN = 'words_gen';
// the keys in the keyboard's file
const IME_KEYS: string[] = [CLEAR_DONE, CLEARED_AT, CLEAR_NOT, WORDS_DONE, WORD_RESULTS, WORDS_ANSWERED, WORDS, WORDS_GEN];

// a large text (preferences are for small values): a file of its own in the data directory, written by one process,
// and its generation in that process's preferences; [key] the preferences key it was before (read while the
// generation is 0, a build before the files)
interface TextFile {
  key: string;
  gen: string;
  file: string;
}

const PHRASES_FILE: TextFile = { key: PHRASES, gen: PHRASES_GEN, file: 'custom_phrases.txt' };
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
export class Settings implements WordMail {
  haptic: string = FOLLOWING_SYSTEM;
  sound: string = FOLLOWING_SYSTEM;
  followDark: boolean = true;
  pinyinKeyboard: string = FULL;
  normalTheme: ThemeChoice = DEFAULT_NORMAL;
  lightTheme: ThemeChoice = DEFAULT_LIGHT;
  darkTheme: ThemeChoice = DEFAULT_DARK;
  fuzzy: string[] = [];
  // the custom phrase file's text; empty for none
  phrases: string = '';
  phrasesGen: number = 0;
  // the word library's mailbox (Words.ets), each as its JSON or id
  wordOps: string = '';
  wordsAsked: string = '';
  wordsDone: number = 0;
  wordResults: string = '';
  wordsAnswered: string = '';
  words: string = '';
  wordsGen: number = 0;
  clearAsked: string = '';
  clearDone: string = '';
  clearedAt: number = 0;
  clearNot: string = '';
  // whether the app's file, and the keyboard's, were read: a page saving whole values over what it read refuses
  // while its file was not (Android's readable), as defaults are not what the file holds
  appOk: boolean = false;
  imeOk: boolean = false;
  // the phrases' file is not there though its generation says it was written (removed from outside): not readable,
  // and nothing to read again, so the phrase page offers to start it anew
  phrasesGone: boolean = false;

  // ThemeManager.activeTheme: the light or dark one by the system's mode while following it, else the one theme
  themeFor(systemDark: boolean): ThemeChoice {
    return this.followDark ? (systemDark ? this.darkTheme : this.lightTheme) : this.normalTheme;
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
    s.pinyinKeyboard = text(app, PINYIN_KEYBOARD) === NINE_KEYS ? NINE_KEYS : FULL;
    s.normalTheme = ThemeChoice.of(text(app, NORMAL_THEME), DEFAULT_NORMAL);
    s.lightTheme = ThemeChoice.of(text(app, LIGHT_THEME), DEFAULT_LIGHT);
    s.darkTheme = ThemeChoice.of(text(app, DARK_THEME), DEFAULT_DARK);
    s.fuzzy = fuzzyOf(text(app, FUZZY));
    s.phrases = text(app, PHRASES);
    s.phrasesGen = time(app, PHRASES_GEN);
    s.wordOps = text(app, WORD_OPS);
    s.wordsAsked = text(app, WORDS_ASKED);
    s.wordsDone = time(ime, WORDS_DONE);
    s.wordResults = text(ime, WORD_RESULTS);
    s.wordsAnswered = text(ime, WORDS_ANSWERED);
    s.words = text(ime, WORDS);
    s.wordsGen = time(ime, WORDS_GEN);
    // a test build before ids stored the request's time
    const asked = app(CLEAR_ASKED, '');
    s.clearAsked = typeof asked === 'number' ? String(asked) : typeof asked === 'string' ? asked : '';
    s.clearDone = text(ime, CLEAR_DONE);
    s.clearedAt = time(ime, CLEARED_AT);
    s.clearNot = text(ime, CLEAR_NOT);
    return s;
  }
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
// an earlier one, apart
export function clearRequest(now: number, salt: number): string {
  return `${now}-${Math.floor(salt * 1e9)}`;
}

// the request a field's start clears for, '' for none: one not yet done
export function clearToDo(s: Settings): string {
  return s.clearAsked.length > 0 && s.clearAsked !== s.clearDone ? s.clearAsked : '';
}

// a field's start clearing what was learned where asked: what the keyboard's file is then to hold (nothing where it
// did not clear, so the request stays for a later field), already set in [s]
export function clearLearnedFor(s: Settings, keeps: () => boolean, clear: () => boolean,
  now: number): [string, preferences.ValueType][] {
  const request = clearToDo(s);
  if (request.length === 0) {
    return [];
  }
  // an engine not keeping what it learns is in memory alone (before the first unlock): cleared there it would come
  // back at the next open. Clearing false: the learning would not open; a throw: the record could not be written. Each
  // way the request stays, tried again at the next field, and the settings page says which
  let cleared = false;
  let why = 'locked';
  if (keeps()) {
    try {
      cleared = clear();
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
  return [[CLEARED_AT, now], [CLEAR_DONE, request]];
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
    return '下次打开键盘时清空';
  }
  return s.clearedAt > 0 ? `已清空（${new Date(s.clearedAt).toLocaleString()}）` : '';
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
export interface DataFiles {
  // the directory found: [grouped] the data group's, false this process's own (the other process does not see it)
  find(grouped: boolean | undefined): Promise<void>;
  // the file's text; throws where it does not read (not there, the directory not found yet)
  read(name: string): string;
  // the whole text into a temporary file then renamed over the file, so a read has the old text or the new
  write(name: string, text: string): void;
  // whether the directory is found, so read and write can work
  ready(): boolean;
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

  private path(name: string): string {
    if (this.dir === undefined) {
      throw new Error('the data directory is not found yet');
    }
    return `${this.dir}/${name}`;
  }

  ready(): boolean {
    return this.dir !== undefined;
  }

  read(name: string): string {
    return fs.readTextSync(this.path(name));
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

export enum Writer { APP, KEYBOARD }

// the settings' preferences, in the app data group when the build has one: each process writes its own file and
// reads the other's afresh
export class SettingsStore {
  private readonly files: PrefsFiles;
  private readonly writer: Writer;
  private readonly data: DataFiles;
  // each TextFile's text as last read or written here, by its generation: an unchanged one is not read again
  private readonly texts: Map<string, TextRead> = new Map();
  // whether the group's files open, undefined until known
  private grouped: boolean | undefined = undefined;

  constructor(files: PrefsFiles, writer: Writer, data: DataFiles) {
    this.files = files;
    this.writer = writer;
    this.data = data;
  }

  // one data directory for the process: found once, not again for each page's store
  private static systemData: SystemData | undefined = undefined;

  static of(context: common.Context, writer: Writer): SettingsStore {
    if (SettingsStore.systemData === undefined) {
      SettingsStore.systemData = new SystemData(context);
    }
    return new SettingsStore(new SystemPrefs(context), writer, SettingsStore.systemData);
  }

  // the data directory found: until then its files neither read nor write
  get dataReady(): boolean {
    return this.data.ready();
  }

  // false: the build has no data group, so the keyboard does not see what is written here
  get shared(): boolean {
    return this.probe() !== false;
  }

  // a profile without the group is final; any other failure (an extension started before the first unlock, its
  // group directory not open yet) is tried again at the next read
  private probe(): boolean | undefined {
    if (this.grouped === undefined) {
      try {
        this.files.getter(this.own(), GROUP, false);
        this.grouped = true;
      } catch (e) {
        // the emulator's preferences throw it with the code as a string
        const no = Number((e as BusinessError).code) === NO_GROUP;
        hilog.warn(DOMAIN, TAG, 'settings: %{public}s: %{public}s %{public}s', no ? 'no data group' : 'not yet',
          String((e as BusinessError).code), (e as Error).message);
        if (no) {
          this.grouped = false;
        }
      }
    }
    return this.grouped;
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
    const app = this.file(APP_FILE, group, this.writer !== Writer.APP);
    if (app === undefined) {
      return new Settings();
    }
    const ime = this.file(IME_FILE, group, this.writer !== Writer.KEYBOARD);
    const s = Settings.from(app, ime ?? ((key: string, fallback: preferences.ValueType) => fallback));
    // the phrases are the app's file's, the lists the keyboard's: one not read is that file not read
    const phrases = this.text(PHRASES_FILE, s.phrasesGen, s.phrases);
    s.phrases = phrases ?? '';
    s.appOk = phrases !== undefined;
    s.phrasesGone = phrases === undefined && this.gone(PHRASES_FILE);
    // the keyboard does not read the lists it writes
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
      return Number((e as BusinessError).code) === NO_FILE;
    }
  }

  // the phrases' file written anew, empty, where it is gone: refused where it is there, or does not read for another
  // reason, so no phrases are written over
  restartPhrases(): Promise<void> {
    if (!this.gone(PHRASES_FILE)) {
      return Promise.reject(new Error('the phrases file is there'));
    }
    return this.put(PHRASES, '');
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
      const own = this.files.getter(this.own(), grouped ? GROUP : undefined, false);
      const old = own(mine.key, '');
      if (typeof old !== 'string' || old.length === 0) {
        return Promise.resolve();
      }
      const gen = own(mine.gen, 0);
      return typeof gen === 'number' && gen > 0 ? this.files.put(this.own(), grouped ? GROUP : undefined, mine.key, '') :
        this.put(mine.key, old);
    });
  }

  // undefined when it does not read (the other process flushing it, say), told apart from one that is empty
  private file(name: string, group: string | undefined, fresh: boolean): Getter | undefined {
    try {
      return this.files.getter(name, group, fresh);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s: %{public}s', name, (e as Error).message);
      return undefined;
    }
  }

  // into this process's own file, written through for the other process's next read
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
      const file = [PHRASES_FILE, WORDS_FILE].find((f: TextFile) => f.key === key);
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
