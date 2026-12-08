// lib/engine-rs/ffi-ohos/src/ohos.rs, by hand: napi-ohos writes none without its CLI.

/** What one key or pick does: delete deleteBefore code points before the cursor, insert commit, then show preedit
 *  and candidates. handedBack: the engine left the key; after that the keyboard does what it does in the field
 *  (Enter: the field's action; Backspace: delete the character before the cursor). */
export interface KeyReply {
  commit: string;
  deleteBefore: number;
  preedit: string;
  candidates: string[];
  predicting: boolean;
  hasPreviousPage: boolean;
  hasNextPage: boolean;
  handedBack: boolean;
  /** The nine keys' syllables offered for what is typed, and the list's id their picks name (syllableKey). */
  syllables: string[];
  syllablesId: number;
}

/** The nine keys' digit as a key while typing pinyin by them; null for no digit. */
export function nineKey(digit: number): string | null;

/** The index-th of the syllables a reply offered in list id, as a key; null for none. */
export function syllableKey(index: number, id: number): string | null;

/** Opens engines by one policy, the shared crate's: a pack that failed is not tried again until its file changes; a
 *  learning directory busy or not writable yet gives an engine that learns in memory (Engine.keeps() false). */
export class Opener {
  constructor();
  /** data: the text pack's .youmopack or a directory of its files; userDir: where learning is kept (undefined:
   *  memory alone); offsetMs: the time zone's offset now. Null when this same pack failed before; throws when it
   *  does not open now. */
  open(data: string, userDir: string | undefined | null, offsetMs: number): Engine | null;
  /** The same over a pack lying in fd from offset for length bytes, as getRawFdSync gives a HAP's rawfile, with the
   *  files it lacks lent (the app's own assets); every fd stays the caller's to close. */
  within(fd: number, offset: number, length: number, lent: LentFile[], userDir: string | undefined | null,
    offsetMs: number): Engine | null;
}

/** A file the text pack lacks, lying in fd as getRawFdSync gives a HAP's rawfile. */
export interface LentFile {
  name: string;
  fd: number;
  offset: number;
  length: number;
}

/** Full pinyin on the Rust engine; every call on the thread that made it. */
export class Engine {
  /** Whether what it learns is kept (false: in memory, the learning directory not writable yet). */
  keeps(): boolean;
  /** Each punctuation key's first mark (the app's table), as the keys and their long presses show it. */
  punctuationKeys(): Record<string, string>;
  /** key: a character as typed, or 'space', 'backspace', 'enter', 'pageUp', 'pageDown'. */
  key(key: string, learning: boolean): KeyReply;
  /** The index-th candidate of the page shown. */
  pick(index: number, learning: boolean): KeyReply;
  /** Pinyin by the nine keys or by letters; what is typed is dropped. */
  setNine(nine: boolean): KeyReply;
  /** count candidates of the whole list from the from-th, fewer at its end: the expanded candidates. */
  candidates(from: number, count: number): string[];
  /** The index-th candidate of the whole list, as candidates counts. */
  pickAt(index: number, learning: boolean): KeyReply;
  reset(): KeyReply;
  setOffset(offsetMs: number): void;
  /** level 'LOW', 'MEDIUM' or 'HIGH' (which sentence models run) and fuzzy the 模糊音 pairs by the engine's names
   *  ('Z_ZH', 'AN_ANG', …); every other setting the engine's default. Throws on a name it does not know. */
  setSettings(level: string, fuzzy: string[]): void;
  /** Android's 清空学到的: what was learned and the habits with it; with all, the user's words, pins and blocks too
   *  (back to as installed). False if there is nothing to clear yet (the learning not there before the first
   *  unlock); throws if the record could not be written. */
  clearLearned(all: boolean): boolean;
  /** The user's custom phrases as formatPhrases wrote them (empty: none, the built-in ones alone). */
  setPhrases(text: string): void;
  /** The user's words of kind ('added', 'learned', 'blocked') as the word page lists them. */
  userWords(kind: string): UserWord[];
  /** The reading the dictionary gives text, null when it has none (Android's pinyinOf). */
  pinyinOf(text: string): string | null;
  /** 添加词, or with block 屏蔽一个词; pinyin blank reads the word's own. */
  putWord(text: string, pinyin: string, block: boolean): WordPutting;
  /** Deletes words as listed of kind: added ones untypeable, learned forgotten, blocked shown again. How many were there. */
  removeWords(kind: string, words: UserWord[]): number;
  /** True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
   *  can be written: close it and open another, which reads the learning there. */
  userDirReady(): boolean;
  /** The messages since the last take, oldest first; each went to hilog as it came. */
  takeLogs(): string[];
  /** Closes the engine, waiting up to timeoutMs for its writes; false if they outlast it. */
  close(timeoutMs: number): boolean;
}

/** A custom phrase: order its place among the candidates from 1, negative while turned off. */
export interface CustomPhrase {
  key: string;
  order: number;
  value: string;
}

/** The user's phrase file read as the engine reads it, turned-off ones too. */
export function customPhrases(text: string): CustomPhrase[];

/** phrases as the phrase file, for customPhrases and Engine.setPhrases. */
export function formatPhrases(phrases: CustomPhrase[]): string;

/** Whether key may be a phrase's key: letters alone. */
export function isPhraseKey(key: string): boolean;

/** A word as the word page lists it: lastUsed local days since the epoch and idle typing days since (-2147483648 when
 *  unknown), order larger for later learned, table the input method of a table's word (empty for pinyin's). */
export interface UserWord {
  text: string;
  pinyin: string;
  count: number;
  lastUsed: number;
  idle: number;
  order: number;
  table: string;
}

/** What Engine.putWord did: outcome 'put' (pinyin the one used), 'unknown' (no reading found) or 'invalid'. */
export interface WordPutting {
  outcome: string;
  pinyin?: string;
}

/** Whether pinyin reads text, a syllable a character. */
export function wordReads(text: string, pinyin: string): boolean;

/** Reads the pack at path through as Android's import does (signature, manifest, every file's hash), writes it to out
 *  STORED (to be mapped in place) whatever zip it came as, and returns its version; throws saying why not, nothing
 *  left at out. Trusts the release key alone. */
export function checkPack(path: string, out: string): number;

/** A path of a theme's SVG icon: its outline, its own colour (0xAARRGGBB; none: the icon's tint), rule and alpha. */
export interface SvgPath {
  d: string;
  fill?: number;
  rule: string;
  alpha: number;
}

/** A theme's SVG icon: its view box and paths, fitted alike in a key's box. */
export interface SvgIcon {
  vw: number;
  vh: number;
  vx: number;
  vy: number;
  paths: SvgPath[];
}

/** text read as a theme's SVG icon; null when it is not one a theme may give, and the app's own is drawn. */
export function svgIcon(text: string): SvgIcon | null;

/** A theme as its file's text, the version drawn and the system's colours (ARGB by name); filesIn: a pack's directory,
 *  its files named by their paths there. Read once, on the first scene built with it. */
export class SceneTheme {
  constructor(text: string, dark: boolean, systemLight: Record<string, number>, systemDark: Record<string, number>,
    filesIn: string | undefined | null);
  /** The theme's fonts by name, each a file in filesIn: a text op names its font. */
  fonts(): Record<string, string>;
  /** The theme's icons by name, each a file in filesIn (a raster one an image; an SVG's paths are not drawn here). */
  icons(): Record<string, string>;
  /** The theme's colours by name as 0xAARRGGBB, for this light or dark: the bar and panels drawn beside the scene. */
  colors(): Record<string, number>;
  /** The theme's picture for this light or dark; null with none. */
  picture(): ScenePicture | null;
  /** The bar's own ground; null where the keyboard's shows through. scenes: the window's, as Android's
   *  SceneWindow.scenes (compact, landscape, floating, one-handed, split, flat); dark comes from the theme. */
  barBase(scenes?: string[]): SceneBarBase | null;
}

/** The bar's ground, as Android's SceneBar.background: a colour (0xAARRGGBB), or, picture set, the picture's part
 * under the bar (blur in dp, brightness in percent, a colour over it) and the colour without one. */
export interface SceneBarBase {
  picture: boolean;
  color: number;
  blurDp: number;
  brightness: number;
  over?: number;
}

/** A theme's picture: its cuts' files (each in filesIn), its blur in dp and brightness in percent. */
export interface ScenePicture {
  portrait?: string;
  landscape?: string;
  blurDp: number;
  brightness: number;
}

/** A layout and the fragments it includes (by id), each as its file's text. */
export class SceneLayout {
  constructor(layout: string, fragments: Record<string, string>);
  /** Its named keys' built-in long-press lists, the letters' as caps has them. */
  keyLists(caps: boolean): KeyList[];
  /** Its keys' corners with no setting of the user's, as the env's `marks`; null for a layout not read. */
  marks(punctuation: Record<string, string>): string | null;
}

/** A named key's built-in long-press list: each item's text and how it types (`key`, `as-is`, `keypad:<digit>`,
 *  `action:<name>`), how many are its row, the first (swiped; -1: none) and the one in focus as it opens. */
export interface KeyList {
  name: string;
  items: string[];
  commits: string[];
  row: number;
  first: number;
  focus: number;
}

/** A text measured by ArkTS: its font, weight, size and letter spacing (0: none) as sceneBuild asked, and the answer. */
export interface SceneSize {
  text: string;
  font: string;
  weight: number;
  size: number;
  letterSpacing: number;
  advance: number;
  inkLeft: number;
  inkTop: number;
  inkRight: number;
  inkBottom: number;
  top: number;
  bottom: number;
}

/** The platform's text sizes, told in batches: what sceneBuild answers it lacks, measured and told at once. */
export class SceneMeasurer {
  constructor();
  tell(sizes: SceneSize[]): void;
}

/** The scene of layout in theme for envJson (EnvJson's) as bytes, the encoding Android's SceneBytes reads: the format
 *  (1), then tag 0 and the scene, 1 and the problems that refused it, or 2 and the texts measurer is to be told before
 *  asking again. */
export function sceneBuild(theme: SceneTheme, layout: SceneLayout, envJson: string, measurer: SceneMeasurer): ArrayBuffer;

/** The key preview bubble of text over a key keyWidth wide (size: its text's px, null for a symbol's): sceneBuild's
 *  answer, its tag 0 followed by the popup's own tag (0: a scene). */
export function scenePreview(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, text: string, keyWidth: number,
  size: number | null): ArrayBuffer;

/** A long press's keys' width, height and text size (popup tag 2: numbers) for labels in columns, within room px. */
export function scenePopupKeys(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[],
  columns: number, room: number | null, minWidth: number, height: number): ArrayBuffer;

/** A long press's keys: rows bottom first, each the labels' indices by column (-1: none), selected in focus. */
export function scenePopup(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[],
  rows: number[][], width: number, height: number, size: number, selected: number): ArrayBuffer;

/** The scene calls that panicked so far, caught and answered as refusals; each went to hilog with its place and trace. */
export function scenePanics(): number;
/** youmo-replay's script of a layer (engine, host, scene) over files laid out as the repository under root; a
 *  library built without the `replay` feature answers a `!` line. */
export function replay(layer: string, script: string, root: string): string;
/** Every replay case against its golden file; the last line reads `replay <n> cases, <m> failed`. */
export function replayCheck(root: string): string;
