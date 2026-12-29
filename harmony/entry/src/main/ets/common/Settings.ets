// The settings the app's page writes and the keyboard reads, under Android's names and defaults. The keyboard's
// sandbox sees only an app data group, and each process caches preferences, so the keyboard rereads at each field.
import BuildProfile from 'BuildProfile';
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { BusinessError } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { COMMON_WORDS } from './CommonWords';
import { appPuts, BUTTON_X, BUTTON_Y, chosen, KEYBOARD_KEYS, pickPuts, pickRemoves, SYMBOLS_LOCKED, withPicks } from './KeyboardPicks';
import { noFile, unlocked } from './Files';
import { HardSettings } from './HardwareSettings';
import { StyleSettings } from './StyleSettings';
import { ENABLED_METHODS, methodsOf, optionIn, optionsOf, SHUANGPIN_SCHEME } from './InputMethods';
import {
  CUSTOM, ENGLISH_KEYBOARD, ENGLISH_LAYOUT, FULL, LayoutChoice, LAYOUTS_GEN, LAYOUTS_OFFERED, NINE_KEYS, NUMBER_LAYOUT, PINYIN_KEYBOARD,
  PINYIN_LAYOUT, SHUANGPIN_KEYBOARD, SHUANGPIN_LAYOUT, SYMBOLS_LAYOUT, TABLE_IMS, TABLE_LAYOUT, tableKeyboardKey, tableLayoutKey
} from './Layouts';
import { PHRASES } from './Phrases';
import { RARE_CHARS } from './RareChars';
import { EXPORT_ASKED, EXPORT_DONE, EXPORT_KEPT, exportFound, FileMail, IMPORT_ASKED, IMPORT_DONE, IMPORT_TRIED, MailFiles } from './WordFiles';
import { WORD_OPS, WORD_RESULTS, WordMail, WORDS, WORDS_ANSWERED, WORDS_ASKED, WORDS_DONE } from './Words';
import { AUTO_BACKUP, BACKUP_ANSWER, BACKUP_ASK } from './KeptBackups';

import { FxSettings, PET_ACTIONS } from './FxSettings';
import { SizeStyle } from './SizeStyle';
import {
  COMMON_FILE, COMMON_WORDS_GEN, DataFiles, Getter, GROUP, PHRASES_FILE, PHRASES_GEN, PrefsFiles, RARE_CHARS_GEN, RARE_FILE, SeenFiles, SystemData,
  SystemPrefs, TextFile, TextRead, VOICE_FILE, VOICE_WRITING, VOICE_WRITING_GEN, WORDS_FILE, WORDS_GEN
} from './SettingsFiles';
const DOMAIN = 0x5970;
const TAG = 'youmo';
// one file for each process to write: a flush writes back the whole of this process's copy of a file, so a key the
// other process wrote in the same file would be put back to what this one last read
export const APP_FILE = 'settings';
export const IME_FILE = 'settings-ime';
// preferences' error: the signing profile names no such group
const NO_GROUP = 15501002;
// what the app's pages say then: nothing imported or set here reaches the keyboard. Not at once to install again, which
// loses the words that are only out of sight
export const NO_SHARED_DATA = '读不到和键盘共用的数据（设置、学到的词）：请重启手机；还不行再从应用市场重新安装，没备份的词会丢';
// in a preferences file once its process has put anything there (SeenFiles)
export const WRITTEN = 'written';
// the first-run guide and the versions' intros (Guide.ets)
export const INTRO_SEEN = 'intro_seen';
export const INTRO_NEVER = 'intro_never';
export const GUIDE_PENDING = 'guide_pending';
export const GUIDE_STEP = 'guide_step';
// the keyboard's own file not loading this many reads in a row is lost, and begun anew: all in it is made again
// (DoneNotes, the lists). The app's is the user's to give up (restart)
const LOST_READS = 3;

// Android's InputFeedbackMode, by its names
export const FOLLOWING_SYSTEM = 'FollowingSystem';
export const ENABLED = 'Enabled';
export const DISABLED = 'Disabled';
export const FEEDBACK_MODES: string[][] = [[FOLLOWING_SYSTEM, '跟随系统设置'], [ENABLED, '启用'], [DISABLED, '禁用']];

// AppPrefs' and ThemePrefs' keys
export const HAPTIC = 'haptic_on_keypress';
export const TOOLBAR_BUTTONS = 'toolbar_buttons';
// off: the menu key taken off the bar, the toolbar opened by a swipe across it or a command
export const TOOLBAR_EXPAND = 'toolbar_expand_button';
export const TOOLBAR_EVEN = 'toolbar_even_spacing';
export const EMOJI_TONE = 'default_emoji_skin_tone';
// EmojiModifier.SkinTone, by its place there
export const EMOJI_TONES: string[][] = [['Default', '无'], ['Type_1_2', '🏻 浅肤色'], ['Type_3', '🏼 中等浅肤色'], ['Type_4', '🏽 中等肤色'],
  ['Type_5', '🏾 中等深肤色'], ['Type_6', '🏿 深肤色']];
export const SOUND = 'sound_on_keypress';
// Android's 在键上划
export const KEY_DRAWING = 'key_drawing';
export const LONG_PRESS_DELAY = 'keyboard_long_press_delay';
// AppPrefs' levels, in ms
export const LONG_PRESS_LEVELS: [number, string][] = [[200, '短'], [300, '中'], [450, '长']];
export const SWIPE_UP = 'swipe_up';
export const SWIPE_DOWN = 'swipe_down';
export const SWIPE_LEFT = 'swipe_left';
export const SWIPE_RIGHT = 'swipe_right';
export const SPACE_MOVES = 'space_swipe_move_cursor';
// 开发者's, not in a backup
export const VERBOSE_LOG = 'verbose_log';
export const FIELD_INSPECTOR = 'editor_info_inspector';
export const QUICK_SWITCH = 'quick_switch_input_methods';
// the keyboard's: the input method in use before the current one, for 🌐 to go back to after a restart
export const LAST_OTHER_METHOD = 'last_other_input_method';
export const POPUP_ON_KEY_PRESS = 'popup_on_key_press';
export const LETTER_CASE = 'letter_case';
export const NINE_LETTERS = 't9_letters';
export const LETTER_CASES: string[][] = [['Lower', '总是小写'], ['Shift', '跟随 Shift'], ['Upper', '总是大写']];
export const KEY_SWIPES = 'key_swipes';
export const TWO_FINGER_GESTURES = 'two_finger_gestures';
// a longer key_swipes reads as none: a broken or made-up backup's (up to 4 MB) would be parsed at each Shift and each
// word typed
export const MOST_KEY_SWIPES = 256 * 1024;
// the 按键字符和快捷键 page's (AppPrefs' keys): long presses, scroll lists, the pet's gestures, where the ways' marks go
export const KEY_LISTS = 'key_lists';
export const SCROLL_LISTS = 'scroll_lists';
export const SWIPE_UP_AT = 'swipe_up_position';
export const SWIPE_DOWN_AT = 'swipe_down_position';
export const SWIPE_LEFT_AT = 'swipe_left_position';
export const SWIPE_RIGHT_AT = 'swipe_right_position';
/** 滑动方向's four, in mark_places' order: key, name, where its mark goes, that place before the user picks one. */
export const SWIPE_WAYS: [string, string, string, string][] = [
  [SWIPE_UP, '上滑', SWIPE_UP_AT, 'TopRight'], [SWIPE_DOWN, '下滑', SWIPE_DOWN_AT, 'TopLeft'],
  [SWIPE_LEFT, '左滑', SWIPE_LEFT_AT, 'Left'], [SWIPE_RIGHT, '右滑', SWIPE_RIGHT_AT, 'Right']];
export const DRAWS_GLIDE = 'Glide';
export const DRAWS_STROKES = 'StrokeFilter';
export const DRAWS_NOTHING = 'Off';
export const KEY_DRAWINGS: [string, string][] = [[DRAWS_GLIDE, '滑行输入'], [DRAWS_STROKES, '笔画/声调筛选'], [DRAWS_NOTHING, '关']];
export const STROKE_LIFT = 'stroke_lift';
// how far a stroke goes before it is no tap: youmo-board's StrokeLift has the numbers, in the pressed key's heights
export const STROKE_LIFTS: [string, string][] = [['High', '高（0.32 个键高）'], ['Medium', '中（0.48 个键高）'], ['Low', '低（0.8 个键高）']];
export const STROKE_PLAIN_KEYS = 'stroke_plain_keys';
export const SWIPE_GUARD_TYPING = 'swipe_guard_typing';
// the toolbar's 手写: the keyboard's, as `<HANDWRITING_RESTORED then>:<on>`, and what a restore brought in the app's file,
// which holds till it is turned again
export const HANDWRITING_OPEN = 'handwriting_open';
// the style 候选词注音 had as its command turned it off
export const READING_LAST = 'candidate_reading_last';
const HANDWRITING_RESTORED = 'handwriting_restored';
// 展开候选's split page's mask, the board crate's ZonesHint: the keyboard's, as `<ZONES_HINT_AGAIN then>|<hint>`, and when
// 手势's 「再显示一次」 last started it anew in the app's file
export const ZONES_HINT = 'expanded_zones_hint_seen';
// 注音's word on 繁体字 was said, once ever
export const ZHUYIN_TOLD = 'zhuyin_traditional_told';
// the clipboard's page last open and the emoji key's panel (Emoji, Emoticon): the keyboard's, in no backup
export const CLIP_PAGE_LEFT = 'clipboard_page';
export const LAST_PICKER = 'last_picker_type';
export const ZONES_HINT_AGAIN = 'expanded_zones_hint_again';
// the system's row under the keyboard upright and turned, vp, as the keyboard was last told: 大小与样式's sliders start over it
export const SYSTEM_ROWS: string[] = ['system_row', 'system_row_landscape'];
export const HANDWRITING_PAUSE = 'handwriting_pause';
// HandwritingPause, by its names: what the setting says and the pause in ms
export const PAUSES: string[][] = [['Fastest', '很短（0.3 秒）', '300'], ['Fast', '短（0.5 秒）', '500'], ['Medium', '中（0.7 秒）', '700'],
  ['Slow', '长（1 秒）', '1000'], ['Slowest', '很长（1.5 秒）', '1500']];
const MEDIUM_PAUSE = 2;
export const FOLLOW_DARK = 'follow_system_dark_mode';
export const NORMAL_THEME = 'normal_mode_theme';
export const LIGHT_THEME = 'light_mode_theme';
export const DARK_THEME = 'dark_mode_theme';
// each written with its theme: the version it names is the user's (youmo_themes::Slots)
export const NORMAL_KEPT = 'normal_mode_theme_kept';
export const LIGHT_KEPT = 'light_mode_theme_kept';
export const DARK_KEPT = 'dark_mode_theme_kept';

// a theme setting's choice, and beside it whether that names a version (youmo_themes::kept)
export function themePuts(slot: string, value: string): [string, string | boolean][] {
  return [[`${slot}_kept`, value.endsWith('#light') || value.endsWith('#dark')], [slot, value]];
}

// ImKeyboard's, each an input method's own choice of them (boardChoices)
export const KEYBOARDS: string[][] = [[FULL, '全键盘'], ['Keys18', '18 键'], ['Keys14', '14 键'], [NINE_KEYS, '九键'], ['ZhuyinNine', '注音九键'],
  ['ZhuyinFull', '注音全键盘']];
export const T9_MULTI_TAP = 't9_multi_tap';
// T9MultiTap's, each with its ms
export const MULTI_TAPS: string[][] = [['Off', '关', '0'], ['Fast', '快（0.4 秒）', '400'], ['Medium', '中（0.6 秒）', '600'], ['Slow', '慢（0.9 秒）', '900']];
export const T9_ENGLISH = 't9_english_typing';
export const T9_ENGLISH_TYPINGS: string[][] = [['Predictive', '预测'], ['MultiTap', '连按']];
export const AUTO_PAIRS = 'auto_pairs';
export const ENTER_SENDS = 'enter_sends';
export const DOUBLE_SPACE = 'double_space';
export const DOUBLE_SPACES: [string, string][] = [['Off', '关'], ['FullStop', '。'], ['Comma', '，'], ['Pause', '、'],
  ['Exclamation', '！'], ['Question', '？']];
// the 模糊音 pairs ticked, by the engine's names, as a JSON list
export const FUZZY = 'fuzzy';
// 英文's 句首自动大写
export const ENGLISH_AUTO_CAPS = 'english_auto_caps';
// the clipboard's, by Android's keys
export const CLIPBOARD_ON = 'clipboard_enable';
export const CLIPBOARD_LIMIT = 'clipboard_limit';
export const CLIPBOARD_USED_FIRST = 'clipboard_move_used_first';
export const CLIPBOARD_CLEAR_URLS = 'clipboard_clear_urls';
export const CLIPBOARD_RETURN = 'clipboard_return_after_paste';
export const QUICK_PHRASE_LIST = 'quick_phrase_list';
export const CLIPBOARD_SUGGESTION = 'clipboard_suggestion';
export const CLIPBOARD_UNLIMITED = 2147483647;
const CLIPBOARD_LIMIT_DEFAULT = 10;
// 用我的输入习惯
export const USE_HABITS = 'learning.use_habits';
// 长按空格 (AppPrefs' SpaceLongPressBehavior), its choices in Android's order
export const SPACE_LONG_PRESS = 'space_long_press_behavior';
export const HOLD_TALKS = 'Voice';
export const SPACE_HOLDS: string[][] = [['None', '无'], ['Enumerate', '轮换输入法'], ['ToggleActivate', '在当前输入法和第一个输入法之间切换'],
  ['ShowPicker', '显示输入法选择对话框'], [HOLD_TALKS, '语音输入']];
export const LANG_KEY = 'show_lang_switch_key';
// 语音输入's, by AppPrefs' keys
export const VOICE_PAUSE = 'voice_pause_playback';
export const VOICE_END_MARK = 'voice_end_mark';
export const VOICE_END_MARKS: string[][] = [['Auto', '按输入框', '按输入框：聊天、搜索框和单行输入框里不加'],
  ['Keep', '保留', '照说的保留（单行框仍不加）'], ['Drop', '不加', '都不加']];
export const VOICE_UNIT_SYMBOLS = 'voice_unit_symbols';
export const VOICE_SENSITIVITY = 'voice_sensitivity';
// in the order youmo-voice's probe answers them
export const VOICE_SENSITIVITIES: string[][] = [['Normal', '标准', '标准'], ['High', '高', '高：小声说话也能听到'],
  ['Higher', '很高', '很高：很小声时用，适合安静的地方']];
export const VOICE_MARKS_AS_SPACES = 'voice_marks_as_spaces';
export const VOICE_ASK = 'learning.voice_ask_remember';
// how often it asked and was told to remember, and the once-only hint was said: the keyboard's, in no backup
export const VOICE_ASK_SHOWN = 'learning.voice_ask_shown';
export const VOICE_ASK_TAKEN = 'learning.voice_ask_taken';
export const VOICE_ASK_HINTED = 'learning.voice_ask_hint_shown';
export const VOICE_BOARD_SLOTS = 'voice_board_slots';
export const VOICE_BOARD_UNDO = 'voice_board_undo';
// 语音写法's file (VoiceWritingManager's voice/writing.txt under the host's data): never a preferences key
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
// the keys in the keyboard's file
const IME_KEYS: string[] = [CLEAR_DONE, CLEARED_AT, CLEAR_NOT, WORDS_DONE, WORD_RESULTS, WORDS_ANSWERED, WORDS, WORDS_GEN,
  IMPORT_TRIED, IMPORT_DONE, EXPORT_DONE, HANDWRITING_OPEN, BACKUP_ANSWER, LAST_OTHER_METHOD, READING_LAST, ZONES_HINT, ZHUYIN_TOLD,
  CLIP_PAGE_LEFT, LAST_PICKER, VOICE_ASK_SHOWN, VOICE_ASK_TAKEN, VOICE_ASK_HINTED].concat(SYSTEM_ROWS);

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
  // an imported theme's (Themes.ets), its value as stored; '' for a built-in
  readonly pack: string;

  constructor(name: string, dark: boolean, pack: string = '') {
    this.name = name;
    this.dark = dark;
    this.pack = pack;
  }

  static of(value: string, fallback: ThemeChoice): ThemeChoice {
    const at = value.lastIndexOf('#');
    const name = at < 0 ? value : value.substring(0, at);
    const variant = at < 0 ? '' : value.substring(at + 1);
    const theme = THEMES.find((t: BuiltinTheme) => t.name === name);
    if (theme === undefined) {
      const versioned = variant === 'light' || variant === 'dark';
      return value.length === 0 ? fallback : new ThemeChoice(versioned ? name : value, versioned ? variant === 'dark' : fallback.dark, value);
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
    if (this.pack.length > 0) {
      return this.pack;
    }
    const theme = THEMES.find((t: BuiltinTheme) => t.name === this.name);
    const paired = theme === undefined || (theme.light && theme.dark);
    return paired ? `${this.name}#${this.dark ? 'dark' : 'light'}` : this.name;
  }

  label(): string {
    const theme = THEMES.find((t: BuiltinTheme) => t.name === this.name);
    const both = this.pack.length > 0 ? this.pack !== this.name : theme !== undefined && theme.light && theme.dark;
    return (theme?.label ?? this.name) + (both ? (this.dark ? ' · 深色' : ' · 浅色') : '');
  }
}

// ThemePrefs' defaults (the release build's): Pixel, ThemeManager.DefaultTheme its dark one
const DEFAULT_NORMAL = new ThemeChoice('pixel', true);
const DEFAULT_LIGHT = new ThemeChoice('pixel', false);
const DEFAULT_DARK = new ThemeChoice('pixel', true);

// one read of the settings, every value its default where it is missing or not one of its choices
export class Settings implements WordMail, FileMail, LayoutChoice {
  haptic: string = FOLLOWING_SYSTEM;
  toolbar: string = '';
  toolbarExpand: boolean = true;
  // counts only with no menu key on the bar
  toolbarEven: boolean = false;
  // of EMOJI_TONES
  emojiTone: number = 0;
  sound: string = FOLLOWING_SYSTEM;
  glide: boolean = false;
  // 网址/邮箱后缀's lists as stored, a line each; undefined for the default ones
  addressEmail: string | undefined = undefined;
  addressUrl: string | undefined = undefined;
  rememberAddresses: boolean = true;
  hard: HardSettings = new HardSettings();
  style: StyleSettings = new StyleSettings();
  drawing: string = DRAWS_NOTHING;
  strokeLift: string = 'Medium';
  strokePlainKeys: boolean = false;
  swipeGuardTyping: boolean = true;
  longPressMs: number = 300;
  swipeUp: boolean = true;
  swipeDown: boolean = true;
  /** A character key's swipes left and right, as set: 滑行输入 takes them (glides). */
  swipeLeft: boolean = false;
  swipeRight: boolean = false;
  spaceMoves: boolean = true;
  popupOnKeyPress: boolean = true;
  // 大小与样式
  size: SizeStyle = new SizeStyle();
  fx: FxSettings = new FxSettings();
  // of LETTER_CASES
  letterCase: string = 'Shift';
  // 九键's 按键字母 as Android stores it; empty: a phone's
  nineLetters: string = '';
  // READING_LAST's; empty: none
  readingLast: string = '';
  clipboardPage: string = 'Recent';
  lastPicker: string = 'Emoji';
  symbolsLocked: boolean = false;
  // the lone hardware keyboard button's place where no cursor is told, fractions of the screen; negative for none
  buttonX: number = -1;
  buttonY: number = -1;
  handwriting: boolean = false;
  handwritingRestored: number = 0;
  // of PAUSES
  pause: number = MEDIUM_PAUSE;
  keySwipes: string = '';
  // 两指手势 as stored (youmo-board's two_finger)
  twoFingerGestures: string = '';
  // past MOST_KEY_SWIPES: read as none, so never written over
  keySwipesUnread: boolean = false;
  // as stored, for the 按键字符和快捷键 page alone: undefined where key_lists is not
  keyLists: string | undefined = undefined;
  scrollLists: string = '';
  petActions: string = '';
  swipeUpAt: string = '';
  swipeDownAt: string = '';
  swipeLeftAt: string = '';
  swipeRightAt: string = '';
  followDark: boolean = true;
  pinyinKeyboard: string = FULL;
  // the user's layouts (Layouts.ets)
  pinyinLayout: string = '';
  shuangpinKeyboard: string = FULL;
  shuangpinLayout: string = '';
  englishKeyboard: string = FULL;
  // of MULTI_TAPS
  multiTap: string = MULTI_TAPS[0][0];
  ninePredicts: boolean = true;
  autoPairs: boolean = true;
  enterSends: boolean = false;
  // 连按两下空格打出 (Android's double_space): Off or the punctuation's name
  doubleSpace: string = 'Off';
  englishLayout: string = '';
  tableLayout: string = '';
  tableKeyboards: Record<string, string> = {};
  tableLayouts: Record<string, string> = {};
  numberLayout: string = '';
  symbolsLayout: string = '';
  layoutsOffered: string = '';
  layoutsGen: number = 0;
  normalTheme: ThemeChoice = DEFAULT_NORMAL;
  lightTheme: ThemeChoice = DEFAULT_LIGHT;
  darkTheme: ThemeChoice = DEFAULT_DARK;
  normalKept: boolean = false;
  lightKept: boolean = false;
  darkKept: boolean = false;
  fuzzy: string[] = [];
  // the engine's other settings apart from their defaults (InputMethods.ets)
  options: string[][] = [];

  get scheme(): string {
    return optionIn(this.options, SHUANGPIN_SCHEME);
  }

  methods: string[] = methodsOf('');
  /** 🌐 after a pause back to the one used before. */
  quickSwitch: boolean = true;
  verboseLog: boolean = false;
  fieldInspector: boolean = false;
  lastOtherMethod: string = '';
  // ZONES_HINT's hint since ZONES_HINT_AGAIN
  zonesHint: string = '';
  zonesHintAgain: number = 0;
  /** The newest version whose intro was shown; undefined: not judged yet. */
  introSeen: string | undefined = undefined;
  introNever: boolean = false;
  guidePending: boolean = false;
  guideStep: string = '';
  /** The app has written a setting before; the keyboard has, which being chosen is enough for. */
  written: boolean = false;
  imeWritten: boolean = false;
  zhuyinTold: boolean = false;
  // SYSTEM_ROWS, -1 where the keyboard was not told yet
  systemRows: number[] = [-1, -1];
  englishAutoCaps: boolean = true;
  // off until read, as the habits
  clipboardOn: boolean = false;
  // the switch as last read: a favourite given up goes back to 最近 by it, where clipboardOn off for unread would delete it
  clipboardSet: boolean = true;
  clipboardLimit: number = CLIPBOARD_LIMIT_DEFAULT;
  clipboardUsedFirst: boolean = true;
  clipboardClearUrls: boolean = true;
  clipboardReturn: boolean = true;
  // 快速输入 as a list in place of the keys
  quickPhraseList: boolean = false;
  clipboardSuggestion: boolean = true;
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
  // 语音输入's
  spaceHold: string = HOLD_TALKS;
  langKey: boolean = true;
  voicePause: boolean = true;
  voiceEndMark: string = 'Auto';
  voiceUnitSymbols: boolean = false;
  voiceSensitivity: string = 'Normal';
  voiceMarksAsSpaces: boolean = false;
  voiceAsk: boolean = true;
  voiceAskShown: number = 0;
  voiceAskTaken: number = 0;
  voiceAskHinted: boolean = false;
  voiceBoardSlots: string = '';
  voiceBoardUndo: boolean = true;
  voiceWriting: string = '';
  voiceWritingGen: number = 0;
  // the word library's mailbox (Words.ets), each as its JSON or id
  wordOps: string = '';
  wordsAsked: string = '';
  wordsDone: number = 0;
  wordResults: string = '';
  wordsAnswered: string = '';
  words: string = '';
  // the keyboard's, from its own notes (DoneNotes)
  wordsUndo: string = '';
  wordsGen: number = 0;
  // the word library's files (WordFiles.ets)
  importAsked: string = '';
  importTried: number = 0;
  importDone: string = '';
  exportAsked: number = 0;
  exportKept: string = '';
  exportDone: string = '';
  // 学习备份 (KeptBackups.ets)
  autoBackup: boolean = true;
  backupAsk: string = '';
  backupAnswer: string = '';
  clearAsked: string = '';
  clearDone: string = '';
  clearedAt: number = 0;
  clearNot: string = '';
  // whether the app's file, and the keyboard's, were read: a page saving whole values over what it read refuses
  // while its file was not (Android's readable), as defaults are not what the file holds
  appOk: boolean = false;
  // handwriting is what the keyboard's own file says
  handwritingOk: boolean = false;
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
  voiceWritingOk: boolean = false;
  voiceWritingGone: boolean = false;

  // ThemeManager.activeTheme: the light or dark one by the system's mode while following it, else the one theme
  themeFor(systemDark: boolean): ThemeChoice {
    return this.followDark ? (systemDark ? this.darkTheme : this.lightTheme) : this.normalTheme;
  }

  // whether that one's version is the user's
  keptFor(systemDark: boolean): boolean {
    return this.followDark ? (systemDark ? this.darkKept : this.lightKept) : this.normalKept;
  }

  /** ZONES_HINT as the keyboard keeps it. */
  zonesHintKept(hint: string): string {
    return `${this.zonesHintAgain}|${hint}`;
  }

  /** HANDWRITING_OPEN as the keyboard keeps it. */
  handwritingKept(on: boolean): string {
    return `${this.handwritingRestored}:${on}`;
  }

  // the engine's settings by the schema's keys, all that are not its defaults
  engineOptions(): string[][] {
    return this.fuzzy.map((p: string) => [`Fuzzy/${p}`, 'True']).concat(this.options);
  }

  // [app]: the app's file, [ime]: the keyboard's
  static from(app: Getter, ime: Getter): Settings {
    const s = new Settings();
    // the bar's buttons and the commands flip both too
    const mode = (key: string): string => {
      const v = chosen(app, ime)(key, FOLLOWING_SYSTEM);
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
    // a long press on a button arranges it too
    s.toolbar = text(chosen(app, ime), TOOLBAR_BUTTONS);
    s.toolbarExpand = app(TOOLBAR_EXPAND, true) !== false;
    s.toolbarEven = app(TOOLBAR_EVEN, false) === true;
    s.emojiTone = Math.max(0, EMOJI_TONES.findIndex((t: string[]) => t[0] === text(app, EMOJI_TONE)));
    s.sound = mode(SOUND);
    s.drawing = KEY_DRAWINGS.find((d: [string, string]) => d[0] === text(app, KEY_DRAWING))?.[0] ?? DRAWS_NOTHING;
    s.glide = s.drawing === DRAWS_GLIDE;
    s.strokeLift = STROKE_LIFTS.find((l: [string, string]) => l[0] === text(app, STROKE_LIFT))?.[0] ?? 'Medium';
    s.strokePlainKeys = app(STROKE_PLAIN_KEYS, false) === true;
    s.swipeGuardTyping = app(SWIPE_GUARD_TYPING, true) !== false;
    const delay = app(LONG_PRESS_DELAY, 300);
    s.longPressMs = typeof delay === 'number' && delay >= 100 && delay <= 700 ? delay : 300;
    s.swipeUp = app(SWIPE_UP, true) !== false;
    s.swipeDown = app(SWIPE_DOWN, true) !== false;
    s.swipeLeft = app(SWIPE_LEFT, false) === true;
    s.swipeRight = app(SWIPE_RIGHT, false) === true;
    s.spaceMoves = app(SPACE_MOVES, true) !== false;
    s.popupOnKeyPress = app(POPUP_ON_KEY_PRESS, true) !== false;
    s.size = SizeStyle.from(app);
    // the spots the pet was dragged to are the keyboard's picks too
    s.fx = FxSettings.from(chosen(app, ime));
    s.nineLetters = text(app, NINE_LETTERS);
    s.letterCase = LETTER_CASES.find((c: string[]) => c[0] === text(app, LETTER_CASE))?.[0] ?? 'Shift';
    s.readingLast = text(ime, READING_LAST);
    s.clipboardPage = text(ime, CLIP_PAGE_LEFT) === 'Favorites' ? 'Favorites' : 'Recent';
    s.lastPicker = text(ime, LAST_PICKER) === 'Emoticon' ? 'Emoticon' : 'Emoji';
    s.handwritingRestored = time(app, HANDWRITING_RESTORED);
    s.handwriting = [true, false].find((on: boolean) => ime(HANDWRITING_OPEN, '') === s.handwritingKept(on)) ??
      app(HANDWRITING_OPEN, false) === true;
    const email = app('address_email_suffixes', 0);
    const url = app('address_url_suffixes', 0);
    s.addressEmail = typeof email === 'string' ? email : undefined;
    s.addressUrl = typeof url === 'string' ? url : undefined;
    s.rememberAddresses = app('address_remember', true) !== false;
    s.hard = HardSettings.from(app);
    const pause = PAUSES.findIndex((p: string[]) => p[0] === text(app, HANDWRITING_PAUSE));
    s.pause = pause < 0 ? MEDIUM_PAUSE : pause;
    const swipes = text(app, KEY_SWIPES);
    s.keySwipesUnread = swipes.length > MOST_KEY_SWIPES;
    s.keySwipes = s.keySwipesUnread ? '' : swipes;
    const gestures = app(TWO_FINGER_GESTURES, '');
    s.twoFingerGestures = typeof gestures === 'string' ? gestures : '';
    const lists = app(KEY_LISTS, false);
    s.keyLists = typeof lists === 'string' ? lists : undefined;
    s.petActions = text(app, PET_ACTIONS);
    s.swipeUpAt = text(app, SWIPE_UP_AT);
    s.swipeDownAt = text(app, SWIPE_DOWN_AT);
    s.swipeLeftAt = text(app, SWIPE_LEFT_AT);
    s.swipeRightAt = text(app, SWIPE_RIGHT_AT);
    s.followDark = app(FOLLOW_DARK, true) !== false;
    // the keyboard's 选键盘 over the app's
    const keys = chosen(app, ime);
    s.symbolsLocked = keys(SYMBOLS_LOCKED, false) === true;
    s.buttonX = fractionOf(keys(BUTTON_X, -1));
    s.buttonY = fractionOf(keys(BUTTON_Y, -1));
    // the keyboard's column menu writes it too
    s.scrollLists = text(keys, SCROLL_LISTS);
    s.style = StyleSettings.from(keys);
    const keyboard = (key: string, choices: string[]): string => choices.find((k: string) => k === text(keys, key)) ?? FULL;
    s.pinyinKeyboard = keyboard(PINYIN_KEYBOARD, KEYBOARDS.map((k: string[]) => k[0]).concat([CUSTOM]));
    s.shuangpinKeyboard = keyboard(SHUANGPIN_KEYBOARD, ['Keys18', 'Keys14', NINE_KEYS, CUSTOM]);
    s.shuangpinLayout = text(keys, SHUANGPIN_LAYOUT);
    s.pinyinLayout = text(keys, PINYIN_LAYOUT);
    s.englishKeyboard = keyboard(ENGLISH_KEYBOARD, [NINE_KEYS, CUSTOM]);
    s.multiTap = (MULTI_TAPS.find((m: string[]) => m[0] === text(app, T9_MULTI_TAP)) ?? MULTI_TAPS[0])[0];
    s.ninePredicts = text(app, T9_ENGLISH) !== 'MultiTap';
    s.autoPairs = app(AUTO_PAIRS, true) !== false;
    s.enterSends = app(ENTER_SENDS, false) === true;
    s.doubleSpace = text(app, DOUBLE_SPACE) || 'Off';
    s.englishLayout = text(keys, ENGLISH_LAYOUT);
    s.tableLayout = text(keys, TABLE_LAYOUT);
    TABLE_IMS.forEach((im: string) => {
      // one never chosen for stays unsaid: it is on what the tables shared
      if (text(keys, tableKeyboardKey(im)).length > 0) {
        s.tableKeyboards[im] = keyboard(tableKeyboardKey(im), ['Keys18', 'Keys14', NINE_KEYS, CUSTOM]);
        s.tableLayouts[im] = text(keys, tableLayoutKey(im));
      }
    });
    s.numberLayout = text(app, NUMBER_LAYOUT);
    s.symbolsLayout = text(app, SYMBOLS_LAYOUT);
    s.layoutsOffered = text(keys, LAYOUTS_OFFERED);
    s.layoutsGen = time(app, LAYOUTS_GEN);
    s.normalTheme = ThemeChoice.of(text(app, NORMAL_THEME), DEFAULT_NORMAL);
    s.lightTheme = ThemeChoice.of(text(app, LIGHT_THEME), DEFAULT_LIGHT);
    s.darkTheme = ThemeChoice.of(text(app, DARK_THEME), DEFAULT_DARK);
    s.normalKept = app(NORMAL_KEPT, false) === true;
    s.lightKept = app(LIGHT_KEPT, false) === true;
    s.darkKept = app(DARK_KEPT, false) === true;
    s.fuzzy = fuzzyOf(text(app, FUZZY));
    // 单词提示 as the bar flipped it
    s.options = optionsOf(keys);
    s.methods = methodsOf(text(app, ENABLED_METHODS));
    s.quickSwitch = app(QUICK_SWITCH, true) !== false;
    s.verboseLog = app(VERBOSE_LOG, false) === true;
    s.fieldInspector = app(FIELD_INSPECTOR, false) === true;
    s.lastOtherMethod = text(ime, LAST_OTHER_METHOD);
    s.zonesHintAgain = time(app, ZONES_HINT_AGAIN);
    const seen = app(INTRO_SEEN, 0);
    s.introSeen = typeof seen === 'string' ? seen : undefined;
    s.introNever = app(INTRO_NEVER, false) === true;
    s.guidePending = app(GUIDE_PENDING, false) === true;
    s.guideStep = text(app, GUIDE_STEP);
    s.written = app(WRITTEN, false) === true;
    s.imeWritten = ime(WRITTEN, false) === true;
    s.systemRows = SYSTEM_ROWS.map((key: string) => {
      const row = ime(key, -1);
      return typeof row === 'number' ? row : -1;
    });
    s.zhuyinTold = ime(ZHUYIN_TOLD, false) === true;
    const hint = text(ime, ZONES_HINT);
    const since = `${s.zonesHintAgain}|`;
    s.zonesHint = hint.startsWith(since) ? hint.substring(since.length) : '';
    s.englishAutoCaps = app(ENGLISH_AUTO_CAPS, true) !== false;
    s.clipboardOn = app(CLIPBOARD_ON, true) !== false;
    s.clipboardSet = s.clipboardOn;
    const limit = app(CLIPBOARD_LIMIT, CLIPBOARD_LIMIT_DEFAULT);
    s.clipboardLimit = typeof limit === 'number' && limit >= 0 ? Math.min(Math.floor(limit), CLIPBOARD_UNLIMITED) : CLIPBOARD_LIMIT_DEFAULT;
    s.clipboardUsedFirst = app(CLIPBOARD_USED_FIRST, true) !== false;
    s.clipboardClearUrls = app(CLIPBOARD_CLEAR_URLS, true) !== false;
    s.clipboardReturn = app(CLIPBOARD_RETURN, true) !== false;
    s.quickPhraseList = app(QUICK_PHRASE_LIST, false) === true;
    s.clipboardSuggestion = app(CLIPBOARD_SUGGESTION, true) !== false;
    s.useHabits = keys(USE_HABITS, true) !== false;
    s.phrases = text(app, PHRASES);
    s.phrasesGen = time(app, PHRASES_GEN);
    s.commonWordsGen = time(app, COMMON_WORDS_GEN);
    s.rareCharsGen = time(app, RARE_CHARS_GEN);
    s.spaceHold = SPACE_HOLDS.find((c: string[]) => c[0] === text(app, SPACE_LONG_PRESS))?.[0] ?? HOLD_TALKS;
    s.langKey = app(LANG_KEY, true) !== false;
    s.voicePause = app(VOICE_PAUSE, true) !== false;
    s.voiceEndMark = VOICE_END_MARKS.find((m: string[]) => m[0] === text(app, VOICE_END_MARK))?.[0] ?? 'Auto';
    s.voiceUnitSymbols = app(VOICE_UNIT_SYMBOLS, false) === true;
    s.voiceSensitivity = VOICE_SENSITIVITIES.find((m: string[]) => m[0] === text(app, VOICE_SENSITIVITY))?.[0] ?? 'Normal';
    s.voiceMarksAsSpaces = app(VOICE_MARKS_AS_SPACES, false) === true;
    s.voiceAsk = app(VOICE_ASK, true) !== false;
    s.voiceAskShown = ime(VOICE_ASK_SHOWN, 0) as number;
    s.voiceAskTaken = ime(VOICE_ASK_TAKEN, 0) as number;
    s.voiceAskHinted = ime(VOICE_ASK_HINTED, false) === true;
    s.voiceBoardSlots = text(app, VOICE_BOARD_SLOTS);
    s.voiceBoardUndo = app(VOICE_BOARD_UNDO, true) !== false;
    s.voiceWritingGen = time(app, VOICE_WRITING_GEN);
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
    s.autoBackup = app(AUTO_BACKUP, true) !== false;
    s.backupAsk = text(app, BACKUP_ASK);
    s.backupAnswer = text(ime, BACKUP_ANSWER);
    // a test build before ids stored the request's time
    const asked = app(CLEAR_ASKED, '');
    s.clearAsked = typeof asked === 'number' ? String(asked) : typeof asked === 'string' ? asked : '';
    s.clearDone = text(ime, CLEAR_DONE);
    s.clearedAt = time(ime, CLEARED_AT);
    s.clearNot = text(ime, CLEAR_NOT);
    return s;
  }
}

function fractionOf(v: preferences.ValueType): number {
  return typeof v === 'number' && v >= 0 && v <= 1 ? v : -1;
}

// the keyboard's settings after [read], [last] those before: the app's file not read is not the user's settings, so the
// last read stay (no phrases dropped), but 用我的输入习惯 and 记录剪贴板历史, which are then off. The keyboard's own not
// read keeps back no change made in the app: imeOk, false, has the app's requests wait (Settler), so none is done again
export function settingsAfter(last: Settings, read: Settings): Settings {
  const s = read.appOk || !last.appOk ? read : last;
  s.useHabits = read.useHabits;
  s.clipboardOn = read.clipboardOn;
  // the keyboard's own, read with or without the app's
  s.handwriting = read.handwritingOk ? read.handwriting : last.handwriting;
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
  if (!s.voiceWritingOk && last.voiceWritingOk) {
    s.voiceWriting = last.voiceWriting;
    s.voiceWritingOk = true;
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
  private readonly texts: Map<string, TextRead>;
  // the files of [texts] this store found there: one gone since another store read it is said so
  private readonly found: Set<string> = new Set();
  // whether the group's files open, undefined until known
  private grouped: boolean | undefined = undefined;
  // every install of this build has the group
  private readonly always: boolean;
  // the last answer was "no data group" where there is one
  private missing: boolean = false;

  constructor(files: PrefsFiles, writer: Writer, data: DataFiles, seen: SeenFiles, always: boolean = false,
    texts: Map<string, TextRead> = new Map()) {
    this.texts = texts;
    this.always = always;
    this.files = files;
    this.writer = writer;
    this.data = data;
    this.seen = seen;
  }

  // one data directory for the process: found once, not again for each page's store; nor are its texts read again, the
  // learned words' megabytes among them
  private static systemData: SystemData | undefined = undefined;
  private static systemSeen: SeenFiles | undefined = undefined;
  private static readonly systemTexts: Map<string, TextRead> = new Map();

  static of(context: common.Context, writer: Writer): SettingsStore {
    if (SettingsStore.systemData === undefined) {
      SettingsStore.systemData = new SystemData(context);
    }
    if (SettingsStore.systemSeen === undefined) {
      const own = new SystemData(context);
      own.find(false);
      SettingsStore.systemSeen = new SeenFiles(own);
    }
    return new SettingsStore(new SystemPrefs(context), writer, SettingsStore.systemData, SettingsStore.systemSeen,
      !BuildProfile.DEBUG, SettingsStore.systemTexts);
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

  // [name]'s path, none until the directory is found: the keyboard can be told of a field before that
  foundPath(name: string): string | undefined {
    return this.data.ready() ? this.data.path(name) : undefined;
  }

  // false: the build has no data group, so the keyboard does not see what is written here; or the system says so where it has
  get shared(): boolean {
    return this.probe() !== false && !this.missing;
  }

  // the system says there is no data group where there is: nothing read here is the user's
  get astray(): boolean {
    return this.missing;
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
  // mean another thing); any other failure (the group's directory not open yet) is tried again at the next read. So is the
  // same error where the group is known to be there: taken at its word, the user's words and settings would be out of
  // sight, and what is learned meanwhile in a place of its own
  private probe(): boolean | undefined {
    if (this.grouped === undefined) {
      try {
        this.mine(GROUP);
        this.grouped = true;
        this.missing = false;
      } catch (e) {
        const no = this.noGroup(e as Error);
        hilog.warn(DOMAIN, TAG, 'settings: %{public}s: %{public}s %{public}s', no ? 'no data group' : 'not yet',
          String((e as BusinessError).code), (e as Error).message);
        this.missing = no && (this.always || this.seen.grouped(GROUP));
        if (no && !this.missing) {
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
      return this.ownAlone(group);
    }
    const ime = this.file(IME_FILE, group);
    const s = Settings.from(app, ime ?? ((key: string, fallback: preferences.ValueType) => fallback));
    const phrases = this.text(PHRASES_FILE, s.phrasesGen, s.phrases);
    s.phrases = phrases ?? '';
    s.appOk = true;
    s.handwritingOk = ime !== undefined;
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
    const writing = this.text(VOICE_FILE, s.voiceWritingGen, '');
    s.voiceWriting = writing ?? '';
    s.voiceWritingOk = writing !== undefined;
    s.voiceWritingGone = writing === undefined && this.gone(VOICE_FILE);
    // the lists are the keyboard's file's: not read, that file is not. The keyboard does not read those it writes
    const words = this.writer === Writer.APP ? this.text(WORDS_FILE, s.wordsGen, s.words) : '';
    s.words = words ?? '';
    s.imeOk = ime !== undefined && words !== undefined;
    this.migrate().catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
    return s;
  }

  // what the user turns on the keyboard itself, the app's file unread. No miss: with neither file to be read, three would
  // have the keyboard's begun anew
  private ownAlone(group: string | undefined): Settings {
    const s = new Settings();
    const ime = this.writer === Writer.KEYBOARD ? this.file(IME_FILE, group, false) : undefined;
    if (ime !== undefined) {
      // kept as `<restored>:<on>` (handwritingKept); which restore it follows is the app's file's to say
      const kept = ime(HANDWRITING_OPEN, false);
      s.handwriting = kept === true || (typeof kept === 'string' && kept.endsWith(':true'));
      s.handwritingOk = true;
    }
    return s;
  }

  // [file]'s text at generation [gen] (0: [old], its preferences key's, but for the phrases the keyboard wrote first, a
  // built-in one deleted there); undefined where it does not read, which is not kept, so the next read tries again
  private text(file: TextFile, gen: number, old: string): string | undefined {
    if (gen === 0 && (file !== PHRASES_FILE || !this.data.ready() || this.gone(file))) {
      return old;
    }
    const last = this.texts.get(file.file);
    try {
      // the keyboard deletes from the app's lists, whose generation it cannot write; before the read, so one written
      // meanwhile is read again
      const stamp = this.stamped(file.file);
      if (last !== undefined && last.gen === gen && (stamp === undefined || stamp === last.stamp)) {
        this.found.add(file.file);
        return last.text;
      }
      const text = this.data.read(file.file);
      this.found.add(file.file);
      this.texts.set(file.file, new TextRead(gen, text, stamp ?? ''));
      return text;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s: %{public}s', file.file, (e as Error).message);
      return undefined;
    }
  }

  // undefined for one that does not say now, though this store found it before
  private stamped(name: string): string | undefined {
    try {
      return this.data.stamp(name);
    } catch (e) {
      if (this.found.has(name)) {
        return undefined;
      }
      throw e as Error;
    }
  }

  // whether [file] is not there at all, rather than not readable for now
  private gone(file: TextFile): boolean {
    try {
      this.data.stamp(file.file);
      return false;
    } catch (e) {
      return noFile(e as Error, () => this.data.probe());
    }
  }

  // the file of [key], PHRASES, COMMON_WORDS, RARE_CHARS or VOICE_WRITING, written anew, empty, where it is gone: refused
  // where it is there, or does not read for another reason, so nothing of the user's is written over
  restartText(key: string): Promise<void> {
    const file = [PHRASES_FILE, COMMON_FILE, RARE_FILE, VOICE_FILE].find((f: TextFile) => f.key === key);
    if (file === undefined) {
      return Promise.reject(new Error(`${key} is no text file`));
    }
    if (!this.gone(file)) {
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
      // the keyboard's deletion made the phrases' file of the old key's; one not to be looked at now waits for the next read
      const none = mine !== PHRASES_FILE || this.gone(mine);
      if (!none && this.stamped(mine.file) === undefined) {
        return Promise.resolve();
      }
      return !none || typeof gen === 'number' && gen > 0 ? this.files.put(this.own(), grouped ? GROUP : undefined, mine.key, '') :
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
  private file(name: string, group: string | undefined, counts: boolean = true): Getter | undefined {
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
      if (counts && mine && this.writer === Writer.KEYBOARD) {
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
        [VOICE_WRITING_GEN, gen(VOICE_FILE)],
        ...exportFound(this.data.list(), String(this.file(IME_FILE, group)?.(EXPORT_DONE, '') ?? '')), [WRITTEN, true]];
      return Promise.all(anew.map((w: [string, preferences.ValueType]) => this.files.put(APP_FILE, group, w[0], w[1])))
        .then(() => {});
    });
  }

  // the app's own file for a backup, with the keyboard's 手写; undefined where it did not load
  appValues(): Map<string, preferences.ValueType> | undefined {
    const grouped = this.probe();
    const group = grouped ? GROUP : undefined;
    const app = this.writer !== Writer.APP || grouped === undefined ? undefined : this.file(APP_FILE, group);
    if (app === undefined) {
      return undefined;
    }
    const all = this.files.all(APP_FILE, group);
    const ime = this.file(IME_FILE, group);
    if (ime !== undefined && ime(HANDWRITING_OPEN, '') !== '') {
      all.set(HANDWRITING_OPEN, Settings.from(app, ime).handwriting);
    }
    if (ime !== undefined) {
      withPicks(all, ime);
    }
    return all;
  }

  // a restore's settings, refused as put refuses
  change(puts: [string, preferences.ValueType][], removes: string[]): Promise<void> {
    const app = this.appValues();
    if (app === undefined) {
      return Promise.reject(new Error('没能读出设置'));
    }
    const more: [string, preferences.ValueType][] = [[WRITTEN, true]];
    if (removes.includes(HANDWRITING_OPEN) || puts.some((p: [string, preferences.ValueType]) => p[0] === HANDWRITING_OPEN)) {
      more.push([HANDWRITING_RESTORED, Math.max(Number(app.get(HANDWRITING_RESTORED) ?? 0) + 1, Date.now())]);
    }
    const group = this.grouped === true ? GROUP : undefined;
    const ime = this.file(IME_FILE, group);
    if (ime !== undefined) {
      const get = (key: string, fallback: preferences.ValueType) => app.get(key) ?? fallback;
      more.push(...appPuts(get, ime, puts.map((p: [string, preferences.ValueType]) => p[0]).concat(removes)));
    }
    return this.files.change(APP_FILE, group, puts.concat(more), removes);
  }

  // the files a restore may have put others in place of, or taken away: each text and layout to be read anew by both processes
  reread(more: [string, preferences.ValueType][]): Promise<void> {
    const app = this.appValues();
    const gen = (key: string): number => Math.max(Number(app?.get(key) ?? 0) + 1, Date.now());
    const text = (file: TextFile): number => this.gone(file) ? 0 : gen(file.gen);
    this.texts.clear();
    return this.change([[PHRASES_GEN, text(PHRASES_FILE)], [COMMON_WORDS_GEN, text(COMMON_FILE)], [RARE_CHARS_GEN, text(RARE_FILE)],
      [VOICE_WRITING_GEN, text(VOICE_FILE)], [LAYOUTS_GEN, gen(LAYOUTS_GEN)], ...more], []);
  }

  // 选键盘's keys, which both processes write, each into its own file (KeyboardPicks); refused where either does not read
  keyboards(puts: [string, preferences.ValueType][]): Promise<void> {
    const grouped = this.probe();
    if (grouped === undefined) {
      return Promise.reject(new Error('the settings cannot be opened yet'));
    }
    const group = grouped ? GROUP : undefined;
    const app = this.file(APP_FILE, group);
    const ime = this.file(IME_FILE, group);
    if (app === undefined || ime === undefined) {
      return Promise.reject(new Error('没能读出设置'));
    }
    const written: [string, preferences.ValueType] = [WRITTEN, true];
    if (this.writer === Writer.KEYBOARD) {
      return this.files.change(IME_FILE, group, pickPuts(app, puts).concat([written]), pickRemoves(app, ime, puts));
    }
    const keys = puts.map((p: [string, preferences.ValueType]) => p[0]);
    return this.files.change(APP_FILE, group, puts.concat(appPuts(app, ime, keys), [written]), []);
  }

  // into this process's own file, written through for the other process's next read; refused where that file did not
  // load, as a flush would write the empty copy over it
  // [over]: how a list the keyboard changes too is written, given the data directory
  put(key: string, value: preferences.ValueType, over?: (home: string) => void): Promise<void> {
    if (KEYBOARD_KEYS.includes(key)) {
      return this.keyboards([[key, value]]);
    }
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
      const file = [PHRASES_FILE, COMMON_FILE, RARE_FILE, WORDS_FILE, VOICE_FILE].find((f: TextFile) => f.key === key);
      return file === undefined ? this.files.put(this.own(), group, key, value) :
        this.putText(file, typeof value === 'string' ? value : String(value), group, over);
    } catch (e) {
      return Promise.reject(e);
    }
  }

  // the file first, then its generation: a read never has a generation whose file is not there yet; the old key
  // emptied (a build before the files)
  private putText(file: TextFile, text: string, group: string | undefined, over?: (home: string) => void): Promise<void> {
    if (over !== undefined) {
      over(this.data.home());
    } else {
      this.data.write(file.file, text);
    }
    const own = this.files.getter(this.own(), group, false);
    const last = own(file.gen, 0);
    const gen = Math.max((typeof last === 'number' ? last : 0) + 1, Date.now());
    this.texts.set(file.file, new TextRead(gen, text, this.data.stamp(file.file)));
    const flushed: Promise<void>[] = [this.files.put(this.own(), group, file.gen, gen)];
    const old = own(file.key, '');
    if (typeof old === 'string' && old.length > 0) {
      flushed.push(this.files.put(this.own(), group, file.key, ''));
    }
    return Promise.all(flushed).then(() => {});
  }
}
