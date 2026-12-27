// The keyboard's side of typing: keys to the Rust engine (libyoumo_ohos.so), its reply applied to the field. The
// engine is made on this thread as a field opens and used on it alone (the binding refuses other threads).
import BuildProfile from 'BuildProfile';
import { deviceInfo, pasteboard } from '@kit.BasicServicesKit';
import { inputMethod, InputMethodExtensionContext, inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { common, Want } from '@kit.AbilityKit';
import { AddressOffer, AddressRead, AddressStrip, AsideSince, capsWanted, CardHead, Clips, Editing, Engine, FieldEdit, FieldTaken, Handwriting, HardwareReply, handwritingOffered, LiveWord, handwritingWritable, tempMode, InputMethods, KeyReply, KeyTap, LearnedItem,
  FontTexts, learningFree, LentFile, MenuDone, MenuLine, Opener, PhraseMenu, QuickPhrases, RemovedPhrase, readLayout, restoreUnread, TableBoard,
  UserWord, Asks, boardShown, quickInputLetters, nineSpells, autoModelLevel, BarToggle, CandidatePage, nineLetters, backUpAddresses, sumRead,
  quickListCloses, quickListOpens, VoiceField, VoicePreviewWatch, voiceRestOf, filterBar, doubleSpaceTwice, doubleSpaceSecond,
  doubleSpaceText, asideNow, chaiziPick, feedbackFlipped, feedbackOn, fieldIsTerminal, newlineBy, plainWordBefore, LastCommit, MarkOffers, NumbersKept, readingFlipped, ResizeKept, resizeField, returnSends, schemeKeyHints, typesAsIs, pickedAsIs, VoiceAskNow, VoiceRemembered } from 'libyoumo_ohos.so';
import { CLIPBOARD_PAGE, ENGLISH, isTable, HOME_PAGE, STROKE, PHRASES_PAGE, METHODS_PAGE, nameOf, NINE, optionIn, PINYIN, SHUANGPIN_SCHEME,
  ENGLISH_SUGGEST, CANDIDATE_READING, CHAIZI, storedAs } from '../common/InputMethods';
import { undrawnFound } from '../common/AppEngine';
import { appVersion } from '../common/AppVersion';
import { Wrote } from '../common/ClipTake';
import { DrawnTheme, SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { slotOf } from '../common/KeyboardChoices';
import { noteField, openJournal } from '../common/Journal';
import { ChosenLayouts, LayoutWrite } from '../common/Layouts';
import { APP_ASSETS, OpenPack, PackGate } from '../common/Packs';
import { SystemPacks } from '../common/SystemPacks';
import { dropUndoAtKeyboard, recoverAtOpen } from '../common/RestoreFiles';
import { withLayoutGestures } from '../common/LayoutGestures';
import { schemeRead } from '../common/Schemes';
import {
  CLIP_PAGE_LEFT, DRAWS_STROKES, HANDWRITING_OPEN, LAST_OTHER_METHOD, LAST_PICKER, PAUSES, READING_LAST, Settings, settingsAfter, SettingsStore,
  Writer, SYSTEM_ROWS, ZHUYIN_TOLD, VOICE_ASK_HINTED, VOICE_ASK_SHOWN, VOICE_ASK_TAKEN, ZONES_HINT, MULTI_TAPS, USE_HABITS, HAPTIC, SOUND,
  TOOLBAR_BUTTONS
} from '../common/Settings';
import { DataFiles } from '../common/SettingsFiles';
import { BUTTON_X, BUTTON_Y, SYMBOLS_LOCKED } from '../common/KeyboardPicks';
import { HardSettings } from '../common/HardwareSettings';
import { StyleSettings } from '../common/StyleSettings';
import { onStoreWanted } from '../common/StoreCalls';
import { DoneNotes, Mailbox, SettleDoors, SettleHost, Settler } from '../common/Settle';
import { KeptList, KeptRestored } from '../common/KeptBackups';
import { Exported, ImportCounts, Imports } from '../common/WordFiles';
import { otherWork } from '../common/TrialLists';
import { EnglishRow, ImportBatch, ItemRow, WordPut, WordsGone, WordRow } from '../common/Words';
import { commandName } from '../common/CommandNames';
import { Field } from './Field';
import { EmojiShows } from './EmojiShows';
import { FontGaps, FontGapsMemory } from './FontGaps';
import { KeyFeedback } from './KeyFeedback';
import { PANEL_ROOM } from './PanelRoom';
import { applied, beforeCommand, beforeGlide, beforeMove, dropTyped, fieldAmong, FieldRead, FieldSides, GestureDoors, mayChange, ReplyWrites,
  typedText, withCursor, FieldAround } from './FieldWord';
import { Ink } from './Ink';
import { keypadKey, oneCharacter, semicolonKey } from './KeyRules';
import { InkSwitch, WrittenFor } from './InkRules';
import { noEngineSaid, PackSession, SessionHost } from './PackSession';
import { prefsOf, SymbolPrefs, SymbolStore } from './Symbols';
import { NOW } from './LiveVariables';
import { Clock } from './Touches';
import { Aside, Piece } from './VoiceLost';
import { CHANGED_MS } from './VoiceWait';
import { TouchGuide } from './Speech';
import { BAR_FOLD, SUMS } from './SumOffer';
import { ADDRESSES } from './AddressOffers';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// Action.Context.HOST_CHARS
const FIELD_READ = 64;
// about what ArkWeb answers a read late by
const OWED_MS = 100;
// NoticeState.UNDO_MS
const UNDO_MS = 3000;
// the panel's hide may come after what was thrown at as it went
const ASIDE_MS = 1000;
const ASIDE_MOST_MS = 30000;
// back past what was typed meanwhile
const ASIDE_READ = 1000;

const PHRASE_ACTS: Map<string, string> = new Map([['commit', '上屏'], ['copy', '复制'], ['edit', '编辑'], ['delete', '删除']]);

interface HeldPhrase {
  index: number;
  text: string;
  menu: PhraseMenu;
}
// Android's UNWRITTEN_MS
const OFFERED_MS = 8000;
// board's CommitCheck::READ units, asked for as before() counts
const CHECK_READ = 16;
// a paste the field took has told its new cursor by then
const PASTE_HEARD_MS = 500;
// 复制 and 剪切 of a whole field: each side read up to so much, and asked again till what was just typed is told
const TAKE_READ = 1000000;
// as much as Editing keeps of what was written
const TAKE_NEAR = 128;
const TAKE_TRIES = 10;
const TAKE_AGAIN_MS = 50;
const NOT_COPIED = '没有复制上';
const NOT_CUT = '没有剪切，字都还在';
// how much before the cursor a sum is looked for in, as the engine reads it
const SUM_READ = sumRead();
// AddressStrip.READ: more is a text that is no address, learned from not at all
const ADDRESS_READ = 256;
// Android's learning_restore_unreadable, as much as the code row has room for
const RESTORE_UNREAD = '恢复的备份里学到的读不出来，没有并进来';
const RESTORE_UNREAD_MS = 8000;
const ORDER_CHANGED = '候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。';
const ORDER_CHANGED_MS = 8000;
// a preview put this short before another field starts may have gone into that one
const STRAY_MS = 300;
// the field's text read lags what was put by some 20 ms (measured)
const STRAY_READ_MS = 50;
// a word typed back over voice's to the field read for 记住: past the key, the app done with it
const ASK_READ_MS = 100;
// an app hides the keyboard as its →| submits, and focuses the next field some 20 ms later
const REFOCUS_MS = 500;
const NEXT_SAID_MS = 5 * 60 * 1000;
// on the notice's one line
const UNWRITTEN_SHOWN = 24;
// Android's learning_kept_aside, told once a process
const KEPT_ASIDE = '学习记录有读不出来的内容：原文件已另存一份，读得出的部分照常使用，其余学到的词这次用不上了。想找回以前学到的词，可以在 学习备份 里恢复。';
// Android's learning_unkept, told once a process
const UNKEPT = '学到的词暂时无法保存：只记在内存里，键盘被系统停止或手机重启后就会丢失（以前存下的不受影响）。清出一些存储空间后会照常保存；还不行就重启手机。';
// what is learned is written behind the key
const UNKEPT_READ_MS = 300;
// the engine takes a restore's learning in behind the first keys
const RESTORE_READ_MS = 3000;
// clears.rs's READ, and ClearedText's of a run of Backspaces
const CLEAR_READ = 10000;
// board's swipe_selection::READ
const SELECT_READ = 500;
// word_before.rs's READ
const WORD_READ: number = 256;
const RUN_READ = 1000;
const RUN_READ_AFTER = 64;
// beginWaiting's at a step, the cursor where it was
const WAIT_READ_MS = 100;

/** What its field did not take before it was left; said: by voice; at: Typing.starts as it was kept. */
interface Unwritten {
  text: string;
  said: boolean;
  at: number;
  // till it is known whether its field has it
  aside: Aside | undefined;
  // as it was till then
  was?: Aside;
  // in or not cannot be told: said, not offered
  unsure?: boolean;
}

interface Waited {
  at: number | null;
  time: number;
}

// the app's field_cleared and nothing_to_restore
const CLEARED = '已清除';
const ZHUYIN_TRADITIONAL = '注音一般配繁体字：要繁体，在 ⋯ 里点「繁体」。';
// EngineNotices.ONCE_MS
const ONCE_MS = 8000;
const NOTHING_TO_RESTORE = '没有可恢复的内容';
// 撤销's token of a clear, none of the engine's
const RESTORES = -1;
const NOT_WRITTEN_HERE = '这里不能手写：英文和密码框里没有手写';
const NOT_WRITTEN_ON = '这里不能手写：数字、符号、表情、快速输入、Unicode 和反查里没有手写';
const NOT_WRITTEN_READ = '读屏开着时不能手写';
// Android's engine_unloadable
const UNLOADABLE = '输入法数据无法加载，请重新安装应用；如果是导入的码表，请重新导入。';
// the learning directory is another engine's for now
const NOT_KEPT = '没存下，过一会儿再试一次';
const PAGE_NOT_OPENED = '页面没有打开，可以从桌面点幽默输入法的图标';
// either side of the cursor: a longer text is not told apart from another
const WHOLE_READ = 10000;
// handwriting's models stay this long after 手写 is off
const INK_REST_MS = 60000;
// back to a sentence's end, at the cursor
const CAPS_READ = 64;
// a table's 拼
// 拼: the 26 keys', then each board's of several letters a key (keyboard.rs LOOKUP, TABLE_LOOKUP)
const LOOK_UP: string[] = [0xF0104, 0xF5400, 0xF5401, 0xF5402, 0xF5403].map((c: number) => String.fromCodePoint(c));

@ObservedV2
export class Shown {
  @Trace preedit: string = '';
  // before it on the code row; quick: 快速输入 is open, the candidates its phrases
  @Trace aux: string = '';
  @Trace quick: boolean = false;
  // 快速输入's phrases one to a row in place of the keys
  @Trace quickList: boolean = false;
  // the clipboard is over the keys
  @Trace clipboard: boolean = false;
  @Trace candidates: string[] = [];
  // those of variables, with what each says now
  live: LiveWord[] = [];
  // beside each candidate (a table's keys still to press), as many or none at all
  @Trace hints: string[] = [];
  @Trace readings: string[][] = [];
  @Trace predicting: boolean = false;
  // a hardware keyboard's page: its highlighted candidate (-1 none), laid out top to bottom
  @Trace pageCursor: number = -1;
  @Trace vertical: boolean = false;
  // 展开候选's bar: lone characters only, as the engine lists them
  @Trace singlesOnly: boolean = false;
  // the candidate bar's 形: shown, and lit while an aux code is typed
  @Trace auxCodeOffered: boolean = false;
  @Trace auxCodeOn: boolean = false;
  // preedit is written over the keys, not typed
  @Trace inking: boolean = false;
  // how many there are, those in candidates the first (-1: more, not counted)
  total: number = 0;
  // the one space takes, drawn as the first; -1 for none
  @Trace lead: number = -1;
  // why typing is plain letters: the pack does not read yet, or did not open
  @Trace status: string = '';
  // over the whole keyboard: no pack it can type with
  @Trace gate: PackGate | undefined = undefined;
  // the field takes keys as they are (，。 are , .)
  @Trace plain: boolean = true;
  // the field's action on Return (ReturnFace's names) and its kind as the scene's `field` names it
  @Trace action: string = 'enter';
  @Trace field: string = 'text';
  // the theme's variant drawn: the system's dark mode while the settings follow it
  @Trace dark: boolean = false;
  // a field started (its count) and whether it is a number's, a phone's or a date's: the keyboard opens on the
  // number pad there and on the letters elsewhere, as Android's KeyboardWindow.onStartInput
  @Trace fieldStarts: number = 0;
  // a field ended (its count): what a finger held there is let go
  @Trace fieldStops: number = 0;
  // the keyboard hidden (its count), the field going on maybe: no lift is told any more
  @Trace hides: number = 0;
  // the keyboard shown (its count), and whether it is: a theme's first frame is waited for only while it is
  @Trace shows: number = 0;
  showing: boolean = false;
  // preedit as the code row shows it, its cursor where that is not at the end
  @Trace code: string = '';
  // where code's cursor is drawn (UTF-16), -1 at the end
  codeCursor: number = -1;
  // the syllables of preedit a tap lists (each one's first and last place), and which is listed, -1 for none
  @Trace codeSyllables: number[] = [];
  @Trace syllableListed: number = -1;
  // the pieces of preedit read other than as typed, each one's first and last place
  @Trace corrected: number[] = [];
  // the engine opened (its count): the keys' marks are the engine's from then on
  @Trace opens: number = 0;
  // a bar toggle flipped (its count): 中英文标点 changes the marks the keys show
  @Trace flips: number = 0;
  numberField: boolean = false;
  // the number keyboard shows in a field with no pad of its own
  numbersKept: boolean = false;
  // the nine keys' syllables for what is typed, and the list's id a pick names
  @Trace syllables: string[] = [];
  syllablesId: number = 0;
  // as the screen reader says them where not as shown: a key's letter A apart from the syllable a
  syllablesSaid: string[] = [];
  // the theme drawn, by its key: a built-in's, rawfile/scene/<theme>.xml, or a pack's (Typing.drawnTheme)
  @Trace theme: string = 'pixel';
  // the input method typed with, by Android's name
  @Trace im: string = PINYIN;
  // 双拼's scheme, by the engine's name
  @Trace scheme: string = SHUANGPIN_SCHEME.values[0];
  // whether it types on `;`
  @Trace semicolon: boolean = false;
  // what it has on each key, by a layout's binding (`sp-hint:q`)
  @Trace schemeHints: Record<string, string> = {};
  // the table typed with, told anew as tables counts
  table: TableBoard | undefined = undefined;
  @Trace tables: number = 0;
  // what a tap in a candidate's menu did, and whether 撤销 is beside it
  @Trace said: string = '';
  @Trace undoable: boolean = false;
  // its button's word
  @Trace act: string = '撤销';
  // the line for what the field took and did not write: a tap writes it (Typing.writeKept)
  @Trace kept: string = '';
  // whether the field wants a capital here (TextUtils.getCapsMode), told anew as capsTold counts
  wantsCaps: boolean = false;
  @Trace capsTold: number = 0;
  // the letters' keyboard (boardShown)
  @Trace letters: string = 'Text';
  // the toolbar's 手写 is on; it works here; the letters are written on now
  @Trace handwriting: boolean = false;
  @Trace handwritingHere: boolean = false;
  // ... and the keys shown now are written on
  @Trace handwritable: boolean = false;
  // the letters, which handwriting writes on, are the board shown (KeyRules' writtenOn)
  letterBoard: boolean = true;
  @Trace writing: boolean = false;
  // the engine's toggles offered here (简繁, 全角, 中英文标点), none in English or with no engine
  @Trace toggles: BarToggle[] = [];
  // counts the times another layout of the user's is drawn (Typing.layouts)
  @Trace layouts: number = 0;
}

// fields whose keys type themselves, as Android's number fields and its password fields: a number has no use for pinyin
// or Chinese marks, and a password must not be learned. An address's field types Chinese as on Android (a browser's
// address bar is one), only English's keys type themselves there (ADDRESS_PATTERNS)
const PASSWORD_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PASSWORD_SCREEN_LOCK, inputMethodEngine.PATTERN_NEW_PASSWORD
];
// EditorTraits.number's classes: TYPE_CLASS_NUMBER (a number password too), PHONE and DATETIME
const NUMBER_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_DATETIME
];
const PLAIN_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PASSWORD_SCREEN_LOCK, inputMethodEngine.PATTERN_NEW_PASSWORD,
  inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PHONE,
  inputMethodEngine.PATTERN_DATETIME, inputMethodEngine.PATTERN_ONE_TIME_CODE
];
// English's words are offered in one, no more: a code is not language
const CODE_PATTERNS: number[] = [inputMethodEngine.PATTERN_ONE_TIME_CODE];
const ADDRESS_PATTERNS: number[] = [inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_URI];
const CANNOT_SELECT = '这个输入框不能选中文字';
const LINES_IN_TERMINAL = '多行内容请用终端自己的粘贴（长按）';
// what a sum ends in, its = typed or not
const MAY_END_A_SUM = /[0-9０-９)）%％=＝]$/;

/** The input method English took the place of, and 🌐's previous then. */
interface BeforeEmail {
  im: string | null;
  previous: string | null;
}

// ArkUI's email field (InputType.Email) keeps only letters, digits and @ . _ - +: the Chinese put in is dropped, so it
// starts in English, the user free to switch. A web page's email field takes Chinese: ArkWeb tells no ability
function dropsChinese(attribute: inputMethodEngine.EditorAttribute | undefined): boolean {
  return attribute?.inputPattern === inputMethodEngine.PATTERN_EMAIL && (attribute.abilityName ?? '') !== '';
}

// in what the keyboard reads of them
function attributesSame(a: inputMethodEngine.EditorAttribute | undefined, b: inputMethodEngine.EditorAttribute): boolean {
  return a !== undefined && a.inputPattern === b.inputPattern && a.enterKeyType === b.enterKeyType &&
    a.capitalizeMode === b.capitalizeMode;
}

function actionOf(type: number): string {
  switch (type) {
    case inputMethodEngine.ENTER_KEY_TYPE_GO: return 'go';
    case inputMethodEngine.ENTER_KEY_TYPE_SEARCH: return 'search';
    case inputMethodEngine.ENTER_KEY_TYPE_SEND: return 'send';
    case inputMethodEngine.ENTER_KEY_TYPE_NEXT: return 'next';
    case inputMethodEngine.ENTER_KEY_TYPE_PREVIOUS: return 'previous';
    case inputMethodEngine.ENTER_KEY_TYPE_DONE: return 'done';
    default: return 'enter';
  }
}

// SceneTyping.field: an address's and an email's keys (/ and @) where they are wanted
function fieldOf(pattern: number): string {
  switch (pattern) {
    case inputMethodEngine.PATTERN_URI: return 'url';
    case inputMethodEngine.PATTERN_EMAIL: return 'email';
    default: return 'text';
  }
}

function messageOf(e: Object): string {
  return e instanceof Error ? e.message : JSON.stringify(e);
}

function offsetNow(): number {
  return -new Date().getTimezoneOffset() * 60000;
}

// 光标到开头/结尾, 选中至文首/文尾: to which edge, and whether selecting
const FIELD_EDGES: Map<string, boolean[]> = new Map([
  ['field_start', [true, false]], ['field_end', [false, false]],
  ['select_to_start', [true, true]], ['select_to_end', [false, true]]
]);
// past any field's end: IME Kit puts a range beyond the text at its end, so the end is found without reading the field
const FAR = 0x7FFFFFFF;

const EXTEND: Map<string, inputMethodEngine.ExtendAction> = new Map([
  ['select_all', inputMethodEngine.ExtendAction.SELECT_ALL], ['paste', inputMethodEngine.ExtendAction.PASTE]
]);

/** Where 复制 and 剪切 of a whole field go; a test's own in its place. */
export interface Board {
  set: (text: string) => void;
  /** Goes up with each copy. */
  count: () => number;
}

const SYSTEM_BOARD: Board = {
  set: (text: string) =>
    pasteboard.getSystemPasteboard().setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, text)),
  count: () => pasteboard.getSystemPasteboard().getChangeCount()
};

// a refusal may throw nothing: the count tells
function putOn(board: Board, text: string): boolean {
  try {
    const before = board.count();
    board.set(text);
    return board.count() !== before;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'copy: %{public}s', messageOf(e));
    return false;
  }
}

const READING_SAID: Map<string, string> = new Map([['Pinyin', '拼音'], ['Zhuyin', '注音符号']]);

export class Typing {
  static shown: Shown = new Shown();
  private static engine: Engine | undefined = undefined;
  private static client: Field | undefined = undefined;
  // selection changes told
  private static heard: number = 0;
  private static filesDir: string = '';
  private static resources: resourceManager.ResourceManager | undefined = undefined;
  // the field's as last told
  private static attribute: inputMethodEngine.EditorAttribute | undefined = undefined;
  // a fold's finish and start again of the same field keep its code (board::resized::Kept, shared with Android); made at the first resize
  private static kept: ResizeKept | undefined = undefined;
  static numbers: NumbersKept = new NumbersKept();
  // 重复上屏's (board's last_commit)
  private static last: LastCommit = new LastCommit();
  private static marks: MarkOffers = new MarkOffers();
  private static marksWith: Record<string, string> = {};
  // which voice talk, its stretches repeated as one
  private static talk: number = 0;
  // the field's, safe until it says otherwise
  // its pattern's: a password's, a number's, a one-time code's
  private static asTypedField: boolean = true;
  // a one-time code's
  private static codeField: boolean = false;
  // a terminal's, told by its app: what goes in is run, not kept as text
  private static terminalField: boolean = false;
  // a URL's or an email's: English suggests, corrects, capitalises and glides nothing there (the board's english_field)
  private static addressField: boolean = false;
  // a password's: what is picked there is not kept among the recently used (CapabilityFlag.PasswordOrSensitive)
  private static passwordField: boolean = false;
  // a write ended in a digit, ), % or =, or a deletion: the sum before the cursor is looked for at the field's next cursor
  private static sumWanted: boolean = false;
  // the last write was a deletion: a held ⌫'s sum is looked for once the finger lets go, a read being a call to the app
  private static sumDeleted: boolean = false;
  // the cursor such a look waits at; -1 for none
  private static sumAt: number = -1;
  // the learning set aside was told: once a process, as Android's EngineNotices.failedOnce
  private static asideTold: boolean = false;
  // an engine closed before it could be told
  private static asideWaits: boolean = false;
  private static unkeptTold: boolean = false;
  private static unkeptRead: number = -1;
  private static methods: InputMethods = new InputMethods();
  // the one before the current as the keyboard's file has it: read once, then written as it changes
  private static previousMethod: string | undefined = undefined;
  private static capsMode: number = 0;
  // the engine is to be told the text before the cursor: not put there by it (undefined: it is not; true: a field started)
  private static untold: boolean | undefined = undefined;
  // the engine left the cursor's place ([Engine.moved]) and is to be told the new one before anything else, or to start anew
  private static movedOn: boolean = false;
  // some of the field's text is selected, as it last said
  private static selects: boolean = false;
  private static saying: number = -1;
  private static nextSaid: string = '';
  // offered in the order they were typed, till put in, or their notice went by itself
  private static unwritten: Unwritten[] = [];
  // how many of them the notice offers
  private static offered: Unwritten[] = [];
  // fields started
  private static starts: number = 0;
  private static nextSaidAt: number = 0;
  private static nextGoes: number = -1;
  // what is said now is [offerAtNext]'s
  private static offering: boolean = false;
  // a selection made with no preview up was told the talk
  private static voiceSelected: boolean = false;
  // the Return key of the talk's field, and whether another started since that only its own tells apart
  private static voiceReturn: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  private static voiceApart: boolean = false;
  private static leading: number = -1;
  // beginWaiting's last read: the cursor, and when
  private static waited: Waited = { at: null, time: 0 };
  // of the menu's last act (MenuDone.undo)
  private static undoToken: number = 0;
  // what 撤销 does instead, after the clipboard's panel said something
  private static undoes: (() => void) | undefined = undefined;
  private static phrases: QuickPhrases | undefined = undefined;
  private static heldPhrase: HeldPhrase | undefined = undefined;
  private static down: boolean = false;
  /** A held candidate's menu is shown: its lines are this engine's. */
  static menuOpen: boolean = false;
  // pinyin by the nine keys
  private static nine: boolean = false;
  private static enterKeyType: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  private static session: PackSession | undefined = undefined;
  // the learning directory of the engine last opened
  private static learning: string = '';
  // what is written into the field, and where that leaves its cursor
  private static editing: Editing = new Editing();
  private static store: SettingsStore | undefined = undefined;
  private static addresses: AddressStrip | undefined = undefined;
  /** Handwriting, from when 手写 is first on. */
  static ink: Ink | undefined = undefined;
  static inkDrawn: () => void = () => {};
  private static inkRest: number = -1;
  // kept with the restore it follows (Settings.handwritingKept)
  private static inkSwitch: InkSwitch = Typing.newInkSwitch();
  private static writtenFor: WrittenFor = new WrittenFor(() => Typing.whole());
  static layouts: ChosenLayouts = new ChosenLayouts(readLayout);
  private static settings: Settings = new Settings();
  private static systemDark: boolean = false;
  // the open engine's
  private static settler: Settler | undefined = undefined;
  private static mailbox: Mailbox | undefined = undefined;
  private static imports: Imports = new Imports();
  private static context: common.Context | undefined = undefined;
  // the input method the engine types with
  private static engineIm: string = PINYIN;
  // an ArkUI email field put English in place of these: back after it if still English
  private static beforeEmail: BeforeEmail | undefined = undefined;

  static setFiles(filesDir: string, resources: resourceManager.ResourceManager): void {
    Typing.filesDir = filesDir;
    Typing.resources = resources;
    Typing.setSystemDark(resources.getConfigurationSync().colorMode === resourceManager.ColorMode.DARK);
  }

  static setStore(context: common.Context): void {
    KeyFeedback.setContext(context);
    Typing.useStore(context, SettingsStore.of(context, Writer.KEYBOARD));
  }

  // what the store began with it (its migration, the recovery at open), which the harness's next store waits for
  private static storeWork: Promise<void> = Promise.resolve();

  /** [store] for the settings and data, the system's feedback switches unread: the test harness's. */
  static useStore(context: common.Context, store: SettingsStore): void {
    Typing.context = context;
    Typing.store = store;
    PANEL_ROOM.rowTold = (turned: boolean, vp: number) => Typing.keepSystemRow(turned, vp);
    Typing.session = Typing.sessionOf(store, new SystemPacks(store, context));
    Typing.mailbox = new Mailbox(store, new DoneNotes(store.dataFiles));
    Typing.trySettings();
    onStoreWanted(() => Typing.letGo());
    // the layouts and themes are files of the data directory, which is found only now
    Typing.storeWork = Typing.store.migrate().then(() => {
      openJournal(store, true);
      // the field that started the keyboard came before the data directory was found
      noteField(store, Typing.settings, Typing.attribute, Typing.passwordField);
      Typing.chooseLayouts();
      Typing.setSystemDark(Typing.systemDark);
      const dir = Typing.store?.foundPath('');
      return dir === undefined ? Promise.resolve() : recoverAtOpen(dir);
    })
      .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', e.message));
  }

  private static chooseLayouts(): void {
    const s = Typing.settings;
    if (Typing.store === undefined || !s.appOk) {
      return;
    }
    if (Typing.layouts.choose(s, s.layoutsGen, Typing.store.dataFiles)) {
      Typing.shown.layouts++;
    }
    Typing.setNine(Typing.layouts.nine);
    Typing.tellOwnKeys();
    Typing.tellNineLetters(false);
    Typing.tellSentenceCaps(false);
    Typing.tellBoard();
  }

  // before a key of the layout's: the engine reads its codes by them
  private static tellOwnKeys(): void {
    // an address's field too, and under English: the next may be pinyin's
    const own = Typing.layouts.ownKeys(slotOf(Typing.engineIm) ?? '');
    Typing.edit(() => Typing.engine?.setOwnKeys(own.length > 0 ? own : null));
  }

  private static ninesTold: string | undefined = undefined;
  private static nineFaces: Record<string, string> = {};
  private static ninesFaced: string | undefined = undefined;

  // as Android's platform facts: the nine keys type by 按键字母, told again once changed
  private static tellNineLetters(opened: boolean): void {
    const text = Typing.settings.nineLetters;
    if ((opened || text !== Typing.ninesTold) && Typing.edit(() => Typing.engine?.setNineLetters(text))) {
      Typing.ninesTold = text;
    }
  }

  private static capsTold: boolean | undefined = undefined;

  // the words offered at a sentence's start; an engine opens with it on
  private static tellSentenceCaps(opened: boolean): void {
    const on = Typing.settings.englishAutoCaps;
    if ((opened || on !== Typing.capsTold) && Typing.edit(() => Typing.engine?.setSentenceCaps(on))) {
      Typing.capsTold = on;
    }
  }

  /** The nine keys' letters by digit, for their faces. */
  static nineLetterFaces(): Record<string, string> {
    const text = Typing.settings.nineLetters;
    if (text !== Typing.ninesFaced) {
      Typing.ninesFaced = text;
      const faces: Record<string, string> = {};
      nineLetters(text).forEach((letters: string, i: number) => faces[`${i + 2}`] = letters);
      Typing.nineFaces = faces;
    }
    return Typing.nineFaces;
  }

  static drawnTheme: DrawnTheme = new DrawnTheme('pixel', false, '', 'pixel');
  static themes: ThemeShelf = new ThemeShelf(new SystemThemes(() => Typing.store), true);

  static setSystemDark(dark: boolean): void {
    Typing.systemDark = dark;
    Typing.drawnTheme = Typing.themes.of(Typing.settings, dark);
    Typing.shown.theme = Typing.drawnTheme.key;
    Typing.shown.dark = Typing.drawnTheme.dark;
  }

  // a keyboard or a field without them still types
  private static trySettings(): void {
    try {
      Typing.readSettings();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s', messageOf(e));
    }
  }

  // what to say where 双拼's scheme does not read, and what was said
  private static schemeUnread: string | undefined = undefined;
  private static schemeSaid: string | undefined = undefined;

  // what the app's settings page wrote since the last field
  private static readSettings(): void {
    if (Typing.store !== undefined) {
      Typing.settings = withLayoutGestures(Typing.store, settingsAfter(Typing.settings, Typing.store.read()));
      Typing.settings.handwriting = Typing.inkSwitch.after(Typing.settings.handwriting);
    }
    KeyFeedback.set(Typing.settings.haptic, Typing.settings.sound);
    KeyFeedback.sounds(Typing.settings.fx.soundFromTheme, Typing.settings.fx.soundPercent);
    KeyFeedback.buzzLengths(Typing.settings.fx.buzz);
    // unread settings have the default list: the one last read stays
    if (Typing.settings.appOk) {
      const scheme = schemeRead(Typing.store, optionIn(Typing.settings.options, SHUANGPIN_SCHEME));
      Typing.shown.scheme = scheme.stored;
      Typing.shown.semicolon = scheme.semicolon;
      const hints = schemeKeyHints(scheme.stored);
      if (JSON.stringify(hints) !== JSON.stringify(Typing.shown.schemeHints)) {
        Typing.shown.schemeHints = hints;
      }
      Typing.schemeUnread = scheme.notice ?? undefined;
      Typing.methods.setListed(Typing.settings.methods);
      if (Typing.previousMethod === undefined) {
        Typing.previousMethod = Typing.settings.lastOtherMethod;
        Typing.methods.restorePrevious(Typing.previousMethod);
      }
      Typing.useMethod();
      PANEL_ROOM.sized(Typing.settings.size, optionIn(Typing.settings.options, CANDIDATE_READING));
    }
    Typing.chooseLayouts();
    Typing.setSystemDark(Typing.systemDark);
  }

  // quick input or Unicode, as last told
  private static temp: boolean = false;

  // KeyWriting.update
  static tellWriting(): void {
    // the engine's toggles too, which the same changes change
    Typing.tellToggles();
    const im = Typing.methods.current();
    const s = Typing.shown;
    s.handwriting = Typing.settings.handwriting;
    s.handwritingHere = handwritingOffered(im, Typing.passwordField);
    s.handwritable = handwritingWritable(im, Typing.passwordField, Typing.temp, s.letterBoard, TouchGuide.on());
    const engine = Typing.engine;
    if (!s.handwriting || !s.handwritingHere || engine === undefined) {
      s.writing = false;
      return;
    }
    const ink = Typing.ink ?? Typing.makeInk(engine);
    s.writing = ink.pad.writes(true, im, Typing.passwordField, Typing.temp, TouchGuide.on());
    // the first stroke does not wait for it
    ink.pad.warmUp();
  }

  private static makeInk(engine: Engine): Ink {
    const ink = new Ink((notice: () => void) => new Handwriting(notice), Clock.current, {
      engine: () => Typing.passwordField ? undefined : Typing.engine,
      now: () => Clock.now(),
      pauseMs: () => Number(PAUSES[Typing.settings.pause][2]),
      deliver: () => Typing.deliverInk(),
      unloadable: () => {
        Typing.setHandwriting(false);
        Typing.say(UNLOADABLE, 0);
      }
    });
    ink.drawn = () => Typing.inkDrawn();
    ink.pad.engine(engine);
    Typing.ink = ink;
    return ink;
  }

  private static deliverInk(): void {
    const engine = Typing.engine;
    if (engine === undefined || Typing.client === undefined || Typing.passwordField) {
      return;
    }
    Typing.hush();
    const reply = Typing.ink?.pad.deliver(engine, Typing.learns()) ?? null;
    if (reply !== null) {
      Typing.run('', () => reply);
    }
    if (Typing.composing()) {
      Typing.writtenFor.began(Typing.editing.settled());
    }
  }

  /** The models let go of, loaded again when next written; not under what is written. */
  static restInk(): void {
    const engine = Typing.engine;
    if (engine !== undefined && !Typing.composing()) {
      Typing.ink?.rest(engine);
    }
  }

  /** The engine let go of where no field is typed into: the next one opens another. */
  static restEngine(): void {
    if (Typing.client === undefined) {
      Typing.letGo();
    }
  }

  /** What a key or button does, after what was written before it; action as Handwriting.took's. */
  static inTurn(action: string, f: () => void): void {
    if (Typing.ink === undefined) {
      f();
    } else {
      Typing.ink.key(action, f);
    }
  }

  static closeInk(): void {
    Clock.stop(Typing.inkRest);
    Typing.inkDrawn = () => {};
    Typing.ink?.close();
    Typing.ink = undefined;
  }

  /** The toolbar's 手写 tapped. */
  static flipHandwriting(): void {
    if (Typing.shown.handwritable) {
      Typing.setHandwriting(!Typing.settings.handwriting);
    } else {
      Typing.say(!Typing.shown.handwritingHere ? NOT_WRITTEN_HERE : TouchGuide.on() ? NOT_WRITTEN_READ : NOT_WRITTEN_ON, 0);
    }
  }

  /** Another board shown, the letters or not. */
  static boardShown(letters: boolean): void {
    if (letters !== Typing.shown.letterBoard) {
      Typing.shown.letterBoard = letters;
      Typing.tellWriting();
    }
  }

  private static setHandwriting(on: boolean): void {
    Typing.settings.handwriting = on;
    Typing.inkSwitch.turn(on);
    Clock.stop(Typing.inkRest);
    if (!on) {
      // the character being written is done as it is
      Typing.ink?.wipe();
      Typing.inkRest = Clock.later(() => Typing.restInk(), INK_REST_MS);
    } else if (Typing.client !== undefined && Typing.writtenInto()) {
      // a one-time code's field opened none
      Typing.opened();
    }
    Typing.tellWriting();
  }

  static habits(): boolean {
    return Typing.settings.useHabits;
  }

  private static learns(): boolean {
    return (Typing.settler?.learns ?? false) && !Typing.ownField() && !Typing.terminalField && !Typing.codeField;
  }

  // a field of this app learns nothing, as Android's (CapabilityFlags.forField); the UAT build's do, standing in for
  // another app's as the debug TypingHostActivity's
  private static ownField(): boolean {
    const name = Typing.attribute?.bundleName;
    return !(BuildProfile.DEBUG && BuildProfile.UAT) && name !== undefined && name !== '' &&
      name === Typing.context?.applicationInfo.name;
  }

  private static settlerOf(engine: Engine): Settler {
    const host: SettleHost = {
      live: () => Typing.engine === engine,
      idle: () => Typing.idle(),
      settings: () => Typing.settings,
      dropTyped: () => Typing.clear(),
      later: (f: () => void, ms: number) => {
        Clock.later(f, ms);
      },
      reopen: () => {
        Typing.close();
        Typing.opened(true);
      },
      clearSymbols: () => Typing.clearPicked(0)
    };
    return new Settler(new EngineDoors(engine), host, Typing.imports);
  }

  // keys that type themselves: English suggests in a number's field as anywhere, and Chinese has no use there
  private static get plainField(): boolean {
    return Typing.asTypedField && (Typing.passwordField || Typing.attribute === undefined || !Typing.english());
  }

  // never read, and nothing of it kept
  private static get closedField(): boolean {
    return Typing.passwordField || Typing.terminalField;
  }

  /** Whether what is picked here may stand among the recently used: not this app's own boxes, as on Android. */
  static keepsRecent(): boolean {
    return !Typing.closedField && !Typing.ownField();
  }

  static inTerminal(): boolean {
    return Typing.terminalField;
  }

  static inField(): boolean {
    return Typing.client !== undefined;
  }

  static inPassword(): boolean {
    return Typing.passwordField;
  }

  static contextOf(): common.Context | undefined {
    return Typing.context;
  }

  static emojiTone(): number {
    return Typing.settings.emojiTone;
  }

  static filesOf(): string {
    return Typing.filesDir;
  }

  // where Android keeps them too (pinyinDicDir), so backups carry them both ways
  private static baseDictionaries(): string {
    const store = Typing.store;
    return store === undefined ? '' : `${store.dataFiles.path('host')}/pinyin/dictionaries`;
  }

  // the keyboard page reads the scene's theme, layout and icons from the same rawfile as the pack
  static resourcesOf(): resourceManager.ResourceManager | undefined {
    return Typing.resources;
  }

  private static controller: inputMethodEngine.KeyboardController | undefined = undefined;

  /** The field typed into from here on: the system's (RealField) or a test's. */
  static attachField(client: Field, controller?: inputMethodEngine.KeyboardController): void {
    const inField = Typing.client !== undefined;
    Typing.client = client;
    Typing.shown.clipboard = false;
    Typing.controller = controller;
    Typing.hush(true);
    let attribute: inputMethodEngine.EditorAttribute | undefined = undefined;
    try {
      attribute = client.getEditorAttributeSync();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'no editor attribute: %{public}s', messageOf(e));
    }
    // the same field started again soon after a fold goes on where it was: its cursor as known, so the selection it
    // tells at the start is no move that would end the code
    const kept = Typing.kept?.started(Typing.resizedField(attribute), Clock.now()) === 'keep';
    const goesOn = !kept && inField && Typing.goesOn(client, attribute);
    if (!kept && !goesOn) {
      Typing.edit(() => Typing.editing.start());
    }
    if (goesOn) {
      Typing.inkGoesOn();
    } else {
      Typing.ink?.restart();
    }
    // before a setting changes the input method, which would put what was typed for the last field into this one. Nor is
    // what is written put in here: two boxes of a window may tell the same of themselves
    if (!kept) {
      Typing.endInput(goesOn);
    }
    Typing.starts++;
    const same = attribute !== undefined && Typing.resizedField(Typing.attribute) === Typing.resizedField(attribute);
    // before the settings, whose change of input method reads the field: not a password
    Typing.attributes(attribute, goesOn);
    Typing.checkField(same);
    Typing.trySettings();
    // 回车键直接发送 and the input method as just read
    Typing.tellAction();
    Typing.tellPlain();
    // after them: the inspector just turned off writes no more
    noteField(Typing.store, Typing.settings, attribute, Typing.passwordField);
    Typing.session?.start();
    if (Typing.engine !== undefined) {
      const engine = Typing.engine;
      Typing.edit(() => engine.setOffset(offsetNow()));
      Typing.settler?.settle(Typing.mailbox);
      Typing.edit(() => engine.setDictionaries(Typing.baseDictionaries()));
      // its labels and 五笔's version may be set otherwise
      Typing.tellTable();
    } else if (!Typing.plainField || Typing.writtenInto()) {
      // here rather than at the first key, which would wait for it
      Typing.opened(true);
    }
    Typing.tellWriting();
    Typing.tellCaps();
    Typing.tellField(true);
    if (goesOn) {
      Typing.inkToldAgain();
    }
    Typing.tellRestore();
    Typing.startAddresses();
    Typing.voiceRestarted(true);
    // the timer stands still while the phone sleeps
    if (Clock.now() - Typing.nextSaidAt > NEXT_SAID_MS) {
      Typing.forgetNext();
    }
    Typing.settleAside(client);
    if (Typing.shown.said.length === 0) {
      Typing.sayNext();
    }
    Typing.tellScheme();
    Typing.tellOrder();
    Typing.tellUnkept();
  }

  // an app may start its field's input again after every edit: with a finger or ink on the keys, both go on (Android's
  // KeyboardWindow.keepsTouch). IME Kit gives no field an id, so another alike is told by its text and cursor, in doubt
  // another; a password's, or one shown again, always is
  private static goesOn(client: Field, attribute: inputMethodEngine.EditorAttribute | undefined): boolean {
    const was = Typing.attribute;
    if (!(Typing.down || (Typing.ink?.written() ?? false)) || Typing.hidAt !== undefined || attribute === undefined ||
      was === undefined || Typing.passwordField || attribute.inputPattern === inputMethodEngine.PATTERN_ONE_TIME_CODE ||
      was.windowId !== attribute.windowId || Typing.resizedField(was) !== Typing.resizedField(attribute)) {
      return false;
    }
    const before = Typing.before(client, CHECK_READ);
    const cursor = Typing.cursor(client);
    let same = false;
    Typing.edit(() => {
      same = Typing.editing.sameField(before, cursor);
    });
    return same;
  }

  // the piece being written goes on: what was read of it is taken back, for the end of the input to put in only the
  // characters before it
  private static inkGoesOn(): void {
    const engine = Typing.engine;
    const reply = engine === undefined ? null : Typing.ink?.goOn(engine, Typing.learns()) ?? null;
    if (reply !== null) {
      Typing.run('', () => reply);
    }
  }

  private static inkToldAgain(): void {
    const engine = Typing.engine;
    const reply = engine === undefined ? null : Typing.ink?.toldAgain(engine, Typing.learns()) ?? null;
    if (reply !== null) {
      Typing.run('', () => reply);
      Typing.writtenFor.began(Typing.editing.settled());
    }
  }

  // once for each that does not read, and again after one that did; what is said now goes first, and it waits
  private static tellScheme(): void {
    const unread = Typing.schemeUnread;
    if (unread !== undefined && unread !== Typing.schemeSaid) {
      if (Typing.client === undefined || Typing.shown.said.length > 0 || !Typing.idle()) {
        return;
      }
      Typing.tell(unread);
    }
    Typing.schemeSaid = unread;
  }

  /** 注音's keys come up: once ever, that it usually goes with 繁体, while pinyin types 简体 (KeyboardWindow.tellZhuyinOnce).
   *  False while that cannot be known yet. */
  static tellZhuyin(): boolean {
    const s = Typing.settings;
    const traditional = Typing.shown.toggles.find((b: BarToggle) => b.key === 'trad_simp')?.on;
    if (!s.imeOk || traditional === undefined) {
      return false;
    }
    if (s.zhuyinTold || traditional) {
      return true;
    }
    // the ⋯ panel closing or the field starting as the keys show would take a notice said now with it
    Clock.later(() => {
      if (Typing.settings.zhuyinTold || Typing.client === undefined) {
        return;
      }
      Typing.settings.zhuyinTold = true;
      Typing.store?.put(ZHUYIN_TOLD, true).catch((e: Error) => hilog.error(DOMAIN, TAG, 'zhuyin told: %{public}s', e.message));
      Typing.say(ZHUYIN_TRADITIONAL, 0, ONCE_MS);
    }, 0);
    return true;
  }

  // once after the upgrade from 0.7.3, whom a table's or 笔画's order changed for (the engine knows); what is said now
  // goes first, and it waits
  private static tellOrder(): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    if (engine === undefined || Typing.shown.said.length > 0 || !Typing.idle()) {
      return;
    }
    let due = false;
    Typing.edit(() => {
      due = engine.takeOrderNotice(Typing.learns());
    });
    if (due) {
      Typing.say(ORDER_CHANGED, 0, ORDER_CHANGED_MS);
    }
  }

  // what is said now goes first: it may offer what a field did not take
  private static tellRestore(): void {
    if (Typing.client === undefined || Typing.shown.said.length > 0 || !Typing.idle()) {
      return;
    }
    if (Typing.learning.length > 0 && restoreUnread(Typing.learning)) {
      Typing.say(RESTORE_UNREAD, 0, RESTORE_UNREAD_MS);
      return;
    }
    let aside = Typing.asideWaits;
    Typing.asideWaits = false;
    Typing.edit(() => {
      aside = (Typing.engine?.takeKeptAside() ?? false) || aside;
    });
    if (aside && !Typing.asideTold) {
      Typing.asideTold = true;
      Typing.say(KEPT_ASIDE, 0, RESTORE_UNREAD_MS);
    }
  }

  /** Whether what is learned reaches the disk: for ⋯'s line. Before the first unlock nothing is kept, and nothing is wrong. */
  static learningSaved(): boolean {
    let saved = true;
    if (Typing.engine !== undefined && Typing.keeps()) {
      Typing.edit(() => {
        saved = Typing.engine?.learningSaved() ?? true;
      });
    }
    return saved;
  }

  // what is said now goes first, and it waits. Before the first unlock nothing is kept, and nothing is wrong
  private static tellUnkept(): void {
    const engine = Typing.client === undefined || Typing.unkeptTold ? undefined : Typing.engine;
    if (engine === undefined || Typing.shown.said.length > 0 || !Typing.idle() || !Typing.keeps()) {
      return;
    }
    Typing.edit(() => {
      Typing.unkeptTold = engine.takeUnkept();
    });
    if (Typing.unkeptTold) {
      Typing.say(UNKEPT, 0, RESTORE_UNREAD_MS);
    }
  }

  // a one-time code's field too, though its keys type themselves: neither a password's nor a number's
  private static writtenInto(): boolean {
    return Typing.settings.handwriting && !Typing.passwordField && !Typing.shown.numberField;
  }

  private static tellWordHints(): void {
    const engine = Typing.engine;
    if (engine !== undefined) {
      Typing.edit(() => {
        engine.setWordHints(!Typing.passwordField && !Typing.addressField);
        engine.setTerminal(Typing.terminalField);
        engine.setCorrects(!Typing.codeField);
      });
    }
  }

  private static engineCall(call: (engine: Engine) => void): void {
    const engine = Typing.engine;
    if (engine !== undefined && (!Typing.plainField || Typing.writtenInto())) {
      try {
        call(engine);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'engine: %{private}s', messageOf(e));
      }
    }
  }

  // the field's text told to the engine once it is the field's: not while a write made here is on its way, nor mid-word
  private static tellField(started: boolean | undefined): void {
    if (started !== undefined) {
      Typing.untold = started || Typing.untold === true;
      // another field's
      Typing.selects = Typing.selects && !started;
    }
    Typing.tellNow();
    if (Typing.movedOn) {
      Typing.movedOn = false;
      Typing.edit(() => Typing.engine?.reset());
    }
  }

  private static tellNow(): void {
    const client = Typing.client;
    if (Typing.untold === undefined || client === undefined || Typing.engine === undefined ||
      Typing.plainField && !Typing.writtenInto() || Typing.composing() || !Typing.editing.settled()) {
      return;
    }
    // a terminal's: nothing, that what the last field had is no longer gone by
    const before = Typing.terminalField ? '' : Typing.before(client, FIELD_READ);
    if (before !== null) {
      const first = Typing.untold;
      Typing.untold = undefined;
      const cursor = Typing.cursor(client);
      if (cursor !== null) {
        Typing.editing.saw(before, cursor);
      }
      const after = Typing.terminalField ? null : Typing.after(client, FIELD_READ * 2);
      Typing.engineCall((e: Engine) => {
        e.field(before, after, Typing.selects, first, Typing.learns());
        Typing.movedOn = false;
      });
    }
  }

  /** Whether a finger is on the keys. */
  static touched(down: boolean): void {
    Typing.down = down;
    // one finger more, or one of several lifted: the look still waits for the last
    if (down) {
      return;
    }
    const at = Typing.sumAt;
    Typing.sumAt = -1;
    if (at >= 0 && Typing.client !== undefined) {
      Typing.offerSum(Typing.client, at);
    }
  }

  /** [touched] by no finger, a page going away with one down: not the lift that offers a sum, which reads the field. */
  static pageGone(): void {
    Typing.sumAt = -1;
    Typing.touched(false);
  }

  /** A held candidate's menu: index on the page shown if paged, else of the whole list. Empty for none. */
  static menu(index: number, text: string, paged: boolean): MenuLine[] {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    if (engine === undefined) {
      return [];
    }
    if (Typing.shown.quick) {
      return paged ? [] : Typing.phraseMenu(engine, index, text);
    }
    try {
      return engine.menu(index, text, paged, Typing.learns());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'menu: %{private}s', messageOf(e));
      return [];
    }
  }

  /** The held candidate's card, asked for or stepped through; undefined for none. */
  static card(ask: (engine: Engine) => CardHead | null): CardHead | undefined {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    try {
      return engine === undefined ? undefined : ask(engine) ?? undefined;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'card: %{private}s', messageOf(e));
      return undefined;
    }
  }

  static copy(text: string): boolean {
    return Typing.edit(() => pasteboard.getSystemPasteboard().setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, text)));
  }

  // Android's quickPhraseLines, their ids below the engine's
  private static phraseMenu(engine: Engine, index: number, text: string): MenuLine[] {
    let menu: PhraseMenu | null = null;
    Typing.edit(() => {
      menu = engine.phraseMenu(index);
    });
    const held = menu as PhraseMenu | null;
    if (held === null) {
      return [];
    }
    Typing.heldPhrase = { index: index, text: text, menu: held };
    return held.acts.map((act: string, i: number): MenuLine =>
      ({ id: -1 - i, label: PHRASE_ACTS.get(act) ?? act, enabled: true, then: [] }));
  }

  private static phraseAct(held: HeldPhrase, act: string): void {
    const phrase = held.menu.phrase;
    if (act === 'commit') {
      Typing.pick(held.index, held.text);
    } else if (act === 'copy') {
      Typing.copy(Typing.candidateNow(held.index) ?? phrase.content);
    } else if (act === 'edit') {
      Typing.openApp(PHRASES_PAGE, { 'key': phrase.key, 'phrase': phrase.content, 'note': phrase.note });
    } else {
      let removed: RemovedPhrase | null = null;
      if (Typing.changePhrases((files: QuickPhrases) => {
        removed = files.remove(phrase);
      })) {
        const gone = removed as RemovedPhrase | null;
        Typing.tell('已删除', gone === null ? undefined : () => {
          Typing.changePhrases((files: QuickPhrases) => {
            files.restore(gone);
          });
        });
      }
    }
  }

  private static changePhrases(change: (files: QuickPhrases) => void): boolean {
    const engine = Typing.engine;
    const phrases = Typing.phrases;
    if (engine === undefined || phrases === undefined) {
      return false;
    }
    if (!Typing.edit(() => change(phrases))) {
      Typing.tell('没能保存');
      return false;
    }
    Typing.run('', () => engine.phrasesChanged(phrases));
    return true;
  }

  static menuAct(id: number): void {
    const held = Typing.heldPhrase;
    if (id < 0) {
      if (held !== undefined) {
        Typing.phraseAct(held, held.menu.acts[-1 - id]);
      }
      return;
    }
    Typing.acted((e: Engine) => e.menuAct(id));
  }

  static undoAct(): void {
    const token = Typing.undoToken;
    const undoes = Typing.undoes;
    Typing.hush(true);
    if (undoes !== undefined) {
      undoes();
      return;
    }
    if (token === RESTORES) {
      Typing.restore();
      return;
    }
    Typing.acted((e: Engine) => e.undoAct(token));
  }

  private static acted(act: (engine: Engine) => MenuDone): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    if (engine === undefined) {
      return;
    }
    let done: MenuDone | undefined = undefined;
    Typing.run('', () => {
      done = act(engine);
      return done.reply;
    });
    const d = done as MenuDone | undefined;
    if (d === undefined || d.said.length === 0) {
      return;
    }
    const copy = d.copy;
    if (copy !== undefined && copy !== null && !Typing.edit(() => pasteboard.getSystemPasteboard()
      .setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, copy)))) {
      return;
    }
    if (typeof copy !== 'string' && !Typing.keeps()) {
      // done in memory all the same
      Typing.say(NOT_KEPT, d.undo);
    } else {
      Typing.say(d.said, d.undo);
    }
  }

  private static say(said: string, undo: number, ms: number = UNDO_MS): void {
    Typing.unsaid();
    Typing.undoToken = undo;
    Typing.shown.undoable = undo !== 0;
    Typing.shown.act = '撤销';
    Typing.shown.said = said;
    Typing.offering = false;
    Typing.saying = Clock.later(() => Typing.noticeTapped(), TouchGuide.stays(ms));
    TouchGuide.announce(said);
  }

  /** Said on the code row, with 撤销 (or act) where there is an undo. */
  static tell(said: string, undo?: () => void, act?: string, ms: number = UNDO_MS): void {
    Typing.say(said, undo === undefined ? 0 : 1, ms);
    Typing.undoes = undo;
    Typing.shown.act = act ?? Typing.shown.act;
  }

  /** Said at the next field's start, if that is soon: this one is going. */
  static tellAtNext(said: string): void {
    Typing.nextSaid = said;
    Typing.keepsNext();
  }

  private static keepsNext(): void {
    Typing.nextSaidAt = Clock.now();
    Clock.stop(Typing.nextGoes);
    // kept no longer where no field starts to ask
    Typing.nextGoes = Clock.later(() => Typing.forgetNext(), NEXT_SAID_MS);
  }

  private static forgetNext(): void {
    Clock.stop(Typing.nextGoes);
    Typing.nextGoes = -1;
    Typing.nextSaid = '';
    // what a notice offers now goes with it
    Typing.unwritten = Typing.offering ? Typing.offered : [];
  }

  /** [text] its field could not take, [said] or written by hand, offered at the next one's start: put in by the user's
   *  tap alone. */
  static offerAtNext(text: string, said: boolean = true): void {
    const aside = Typing.aside;
    Typing.aside = undefined;
    const left = Typing.unwritten;
    // after what waits; what is written goes ahead of what a talk left as the same field went
    const ahead = said ? -1 : left.findIndex((l: Unwritten) => l.said && l.at === Typing.starts);
    const now: Unwritten = { text: text, said: said, at: Typing.starts, aside: aside };
    left.splice(ahead < 0 ? left.length : ahead, 0, now);
    if (aside !== undefined) {
      Typing.awaitAside();
    }
    Typing.nextSaid = '';
    Typing.keepsNext();
    if (Typing.offering) {
      // its notice no longer names all of it
      Typing.hush(true);
    }
  }

  /** A talk's text its field could not take, each piece told and let go of apart from the others. */
  static offerPieces(pieces: Piece[]): void {
    for (const p of pieces) {
      Typing.aside = p.aside;
      Typing.offerAtNext(p.text);
    }
  }

  private static dropOffered(offered: Unwritten[]): void {
    Typing.unwritten = Typing.unwritten.filter((l: Unwritten) => !offered.includes(l));
  }

  // where the field stays: read again till it says whether it has the text
  private static awaitAside(): void {
    if (Typing.awaiting >= 0) {
      return;
    }
    Typing.awaiting = Clock.later(() => {
      Typing.awaiting = -1;
      const client = Typing.client;
      if (Typing.shown.showing && client !== undefined) {
        Typing.settleAside(client, false);
        Typing.sayUnwritten();
      }
    }, Typing.asideMs);
    Typing.asideMs = Math.min(Typing.asideMs * 2, ASIDE_MOST_MS);
  }

  private static awaiting: number = -1;
  // till the next read, longer each time
  private static asideMs: number = ASIDE_MS;

  // the field answers again, or is looked at again: read soon
  private static awaitAsideAnew(): void {
    // not put off by each key of one who types on
    if (Typing.awaiting >= 0 && Typing.asideMs <= 2 * ASIDE_MS) {
      return;
    }
    if (Typing.unwritten.some((l: Unwritten) => l.aside !== undefined)) {
      Clock.stop(Typing.awaiting);
      Typing.awaiting = -1;
      Typing.asideMs = ASIDE_MS;
      Typing.awaitAside();
    }
  }

  // [starts]: as a field starts. In one that stays, a busy app may read as it was before a text it takes yet: lacking it
  // twice, a wait apart, it has none
  private static settleAside(client: Field, starts: boolean = true): void {
    Typing.unwritten = Typing.unwritten.filter((l: Unwritten) => {
      if (l.aside === undefined) {
        return true;
      }
      const away = Typing.asideIn(client, l.aside, l.text);
      const lacked = l.aside.lacked === true;
      const lacks = away === 'yes' || away === 'unsure';
      l.aside.lacked = lacks;
      if (lacks) {
        Typing.asideMs = ASIDE_MS;
        l.aside.since.lacked = away === 'yes';
      }
      if (lacks && (starts || lacked) && !Typing.halfTyped()) {
        Typing.settled(l, l.aside, away);
      } else if (away !== 'no') {
        Typing.awaitAside();
      }
      return away !== 'no';
    });
  }

  private static settled(l: Unwritten, aside: Aside, away: string): void {
    l.was = aside;
    l.aside = undefined;
    l.unsure = away === 'unsure';
  }

  // what its field, if it is this one, says by now of one settled
  private static lateIn(client: Field, l: Unwritten): string {
    const was = l.was;
    return was !== undefined && Typing.sameAs(was) ? Typing.asideIn(client, was, l.text) : 'aside';
  }

  // whether [l] goes in at the tap: one no longer sure not to be in is said instead
  private static goesIn(client: Field, l: Unwritten): boolean {
    const late = Typing.lateIn(client, l);
    if (late === 'unsure') {
      l.unsure = true;
      Typing.unwritten.push(l);
    }
    return late !== 'no' && late !== 'unsure';
  }

  // an offer on show is taken back once its field has the text, or may
  private static takeBack(): void {
    const client = Typing.client;
    if (!Typing.offering || client === undefined) {
      return;
    }
    const back: Unwritten[] = [];
    let doubt = false;
    for (const l of Typing.offered) {
      const late = Typing.lateIn(client, l);
      if (late === 'no') {
        back.push(l);
      } else if (late === 'unsure' && l.unsure !== true) {
        l.unsure = true;
        doubt = true;
      }
    }
    if (back.length > 0 || doubt) {
      Typing.dropOffered(back);
      Typing.unsaid(true);
      Typing.sayUnwritten();
    }
  }

  /** The field is told to have ended: what it is not seen to have taken is not in it. */
  static fieldGone(): void {
    Typing.stopping = true;
    if (Typing.client !== undefined && Typing.unwritten.some((l: Unwritten) => l.aside !== undefined)) {
      Typing.settleAside(Typing.client);
    }
    Typing.aside = undefined;
    Typing.takeBack();
    // taken since it was last read without it, the panel hidden
    Typing.unwritten = Typing.unwritten.filter((l: Unwritten) => Typing.client === undefined ||
      Typing.lateIn(Typing.client, l) !== 'no');
    for (const l of Typing.unwritten) {
      if (l.aside !== undefined) {
        Typing.settled(l, l.aside, asideNow(l.aside.text, l.text, null, null, false, l.aside.since, false));
      }
      // another that looks the same, empty, is not it sent
      l.was = undefined;
    }
  }

  static sayNext(): void {
    if (Typing.client === undefined) {
      return;
    }
    if (Typing.privateField()) {
      // never into a password, nor kept past one
      Typing.unwritten = [];
    }
    const ready = Typing.unwritten.filter((l: Unwritten) => l.aside === undefined);
    const sure = ready.filter((l: Unwritten) => l.unsure !== true);
    const offered = sure.length > 0 ? sure : ready;
    const all = offered.map((l: Unwritten) => l.text).join('');
    if (all.length > 0) {
      let from = Math.max(0, all.length - UNWRITTEN_SHOWN);
      if (from > 0 && /^[\uDC00-\uDFFF]/.test(all.charAt(from))) {
        from++;
      }
      const end = `${from > 0 ? '…' : ''}${all.substring(from)}`;
      if (sure.length > 0) {
        Typing.tell(`刚才没上屏的：${end}`, () => {
          Typing.dropOffered(sure);
          const client = Typing.client;
          const now = sure.filter((l: Unwritten) => client === undefined || Typing.goesIn(client, l));
          if (now.length > 0) {
            Typing.text(now.map((l: Unwritten) => l.text).join(''), '', false);
          }
          Typing.sayUnwritten();
        }, '放到这里', OFFERED_MS);
      } else {
        Typing.tell(`可能没上屏：${end}`, undefined, undefined, OFFERED_MS);
      }
      Typing.offering = true;
      Typing.offered = offered;
    } else if (Typing.nextSaid.length > 0) {
      Typing.tell(Typing.nextSaid);
      Typing.nextSaid = '';
    }
  }

  // in the field under it now, what is said there going first
  private static sayUnwritten(): void {
    if (Typing.unwritten.length > 0 && !Typing.offering && Typing.shown.said.length === 0) {
      Typing.sayNext();
    }
  }

  /** The keyboard was put away: an offer is made again as it comes back. */
  static hidden(): void {
    if (Typing.offering) {
      Typing.hush(true);
    }
    Typing.edit(() => Typing.editing.forgetUnwritten());
    Typing.showKept();
    Typing.edit(() => Typing.engine?.hidden());
    Typing.hidAt = Clock.now();
  }

  private static hidAt: number | undefined = undefined;

  /** The number pad's keeping told of the hiding, which a field started at once after it takes back. */
  static numbersHidden(): void {
    if (Typing.hidAt !== undefined) {
      Typing.hidAt = undefined;
      Typing.numbers.hidden();
      Typing.last.forget();
    }
  }

  static shownAgain(): void {
    if (Clock.now() - Typing.nextSaidAt > NEXT_SAID_MS) {
      Typing.forgetNext();
    }
    Typing.sayUnwritten();
    Typing.awaitAsideAnew();
  }

  /** A password's, a one-time code's, a terminal's: its text is offered to no other field, nor another's to it. */
  static privateField(): boolean {
    return Typing.asTypedField || Typing.terminalField;
  }

  private static keeps(): boolean {
    let keeps = false;
    Typing.edit(() => {
      keeps = Typing.engine?.keeps() ?? false;
    });
    return keeps;
  }

  // [keeps]: what it offers is offered again; else it goes with it, as at a key typed
  static hush(keeps: boolean = false): void {
    if (!keeps) {
      Typing.endMarks();
    }
    Typing.unsaid(keeps);
  }

  // the notice alone: 1's marks stay
  private static unsaid(keeps: boolean = false): void {
    if (Typing.offering && !keeps) {
      Typing.dropOffered(Typing.offered);
    }
    Clock.stop(Typing.saying);
    Typing.undoes = undefined;
    Typing.offering = false;
    Typing.shown.said = '';
  }

  /** The notice tapped off its button: gone with what it offers, as Android's. */
  static noticeTapped(): void {
    Typing.unsaid();
    if (Typing.shown.showing) {
      // what may be in is said after what is offered
      Typing.sayUnwritten();
    }
  }

  // the height it was last asked for
  private static tableCompact: boolean = false;

  /** The keys are built at another height: a table's may show something else. */
  static tableAtHeight(): void {
    if (Typing.tableCompact !== PANEL_ROOM.compact) {
      Typing.tellTable();
    }
  }

  private static tableNow(compact: boolean): TableBoard | null {
    const own = Typing.layouts.ownKeys(slotOf(Typing.engineIm) ?? '').length > 0;
    return Typing.engine?.tableBoard(compact, Typing.shown.letters, own) ?? null;
  }

  // what the table's keyboard shows, where it changed
  private static tellTable(): void {
    Typing.tableCompact = PANEL_ROOM.compact;
    let board: TableBoard | undefined = undefined;
    if (isTable(Typing.methods.current())) {
      Typing.edit(() => {
        board = Typing.tableNow(Typing.tableCompact) ?? undefined;
      });
    }
    if (JSON.stringify(board) !== JSON.stringify(Typing.shown.table)) {
      Typing.shown.table = board;
      Typing.shown.tables++;
    }
  }

  // the field's attributes changed under the keyboard (another kind of field): what is typed is dropped. The system tells
  // them at a tap and after a selection too, unchanged, which is no change: the selection told says if the cursor moved
  static attributesChanged(attribute: inputMethodEngine.EditorAttribute): void {
    if (attributesSame(Typing.attribute, attribute)) {
      return;
    }
    // first: an email's field may switch to English, which would put the code in there
    Typing.ink?.restart();
    Typing.endInput(false);
    Typing.attributes(attribute);
    noteField(Typing.store, Typing.settings, attribute, Typing.passwordField);
    Typing.checkField(false);
    Typing.tellWriting();
    Typing.tellCaps();
    Typing.tellField(false);
    Typing.startAddresses();
    Typing.voiceRestarted(false);
    Typing.sayUnwritten();
  }

  // 回车键直接发送's action where Return would be a new line, for the key to do and show; undefined where it does its own
  private static sendsBy: number | undefined = undefined;
  // 换行's Return, which never sends
  private static breaksLine: boolean = false;

  private static tellAction(): void {
    const a = Typing.attribute;
    Typing.sendsBy = Typing.settings.enterSends && a !== undefined && Typing.multiLine() ?
      returnSends(a.inputPattern, a.bundleName ?? '', a.placeholder ?? '') ?? undefined : undefined;
    Typing.shown.action = actionOf(Typing.sendsBy ?? Typing.enterKeyType);
  }

  // [goesOn]: the same field's, a finger or ink on the keys, which are told of no new field
  private static attributes(attribute: inputMethodEngine.EditorAttribute | undefined, goesOn: boolean = false): void {
    const same = attribute !== undefined && Typing.resizedField(Typing.attribute) === Typing.resizedField(attribute);
    const was = Typing.fieldIdentity();
    Typing.attribute = attribute;
    Typing.sumAt = -1;
    TouchGuide.look();
    Typing.asTypedField = fieldAmong(attribute?.inputPattern, PLAIN_PATTERNS);
    Typing.passwordField = fieldAmong(attribute?.inputPattern, PASSWORD_PATTERNS);
    Typing.codeField = attribute !== undefined && fieldAmong(attribute.inputPattern, CODE_PATTERNS);
    Typing.terminalField = attribute !== undefined &&
      fieldIsTerminal(attribute.inputPattern, attribute.bundleName ?? '', attribute.placeholder ?? '');
    if (Typing.privateField()) {
      if (Typing.offering) {
        Typing.hush();
      }
      Typing.unwritten = [];
    }
    // two alike are told apart by the engine, from their text
    if (was !== Typing.fieldIdentity() || !Typing.voiceAsks()) {
      Typing.voiceAskReset();
    }
    Typing.addressField = fieldAmong(attribute?.inputPattern, ADDRESS_PATTERNS);
    Typing.emailInEnglish(dropsChinese(attribute));
    Typing.tellWordHints();
    Typing.edit(() => Typing.editing.startCode(Typing.passwordField, Typing.asTypedField || Typing.terminalField,
      attribute?.isTextPreviewSupported ?? false));
    Typing.enterKeyType = attribute === undefined ? inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED :
      attribute.enterKeyType;
    Typing.capsMode = attribute?.capitalizeMode ?? 0;
    Typing.shown.plain = Typing.plainField;
    Typing.tellBoard();
    Typing.shown.numberField = attribute !== undefined && NUMBER_PATTERNS.includes(attribute.inputPattern);
    Typing.shown.field = attribute === undefined ? 'text' : fieldOf(attribute.inputPattern);
    if (Typing.hidAt !== undefined && Clock.now() - Typing.hidAt >= REFOCUS_MS) {
      Typing.numbersHidden();
    }
    Typing.hidAt = undefined;
    Typing.shown.numbersKept = Typing.numbers.started(attribute?.bundleName ?? '', !Typing.asTypedField && !Typing.addressField && !Typing.terminalField,
      Typing.shown.numberField, same);
    Typing.tellAction();
    // never told its text (tellNow): that it learns nothing, else the engine goes by the field before
    if (Typing.plainField && !Typing.writtenInto()) {
      Typing.edit(() => Typing.engine?.field('', null, false, true, false));
    }
    if (!goesOn) {
      Typing.shown.fieldStarts++;
    }
    Typing.endMarks();
    hilog.debug(DOMAIN, TAG, 'field: pattern %{public}d, enter %{public}d', attribute?.inputPattern ?? -1,
      Typing.enterKeyType);
  }

  private static asking: number = 0;
  /** Counts what may put something else before the cursor, the keyboard's own writes too. */
  static changes: number = 0;

  // the cursor or selection moved: what is typed is dropped unless the keyboard's own commit put it there
  static selectionChanged(newBegin: number, newEnd: number): void {
    Typing.heard++;
    if (newBegin === newEnd && Typing.voiceTalk === undefined && Typing.codeTapped(newBegin)) {
      return;
    }
    if (BAR_FOLD.sumCursor(newBegin, newEnd)) {
      SUMS.turns++;
    }
    // the same cursor may be told twice
    if (newBegin !== Typing.sumAt || newBegin !== newEnd) {
      Typing.sumAt = -1;
    }
    if (Typing.sumWanted && newBegin === newEnd && Typing.client !== undefined) {
      Typing.sumWanted = false;
      if (Typing.sumDeleted && Typing.down) {
        Typing.sumAt = newBegin;
      } else {
        Typing.offerSum(Typing.client, newBegin);
      }
    }
    const written = !Typing.editing.settled();
    let moved = true;
    Typing.selects = newBegin !== newEnd;
    const client = Typing.client;
    Typing.edit(() => {
      if (client !== undefined && Typing.editing.mayLand(newBegin, newEnd)) {
        Typing.editing.landed(newBegin, Typing.before(client, CHECK_READ));
      }
      moved = Typing.editing.moved(newBegin, newEnd);
    });
    if (Typing.voiceTalk !== undefined && Typing.client !== undefined) {
      // the echo of what was typed before the talk, told once the preview shows, is no tap away
      if (written && !moved && Typing.voicePreviewed) {
        Typing.voiceWatch?.echo(newBegin, newEnd);
      } else {
        Typing.voiceMoved(Typing.client, newBegin, newEnd, Typing.voiceTalk);
      }
    }
    // with nothing shown too: the engine may hold what it put in (English's space, an emoji's word) to take back
    // the space's slide told after a key typed since: that key stays
    const slid = !moved && Typing.editing.slid();
    Typing.stepIn(false);
    Typing.quoteFell(Typing.editing.quoteLeftOpen());
    if (moved || slid) {
      Typing.changes++;
    }
    for (const s of Typing.sinces) {
      s.stood = s.stood || newBegin > 0;
      // at the start of one never seen to have any: still empty
      s.other = s.other || (s.stood && (moved || slid));
      s.sent = s.sent || (s.stood && newBegin === 0 && newEnd === 0 && Typing.seemsEmpty());
    }
    Typing.takeBack();
    Typing.awaitAsideAnew();
    if (moved) {
      Typing.endMarks();
    }
    if (moved || (slid && !Typing.composing())) {
      Typing.endInput(moved && newBegin === newEnd && Typing.writtenFor.moved(), true);
      Typing.sayUnwritten();
    } else {
      Typing.writtenFor.told(Typing.editing.settled());
    }
    Typing.showKept();
    if (Typing.client !== undefined && Typing.editing.swipeWaits() && Typing.editing.settled()) {
      Typing.beginWaiting(Typing.client);
    }
    if (Typing.editing.swipeUnchecked() >= 0 && Typing.editing.swipeTold()) {
      Typing.checkSwipe();
    }
    Typing.tellCaps();
    // a plain field's keys go past the engine
    Typing.tellField(moved || slid || Typing.plainField ? false : undefined);
    Typing.readAddresses(newBegin === newEnd);
  }

  // the field the addresses were last offered for
  private static addressesOf: string = '';

  // AddressStrip.start: the field left before learned if the user changed it, not where it asks not to be (a password's,
  // the habits off); and this one read for the suggestions alone there
  private static startAddresses(): void {
    const dir = Typing.store?.foundPath('');
    if (Typing.addresses === undefined && dir !== undefined) {
      Typing.addresses = new AddressStrip(dir);
    }
    const strip = Typing.addresses;
    const client = Typing.client;
    if (strip === undefined && client !== undefined) {
      Typing.startAddressesOnceFound(client);
    }
    if (strip === undefined || client === undefined) {
      return;
    }
    const a = Typing.attribute;
    const field = Typing.shown.field;
    const name = `${a?.bundleName ?? ''}\t${a?.windowId ?? -1}\t${a?.inputPattern ?? -1}\t${a?.placeholder ?? ''}`;
    // not attachField's: the attributes told just before another field's start have made it the same by then
    const anew = name !== Typing.addressesOf;
    Typing.addressesOf = name;
    const learns = !Typing.closedField && !Typing.codeField && !Typing.ownField() && Typing.settings.useHabits;
    const read = field === 'text' || !learns ? undefined : Typing.around(client, true);
    const s = Typing.settings;
    Typing.edit(() => {
      strip.start(name, field, read, learns, s.addressEmail, s.addressUrl, s.rememberAddresses);
    });
    if (strip.reads) {
      Typing.offerAddresses(strip, read ?? Typing.around(client, true), anew);
    } else {
      ADDRESSES.offer([]);
    }
  }

  // a field can come before the data directory is found: the process just started, or the app's settings not there to
  // read (SettingsStore.read finds it only then). Before the first unlock it is not found here; the next field asks again
  private static startAddressesOnceFound(client: Field): void {
    Typing.store?.migrate().then(() => {
      if (Typing.client === client && Typing.addresses === undefined && Typing.store?.dataReady === true) {
        Typing.startAddresses();
      }
    }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'addresses: %{public}s', e.message));
  }

  private static endAddresses(): void {
    const strip = Typing.addresses;
    ADDRESSES.offer([]);
    if (strip !== undefined) {
      Typing.edit(() => {
        strip.end(Typing.settings.rememberAddresses);
      });
    }
  }

  // the cursor moved: offered anew; a selection gets none, nor is it read
  private static readAddresses(collapsed: boolean): void {
    const strip = Typing.addresses;
    const client = Typing.client;
    if (strip === undefined || client === undefined || !strip.reads) {
      return;
    }
    const read = collapsed ? Typing.around(client, collapsed) : undefined;
    strip.seen(read);
    Typing.offerAddresses(strip, read);
  }

  private static offerAddresses(strip: AddressStrip, read: AddressRead | undefined, anew: boolean = false): void {
    const s = Typing.settings;
    // what is typed is no address yet: the engine's, or a selection
    ADDRESSES.offer(read === undefined || Typing.composing() || !strip.reads ? [] :
      strip.suggest(read.before, read.after, s.useHabits, s.rememberAddresses), anew);
  }

  // undefined where the field gave nothing (a page's timeout), not an empty field
  private static around(client: Field, collapsed: boolean): AddressRead | undefined {
    if (!collapsed) {
      return undefined;
    }
    let read: AddressRead | undefined = undefined;
    Typing.edit(() => {
      read = { before: client.getForwardSync(ADDRESS_READ), selected: '', after: client.getBackwardSync(ADDRESS_READ) };
    });
    return read;
  }

  /** An address offered on the bar tapped: put in around the cursor, the cursor where the offer says. */
  static takeAddress(o: AddressOffer): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.write(client, () => {
      Typing.editing.wrotePast(o.text, o.deleteBefore);
      const edits: FieldEdit[] = [];
      if (o.deleteBefore > 0) {
        edits.push({ kind: 'delete', text: '', count: o.deleteBefore, to: 0 });
      }
      if (o.deleteAfter > 0) {
        edits.push({ kind: 'delete-after', text: '', count: o.deleteAfter, to: 0 });
      }
      edits.push({ kind: 'insert', text: o.text, count: 0, to: 0 });
      for (let i = o.cursor; i < o.text.length; i++) {
        edits.push({ kind: 'move', text: '', count: -1, to: 0 });
      }
      return edits;
    }, true);
    Typing.wentIn(o.text);
  }

  // KeyboardWindow.updateAutoCaps
  private static tellCaps(): void {
    const client = Typing.client;
    if (client === undefined || Typing.composing()) {
      return;
    }
    let wants = false;
    if (Typing.english() && !Typing.plainField && !Typing.addressField && !Typing.terminalField && !Typing.codeField && Typing.settings.englishAutoCaps) {
      // the field's text is from before a write it has not told
      const before = Typing.editing.settled() ? Typing.before(client, CAPS_READ) : null;
      if (before === null) {
        return;
      }
      wants = capsWanted(Typing.capsMode, before);
    }
    Typing.shown.wantsCaps = wants;
    Typing.shown.capsTold++;
  }

  // what is written on the keys goes in where it may, else is offered; what is typed is dropped. [moved]: by the cursor, in
  // the same field; another field starts the engine anew, which reads an edited 双拼 scheme then
  private static endInput(goesIn: boolean, moved: boolean = false): void {
    const engine = Typing.engine;
    if (Typing.ink !== undefined && engine !== undefined && Typing.client !== undefined && !Typing.english() &&
      !Typing.passwordField && Typing.composing()) {
      let text = '';
      const end = (): KeyReply => {
        const reply = engine.endInput();
        text = reply.commit;
        return reply;
      };
      Typing.wrote = 'none';
      Typing.aside = undefined;
      if (goesIn) {
        Typing.run('', end);
      } else {
        Typing.edit(() => {
          end();
        });
      }
      if (Typing.wrote === 'none' && text.length > 0) {
        if ((!goesIn || Typing.turnedAway(text)) && !Typing.privateField()) {
          Typing.offerAtNext(text, false);
        }
      }
    }
    Typing.clear(moved);
  }

  /** A key goes to the app itself, whose Return may send: what waits is not judged. */
  static changedPast(up: boolean): void {
    if (!up) {
      Typing.edit(() => Typing.pastChanged());
    }
  }

  /** The field is told to have ended, till another starts. */
  static stopping: boolean = false;
  // the last thrown at, for [offerAtNext] to keep aside
  private static aside: Aside | undefined = undefined;
  // of each still waiting to be told of, or offered
  private static sinces: AsideSince[] = [];

  // [text] typed, [deleted] characters gone before the cursor, else anything that may have changed the field
  private static did(text: string, deleted: number = 0): void {
    for (const s of Typing.sinces) {
      if (text.length > 0 && !Typing.closedField) {
        s.typed += text;
      } else if (deleted > 0) {
        const typed = Array.from(s.typed);
        s.typed = typed.slice(0, Math.max(0, typed.length - deleted)).join('');
        s.deleted += Math.max(0, deleted - typed.length);
      } else {
        s.other = true;
      }
    }
  }

  private static pastChanged(): void {
    Typing.did('');
    Typing.editing.changedPast();
  }

  // one that tells nothing of itself may be the same
  private static sameAs(aside: Aside): boolean {
    const field = Typing.fieldIdentity();
    return field.length === 0 || aside.field.length === 0 || aside.field === field;
  }

  private static asideIn(client: Field, aside: Aside, rest: string): string {
    const same = Typing.sameAs(aside);
    const sides = same ? Typing.sides(client, ASIDE_READ, ASIDE_READ) : undefined;
    return asideNow(aside.text, rest, sides?.before ?? null, sides?.after ?? null, same, aside.since,
      Typing.halfTyped());
  }

  private static seemsEmpty(): boolean {
    const client = Typing.client;
    const sides = client === undefined ? undefined : Typing.sides(client, 1, 1);
    return ((sides?.before ?? '') + (sides?.after ?? '')).length === 0;
  }

  // a preview or a word half typed stands in the field
  private static halfTyped(): boolean {
    return Typing.voicePreviewed || (Typing.wordInField() && Typing.composing());
  }

  // a talk's own waits with it till its end
  private static asideWaiting(): boolean {
    return Typing.voiceTalk?.asideWaits?.() === true ||
      Typing.unwritten.some((l: Unwritten) => l.aside !== undefined || l.was !== undefined);
  }

  // [text] was thrown at: whether the field lacks it all the same, or may, and it is to be offered at the next one
  private static turnedAway(text: string): boolean {
    let away = 'yes';
    Typing.edit(() => {
      const client = Typing.client;
      if (client !== undefined) {
        away = Typing.editing.turnedAway(text, Typing.before(client, CHECK_READ), Typing.cursor(client),
          Typing.stopping);
      }
    });
    if (!Typing.asideWaiting()) {
      Typing.sinces = [];
    }
    Typing.aside = undefined;
    for (const s of Typing.sinces) {
      s.thrown.push(text);
    }
    if (away === 'aside') {
      const at = Typing.editing.selected();
      const since: AsideSince = { typed: '', deleted: 0, other: false, stood: at !== null && at[0] > 0,
        thrown: [], lacked: false, sent: false };
      Typing.sinces.push(since);
      Typing.asideMs = ASIDE_MS;
      Typing.aside = { text: text, field: Typing.fieldIdentity(), since: since };
    }
    return away !== 'no';
  }

  // of the field as attributes() has it: a password's is never read, and a terminal's sends on what it takes
  private static checkField(same: boolean): void {
    Typing.edit(() => Typing.editing.checkField(!Typing.closedField, same));
    Typing.showKept();
  }

  // the field is read once a write it told nothing of has waited; one timer, however many wait
  private static awaitWrite(): void {
    const ms = Typing.judging >= 0 || Typing.client === undefined ? -1 : Typing.editing.waitLeft();
    if (ms >= 0) {
      Typing.judging = Clock.later(() => {
        Typing.judging = -1;
        const client = Typing.client;
        const left = Typing.editing.waitLeft();
        if (client !== undefined && left === 0) {
          const read = Typing.read(client);
          Typing.edit(() => Typing.editing.judge(read.before, read.cursor));
          Typing.showKept();
        }
        Typing.awaitWrite();
      }, ms);
    }
  }

  private static showKept(): void {
    if (Typing.editing.keptDue()) {
      Typing.writeKept();
      return;
    }
    const kept = Typing.editing.kept();
    const line = kept === null ? '' : `没写进去：${kept}，点一下输入框`;
    if (line !== Typing.shown.kept) {
      Typing.shown.kept = line;
      if (line.length > 0) {
        TouchGuide.announce(line);
      }
    }
  }

  /** The line of what the field did not take, tapped: written at the cursor. */
  static writeKept(): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    // English's word is the field's own text: what is put in after it is not of it
    if (Typing.wordInField()) {
      Typing.clear();
    }
    const before = Typing.before(client, CHECK_READ);
    Typing.write(client, () => Typing.editing.writeKept(before));
    Typing.tellField(false);
    Typing.showKept();
  }

  /** Folded, unfolded or turned: the engine's code held a while for the field, should its app start it again. */
  static resized(): void {
    // no field: a stop already held the code for its field, which a fold's later event would take away
    if (Typing.client === undefined) {
      return;
    }
    Typing.kept ??= new ResizeKept();
    // code written into the field stays there as text when an app remakes its screen (Android's): that one ends as before
    Typing.kept.resized(Typing.resizedField(Typing.attribute), Typing.composing() && !Typing.editing.codeInField(), Clock.now());
  }

  // IME Kit has no field id nor name: the app, its ability, the pattern, Return's kind, the capitalize mode and the
  // placeholder tell fields apart
  private static resizedField(a: inputMethodEngine.EditorAttribute | undefined): string | undefined {
    return a === undefined ? undefined : resizeField(a.bundleName ?? '', a.inputPattern, a.enterKeyType, a.placeholder ?? '',
      a.abilityName ?? '', a.capitalizeMode ?? -1);
  }

  // the field went away: as on a cursor move; one a fold finishes keeps its code for its return
  static detach(): void {
    Typing.voicePreviewed = false;
    Typing.voiceAskReset();
    Typing.endAddresses();
    if (!(Typing.kept?.finishing(Clock.now()) ?? false)) {
      Typing.leaving();
      Typing.edit(() => Typing.editing.forgetUnwritten());
      Typing.showKept();
    } else {
      Typing.edit(() => Typing.pastChanged());
    }
    Typing.ink?.restart();
    Typing.shown.clipboard = false;
    Typing.hush(true);
    Typing.client = undefined;
    Typing.shown.fieldStops++;
  }

  private static idle(): boolean {
    return !Typing.composing() && !(Typing.ink?.busy() ?? false) && !Typing.shown.quick && !Typing.down && !Typing.menuOpen;
  }

  // the app backs up or restores the learning; mid-word it asks again. The next field, or key, opens another
  private static letGo(): void {
    if (Typing.idle()) {
      Typing.dropEngine();
    }
  }

  // its candidates and 撤销 go with it
  private static dropEngine(): void {
    if (Typing.engine !== undefined) {
      Typing.clear();
      Typing.hush();
    }
    Typing.close();
  }

  static close(): void {
    const engine = Typing.engine;
    Typing.ink?.restart();
    Typing.ink?.pad.engine(null);
    Typing.engine = undefined;
    Typing.settler = undefined;
    Typing.shown.writing = false;
    if (engine !== undefined) {
      Typing.edit(() => {
        Typing.asideWaits = engine.takeKeptAside() || Typing.asideWaits;
      });
      try {
        engine.close(2000);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'close: %{public}s', messageOf(e));
      }
    }
  }

  private static tellPlain(): void {
    Typing.shown.plain = Typing.plainField || Typing.engine === undefined;
    Typing.tellBoard();
  }

  // [settingsRead]: just now
  private static opened(settingsRead: boolean = false): Engine | undefined {
    Typing.session?.open(settingsRead && Typing.settings.appOk);
    // without an engine the keys type themselves (, .), so they say so
    Typing.tellPlain();
    return Typing.engine;
  }

  private static sessionOf(store: SettingsStore, packs: SystemPacks): PackSession {
    const host: SessionHost = {
      packs: packs,
      engine: () => Typing.engine,
      find: () => store.migrate(),
      openInField: () => {
        if (Typing.client !== undefined && (!Typing.plainField || Typing.writtenInto())) {
          Typing.opened();
          Typing.tellCaps();
          Typing.tellField(true);
        }
      },
      readSettings: () => Typing.readSettings(),
      open: (pack: OpenPack) => Typing.open(pack),
      idle: () => Typing.idle(),
      later: (f: () => void, ms: number) => {
        Clock.later(f, ms);
      },
      close: () => Typing.dropEngine(),
      learningFree: () => learningFree(Typing.learning),
      show: (status: string, gate: PackGate | undefined) => {
        Typing.shown.status = status;
        Typing.shown.gate = gate;
      }
    };
    return new PackSession(host);
  }

  private static open(pack: OpenPack): boolean {
    const resources = Typing.resources;
    const store = Typing.store;
    if (resources === undefined || store === undefined) {
      return false;
    }
    const lent: LentFile[] = [];
    let engine: Engine | null = null;
    const started = Date.now();
    try {
      for (const name of APP_ASSETS) {
        try {
          const r = resources.getRawFdSync(name);
          lent.push({ name: name, fd: r.fd, offset: r.offset, length: r.length });
        } catch (e) {
          hilog.warn(DOMAIN, TAG, 'no %{public}s in the HAP: %{public}s', name, messageOf(e));
        }
      }
      Typing.learning = store.dataFiles.path('engine');
      // before it opens: the engine merges a restore waiting for it as it opens
      backUpAddresses(Typing.learning, store.dataFiles.path(''));
      // a new one each time: it would not try a pack again that did not open, and when to is PackSession's to say
      engine = new Opener().within(pack.fd, pack.offset, pack.length, lent, Typing.learning, offsetNow());
      hilog.info(DOMAIN, TAG, 'engine: opened in %{public}d ms', Date.now() - started);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine did not open: %{public}s', messageOf(e));
    } finally {
      for (const l of lent) {
        try {
          resources.closeRawFdSync(l.name);
        } catch (e) {
          hilog.warn(DOMAIN, TAG, 'rawfile: %{public}s', messageOf(e));
        }
      }
    }
    if (engine === null) {
      return false;
    }
    Typing.engine = engine;
    Typing.tellWordHints();
    Typing.edit(() => Typing.engine?.keepLists(store.dataFiles.path('host')));
    const phrases = QuickPhrases.withConfs(store.dataFiles.path('host'), store.dataFiles.path('config'));
    Typing.phrases = phrases;
    Typing.engineIm = PINYIN;
    Typing.ink?.pad.engine(engine);
    Typing.shown.opens++;
    try {
      // 简繁 as it was left
      engine.giveConfs(phrases);
      // first: the engine has the habits on until it is told
      Typing.settler = Typing.settlerOf(engine);
      Typing.settler.settle(Typing.mailbox);
      engine.setDictionaries(Typing.baseDictionaries());
      Typing.methods.setAvailable(engine.methods());
      Typing.tellOwnKeys();
      Typing.tellNineLetters(true);
      Typing.tellSentenceCaps(true);
      Typing.useMethod();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine: %{public}s', messageOf(e));
    }
    Clock.later(() => Typing.tellRestore(), RESTORE_READ_MS);
    Typing.tellFonts();
    Typing.tellWriting();
    return true;
  }

  // what is kept at once, the rest found while nothing is typed
  private static tellFonts(): void {
    const context = Typing.context;
    if (context === undefined) {
      return;
    }
    let prefs: SymbolPrefs = FontGapsMemory.it;
    try {
      prefs = prefsOf(context)('font_gaps');
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'fonts in memory: %{public}s', messageOf(e));
    }
    const shows = new EmojiShows();
    const told = FontGaps.tell({
      prefs: prefs,
      version: `${deviceInfo.displayVersion} ${(context as common.ExtensionContext).config?.fontId ?? ''} ${appVersion()}`,
      asks: () => Typing.engine?.fontAsks() ?? { emoji: [], text: [] },
      lacks: (lacking: FontTexts) => Typing.engine?.fontsLack(lacking),
      emoji: (all: string[]) => {
        shows.learn(all);
        return all.filter((e: string) => shows.shows(e));
      },
      text: undrawnFound,
      turn: async () => {
        do {
          await otherWork();
        } while (await Typing.typedSince());
      }
    });
    told.catch((e: Error) => hilog.warn(DOMAIN, TAG, 'fonts: %{public}s', e.message));
  }

  // true after a wait where something is being typed
  private static async typedSince(): Promise<boolean> {
    if (Typing.shown.preedit.length === 0) {
      return false;
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, RESTORE_READ_MS);
    });
    return true;
  }

  /** name as the engine takes it; plain what it types without one; tap where the finger touched it.
   *  [picked]: a swipe's or a long press's, which Chinese types as it is, no key of its code. */
  static key(name: string, plain: string = name, tap?: KeyTap, picked: boolean = false): void {
    // between fields: the engine would learn what no field takes
    if (Typing.client === undefined) {
      return;
    }
    // any other key between two spaces makes them no pair
    const spaceBefore = Typing.lastSpace;
    Typing.lastSpace = name === 'space' ? Clock.now() : -1;
    if (name === 'space' && Typing.secondSpace(spaceBefore)) {
      Typing.lastSpace = -1;
      return;
    }
    Typing.hush();
    const engine = Typing.plainField ? Typing.writtenHere(name) : Typing.opened();
    if (engine === undefined) {
      Typing.plain(plain);
      return;
    }
    // PendingInputPolicy.typesAsIs: in an address's field a digit would pick, `_` be ——
    if (Typing.addressField && !Typing.english() && (picked ? pickedAsIs(plain) : Typing.typedAsIs(name, plain))) {
      Typing.text(plain);
      return;
    }
    const client = Typing.client;
    const read = Typing.wordInField() && mayChange(name, Typing.composing()) ? Typing.read(client) : undefined;
    if (read !== undefined && !Typing.editing.sure(read.before, read.cursor)) {
      // it would learn from a correction the field does not get
      Typing.forget();
      Typing.plain(plain, read);
      return;
    }
    // a plain field never reaches the engine
    if (!Typing.run(name, () => engine.key(picked ? `picked:${name}` : name, Typing.learns(), tap), plain, read)) {
      Typing.plain(plain);
    }
    if (LOOK_UP.includes(name)) {
      Typing.tellTable();
    }
  }

  /** A hardware key through the engine (Hardware.ets): whether it took it, else the app types it. */
  static hardwareKey(code: number, mods: number, up: boolean): boolean {
    // a plain field's keys are the app's, as Android's password fields'
    const engine = Typing.plainField ? undefined : Typing.opened();
    if (Typing.client === undefined || engine === undefined) {
      return false;
    }
    if (!up) {
      Typing.hush();
    }
    let r: HardwareReply | null = null;
    let failure: Object | undefined = undefined;
    try {
      r = engine.hardwareKey(code, mods, Typing.learns());
    } catch (e) {
      failure = e as Object;
    }
    if (failure !== undefined) {
      // run's reset of what was shown, as for a screen key the engine failed
      const thrown = failure;
      Typing.run('', () => {
        throw thrown as Error;
      });
      return false;
    }
    const got = r as HardwareReply | null;
    return got !== null && Typing.run('', () => got.reply) && got.taken;
  }

  /** The engine's candidates a page at a time for a hardware keyboard's window, else the bar's whole list. */
  static hardwarePaging(paged: boolean): void {
    const engine = Typing.plainField ? undefined : Typing.opened();
    if (Typing.client !== undefined && engine !== undefined) {
      Typing.run('', () => engine.hardwarePaging(paged));
    }
  }

  /** 实体键盘's settings, as last read. */
  static hardSettings(): HardSettings {
    return Typing.settings.hard;
  }

  static styleSettings(): StyleSettings {
    return Typing.settings.style;
  }

  /** Into the keyboard's file, and so read here till the settings are read again. */
  static putStyle(key: string, value: number | string | boolean): void {
    Typing.settings.style.values.set(key, value);
    Typing.store?.put(key, value).catch((e: Error) => hilog.error(DOMAIN, TAG, 'style: %{public}s', e.message));
  }

  /** Shift+Delete: the hardware window's highlighted candidate deleted or forgotten; whether one was highlighted. */
  static forgetHighlighted(): boolean {
    const engine = Typing.plainField ? undefined : Typing.opened();
    const at = Typing.shown.pageCursor;
    if (Typing.client === undefined || engine === undefined || at < 0 || at >= Typing.shown.candidates.length) {
      return false;
    }
    let done: MenuDone | null = null;
    try {
      done = engine.forgetHighlighted(Typing.learns());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'forget: %{private}s', messageOf(e));
      // the key is taken all the same, as one was highlighted: said, not silent
      Typing.tell('没删掉，再试一次');
      return true;
    }
    const d = done;
    if (d !== null) {
      Typing.acted(() => d);
    }
    return true;
  }

  private static lastSpace: number = -1;

  // 连按两下空格打出: a pair's second space types the chosen text, the first's space taken back where it typed one
  private static secondSpace(first: number): boolean {
    const client = Typing.client;
    const address = Typing.shown.field !== 'text';
    // a plain field's keys type themselves, as a terminal's on Android: its spaces stay spaces
    if (client === undefined ||
      !doubleSpaceTwice(first < 0 ? -1 : Clock.now() - first, Typing.english(), Typing.asTypedField || Typing.terminalField,
        address)) {
      return false;
    }
    // the pair is used up whatever the second does: a third space is a space
    Typing.lastSpace = -1;
    // marks not known before the engine opens count as Chinese, as Android's
    const text = doubleSpaceText(Typing.settings.doubleSpace,
      Typing.engine === undefined || Object.keys(Typing.punctuation()).length > 0);
    if (text === '') {
      return false;
    }
    const before = Typing.before(client, 1);
    const unit = before === null || before.length === 0 ? -1 : before.charCodeAt(before.length - 1);
    const second = doubleSpaceSecond(Typing.composing(), unit);
    if (second === 'space') {
      return false;
    }
    Typing.text(text, second === 'replace' ? ' ' : '');
    return true;
  }

  // the engine in a field whose keys type themselves: for what is written there and its candidates
  private static shownBy(): Engine | undefined {
    return Typing.plainField && !Typing.composing() && Typing.shown.candidates.length === 0 ? undefined : Typing.engine;
  }

  // a key there: what is written takes it, or goes in before it
  private static writtenHere(name: string): Engine | undefined {
    const engine = Typing.shownBy();
    if (engine === undefined || Typing.composing() && ['space', 'backspace', 'enter'].includes(name) ||
      name === 'pageUp' || name === 'pageDown') {
      return engine;
    }
    if (Typing.composing()) {
      Typing.run('', () => engine.commitFirst(Typing.learns()));
    }
    Typing.clear();
    return undefined;
  }

  /** The index-th candidate, if it still is text. */
  static pick(index: number, text: string): void {
    const mark = Typing.marks.pick(index);
    if (mark !== null) {
      const marks = Typing.marksWith;
      if (Typing.text(mark.text, mark.replacing) !== 'none') {
        Typing.offerMarks(mark.text, marks);
      }
      return;
    }
    Typing.hush();
    const engine = Typing.shownBy();
    if (engine !== undefined && Typing.client !== undefined) {
      Typing.run('', () => engine.pick(index, text, Typing.learns()));
    }
  }

  /**
   * 1 typed [mark], [punctuation] as its keyboard had it: the rest of its list on the bar, drawn as 联想 are. The engine
   * knows nothing of them, so no key picks one.
   */
  static offerMarks(mark: string, punctuation: Record<string, string>): void {
    // what was just copied stays on the bar, as a sum's result does (offerSum)
    if (Typing.client === undefined || Typing.passwordField || BAR_FOLD.clipShown()) {
      return;
    }
    Typing.marksWith = punctuation;
    Typing.marks.typed(mark, Typing.settings.keyLists ?? '', punctuation);
    Typing.showMarks();
  }

  /** Anything else pressed or written, or the cursor moved. False: none were offered. */
  static endMarks(): boolean {
    if (!Typing.marks.end()) {
      return false;
    }
    Typing.shown.candidates = [];
    Typing.shown.predicting = false;
    Typing.shown.total = 0;
    return true;
  }

  /** Whether the bar's are 1's marks, not the engine's: nothing to forget, pin or read the card of. */
  static marking(): boolean {
    return Typing.marks.shown().length > 0;
  }

  private static showMarks(): void {
    const marks = Typing.marks.shown();
    if (marks.length === 0) {
      return;
    }
    NOW.listed();
    Typing.shown.live = [];
    Typing.shown.candidates = marks;
    Typing.shown.hints = [];
    Typing.shown.readings = [];
    Typing.shown.predicting = true;
    Typing.shown.total = marks.length;
    Typing.shown.pageCursor = -1;
    Clock.stop(Typing.leading);
    Typing.shown.lead = -1;
  }

  /** The folder 快速输入's open list shows (undefined 全部): its ＋添加 adds there, as the settings page's ＋ does. */
  static quickListFolder: string | undefined = undefined;

  /** 快速输入's open list's folders ('' 未分类); none without an engine, or where its entries are all in one. */
  static quickFolders(): string[] {
    try {
      return Typing.shownBy()?.quickListFolders() ?? [];
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'quick folders: %{public}s', messageOf(e));
      return [];
    }
  }

  /** The candidates of the whole list of folder's entries, ＋添加 last. */
  static quickRows(folder: string): number[] {
    try {
      return Typing.shownBy()?.quickListRows(folder) ?? [];
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'quick rows: %{public}s', messageOf(e));
      return [];
    }
  }

  /** The whole list's candidates from the from-th (the expanded grid); none without an engine. */
  static candidatesFrom(from: number, count: number): CandidatePage {
    if (Typing.marking()) {
      return { words: Typing.marks.shown().slice(from, from + count), readings: [], hints: [], live: [] };
    }
    const engine = Typing.shownBy();
    if (engine === undefined) {
      return { words: [], readings: [], hints: [], live: [] };
    }
    try {
      return engine.candidatesRead(from, count);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'candidates: %{public}s', messageOf(e));
      return { words: [], readings: [], hints: [], live: [] };
    }
  }

  /** What a candidate of variables says now, by its place in the whole list; null for another. */
  static candidateNow(index: number): string | null {
    try {
      return Typing.shownBy()?.candidateNow(index) ?? null;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'candidate now: %{public}s', messageOf(e));
      return null;
    }
  }

  // false if the engine failed: what it showed is dropped, as Android's KeyRouter.call resets it, and the key is
  // left to type itself. plain as key's; read the field as read before the call
  private static run(name: string, call: () => KeyReply, plain: string = name, read?: FieldRead): boolean {
    Typing.changes++;
    let reply: KeyReply;
    try {
      reply = call();
    } catch (e) {
      // what failed can quote what was typed; the engine's own messages went to hilog from Rust
      hilog.error(DOMAIN, TAG, 'engine: %{private}s', messageOf(e));
      Typing.clear();
      return false;
    }
    const quick = Typing.shown.quick;
    const client = Typing.client;
    if (client !== undefined) {
      // what is typed in 快速输入 or Unicode input is not the field's
      const word = Typing.english() && !reply.quickPhrase && reply.aux.length === 0 ? reply.preedit : '';
      // a session reset under the key has no word: the field's stays
      if (reply.handedBack && reply.deleteBefore === 0 && reply.commit.length + word.length === 0) {
        Typing.edit(() => Typing.editing.leave());
      }
      const deletes = Typing.editing.deletes(reply.commit, reply.deleteBefore, word);
      const writes: ReplyWrites = {
        make: () => {
          const asks = Typing.editing.answerAsks(reply.commit, reply.deleteBefore, word, name, Typing.pairing());
          const field = Typing.asked(client, asks, read);
          return Typing.write(client, () => Typing.editing.answer(reply.commit, reply.deleteBefore, word, name, typedText(plain),
            Typing.pairing(), field.before, field.cursor, field.after), reply.commit.length + word.length > 0) === 'all';
        },
        holds: () => Typing.editing.holds(),
        forget: () => Typing.forget()
      };
      if (reply.deleteBefore > 0 || reply.commit.length > 0) {
        // the engine knows what it put in: the field told now would have it forget that
        Typing.untold = undefined;
        Typing.writtenFor.wrote();
      }
      const held = applied(writes);
      Typing.askAgain();
      if (!held) {
        return true;
      }
      if (reply.commit.length > 0) {
        Typing.wentIn(reply.commit);
      }
      if (reply.handedBack) {
        // what a selection was is told by the field without it
        if (Typing.selects && Typing.untold === undefined) {
          Typing.untold = false;
        }
        Typing.plain(plain, deletes === 0 && reply.commit.length === 0 ? read : undefined);
      }
    }
    Typing.show(reply);
    if (reply.commit.length > 0 && !Typing.unkeptTold) {
      Clock.stop(Typing.unkeptRead);
      Typing.unkeptRead = Clock.later(() => Typing.tellUnkept(), UNKEPT_READ_MS);
    }
    if (quick) {
      Typing.edit(() => Typing.engine?.keepPhrases(Typing.phrases!));
    }
    if (reply.addPhrase) {
      const folder = Typing.quickListFolder;
      Typing.openApp(PHRASES_PAGE, folder === undefined ? { 'add': true } : { 'add': true, 'folder': folder });
    }
    return true;
  }

  private static read(client: Field): FieldRead {
    return { before: Typing.before(client, FIELD_READ), cursor: Typing.cursor(client) };
  }

  private static cursor(client: Field): number | null {
    let at: number | null = null;
    Typing.edit(() => {
      at = Typing.editing.placeWithoutCode(client.getTextIndexAtCursorSync());
    });
    return at;
  }

  // the engine's state emptied, and the field's text told it again once known
  private static forget(): void {
    Typing.clear();
    Typing.tellField(false);
  }

  // the engine's state and the bar emptied; English's word stays in the field
  private static clear(moved: boolean = false): void {
    Typing.changes++;
    Typing.edit(() => Typing.editing.leave());
    const engine = Typing.engine;
    if (engine !== undefined) {
      try {
        if (moved) {
          engine.moved();
        } else {
          engine.reset();
        }
        Typing.movedOn = moved;
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'reset: %{public}s', messageOf(e));
      }
    }
    Typing.show(undefined);
  }

  private static show(reply: KeyReply | undefined): void {
    Typing.shown.preedit = reply === undefined ? '' : reply.preedit;
    Typing.shown.aux = reply === undefined ? '' : reply.aux;
    Typing.placeCode(reply === undefined || Typing.wordInField() ? '' : reply.preedit);
    Typing.shown.codeCursor = reply === undefined || reply.preeditCursor >= reply.preedit.length ? -1 : reply.preeditCursor;
    Typing.shown.codeSyllables = reply === undefined ? [] : reply.codeSyllables;
    Typing.shown.syllableListed = reply === undefined ? -1 : reply.syllableListed;
    Typing.shown.corrected = reply === undefined ? [] : reply.corrected;
    Typing.shown.code = reply === undefined || !Typing.codeOnStrip() ? '' :
      withCursor(reply.preedit, reply.preeditCursor);
    NOW.listed();
    Typing.shown.live = reply === undefined ? [] : reply.live;
    Typing.shown.candidates = reply === undefined ? [] : reply.candidates;
    Typing.shown.hints = reply === undefined ? [] : reply.hints;
    Typing.shown.readings = reply === undefined ? [] : reply.readings;
    Typing.shown.predicting = reply !== undefined && reply.predicting;
    Typing.shown.total = reply?.total ?? 0;
    Typing.shown.pageCursor = reply?.pageCursor ?? -1;
    Typing.shown.vertical = reply !== undefined && reply.vertical;
    Typing.shown.singlesOnly = reply !== undefined && reply.singlesOnly;
    Typing.shown.auxCodeOffered = reply !== undefined && reply.auxCodeOffered;
    Typing.shown.auxCodeOn = reply !== undefined && reply.auxCodeOn;
    Typing.shown.inking = reply !== undefined && reply.inking;
    const lead = reply?.lead ?? -1;
    const leadIn = reply?.leadIn ?? 0;
    Clock.stop(Typing.leading);
    Typing.shown.lead = leadIn > 0 ? -1 : lead;
    if (leadIn > 0) {
      Typing.leading = Clock.later(() => Typing.shown.lead = lead, leadIn);
    }
    if (Typing.shown.candidates.length > 0) {
      Typing.marks.end();
    }
    Typing.showMarks();
    Typing.shown.syllables = reply === undefined ? [] : reply.syllables;
    Typing.shown.syllablesId = reply === undefined ? 0 : reply.syllablesId;
    Typing.shown.syllablesSaid = reply === undefined ? [] : reply.syllablesSaid;
    if (!Typing.composing()) {
      Typing.writtenFor.done();
    }
    Typing.ink?.followed();
    const quick = reply !== undefined && reply.quickPhrase;
    const typedEmpty = (reply?.preedit ?? '') === '';
    const temp = tempMode(Typing.shown.aux, typedEmpty, quick);
    if (Typing.shown.quickList) {
      Typing.shown.quickList = !quickListCloses(quick, typedEmpty);
    } else if (!Typing.shown.clipboard && quick && !Typing.shown.quick &&
      quickListOpens(Typing.settings.quickPhraseList, true, typedEmpty)) {
      // only on the way in: Rust asked once, not on every key
      Typing.shown.quickList = true;
    }
    if (quick !== Typing.shown.quick || temp !== Typing.temp) {
      const turned = quick !== Typing.shown.quick;
      Typing.shown.quick = quick;
      Typing.temp = temp;
      if (turned) {
        Typing.tellBoard();
      }
      Typing.tellWriting();
    }
  }

  // the code in the field tapped at [place]
  private static codeTapped(place: number): boolean {
    const client = Typing.client;
    const at = Typing.editing.codeInField() && client !== undefined ? Typing.editing.codeTap(place) : -1;
    if (at < 0 || client === undefined) {
      return false;
    }
    const units = Typing.shown.preedit.length + CHECK_READ;
    const sides = Typing.sides(client, units, units);
    if (!Typing.editing.codeTapped(place, `${sides.before ?? ''}${sides.after ?? ''}`)) {
      return false;
    }
    Typing.tapCode(at);
    return true;
  }

  private static codeOnStrip(): boolean {
    return Typing.editing.codeOnStrip(Typing.shown.syllableListed, Typing.shown.codeCursor);
  }

  // 编码行「输入框里」: the code as the field's preview text, where the field takes it
  private static placeCode(code: string): void {
    const client = Typing.client;
    const inField = Typing.settings.size.codeRow === 'InField';
    if (client === undefined || (!Typing.editing.codeInField() && !inField)) {
      return;
    }
    if (!Typing.editing.codeInField() && code.length === 0) {
      // one that was on the strip is over: the next is placed anew
      Typing.edit(() => Typing.editing.placeCode(inField, ''));
      return;
    }
    Typing.edit(() => {
      if (!Typing.editing.placed()) {
        Typing.editing.place(Typing.editing.placeWithoutCode(client.getTextIndexAtCursorSync()));
      }
    });
    let edits: FieldEdit[] = [];
    Typing.edit(() => edits = Typing.editing.placeCode(inField, code));
    for (const e of edits) {
      if (e.kind === 'preview-end') {
        Typing.endPreview(client);
        continue;
      }
      try {
        client.setPreviewTextSync(e.text, { start: -1, end: -1 });
      } catch (err) {
        hilog.warn(DOMAIN, TAG, 'preview: %{public}s', messageOf(err));
        Typing.editing.codeFellBack();
      }
    }
  }

  // finishing alone would leave the code in the field as text
  private static endPreview(client: Field): void {
    try {
      client.setPreviewTextSync('', { start: -1, end: -1 });
      client.finishTextPreviewSync();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'preview end: %{public}s', messageOf(e));
    }
  }

  /** Each punctuation key's mark as a key typed now commits it: none where keys type themselves. */
  static punctuation(): Record<string, string> {
    const engine = Typing.engine;
    if (Typing.plainField || Typing.english() || engine === undefined) {
      return {};
    }
    // read each time: 中英文标点 off has none, and a flip, an input method or a restored punctuation.conf changes them
    try {
      return engine.punctuationKeys();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'punctuation: %{public}s', messageOf(e));
      return {};
    }
  }

  private static english(): boolean {
    return Typing.methods.current() === ENGLISH;
  }

  /** 🌐: the next input method; false with no other. */
  static nextMethod(): boolean {
    const next = Typing.methods.switchQuick(Typing.nowMs(), Typing.settings.quickSwitch);
    Typing.switchMethod();
    return next;
  }

  /** 长按空格's 在当前输入法和第一个输入法之间切换: nothing with no other. */
  static switchFirst(): void {
    if (Typing.methods.switchFirst()) {
      Typing.switchMethod();
    }
  }

  /** 中英切换; with nothing to go to, that is said. */
  static switchLanguage(): void {
    const english = Typing.english();
    if (Typing.methods.switchLanguage()) {
      Typing.switchMethod();
    } else {
      Typing.tell(english ? '没有添加中文输入法，不能切换' : '没有添加英文，不能切换');
    }
  }

  /** A command's switch to the input method it names ('im_wubi'); one not in the user's list is said. */
  static switchNamed(command: string): void {
    const was = Typing.methods.current();
    const added = Typing.methods.switchNamed(command);
    if (added === true && Typing.methods.current() !== was) {
      Typing.switchMethod();
    } else if (added === false) {
      Typing.tell(`还没添加${commandName(command).replace('切到', '')}，在设置的「输入法」里添加`);
    }
  }

  /** Where 🌐 would go now: 选输入法 puts the finger there. */
  static quickTarget(): string | null {
    return Typing.methods.quickTarget(Typing.nowMs(), Typing.settings.quickSwitch);
  }

  // the time since boot: the wall clock set by the network between two presses would end their run
  private static nowMs(): number {
    return Clock.now();
  }

  /** Those the picker offers, the enabled ones by Android's names. */
  static enabledMethods(): string[] {
    return Typing.methods.enabled();
  }

  static chooseMethod(im: string): void {
    Typing.methods.choose(im);
    Typing.switchMethod();
  }

  // the user's own switch, said: the name is only on Space. The one a field opens with comes with the keyboard itself
  private static switchMethod(): void {
    const was = Typing.shown.im;
    Typing.useMethod();
    Typing.keepPrevious();
    if (Typing.shown.im !== was) {
      TouchGuide.announce(nameOf(Typing.shown.im));
    }
    Typing.tellOrder();
  }

  // dropsChinese's field in English; the next field back on the user's input method unless they switched there
  private static emailInEnglish(here: boolean): void {
    const before = Typing.beforeEmail;
    if (here && before !== undefined && Typing.english()) {
      return;
    }
    Typing.beforeEmail = undefined;
    let changed = false;
    if (before !== undefined && Typing.english() && before.im !== null) {
      Typing.methods.choose(before.im);
      Typing.methods.restorePrevious(before.previous);
      changed = true;
    }
    if (here && !Typing.english() && Typing.methods.enabled().includes(ENGLISH)) {
      Typing.beforeEmail = { im: Typing.methods.current(), previous: Typing.methods.previous() };
      Typing.methods.choose(ENGLISH);
      changed = true;
    }
    if (changed) {
      Typing.useMethod();
    }
  }

  private static keepPrevious(): void {
    const now = Typing.methods.previous() ?? '';
    if (Typing.previousMethod === undefined || now === Typing.previousMethod) {
      return;
    }
    Typing.previousMethod = now;
    Typing.store?.put(LAST_OTHER_METHOD, now).catch((e: Error) => hilog.error(DOMAIN, TAG, 'previous: %{public}s', e.message));
  }


  /** The gate tapped: the pack may have been imported in this very field; else the app opened on its home page. */
  static passGate(): void {
    Typing.session?.look();
    if (Typing.shown.gate === undefined && (Typing.plainField || Typing.opened() !== undefined)) {
      Typing.tellCaps();
      Typing.tellField(true);
      return;
    }
    Typing.openApp(HOME_PAGE);
  }

  /** The system's default input method, else another one that is on. */
  static switchAway(): void {
    try {
      const own = Typing.context?.applicationInfo.name;
      const others = [inputMethod.getDefaultInputMethod()].concat(inputMethod.getSetting().getInputMethodsSync(true))
        .filter((m: inputMethod.InputMethodProperty) => m.name !== own);
      if (others.length > 0) {
        inputMethod.switchInputMethod(others[0])
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'switch: %{public}s', e.message));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'switch: %{public}s', messageOf(e));
    }
  }

  /** The app opened on its 输入法 page. */
  static openMethods(): void {
    Typing.openApp(METHODS_PAGE);
  }

  /** A tap or a hold on the code row: the cursor before code point at. Not English's word, whose letters are the field's. */
  static codeCursorTo(at: number): void {
    const engine = Typing.plainField || Typing.wordInField() ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined && Typing.shown.preedit.length > 0) {
      Typing.run('', () => engine.moveCursor(at));
    }
  }

  /** A tap within the code: the cursor there, and its syllable listed alone. */
  static tapCode(at: number): void {
    const engine = Typing.plainField || Typing.wordInField() ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined && Typing.shown.preedit.length > 0) {
      Typing.run('', () => engine.tapCode(at));
    }
  }

  /** 联想's ×. */
  static dropPredictions(): void {
    if (Typing.endMarks()) {
      return;
    }
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined && Typing.shown.predicting) {
      Typing.run('', () => engine.dropPredictions());
    }
  }

  /** What is selected in the field, '' for nothing or where it is not to be read. */
  static selectedNow(): string {
    const client = Typing.client;
    return client === undefined || !Typing.selecting() ? '' : Typing.selectedText(client, Typing.cursor(client));
  }

  /** The [units] before the cursor, '' where they are not to be read or something is selected. */
  static textBefore(units: number): string {
    const client = Typing.client;
    return client === undefined || units <= 0 || Typing.selecting() ? '' : Typing.before(client, units) ?? '';
  }

  /** [text] in place of the [units] before the cursor, just read. */
  static putBefore(units: number, text: string): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.write(client, () => {
      Typing.editing.wrotePast(text, units);
      const edits: FieldEdit[] = [{ kind: 'delete', text: '', count: units, to: 0 }];
      if (text.length > 0) {
        edits.push({ kind: 'insert', text: text, count: 0, to: 0 });
      }
      return edits;
    }, true);
  }

  static hideKeyboard(): void {
    const hide = (): void => {
      Typing.leaving();
      Typing.controller?.hide().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'hide: %{public}s', e.message));
    };
    // after what is being read
    if (Typing.ink === undefined) {
      hide();
    } else {
      Typing.ink.key('other', hide);
    }
  }

  /** The keyboard is about to be put away: what is written goes in while the field still takes it. */
  static leaving(): void {
    Typing.endInput(Typing.writtenFor.leaves());
  }

  // as stored (board's ToolbarConfig)
  static toolbar(): string {
    return Typing.settings.toolbar;
  }

  static toolbarExpand(): boolean {
    return Typing.settings.toolbarExpand;
  }

  static toolbarEven(): boolean {
    return Typing.settings.toolbarEven;
  }

  // the harness's, in place of the system's
  static pageStarter: ((want: Want) => Promise<void>) | undefined = undefined;

  static openApp(page: string, more: Record<string, number | boolean | string> = {}): void {
    const context = Typing.context as InputMethodExtensionContext | undefined;
    if (context === undefined) {
      return;
    }
    const want: Want = {
      bundleName: context.applicationInfo.name, abilityName: 'EntryAbility',
      parameters: { 'page': page, 'clip': more['clip'], 'add': more['add'], 'scroll': more['scroll'], 'share': more['share'],
        'folder': more['folder'], 'phrase': more['phrase'], 'key': more['key'],
        'list': more['list'], 'layout': more['layout'] }
    };
    const started = Typing.pageStarter === undefined ? context.startAbility(want) : Typing.pageStarter(want);
    started.catch((e: BusinessError) => {
      hilog.error(DOMAIN, TAG, 'app: %{public}d %{public}s', e.code, e.message);
      // with the field gone the next would be told of it
      if (Typing.client !== undefined) {
        Typing.tell(PAGE_NOT_OPENED);
      }
    });
  }

  /** The engine whose language a talk asks: none in a password field. */
  static voiceEngine(): Engine | null {
    return Typing.passwordField ? null : Typing.engine ?? null;
  }

  /** The data group's directory, the voice pack's shelf; none until it is found. */
  static voiceRoot(): string | undefined {
    return Typing.store?.foundPath('.');
  }

  static voiceField(): VoiceField {
    const pattern = Typing.attribute?.inputPattern;
    return {
      search: Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_SEARCH,
      uri: pattern === inputMethodEngine.PATTERN_URI,
      email: pattern === inputMethodEngine.PATTERN_EMAIL,
      sends: Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_SEND,
      shortMessage: false,
      multiLine: Typing.multiLine(),
      package: Typing.attribute?.bundleName ?? ''
    };
  }

  private static voicePreviewed: boolean = false;
  private static voicePreviewAt: number = -1;
  private static voicePreviewText: string = '';
  private static voicePreviewPut: number = 0;
  private static voiceTalk: VoiceHooks | undefined = undefined;
  // 记住's read of the field, waiting for the key's end
  private static voiceAsking: number = -1;
  // the notice that asks, or says it was done, by its timer (saying)
  private static voiceNotice: number | undefined = undefined;
  // what the selection says of the preview, decided in Rust; made at the first talk
  private static voiceWatch: VoicePreviewWatch | undefined = undefined;

  /** 语音输入's settings, as last read at a field's start. */
  static voiceSettings(): Settings {
    return Typing.settings;
  }

  // not its Return key, which a chat box changes once it has text, a talk's preview too
  private static fieldIdentity(): string {
    const a = Typing.attribute;
    return a === undefined ? '' : `${a.bundleName}|${a.windowId}|${a.inputPattern}|${a.placeholder ?? ''}`;
  }

  /** A talk began in this field: told, while it is on, of the field starting again and of its preview taken. */
  static voiceBegan(hooks: VoiceHooks): void {
    hooks.field = Typing.fieldIdentity();
    Typing.voiceTalk = hooks;
    Typing.talk++;
    Typing.voiceSelected = false;
    Typing.voiceReturn = Typing.enterKeyType;
    Typing.voiceApart = false;
    Typing.aside = undefined;
    Typing.edit(() => Typing.engine?.voiceTalkBegan());
    Typing.voiceWatch = Typing.voiceWatch ?? new VoicePreviewWatch();
    Typing.voiceWatch.begin(hooks.field);
  }

  /** The field about to be let go: the keyboard's preview off it, what showed typed in its place when [types] (not
   *  when the talk went with the field), and nothing of the talk after. */
  static voiceLeave(types: boolean): void {
    const client = Typing.client;
    if (client !== undefined && Typing.voicePreviewed) {
      const text = Typing.voicePreviewText;
      const owns = Typing.voiceOwns();
      Typing.voicePreview(client, '');
      if (types && owns) {
        Typing.saidText(text);
      }
    }
    Typing.voiceTalk = undefined;
  }

  // a talk's text goes into the field it began in alone: a late turn never reaches the next field or app
  private static voiceOwns(): boolean {
    return Typing.voiceTalk !== undefined && !Typing.voiceApart && (Typing.voiceWatch?.owns(Typing.fieldIdentity()) ?? false);
  }

  /** What of the talk shows in the field as its preview. */
  static voiceShows(): string {
    return Typing.voicePreviewed ? Typing.voicePreviewText : '';
  }

  /** What of [text], which the field did not take, it has not either: its preview, [shown] last, stays as text where the
   *  field went first, and only a field that can be read says it does not. */
  static voiceRest(text: string, shown: string): string {
    const client = Typing.client;
    const now = client !== undefined && Typing.voiceOwns() ? Typing.before(client, shown.length) : null;
    return now === null || now.endsWith(shown) ? voiceRestOf(text, shown) : text;
  }

  static voiceEnded(): void {
    Typing.voiceTalk = undefined;
    Typing.edit(() => {
      Typing.voiceTold(Typing.engine?.voiceTalkEnded() ?? null);
    });
  }

  /** 改错后问要不要记住's field, as it is now: a number's, a phone's, a date's and a one-time code's ask as little as a
   *  password's, their keys going past the engine. */
  static voiceAskNow(): VoiceAskNow {
    return {
      on: Typing.settings.voiceAsk,
      sensitive: Typing.privateField() || !Typing.learns(),
      started: Typing.client !== undefined && !Typing.stopping
    };
  }

  private static voiceAsks(): boolean {
    const now = Typing.voiceAskNow();
    return now.on && !now.sensitive;
  }

  // a talk's [text], all of it in: the engine follows it from here, where the field asks
  private static voiceTold(text: string | null): void {
    const client = Typing.client;
    if (text === null || client === undefined || Typing.stopping) {
      return;
    }
    const before = Typing.voiceAsks() ? Typing.before(client, FIELD_READ) : null;
    Typing.edit(() => Typing.engine?.voiceTold(text, before, Typing.settings.voiceAskHinted, Typing.voiceAskNow()));
  }

  // [text] not of the talk's own went in: what the engine has to ask of it is asked once the key is done
  private static voiceAskPut(text: string): void {
    const engine = Typing.engine;
    if (engine === undefined) {
      return;
    }
    Typing.edit(() => {
      const window = engine.voiceAskPut(text, Typing.voiceAskNow());
      if (window !== null) {
        Clock.stop(Typing.voiceAsking);
        Typing.voiceAsking = Clock.later(() => Typing.askVoiceWord(window), ASK_READ_MS);
      }
    });
  }

  private static askVoiceWord(window: number): void {
    const client = Typing.client;
    const engine = Typing.engine;
    // not over a letter just typed: 记住 would drop it
    if (client === undefined || engine === undefined || !Typing.voiceAsks() || Typing.composing()) {
      return;
    }
    const before = Typing.before(client, FIELD_READ);
    const after = Typing.after(client, FIELD_READ * 2);
    Typing.edit(() => {
      const ask = engine.voiceAsks(window, before, after, Typing.settings.voiceAskHinted, Typing.voiceAskNow());
      if (ask === null) {
        return;
      }
      if (ask.hint) {
        Typing.settings.voiceAskHinted = true;
        Typing.leftOf(VOICE_ASK_HINTED, true);
        Typing.tell(ask.said, undefined, undefined, ONCE_MS);
        return;
      }
      Typing.settings.voiceAskShown++;
      Typing.leftOf(VOICE_ASK_SHOWN, Typing.settings.voiceAskShown);
      Typing.tell(ask.said, () => Typing.rememberVoiceWord(ask.id), ask.action);
      Typing.voiceNotice = Typing.saying;
    });
  }

  private static rememberVoiceWord(id: number): void {
    const engine = Typing.engine;
    if (engine === undefined || Typing.client === undefined) {
      return;
    }
    let done: VoiceRemembered | null = null;
    Typing.edit(() => {
      done = engine.voiceRemember(id);
    });
    const d = done as VoiceRemembered | null;
    if (d === null) {
      return;
    }
    Typing.run('', () => d.reply);
    if (!d.undo) {
      Typing.tell(d.said);
      return;
    }
    Typing.voiceTaken(1);
    Typing.tell(d.said, () => {
      Typing.voiceTaken(-1);
      Typing.edit(() => engine.voiceForget(id));
    });
    Typing.voiceNotice = Typing.saying;
  }

  private static voiceTaken(by: number): void {
    Typing.settings.voiceAskTaken = Math.max(0, Typing.settings.voiceAskTaken + by);
    Typing.leftOf(VOICE_ASK_TAKEN, Typing.settings.voiceAskTaken);
  }

  // input ended, or the field became one that does not ask: nothing of what voice typed is kept
  private static voiceAskReset(): void {
    Clock.stop(Typing.voiceAsking);
    Typing.voiceAsking = -1;
    // its word, over a password now
    if (Typing.voiceNotice === Typing.saying) {
      Typing.unsaid(true);
    }
    Typing.voiceNotice = undefined;
    Typing.edit(() => Typing.engine?.voiceAskReset());
  }

  // [started]: the field started again, which ends its preview; else its attributes changed
  private static voiceRestarted(started: boolean): void {
    const talk = Typing.voiceTalk;
    if (started) {
      Typing.voiceApart = Typing.voiceApart || Typing.enterKeyType !== Typing.voiceReturn;
      Typing.voiceSelected = false;
      const client = Typing.client;
      // the system turns to the next field some ms before it tells: what was put then is in this one
      if (client !== undefined && Typing.voicePreviewed && !Typing.voiceOwns() && Clock.now() - Typing.voicePreviewPut < STRAY_MS) {
        const text = Typing.voicePreviewText;
        Clock.later(() => Typing.takeStray(client, text), STRAY_READ_MS);
      }
      Typing.voicePreviewed = false;
      Typing.voicePreviewAt = -1;
    }
    if (talk !== undefined) {
      const said = Typing.voiceWatch?.restarted(Typing.fieldIdentity(), started) ?? [false, false];
      const same = said[0] && !Typing.voiceApart;
      const composes = same && !Typing.voiceSelected && !Typing.terminalField;
      if (!started) {
        // the field's own once no other started right after it
        Clock.later(() => {
          Typing.voiceReturn = talk === Typing.voiceTalk ? Typing.enterKeyType : Typing.voiceReturn;
        }, CHANGED_MS);
      }
      // changed alone, it may compose there though nothing does now (a chat box emptied as it sent)
      talk.restarted(same, started ? said[1] && Typing.voicePreviewed : composes, started);
    }
  }

  // only if it is there: an empty preview would replace what the field has selected
  private static takeStray(client: Field, text: string): void {
    if (client === Typing.client && (Typing.before(client, text.length) ?? '').endsWith(text)) {
      Typing.endPreview(client);
    }
  }

  // the selection's news of the preview, decided by Rust's PreviewWatch: the field read for whether it is empty
  private static voiceMoved(client: Field, begin: number, end: number, talk: VoiceHooks): void {
    // selected while nothing of the talk shows in the field: from here the layer alone does, and the end types over it
    if (!Typing.voicePreviewed) {
      Typing.tellSelected(begin !== end, talk);
    }
    const again = Typing.voiceWatch?.bounced(begin, end, Clock.now()) ?? [];
    if (again.length === 2) {
      Typing.edit(() => client.selectByRangeSync({ start: again[0], end: again[1] }));
    }
    if (again.length > 0) {
      return;
    }
    let empty = false;
    Typing.edit(() => {
      empty = client.getForwardSync(1).length === 0 && client.getBackwardSync(1).length === 0;
    });
    const taken = Typing.voiceWatch?.moved(begin, end, empty) ?? '';
    if (taken.length > 0) {
      Typing.voicePreview(client, '');
      const to = Typing.voiceWatch?.putBack(Clock.now()) ?? [];
      if (to.length === 2) {
        Typing.edit(() => client.selectByRangeSync({ start: to[0], end: to[1] }));
      }
      talk.taken(taken === 'gone');
      Typing.tellSelected(begin !== end, talk);
    }
  }

  private static tellSelected(selected: boolean, talk: VoiceHooks): void {
    if (selected || Typing.voiceSelected) {
      Typing.voiceSelected = selected;
      const same = Typing.voiceOwns();
      talk.restarted(same, same && !selected && !Typing.terminalField, false);
    }
  }

  /** A talk's text: [typed] goes in as typed, never paired as keys are (Android's voice text), then [composing] shows
   *  in the field's preview after it. False: the field took nothing of [typed]. */
  static voiceCompose(typed: string, composing: string): boolean {
    Typing.aside = undefined;
    const client = Typing.client;
    if (client === undefined || !Typing.voiceOwns()) {
      return false;
    }
    let wrote: Wrote = 'all';
    // over a selection just made, the talk not told of it yet: the preview would take its place
    const over = typed.length === 0 && !Typing.voicePreviewed && Typing.selecting();
    if (typed.length > 0) {
      const at = Typing.voicePreviewed ? Typing.voicePreviewAt : -1;
      // the preview's text would otherwise stay in the field beside what is typed in its place
      Typing.voicePreview(client, '');
      wrote = Typing.saidText(typed);
      Typing.voiceTyped(client, wrote === 'all' ? at : -1, typed.length);
      Typing.voiceWrote(client);
    }
    if (!over && !Typing.terminalField) {
      Typing.voicePreview(client, composing);
    }
    return wrote !== 'none';
  }

  // the keyboard's own preview comes off whatever the field became; only text waits on the field being the talk's.
  // False: the field took nothing of [text]
  static voiceCommit(text: string): boolean {
    Typing.aside = undefined;
    const client = Typing.client;
    if (client === undefined) {
      return false;
    }
    let wrote: Wrote = 'none';
    const at = Typing.voicePreviewed ? Typing.voicePreviewAt : -1;
    Typing.voicePreview(client, '');
    if (text.length > 0 && Typing.voiceOwns()) {
      wrote = Typing.saidText(text);
      Typing.voiceTyped(client, wrote === 'all' ? at : -1, text.length);
      Typing.voiceWrote(client);
    }
    return wrote !== 'none';
  }

  /** Where the field may yet take what it was just given of a talk. */
  static voiceAside(): Aside | undefined {
    return Typing.aside;
  }

  // what the field takes nothing of, the talk itself offers
  private static saidText(text: string): Wrote {
    Typing.aside = undefined;
    const engine = Typing.engine;
    let talk = 0;
    Typing.edit(() => {
      talk = engine?.voicePosting() ?? 0;
    });
    let wrote = Typing.text(text, '', false, false, Typing.talk);
    if (wrote === 'none' && !Typing.turnedAway(text)) {
      wrote = 'all';
    }
    Typing.edit(() => {
      Typing.voiceTold(engine?.voiceLanded(talk, wrote === 'all' ? text : null) ?? null);
    });
    return wrote;
  }

  // a talk's text typed in the place of the preview that was at [at] (-1: none, or the field did not take it all)
  private static voiceTyped(client: Field, at: number, len: number): void {
    Typing.edit(() => Typing.voiceWatch?.typed(at, len, client.getTextIndexAtCursorSync()));
  }

  // the cursor the keyboard's own write left, whose selection change comes back later
  private static voiceWrote(client: Field): void {
    Typing.edit(() => {
      const cursor = client.getTextIndexAtCursorSync();
      Typing.voiceWatch?.wrote(Typing.voicePreviewAt, Typing.voicePreviewed ? Typing.voicePreviewText.length : 0, cursor);
    });
  }

  private static voicePreview(client: Field, text: string): void {
    if (text.length === 0) {
      if (Typing.voicePreviewed) {
        Typing.voicePreviewed = false;
        Typing.endPreview(client);
        Typing.voiceWrote(client);
        Typing.voicePreviewAt = -1;
        Typing.voicePreviewText = '';
      }
      return;
    }
    Typing.edit(() => {
      if (!Typing.voicePreviewed) {
        const read = client.getTextIndexAtCursorSync();
        Typing.voicePreviewAt = Typing.voiceWatch?.startsAt(read) ?? read;
      }
      client.setPreviewTextSync(text, { start: -1, end: -1 });
      Typing.voicePreviewText = text;
      Typing.voicePreviewPut = Clock.now();
      Typing.voicePreviewed = true;
    });
    Typing.voiceWrote(client);
  }

  // the engine and the keyboard on the input method chosen; what was typed goes in as Return commits it
  private static useMethod(): void {
    // a number's field opens none till English is typed there
    if (Typing.engine === undefined && Typing.client !== undefined && Typing.asTypedField && !Typing.plainField) {
      Typing.opened();
    }
    // what is offered stays: an engine opened again comes here too, unasked
    const offered = Typing.offering;
    Typing.endMarks();
    Typing.unsaid(offered);
    let im = Typing.methods.current();
    const engine = Typing.engine;
    if (engine !== undefined) {
      let left: KeyReply | null = null;
      const name = im === PINYIN && Typing.nine ? NINE : im;
      let set = Typing.edit(() => {
        left = engine.setMethod(name, Typing.learns());
      });
      // its data does not open: the engine still types with the last one, and so does the keyboard
      if (!set) {
        // the one left failed and the switch is made: what was typed is lost but for what the field has
        set = engine.method() === name;
        if (set) {
          Typing.clear();
        }
      }
      if (set) {
        Typing.engineIm = im;
      } else {
        im = Typing.engineIm;
        Typing.methods.choose(im);
      }
      const reply = left as KeyReply | null;
      if (reply !== null) {
        Typing.run('', () => reply);
        Typing.tellField(false);
      }
    }
    Typing.tellOwnKeys();
    Typing.tellTable();
    Typing.tellWriting();
    if (im !== Typing.shown.im) {
      Typing.shown.im = im;
      if (Typing.asTypedField) {
        Typing.tellPlain();
        Typing.tellField(true);
      }
      Typing.tellBoard();
      Typing.tellCaps();
    }
    if (offered) {
      Typing.sayUnwritten();
    }
  }

  // where keys type themselves (a password's, a one-time code's) they are on English's keyboard, as Android's are
  private static tellBoard(): void {
    const letters = boardShown(Typing.shown.plain ? ENGLISH : Typing.shown.im, Typing.layouts.pinyinKeyboard,
      Typing.layouts.shuangpinKeyboard, Typing.layouts.englishKeyboard, Typing.layouts.tableKeyboard(Typing.shown.im), Typing.shown.scheme, Typing.passwordField);
    Typing.shown.letters = Typing.shown.quick ? quickInputLetters(letters) : letters;
    PANEL_ROOM.coded(Typing.shown.letters);
    // its session, marks and names go by the keyboard
    Typing.tellTable();
  }

  static nineSpells(): boolean {
    return nineSpells(Typing.settings.ninePredicts, optionIn(Typing.settings.options, ENGLISH_SUGGEST) === 'True',
      Typing.passwordField, Typing.shown.plain || Typing.addressField || Typing.terminalField);
  }

  static multiTapMs(): number {
    return Number(MULTI_TAPS.find((m: string[]) => m[0] === Typing.settings.multiTap)?.[2] ?? '0');
  }

  /** Pinyin by the nine keys or by letters. */
  static setNine(on: boolean): void {
    if (on === Typing.nine) {
      return;
    }
    Typing.nine = on;
    Typing.useMethod();
  }

  /** Long-press Return's 换行 and the clipboard's ⏎, as Rust's newlineBy: a chat's line break, never its send. */
  static newline(): void {
    const by = newlineBy(Typing.attribute?.inputPattern ?? -1, Typing.multiLine(),
      Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_SEND, Typing.terminalField);
    if (by === 'text') {
      // the first candidate in first: Typing.text's
      Typing.text('\n');
      return;
    }
    // a line broken, not Return tapped: the engine's Return would put the letters in as typed
    if (by === 'key' && Typing.composing()) {
      Typing.commitFirst();
    }
    Typing.breaksLine = by === 'key';
    Typing.key('enter');
    Typing.breaksLine = false;
  }

  /** The 换行 command: a line break as text, never Return's key, which a page may send on however it says Return is
   *  a new line. ArkWeb drops a '\n' put in alone but takes one as a preview finished, as every field with previews does. */
  static newLine(): void {
    if (newlineBy(Typing.attribute?.inputPattern ?? -1, Typing.multiLine(),
      Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_SEND, Typing.terminalField) === 'return') {
      Typing.tell('这个框不能换行');
      return;
    }
    Typing.breaksByPreview = Typing.attribute?.isTextPreviewSupported ?? false;
    Typing.text('\n');
    Typing.breaksByPreview = false;
  }

  /** 删除前一个词, as ⌫'s swipe over it, for 恢复 to put back; what is typed goes alone, a selection and a password as ⌫. */
  static deleteWord(): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    // English's word is the field's, for 恢复 to put back
    if (Typing.composing() && !Typing.wordInField()) {
      Typing.drop();
      return;
    }
    const sides: FieldSides = Typing.selecting() ? { before: null, after: null } :
      Typing.sides(client, RUN_READ, RUN_READ_AFTER);
    // an app that tells no text may say '' past its start, as Android's
    if (Typing.terminalField || sides.before === null || sides.before === '' && (Typing.cursor(client) ?? 0) > 0) {
      Typing.key('backspace');
      return;
    }
    const word = sides.before.slice(-WORD_READ);
    const units = Typing.engine?.wordBefore(word) ?? plainWordBefore(word);
    if (units > 0) {
      Typing.hush();
      // the engine forgets what it put in, maybe deleted with it
      Typing.clear();
      Typing.write(client, () => Typing.editing.deleteWord(units, sides.before, sides.after));
    }
  }

  /** SpaceCursor's field: one whose Return is a new line. */
  static multiLine(): boolean {
    return Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED ||
      Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_NEWLINE;
  }

  /** The space's slide: steps characters right (left negative), or lines down; in pinyin the cursor in what is typed. */
  static moveCursor(lines: boolean, steps: number): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    // a pair's step and a word owed go in first, where the cursor still is
    Typing.stepIn(true);
    if (!beforeMove(Typing.gestures(client))) {
      for (let i = lines ? 0 : Math.abs(steps); i > 0; i--) {
        Typing.key(steps < 0 ? 'left' : 'right', '');
      }
      return;
    }
    Typing.hush();
    const way = lines ? (steps < 0 ? inputMethodEngine.CURSOR_UP : inputMethodEngine.CURSOR_DOWN) :
      (steps < 0 ? inputMethodEngine.CURSOR_LEFT : inputMethodEngine.CURSOR_RIGHT);
    Typing.edit(() => {
      Typing.editing.sliding(steps);
      for (let i = Math.abs(steps); i > 0; i--) {
        Typing.did('');
        client.moveCursorSync(way);
      }
    });
  }

  static beginSelect(): void {
    const client = Typing.client;
    if (client !== undefined) {
      Typing.stepIn(true);
      const at = Typing.cursor(client);
      const selected = Typing.selectedText(client, at);
      const sides = Typing.sides(client, RUN_READ, RUN_READ_AFTER);
      Typing.edit(() => Typing.editing.beginSelect(at, sides.before, selected, sides.after));
    }
  }

  /** Backspace swiped across: the selection grows left (steps negative) or shrinks. */
  static select(steps: number): void {
    const client = Typing.client;
    if (client !== undefined) {
      Typing.hush();
      Typing.write(client, () => Typing.editing.select(steps));
    }
  }

  static deleteSelected(): void {
    const client = Typing.client;
    if (client !== undefined) {
      // the engine forgets what it put in, maybe deleted with it
      Typing.clear();
      const read = Typing.swipeRead(client, RUN_READ);
      Typing.write(client, () => Typing.editing.deleteSelected(read.before, read.cursor));
      Typing.sayRefused();
      Typing.checkLater();
    }
  }

  // a swipe lifted before the field told its selection: told now, or the wait is over
  private static checkSwipe(): void {
    const client = Typing.client;
    if (client !== undefined && Typing.editing.swipeUnchecked() >= 0) {
      const read = Typing.swipeRead(client, RUN_READ);
      Typing.write(client, () => Typing.editing.checkSwipe(read.before, read.cursor));
      Typing.sayRefused();
      Typing.checkLater();
    }
  }

  private static checkLater(): void {
    const wait = Typing.editing.swipeUnchecked();
    if (wait >= 0) {
      Clock.later(() => Typing.checkSwipe(), wait);
    }
  }

  // asked only where the field has not told what the swipe selected; as much as was read when it began, to compare
  private static swipeRead(client: Field, units: number): FieldRead {
    return Typing.editing.swipeTold() ? { before: null, cursor: null } :
      { before: Typing.sides(client, units, 1).before, cursor: Typing.cursor(client) };
  }

  private static sayRefused(): void {
    if (Typing.editing.refused()) {
      Typing.say('这个页面不能滑动选字', 0);
    }
  }

  /** 滑选 reached. */
  static beginSwipeSelect(): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.hush();
    Typing.stepIn(true);
    beforeCommand(Typing.gestures(client));
    Typing.edit(() => Typing.editing.reachSwipeSelect());
    Typing.beginWaiting(client);
  }

  // what was typed just before may not be in the field yet; at a step, read again only where the cursor moved or a
  // while went by: a slow app is made slower by each read, and a selection read is selected again
  private static beginWaiting(client: Field, step: boolean = false): void {
    if (Typing.editing.swipeWaits()) {
      const at = Typing.cursor(client);
      const now = Clock.now();
      if (step && at === Typing.waited.at && now - Typing.waited.time < WAIT_READ_MS) {
        return;
      }
      Typing.waited = { at: at, time: now };
      const selected = Typing.selectedText(client, at);
      const sides = Typing.sides(client, SELECT_READ, SELECT_READ);
      Typing.write(client, () => Typing.editing.beginSwipeSelect(at, sides.before, selected, sides.after));
      Typing.checkLater();
      Typing.swipeSelectLines(Typing.editing.waitedLines());
    }
  }

  /** Its free end steps characters right (left negative). */
  static swipeSelect(steps: number): void {
    const client = Typing.client;
    if (client !== undefined) {
      Typing.write(client, () => Typing.editing.swipeSelect(steps));
      Typing.beginWaiting(client, true);
    }
  }

  /** Lines down (up negative), 滑选's or ⌫'s swipe's: the cursor moves alone, and what it passed is selected. */
  static swipeSelectLines(lines: number): void {
    if (Typing.editing.waitLines(lines)) {
      return;
    }
    const client = Typing.client;
    for (let i = Math.abs(lines); i > 0 && client !== undefined; i--) {
      let from: FieldEdit[] | null = null;
      if (!Typing.edit(() => {
        from = Typing.editing.lineFrom(lines > 0);
      }) || from === null || Typing.write(client, () => from ?? []) !== 'all') {
        return;
      }
      // an app held up still has the cursor at the selection's end, which is no line's
      const head: FieldEdit | undefined = (from as FieldEdit[]).pop();
      if (head !== undefined && Typing.cursor(client) !== head.to) {
        Typing.write(client, () => Typing.editing.lineTo(null, null, null));
        return;
      }
      Typing.edit(() => client.moveCursorSync(lines < 0 ? inputMethodEngine.CURSOR_UP : inputMethodEngine.CURSOR_DOWN));
      const at = Typing.cursor(client);
      const sides = Typing.sides(client, SELECT_READ, SELECT_READ);
      Typing.write(client, () => Typing.editing.lineTo(at, sides.before, sides.after));
    }
  }

  static endSwipeSelect(): void {
    const client = Typing.client;
    if (client !== undefined) {
      Typing.beginWaiting(client);
      const read = Typing.swipeRead(client, SELECT_READ);
      Typing.edit(() => Typing.editing.endSwipeSelect(read.before, read.cursor));
      Typing.sayRefused();
      Typing.checkLater();
    }
  }

  static keySettings(): Settings {
    return Typing.settings;
  }

  /** 滑行输入 is on and what is typed reads one. */
  static glides(): boolean {
    return Typing.settings.glide && !Typing.plainField && !Typing.addressField && Typing.engine !== undefined &&
      Typing.engine.glides();
  }

  /** What 展开候选's bar filters by (filterBar's 0 none, 2 strokes or tones, 3 tones alone). */
  static filterBar(): number {
    return filterBar(Typing.engineIm);
  }

  /** A word typed that strokes narrow (not English's): else a stroke command is nothing. */
  static filtersByStrokes(): boolean {
    return Typing.composing() && (Typing.engine?.filtersByStrokes() ?? false);
  }

  /**
   * 筛选灵敏度 as stored where strokes may be drawn in this field and input method (StrokeDraws.keys);
   * whether something is typed is the touches' TypingClock's. Undefined where none is drawn.
   */
  static strokeLift(): string | undefined {
    const s = Typing.settings;
    const on = s.drawing === DRAWS_STROKES && !Typing.passwordField &&
      (Typing.engine?.filtersByStrokes() ?? false);
    return on ? s.strokeLift : undefined;
  }

  /** The same for a line on 展开候选's page, drawn in 笔画 too, whose keys take none. */
  static zoneLift(): string | undefined {
    return Typing.settings.drawing === DRAWS_STROKES ? Typing.settings.strokeLift : undefined;
  }

  static glide(path: number[], centres: number[], shift: string): void {
    const engine = Typing.engine;
    if (Typing.client === undefined || engine === undefined) {
      return;
    }
    Typing.hush();
    const read = beforeGlide(Typing.gestures(Typing.client));
    try {
      const reply = engine.glide(path, centres, shift === 'once', shift === 'lock', Typing.learns());
      if (reply !== null) {
        Typing.run('', () => reply, '', read);
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine: %{private}s', messageOf(e));
      Typing.clear();
    }
  }

  /**
   * 复制 or 剪切: the app's own of a selection, a copy letting go of it, its end where the cursor is, so that what is
   * typed next does not replace it. With nothing selected the whole field, an empty one said; not for the edit panel,
   * which says all itself (![says]). Nothing in a password's: not every app refuses.
   */
  static takeOut(cut: boolean, says: boolean = true): void {
    const client = Typing.client;
    if (client === undefined || Typing.passwordField) {
      return;
    }
    if (Typing.terminalField) {
      Typing.tell(CANNOT_SELECT);
      return;
    }
    Typing.hush();
    Typing.stepIn(true);
    beforeCommand(Typing.gestures(client));
    Typing.edit(() => {
      Typing.editing.stopSwipes();
      Typing.pastChanged();
    });
    Typing.takeAll(client, cut, says, Typing.changes, TAKE_TRIES);
  }

  // all in one turn, nothing selected and nothing on its way: whatever comes next finds the field as it was, or cut and
  // on the pasteboard. Only a field that has not told what was just typed is asked again, till something else is written
  private static takeAll(client: Field, cut: boolean, says: boolean, changes: number, tries: number): void {
    const cursor = Typing.cursor(client);
    let taken: FieldTaken = { kind: Typing.editing.takes(Typing.before(client, TAKE_NEAR), cursor), text: '' };
    let sides: FieldSides = { before: null, after: null };
    if (taken.kind === 'read') {
      sides = Typing.sides(client, TAKE_READ, TAKE_READ);
      taken = Typing.editing.takeOut(sides.before, sides.after, cursor, TAKE_READ);
    }
    if (taken.kind === 'selected') {
      Typing.takeSelected(client, cut, says);
    } else if (!says) {
      return;
    } else if (taken.kind === 'empty') {
      Typing.tell(cut ? '没有内容可以剪切' : '没有内容可以复制');
    } else if (taken.kind === 'wait' && tries > 0) {
      Clock.later(() => {
        if (client !== Typing.client || Typing.hidAt !== undefined) {
          return;
        }
        if (changes === Typing.changes) {
          Typing.takeAll(client, cut, says, changes, tries - 1);
        } else {
          Typing.tell(cut ? NOT_CUT : NOT_COPIED);
        }
      }, TAKE_AGAIN_MS);
    } else if (taken.kind !== 'all' || !putOn(Typing.board, taken.text)) {
      Typing.tell(cut ? NOT_CUT : NOT_COPIED);
    } else if (cut) {
      Typing.write(client, () => Typing.editing.cutAll(sides.before ?? '', sides.after ?? ''));
    } else {
      Typing.tell('已复制');
    }
  }

  static board: Board = SYSTEM_BOARD;

  private static takeSelected(client: Field, cut: boolean, says: boolean): void {
    const copied = Typing.editing.selected();
    client.sendExtendAction(cut ? inputMethodEngine.ExtendAction.CUT : inputMethodEngine.ExtendAction.COPY).then(() => {
      if (client !== Typing.client || cut) {
        return;
      }
      if (says) {
        Typing.tell('已复制');
      }
      const now = Typing.editing.selected();
      // ArkUI's own fields let go of it themselves; a web page takes no selectByRange and keeps it
      if (copied !== null && now !== null && now[0] === copied[0] && now[1] === copied[1]) {
        Typing.collapseSelection();
      }
    }).catch((e: Object) => hilog.warn(DOMAIN, TAG, 'edit: %{public}s', messageOf(e)));
  }

  /** A KeyCommand of a swipe or the editing menu. */
  static command(name: string): void {
    const client = Typing.client;
    if (name === 'copy' || name === 'cut') {
      Typing.takeOut(name === 'cut');
      return;
    }
    if (name === 'clear' || name === 'restore') {
      name === 'clear' ? Typing.clearField() : Typing.restore();
      return;
    }
    const edge = FIELD_EDGES.get(name);
    if (edge !== undefined) {
      Typing.fieldEdge(edge[0], edge[1]);
      return;
    }
    const action = EXTEND.get(name);
    if (client === undefined || action === undefined) {
      return;
    }
    if (Typing.terminalField) {
      name === 'paste' ? Typing.pasteInTerminal(client, action) : Typing.tell(CANNOT_SELECT);
      return;
    }
    Typing.hush();
    Typing.stepIn(true);
    beforeCommand(Typing.gestures(client));
    Typing.edit(() => {
      Typing.editing.stopSwipes();
      Typing.pastChanged();
    });
    client.sendExtendAction(action).catch((e: Object) => hilog.warn(DOMAIN, TAG, 'edit: %{public}s', messageOf(e)));
    if (name === 'paste') {
      Typing.askPasted(client);
      // what goes into a password is not kept, so it is not read either
      if (Typing.passwordField) {
        return;
      }
      Typing.pastedText().then((text: string | undefined) => {
        if (text !== undefined && Typing.client === client) {
          Typing.wentIn(text);
        }
      }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'pasted: %{public}s', e.message));
    }
  }

  // typed in as Android's, which has no paste to ask of a terminal; a clip that may not be read is the app's own to paste
  private static pasteInTerminal(client: Field, action: inputMethodEngine.ExtendAction): void {
    Typing.pastedText().then((text: string | undefined) => {
      if (Typing.client !== client) {
        return;
      }
      if (text === undefined || text.length === 0) {
        client.sendExtendAction(action).catch((e: Object) => hilog.warn(DOMAIN, TAG, 'edit: %{public}s', messageOf(e)));
      } else if (!Typing.runsLines(text)) {
        Typing.text(text, '', false);
      }
    }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'pasted: %{public}s', e.message));
  }

  /** Whether [text], a clip's, stays out, which is said: a terminal runs each line it is sent. */
  static runsLines(text: string): boolean {
    const runs = Typing.terminalField && /[\n\r]/.test(text);
    if (runs) {
      Typing.tell(LINES_IN_TERMINAL);
    }
    return runs;
  }

  // as Android's Ctrl(+Shift)+Home/End; selecting, from a selection's far end (board's edit_plan::collapse_at)
  private static fieldEdge(toStart: boolean, select: boolean): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    if (select && Typing.terminalField) {
      Typing.tell(CANNOT_SELECT);
      return;
    }
    Typing.hush();
    Typing.stepIn(true);
    beforeCommand(Typing.gestures(client));
    Typing.edit(() => {
      Typing.editing.stopSwipes();
      Typing.pastChanged();
    });
    const edge = toStart ? 0 : FAR;
    let from = edge;
    if (select) {
      const at = Typing.editing.selected();
      const cursor = Typing.cursor(client);
      from = at !== null && at[0] !== at[1] ? (toStart ? Math.max(at[0], at[1]) : Math.min(at[0], at[1])) :
        cursor ?? edge;
    }
    Typing.edit(() => client.selectByRangeSync({ start: Math.min(from, edge), end: Math.max(from, edge) }));
  }

  // read off the field, however its digits got there; not in a password field
  private static offerSum(client: Field, at: number): void {
    if (Typing.passwordField) {
      return;
    }
    let offered: boolean = false;
    Typing.edit(() => {
      const before = client.getForwardSync(SUM_READ);
      offered = BAR_FOLD.offerSum(before, null, at) !== null;
      if (!offered) {
        return;
      }
      // what follows may go on with the sum (10*2|5): read only where there is one, each read being a call to the app
      offered = BAR_FOLD.offerSum(before, client.getBackwardSync(1), at) !== null;
      if (!offered) {
        BAR_FOLD.dropSum();
      }
    });
    if (offered) {
      Typing.endMarks();
      SUMS.turns++;
    }
  }

  /** The bar's sum tapped: its result over the whole sum ([replaces], 「6」), or after it (「3+3=6」). */
  static takeSum(replaces: boolean): void {
    const client = Typing.client;
    const length = BAR_FOLD.sumLength();
    let before: string | null = null;
    if (client !== undefined && length > 0) {
      Typing.edit(() => {
        before = client.getForwardSync(length);
      });
    }
    const taken = BAR_FOLD.takeSum(before, replaces);
    SUMS.turns++;
    if (taken !== null) {
      Typing.text(taken.text, taken.replacing);
    }
  }

  // a field may take a paste from the system's PasteButton only, and says nothing: asked, as a slow app or a page that
  // tells no change looks the same
  private static askPasted(client: Field): void {
    const heard = Typing.heard;
    Clock.later(() => {
      if (Typing.client === client && Typing.heard === heard && Typing.clipHas()) {
        Typing.tell('没贴上？用剪贴板面板里的「粘贴」按钮', () => Typing.openClipboard(), '打开');
      }
    }, PASTE_HEARD_MS);
  }

  // unread, it may well have something
  private static clipHas(): boolean {
    try {
      return pasteboard.getSystemPasteboard().hasDataSync();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'clip: %{public}s', messageOf(e as Object));
      return true;
    }
  }

  static drop(): void {
    const client = Typing.client;
    if (client === undefined) {
      Typing.clear();
    } else {
      dropTyped(Typing.gestures(client));
    }
  }

  private static gestures(client: Field): GestureDoors {
    return {
      english: () => Typing.wordInField(),
      composing: () => Typing.composing(),
      read: () => Typing.read(client),
      sure: (r: FieldRead) => Typing.editing.sure(r.before, r.cursor),
      commitFirst: () => Typing.commitFirst(),
      takeWord: (r: FieldRead) => {
        Typing.write(client, () => Typing.editing.reply('', 0, '', '', r.before, r.cursor));
      },
      clear: () => Typing.clear(),
      forget: () => Typing.forget()
    };
  }

  /** 清除: what is typed, else the field's text (Android's EditPlan.clear). */
  private static clearField(): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.hush();
    const engine = Typing.shownBy();
    if (engine !== undefined && Typing.composing()) {
      const word = Typing.wordInField() ? Typing.shown.preedit : '';
      const sides = Typing.sides(client, CLEAR_READ, CLEAR_READ);
      let again = false;
      if (Typing.run('', () => {
        const cleared = engine.clearTyped(Typing.learns());
        again = cleared.again;
        return cleared.reply;
      })) {
        // not read again: the field may still give the word
        const before = sides.before === null || !sides.before.endsWith(word) ? null :
          sides.before.substring(0, sides.before.length - word.length);
        Typing.sayCleared(Typing.editing.typedCleared(before, sides.after, again));
      }
      return;
    }
    Typing.clear();
    let kept = false;
    let gone = false;
    const selected = Typing.selectedText(client, Typing.cursor(client));
    const sides = Typing.sides(client, CLEAR_READ, CLEAR_READ);
    Typing.write(client, () => {
      const cleared = Typing.passwordField ? Typing.editing.clearUnread() :
        Typing.editing.clear(sides.before, selected, sides.after);
      kept = cleared.kept;
      gone = cleared.edits.length > 0;
      return cleared.edits;
    });
    if (gone) {
      Typing.sayCleared(kept);
    }
  }

  private static sayCleared(kept: boolean): void {
    Typing.say(CLEARED, kept ? RESTORES : 0);
  }

  // IME Kit gives no selected text: the cursor put at the selection's end has it before it, then it is selected again
  // nothing is selected anew where the cursor is at neither end: the user moved it, not told yet
  private static selectedText(client: Field, cursor: number | null): string {
    const at = Typing.passwordField ? null : Typing.editing.selected();
    let text = '';
    if (at !== null && cursor !== null && at.includes(cursor)) {
      Typing.edit(() => {
        client.selectByRangeSync({ start: at[1], end: at[1] });
        const before = client.getForwardSync(CLEAR_READ);
        // an app held up answers from before it
        if (client.getTextIndexAtCursorSync() === at[1] && before.length === at[1]) {
          text = before.substring(at[0]);
        }
      });
      Typing.edit(() => client.selectByRangeSync({ start: at[0], end: at[1] }));
    }
    return text;
  }

  private static sides(client: Field, before: number, after: number): FieldSides {
    const sides: FieldSides = { before: null, after: null };
    if (!Typing.closedField) {
      Typing.edit(() => {
        sides.before = client.getForwardSync(before);
      });
      Typing.edit(() => {
        sides.after = client.getBackwardSync(after);
      });
    }
    return sides;
  }

  /** 恢复: the last clear or run of deletions put back, while the field is as it left it. */
  private static restore(): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.hush();
    const sides = Typing.sides(client, CLEAR_READ, CLEAR_READ);
    let retype = false;
    let nothing = false;
    Typing.write(client, () => {
      const back = Typing.editing.restore(sides.before, sides.after, Typing.composing());
      retype = back.retype;
      nothing = back.nothing;
      if (back.edits.length > 0) {
        Typing.clear();
      }
      return back.edits;
    });
    const engine = Typing.passwordField ? undefined : Typing.engine;
    if (retype && engine !== undefined) {
      Typing.edit(() => {
        const reply = engine.retype(Typing.learns());
        if (reply === null) {
          nothing = true;
        } else {
          Typing.run('', () => reply);
        }
      });
    }
    if (nothing) {
      Typing.say(NOTHING_TO_RESTORE, 0);
    }
  }

  /** What is typed put in as its first candidate, in an address's field as its letters. */
  static commitFirst(): void {
    const engine = Typing.shownBy();
    if (engine !== undefined && !Typing.leaveAsTyped(engine, Typing.learns())) {
      Typing.run('', () => engine.commitFirst(Typing.learns()));
    }
  }

  /** 单词提示 on: English suggests words and corrections, off its keys go in as typed. */
  static wordHintOn(): boolean {
    return optionIn(Typing.settings.options, ENGLISH_SUGGEST) === 'True';
  }

  /** 文本编辑's arrows: the cursor moved, or the selection stretched while [select]ing. */
  static editArrow(way: number, select: boolean): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.hush();
    Typing.stepIn(true);
    beforeCommand(Typing.gestures(client));
    Typing.edit(() => {
      Typing.editing.stopSwipes();
      Typing.pastChanged();
    });
    Typing.edit(() => select ? client.selectByMovementSync({ direction: way }) : client.moveCursorSync(way));
  }

  /** Whether the field has text selected, as last told. */
  static selecting(): boolean {
    const at = Typing.editing.selected();
    return at !== null && at[0] !== at[1];
  }

  /** The selection given up, the cursor at its end. */
  static collapseSelection(): void {
    const client = Typing.client;
    const at = Typing.editing.selected();
    if (client !== undefined && at !== null) {
      const end = Math.max(at[0], at[1]);
      Typing.edit(() => client.selectByRangeSync({ start: end, end: end }));
    }
  }

  // a setting the bar flips, written as the settings page writes it and given to the engine at once
  private static flip(key: string, value: string | boolean, said: string, done: () => void): void {
    const store = Typing.store;
    if (store === undefined) {
      return;
    }
    store.put(key, value).then(() => {
      Typing.readSettings();
      // 用我的输入习惯 off: the engine forgets what was said as it is told, the last question and its timer go here
      if (!Typing.voiceAsks()) {
        Typing.voiceAskReset();
      }
      Typing.settler?.settle(Typing.mailbox);
      Typing.tell(said);
      done();
    }).catch((e: Object) => hilog.error(DOMAIN, TAG, 'flip %{public}s: %{public}s', key, messageOf(e)));
  }

  /** The bar arranged by a long press on a button: stored as the settings page stores it, said with its undo. */
  static putToolbar(stored: string, said: string | undefined, undo: (() => void) | undefined, done: () => void): void {
    const store = Typing.store;
    // the door's answers are typed by a hand-written file: anything but a string would replace the user's bar
    if (store === undefined || typeof stored !== 'string') {
      return;
    }
    store.put(TOOLBAR_BUTTONS, stored).then(() => {
      Typing.readSettings();
      if (said !== undefined) {
        Typing.tell(said, undo);
      }
      done();
    }).catch((e: Object) => hilog.error(DOMAIN, TAG, 'toolbar: %{public}s', messageOf(e)));
  }

  /** The bar's 单词提示: what is typed goes in as typed first, as the engine's sessions are made anew. */
  static flipWordHint(done: () => void): void {
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    const on = !Typing.wordHintOn();
    Typing.flip(storedAs(ENGLISH_SUGGEST), on ? 'True' : 'False', on ? '单词提示：开' : '单词提示：关（逐个字母上屏）', done);
  }

  /** The 候选词注音 command's: off, the style kept, or back on in it. */
  static flipCandidateReading(): void {
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    const now = optionIn(Typing.settings.options, CANDIDATE_READING);
    const to = readingFlipped(now, Typing.settings.readingLast);
    if (to === 'Off') {
      Typing.store?.put(READING_LAST, now).catch((e: Object) => hilog.error(DOMAIN, TAG, 'reading: %{public}s', messageOf(e)));
    }
    Typing.flip(storedAs(CANDIDATE_READING), to, `候选词注音：${READING_SAID.get(to) ?? '关'}`, () => {});
  }

  /** The letter that opens 拆字 here ('u', 'U'), null where nothing does, as in a number's or a password's field: its keys type themselves. */
  static chaiziPick(): string | null {
    return Typing.plainField ? null :
      chaiziPick(Typing.shown.im, Typing.shown.letters, optionIn(Typing.settings.options, CHAIZI) !== 'False');
  }

  /** 按键音 (sound) or 振动 lit on the bar as the keys have it: 跟随系统 by the system's switch. */
  static feedbackOn(sound: boolean): boolean {
    return feedbackOn(sound ? Typing.settings.sound : Typing.settings.haptic, KeyFeedback.systemOn(sound));
  }

  /** The bar's 按键音 or 振动: the settings page's own, flipped from what the keys do now, and said. */
  static flipFeedback(sound: boolean, done: () => void): void {
    const next = feedbackFlipped(sound ? Typing.settings.sound : Typing.settings.haptic, KeyFeedback.systemOn(sound));
    const said = `${sound ? '按键音' : '振动'}：${next === 'Disabled' ? '关' : '开'}`;
    Typing.flip(sound ? SOUND : HAPTIC, next, said, done);
  }

  /** ⋯'s 不用我的输入习惯 and back: nothing on the bar shows which, so it is said. */
  static flipHabits(done: () => void): void {
    const on = !Typing.settings.useHabits;
    Typing.flip(USE_HABITS, on, on ? '已恢复用我的输入习惯' : '已不用我的输入习惯，在 ⋯ 里恢复', done);
  }

  // the panels' 最近 from [from] (epoch ms) on
  private static clearPicked(from: number): void {
    if (Typing.context !== undefined) {
      SymbolStore.clear(prefsOf(Typing.context), from);
    }
  }

  /** 清掉最近 ([span] TenMinutes, Hour or Today), said as Android's learning_cleared and its kin. */
  static clearRecent(span: string): void {
    // none yet in a plain field, or since the app borrowed the learning: opened as 快速输入 opens it
    const engine = Typing.client === undefined ? Typing.engine : Typing.opened();
    if (engine === undefined) {
      Typing.tell(noEngineSaid(Typing.session?.unreadable() === true, Typing.shown.status));
      return;
    }
    // the sessions are made anew: what is half typed goes in first, not learned
    if (Typing.composing() && !Typing.leaveAsTyped(engine, false)) {
      Typing.run('', () => engine.commitFirst(false));
    }
    Typing.clear();
    Typing.tellField(false);
    try {
      const cleared = engine.clearRecent(span);
      // the pack read, so the phone is unlocked: the app has the learning
      Typing.tell(cleared !== null ? cleared.said : 'App 正在用词库，过一会儿再试');
      if (cleared !== null) {
        Typing.clearPicked(Math.max(0, cleared.fromMinute * 60000));
        dropUndoAtKeyboard(Typing.store?.foundPath('') ?? '').then((kept: boolean) => {
          if (kept) {
            Typing.tell('上次恢复留下的旧文件里可能还有清掉的内容，可以在「备份与恢复」里删除');
          }
        }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'a restore\'s snapshot not dropped: %{public}s', e.message));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'clear recent: %{public}s', messageOf(e));
      Typing.tell('没清掉，再试一次');
    }
  }

  /** English's, but what 快速输入 or Unicode input looks up. */
  static wordInField(): boolean {
    return Typing.english() && !Typing.shown.quick && Typing.shown.aux.length === 0;
  }

  /** 重输: what is typed dropped. */
  static retype(): void {
    Typing.clear();
  }

  /** Whether the engine has something typed (the nine keys' 1 and 0 then go into it). */
  static composing(): boolean {
    return Typing.shown.preedit.length > 0;
  }

  // what a key does in the field by itself: without the engine, in a plain field, or the engine left it. read the field
  // as read since the last write
  private static plain(name: string, read?: FieldRead): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    if (name === 'enter') {
      Typing.stepIn(true);
      const type = Typing.breaksLine ? Typing.enterKeyType : Typing.sendsBy ?? Typing.enterKeyType;
      // a new-line field gets its action, since ArkWeb drops an inserted '\n'
      Typing.write(client, () => Typing.editing.enter(type === inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED ? null : type), true);
      return;
    }
    if (name !== 'space' && name !== 'backspace' && !oneCharacter(name)) {
      return;
    }
    if (name === 'backspace') {
      const open = Typing.editing.quoteOpen();
      Typing.write(client, () => {
        const first = !Typing.passwordField && Typing.editing.deletingReads();
        const sides: FieldSides = first ? Typing.sides(client, RUN_READ, RUN_READ_AFTER) : { before: null, after: null };
        const field = Typing.asked(client, Typing.editing.eraseAsks(Typing.pairing()), read);
        Typing.editing.deleting(sides.before, sides.after);
        return Typing.editing.erase(Typing.pairing(), field.before, field.cursor, field.after);
      });
      Typing.quoteFell(open && !Typing.editing.quoteOpen());
    } else {
      const text = name === 'space' ? ' ' : name;
      if (Typing.typeText(client, text) !== 'none') {
        Typing.wentIn(text);
      }
    }
  }

  // told to 重复上屏; [hidden]: a clip shown as dots
  private static wentIn(text: string, hidden: boolean = false, talk?: number): void {
    Typing.last.told(text, talk, hidden || Typing.closedField || Typing.ownField());
    if (talk === undefined) {
      Typing.voiceAskPut(text);
    }
  }

  /** 重复上屏: as a key's text goes in, so a pair has the cursor inside. English's word is the field's: it ends there. */
  static repeatCommit(): void {
    const text = Typing.last.repeat(Typing.passwordField, Typing.composing() && !Typing.wordInField());
    if (text === null) {
      return;
    }
    text === '' ? Typing.tell('还没有可以重复的内容') : Typing.text(text);
  }

  /** What the paste just made puts in, once read: the system's own tells nothing. */
  static pastedText: () => Promise<string | undefined> = async () => undefined;

  // the number board's key: as it is, but in 快速输入 the keyword's, and with a word half typed the engine says
  // whether a digit picks, as on Android
  static keypad(text: string): void {
    if (Typing.shown.quick || Typing.composing() && /^\d$/.test(text)) {
      Typing.key(keypadKey(text), text);
    } else {
      Typing.text(text);
    }
  }

  // [paired]: false for a paste, which goes in as it is
  private static typeText(client: Field, text: string, paired: boolean = true): Wrote {
    const pairs = paired && Typing.pairing();
    const field = Typing.asked(client, Typing.editing.answerAsks(text, 0, '', '', pairs));
    return Typing.write(client, () => Typing.editing.answer(text, 0, '', '', text, pairs, field.before, field.cursor, field.after),
      true);
  }

  // FieldPolicy.pairs
  private static pairing(): boolean {
    return Typing.settings.autoPairs && !Typing.closedField && Typing.attribute?.inputPattern !== inputMethodEngine.PATTERN_PHONE;
  }

  private static after(client: Field, units: number = 2): string | null {
    let text: string | null = null;
    Typing.edit(() => {
      text = client.getBackwardSync(units);
    });
    return text;
  }

  private static asked(client: Field, asks: Asks, read?: FieldRead): FieldAround {
    const field = asks.before ? read ?? Typing.read(client) : undefined;
    return { before: field?.before ?? null, cursor: field?.cursor ?? null, after: asks.after ? Typing.after(client) : null };
  }

  // into a pair just put in; typing: something goes in next, whatever the field shows
  private static stepIn(typing: boolean): void {
    const client = Typing.client;
    if (client !== undefined && Typing.editing.steps()) {
      const read = Typing.read(client);
      Typing.write(client, () => Typing.editing.step(read.before, read.cursor, typing), false, true);
    }
    Typing.askAgain();
  }

  private static askAgain(): void {
    Clock.stop(Typing.asking);
    if (Typing.client !== undefined && Typing.editing.owes()) {
      Typing.asking = Clock.later(() => Typing.stepIn(false), OWED_MS);
    }
  }

  // the engine's count of “ starts anew
  private static quoteFell(fell: boolean): void {
    const engine = Typing.engine;
    if (fell && engine !== undefined && !Typing.composing()) {
      Typing.edit(() => engine.reset());
      Typing.tellField(false);
    }
  }

  // typed as it is: a symbol picked on the panel, a clip, the number board's marks;
  // [replacing]: the last press's of a run on one nine key, taken back; [paired] false for a paste, no bracket closed
  // nor stepped over (照原样上屏); [hidden]: a clip shown as dots; [talk]: the voice talk that said it
  static text(text: string, replacing: string = '', paired: boolean = true, hidden: boolean = false, talk?: number): Wrote {
    const client = Typing.client;
    if (client === undefined) {
      return 'none';
    }
    Typing.hush();
    // PendingInputPolicy: what is typed goes in first, the rest dropped
    const engine = Typing.shownBy();
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    let written: Wrote;
    if (replacing.length > 0) {
      written = Typing.write(client, () => {
        const field = Typing.asked(client, Typing.editing.eraseAsks(Typing.pairing()));
        return Typing.editing.replace(text, replacing, Typing.pairing(), field.before, field.cursor, field.after);
      }, true);
    } else {
      written = Typing.typeText(client, text, paired);
    }
    if (written !== 'none') {
      Typing.wentIn(text, hidden, talk);
    }
    // what the engine last put in is no longer before the cursor: English's next mark would take this for its space
    if (engine !== undefined) {
      Typing.clear();
      Typing.tellField(false);
    }
    return written;
  }

  // CommonKeyActionListener.typedAsIs: a keypad's types itself; a code key (no plain) is the engine's
  private static typedAsIs(name: string, plain: string): boolean {
    if (name.startsWith('keypad:')) {
      return typesAsIs(plain);
    }
    return name === plain && typesAsIs(name) && !Typing.readsAsKey(name);
  }

  // InputMethodCatalog.readsAsKey: a 双拼 scheme's own ; (微软's); while typing, pinyin's ', a table's own keys, and the
  // strokes' wildcard and divider
  private static readsAsKey(c: string): boolean {
    const im = Typing.methods.current();
    if (c === ';' && semicolonKey(im, Typing.shown.semicolon)) {
      return true;
    }
    if (!Typing.composing()) {
      return false;
    }
    if (isTable(im)) {
      // asked now: the keyboard's copy was told before the session was made where the settings or the words changed, with
      // no keys of its own
      let keys = '';
      Typing.edit(() => {
        keys = Typing.tableNow(false)?.keys ?? '';
      });
      return keys.includes(c);
    }
    return c === "'" || im === STROKE && c === '*';
  }

  // PendingInputPolicy in an address's field: half-typed Chinese goes in as its letters, as Enter puts it (xiaoming@,
  // baidu.com, not 小明@); false where nothing was so put in
  private static leaveAsTyped(engine: Engine, learning: boolean): boolean {
    if (!Typing.addressField || !Typing.composing() || Typing.english()) {
      return false;
    }
    Typing.run('enter', () => engine.key('enter', learning));
    return true;
  }

  // what is typed goes in first, as before any panel
  private static finish(): void {
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    Typing.clear();
    Typing.tellField(false);
  }

  /** 快速输入: the user's phrases and the built-in ones in the bar, by the keys typed. */
  static quickPhrase(): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.opened();
    const phrases = Typing.phrases;
    if (engine === undefined || phrases === undefined) {
      return;
    }
    Typing.hush();
    Typing.finish();
    Typing.run('', () => engine.quickPhrase(phrases, Typing.learns()));
    if (phrases.unread()) {
      Typing.tell('自己的快速输入这次没读出，过一会儿再打开');
    }
  }

  /** Unicode input (123's long press): characters by code or name. */
  static unicode(): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.opened();
    if (engine === undefined) {
      return;
    }
    Typing.hush();
    Typing.finish();
    Typing.run('', () => engine.unicode(Typing.learns()));
  }

  /** 简繁, 全角, 中英文标点 (the toolbar's, ⋯'s, a swipe's): the engine's toggle of that bar key turned over, kept where
   *  Android keeps it. */
  static flipToggle(key: string): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.opened();
    const phrases = Typing.phrases;
    if (engine === undefined || phrases === undefined) {
      return;
    }
    let reply: KeyReply | null = null;
    Typing.edit(() => {
      reply = engine.flipToggle(key);
    });
    const flipped = reply as KeyReply | null;
    if (flipped !== null) {
      Typing.run('', () => flipped);
      Typing.edit(() => engine.keepPhrases(phrases));
    }
    Typing.tellToggles();
    Typing.shown.flips++;
  }

  private static tellToggles(): void {
    const engine = Typing.plainField ? undefined : Typing.engine;
    let toggles: BarToggle[] = [];
    Typing.edit(() => {
      toggles = engine?.barToggles() ?? [];
    });
    Typing.shown.toggles = toggles;
  }

  static openClipboard(): void {
    if (Typing.client === undefined) {
      return;
    }
    Typing.hush();
    if (Typing.shownBy() !== undefined) {
      Typing.finish();
    }
    Typing.shown.clipboard = true;
  }

  static settingsNow(): Settings {
    return Typing.settings;
  }

  /** None before the store is made. */
  static dataFiles(): DataFiles | undefined {
    return Typing.store?.dataFiles;
  }

  /** 选键盘's pick written as the app's settings page writes it, and the keys drawn by it. */
  static pickKeyboard(puts: LayoutWrite[], failed: string = '没能存下这个键盘，过一会儿再试'): void {
    // the store's copy has it at once, the flush after
    Typing.store?.keyboards(puts).catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'keyboard: %{public}s', e.message);
      Typing.tell(failed);
    });
    Typing.readSettings();
  }

  /** None before the data directory is found. */
  static clips(): Clips | undefined {
    const files = Typing.store?.dataFiles;
    return files !== undefined && files.ready() ? new Clips(files.path('clipboard')) : undefined;
  }

  /** For the clipboard's search and 切词: opened for them in a field whose keys need none; none without a pack. */
  static engineNow(): Engine | undefined {
    return Typing.opened();
  }

  /** 分享: the app shows the system's panel, which the keyboard may not. */
  static shareClip(id: number): void {
    Typing.openApp('', { 'share': id });
  }

  /** The app's clipboard page (the clip's editor with id), or its new quick phrase filled in with the clip. */
  static openClip(id?: number, asPhrase: boolean = false): void {
    Typing.openApp(asPhrase ? PHRASES_PAGE : CLIPBOARD_PAGE, id === undefined ? {} : { 'clip': id });
  }

  // IME Kit's "forward" is before the cursor (deleteBackward deletes what follows it); asked for generously, whatever
  // unit getForwardSync counts in, so a sequence the deletion ends in is seen whole. A password is not read
  private static before(client: Field, codePoints: number): string | null {
    if (Typing.closedField) {
      return null;
    }
    try {
      return Typing.editing.withoutCode(client.getForwardSync(codePoints * 2 + 16));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'before the cursor: %{public}s', messageOf(e));
      return null;
    }
  }

  private static whole(): string | null {
    const client = Typing.client;
    if (client === undefined || Typing.closedField) {
      return null;
    }
    try {
      return client.getForwardSync(WHOLE_READ) + client.getBackwardSync(WHOLE_READ);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'the field: %{public}s', messageOf(e));
      return null;
    }
  }

  // how the last write went
  private static wrote: Wrote = 'none';
  private static judging: number = -1;

  // 换行's own write
  private static breaksByPreview: boolean = false;

  // the writes [made] gives, made in order, until one breaks off; [types]: a text among them, looked for in the field
  // after; [step]: the cursor put into the pair just typed, 1's too
  private static write(client: Field, made: () => FieldEdit[], types: boolean = false, step: boolean = false): Wrote {
    if (!step) {
      Typing.changes++;
      Typing.endMarks();
    }
    Typing.edit(() => {
      if (!Typing.editing.placed()) {
        Typing.editing.place(Typing.editing.placeWithoutCode(client.getTextIndexAtCursorSync()));
      }
    });
    let some = false;
    let last = '';
    let deleted = false;
    const written = Typing.edit(() => {
      Typing.editing.checkRead(types && Typing.editing.checkAsks() ? Typing.before(client, CHECK_READ) : null);
      for (const e of made()) {
        if (e.kind === 'insert') {
          if (Typing.breaksByPreview && e.text === '\n') {
            client.setPreviewTextSync(e.text, { start: -1, end: -1 });
            client.finishTextPreviewSync();
          } else {
            client.insertTextSync(e.text);
          }
          some = true;
          last = e.text;
          deleted = false;
          Typing.did(e.text);
        } else if (e.kind === 'select') {
          client.selectByRangeSync({ start: e.count, end: e.to });
          Typing.did('');
        } else if (e.kind === 'delete') {
          client.deleteForwardSync(e.count);
          deleted = true;
          Typing.did('', e.count);
        } else if (e.kind === 'delete-after') {
          client.deleteBackwardSync(e.count);
          Typing.did('');
        } else if (e.kind === 'move') {
          Typing.did('');
          client.moveCursorSync(e.count < 0 ? inputMethodEngine.CURSOR_LEFT : inputMethodEngine.CURSOR_RIGHT);
        } else if (e.kind === 'preview-end') {
          Typing.endPreview(client);
        } else {
          Typing.did('');
          Typing.sinces.forEach((s: AsideSince) => {
            s.sent = true;
          });
          client.sendKeyFunction(e.count).catch((e: Object) => {
            hilog.warn(DOMAIN, TAG, 'enter: %{public}s', messageOf(e));
          });
        }
      }
    });
    if (!written) {
      Typing.edit(() => Typing.editing.threw());
    }
    Typing.awaitWrite();
    // read once the field tells its cursor: read now, it may answer from before the write
    Typing.sumWanted = written && (deleted || MAY_END_A_SUM.test(last));
    Typing.sumDeleted = deleted;
    Typing.wrote = written ? 'all' : some ? 'some' : 'none';
    return Typing.wrote;
  }

  // false where it threw: the field may be gone by the time a key lands
  private static edit(f: () => void): boolean {
    try {
      f();
      return true;
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'field: %{public}s', messageOf(e));
      return false;
    }
  }

  /**
   * The keyboard as a new process starts it, its engine closed: the test harness's between its cases, once what the
   * last store began is done (else that would land on the next case's files). Every static of this class is here.
   */
  static async resetForTests(): Promise<void> {
    if (!BuildProfile.DEBUG) {
      throw new Error('resetForTests is the test harness\'s');
    }
    await Typing.storeWork;
    Typing.close();
    Typing.storeWork = Promise.resolve();
    Typing.shown = new Shown();
    Typing.engine = undefined;
    Typing.client = undefined;
    Typing.kept = undefined;
    Typing.numbers = new NumbersKept();
    Typing.heard = 0;
    Typing.filesDir = '';
    Typing.resources = undefined;
    Typing.attribute = undefined;
    Typing.asTypedField = true;
    Typing.terminalField = false;
    Typing.codeField = false;
    Typing.sinces = [];
    Typing.asideMs = ASIDE_MS;
    Typing.awaiting = -1;
    Typing.addressField = false;
    Typing.passwordField = false;
    Typing.sumWanted = false;
    Typing.sumDeleted = false;
    Typing.sumAt = -1;
    Typing.beforeEmail = undefined;
    Typing.quickListFolder = undefined;
    Typing.heldPhrase = undefined;
    Typing.tableCompact = false;
    Typing.stopping = false;
    Typing.hidAt = undefined;
    Typing.aside = undefined;
    Typing.pageStarter = undefined;
    Typing.asideTold = false;
    Typing.asideWaits = false;
    Typing.unkeptTold = false;
    Typing.unkeptRead = -1;
    Typing.methods = new InputMethods();
    Typing.previousMethod = undefined;
    Typing.capsMode = 0;
    Typing.untold = undefined;
    Typing.movedOn = false;
    Typing.selects = false;
    Typing.saying = -1;
    Typing.leading = -1;
    Typing.waited = { at: null, time: 0 };
    Typing.undoToken = 0;
    Typing.undoes = undefined;
    Typing.phrases = undefined;
    Typing.down = false;
    Typing.menuOpen = false;
    Typing.nine = false;
    Typing.enterKeyType = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
    Typing.session = undefined;
    Typing.learning = '';
    Typing.editing = new Editing();
    Typing.store = undefined;
    Typing.addresses = undefined;
    Typing.addressesOf = '';
    Typing.ink = undefined;
    Typing.inkDrawn = () => {};
    Typing.inkRest = -1;
    Typing.inkSwitch = Typing.newInkSwitch();
    Typing.writtenFor = new WrittenFor(() => Typing.whole());
    Typing.layouts = new ChosenLayouts(readLayout);
    Typing.settings = new Settings();
    Typing.systemDark = false;
    Typing.settler = undefined;
    Typing.mailbox = undefined;
    Typing.imports = new Imports();
    Typing.context = undefined;
    Typing.engineIm = PINYIN;
    Typing.ninesTold = undefined;
    Typing.nineFaces = {};
    Typing.ninesFaced = undefined;
    Typing.drawnTheme = new DrawnTheme('pixel', false, '', 'pixel');
    Typing.themes = new ThemeShelf(new SystemThemes(() => Typing.store), true);
    Typing.controller = undefined;
    Typing.asking = 0;
    Typing.changes = 0;
    Typing.lastSpace = -1;
    Typing.voicePreviewed = false;
    Typing.voicePreviewAt = -1;
    Typing.voicePreviewText = '';
    Typing.voicePreviewPut = 0;
    Typing.voiceAsking = -1;
    Typing.voiceNotice = undefined;
    Typing.voiceReturn = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
    Typing.voiceApart = false;
    Typing.offering = false;
    Typing.last = new LastCommit();
    Typing.talk = 0;
    Typing.voiceSelected = false;
    Typing.capsTold = undefined;
    Typing.schemeUnread = undefined;
    Typing.schemeSaid = undefined;
    Typing.pastedText = async () => undefined;
    Typing.breaksByPreview = false;
    Typing.breaksLine = false;
    Typing.sendsBy = undefined;
    Typing.board = SYSTEM_BOARD;
    Typing.forgetNext();
    Typing.nextSaidAt = 0;
    Typing.offered = [];
    Typing.starts = 0;
    Typing.wrote = 'none';
    Typing.judging = -1;
    Typing.voiceTalk = undefined;
    Typing.voiceWatch = undefined;
  }

  /** The split page's mask's showings so far (ZONES_HINT). */
  static zonesHint(): string {
    return Typing.settings.zonesHint;
  }

  static keepZonesHint(hint: string): void {
    Typing.settings.zonesHint = hint;
    Typing.store?.put(ZONES_HINT, Typing.settings.zonesHintKept(hint))
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'zones hint: %{public}s', e.message));
  }

  private static left(key: string, value: string): void {
    Typing.leftOf(key, value);
  }

  private static leftOf(key: string, value: string | number | boolean): void {
    Typing.store?.put(key, value).catch((e: Error) => hilog.error(DOMAIN, TAG, '%{public}s: %{public}s', key, e.message));
  }

  /** The clipboard's page last open, by its name. */
  static keepClipPage(page: string): void {
    if (page !== Typing.settings.clipboardPage) {
      Typing.settings.clipboardPage = page;
      Typing.left(CLIP_PAGE_LEFT, page);
    }
  }

  /** The panel a key of its own opened: the emoji key's from then on. */
  static keepPicker(board: string): void {
    if (board !== Typing.settings.lastPicker) {
      Typing.settings.lastPicker = board;
      Typing.left(LAST_PICKER, board);
    }
  }

  private static leftPicks(puts: LayoutWrite[]): void {
    Typing.store?.keyboards(puts).catch((e: Error) => hilog.error(DOMAIN, TAG, '%{public}s: %{public}s', puts[0][0], e.message));
  }

  static lockSymbols(on: boolean): void {
    Typing.settings.symbolsLocked = on;
    Typing.leftPicks([[SYMBOLS_LOCKED, on]]);
  }

  /** Where the lone hardware keyboard button was let go of, fractions of the screen. */
  static keepButton(x: number, y: number): void {
    Typing.settings.buttonX = x;
    Typing.settings.buttonY = y;
    Typing.leftPicks([[BUTTON_X, x], [BUTTON_Y, y]]);
  }

  // SYSTEM_ROWS, as the panel is told of it
  private static keepSystemRow(turned: boolean, vp: number): void {
    const way = turned ? 1 : 0;
    if (Typing.settings.systemRows[way] === vp || !Typing.settings.imeOk) {
      return;
    }
    Typing.settings.systemRows[way] = vp;
    Typing.store?.put(SYSTEM_ROWS[way], vp).catch((e: Error) => hilog.error(DOMAIN, TAG, 'system row: %{public}s', e.message));
  }

  private static newInkSwitch(): InkSwitch {
    return new InkSwitch((on: boolean) =>
      Typing.store?.put(HANDWRITING_OPEN, Typing.settings.handwritingKept(on)) ?? Promise.reject(new Error('no settings')));
  }
}

/** A talk's: what Typing tells it of the field while it is on (Voice.ets's, which imports this file). */
export interface VoiceHooks {
  // the field the talk began in, as Typing tells one from another
  field: string;
  // [owns]: the preview in the field is still the talk's; [started]: not only its attributes changed
  restarted: (same: boolean, owns: boolean, started: boolean) => void;
  taken: (gone: boolean) => void;
  // something it said may be in the field yet
  asideWaits?: () => boolean;
}

// the engine's doors for Settle.ets
class EngineDoors implements SettleDoors {
  private readonly engine: Engine;

  constructor(engine: Engine) {
    this.engine = engine;
  }

  setOptions(options: string[][]): void {
    const given: Record<string, string> = {};
    options.forEach((o: string[]) => given[o[0]] = o[1]);
    // 性能档位 自动: the level this CPU is decided to have, as Android's DeviceProfile
    this.engine.setOptions(autoModelLevel(), given);
  }

  setAdditions(phrases: string, commonWords: string, rareChars: string): void {
    this.engine.setAdditions(phrases, commonWords, rareChars);
  }

  setUseHabits(on: boolean): void {
    this.engine.setUseHabits(on);
  }

  clearLearned(all: boolean): boolean {
    return this.engine.clearLearned(all);
  }

  keeps(): boolean {
    return this.engine.keeps();
  }

  refused(): number {
    return this.engine.refused();
  }

  putWord(text: string, pinyin: string, block: boolean): WordPut {
    const put = this.engine.putWord(text, pinyin, block);
    const out: WordPut = { outcome: put.outcome, pinyin: put.pinyin };
    return out;
  }

  removeWords(kind: string, rows: WordRow[]): WordsGone {
    return this.engine.removeWords(kind, rows as UserWord[]);
  }

  undoRemoval(undo: string): string {
    return this.engine.undoRemoval(undo);
  }

  editWord(kind: string, word: WordRow, text: string, pinyin: string): WordPut {
    const put = this.engine.editWord(kind, word as UserWord, text, pinyin);
    return { outcome: put.outcome, pinyin: put.pinyin };
  }

  userWords(kind: string): WordRow[] {
    return this.engine.userWords(kind);
  }

  listItems(list: string): ItemRow[] {
    return this.engine.listItems(list);
  }

  removeItems(list: string, items: ItemRow[]): number {
    return this.engine.removeItems(list, items as LearnedItem[]);
  }

  importBatches(): ImportBatch[] {
    return this.engine.importBatches();
  }

  dropImport(batch: ImportBatch): number {
    return this.engine.dropImport(batch);
  }

  exportWords(to: string): Exported {
    return this.engine.exportWords(to);
  }

  importPrepared(from: string, name: string, words: number | undefined): ImportCounts {
    return this.engine.importPrepared(from, name, words);
  }

  setAutoBackup(on: boolean): void {
    this.engine.setAutoBackup(on);
  }

  keptBackups(): KeptList {
    return this.engine.keptBackups();
  }

  restoreKept(name: string): KeptRestored {
    return this.engine.restoreKept(name);
  }

  deleteBackup(name: string): void {
    this.engine.deleteBackup(name);
  }

  revertRestore(): KeptRestored {
    return this.engine.revertRestore();
  }

  englishWords(): EnglishRow[] {
    return this.engine.englishWords();
  }

  addEnglishWord(text: string): boolean {
    return this.engine.addEnglishWord(text);
  }

  forgetEnglishWords(texts: string[]): WordsGone {
    return this.engine.forgetEnglishWords(texts);
  }

  restoreEnglishCorrection(texts: string[]): void {
    this.engine.restoreEnglishCorrection(texts);
  }
}
