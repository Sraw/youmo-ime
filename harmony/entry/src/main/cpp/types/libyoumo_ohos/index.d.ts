// lib/engine-rs/ffi-ohos/src/ohos.rs, by hand: napi-ohos writes none without its CLI.

export interface CandidatePage {
  words: string[];
  readings: string[][];
  /** The small text after each word, as KeyReply's; none where no word has one. */
  hints: string[];
  /** Those of variables, index from the page's start. */
  live: LiveWord[];
}

/** What the index-th of a list's words says now, and the variables text it is filled in from. */
export interface LiveWord {
  index: number;
  text: string;
  template: string;
}

/** What one key or pick does: delete deleteBefore code points before the cursor, insert commit, then show preedit
 *  and candidates. handedBack: the engine left the key; after that the keyboard does what it does in the field
 *  (Enter: the field's action; Backspace: delete the character before the cursor). */
export interface RecentCleared {
  fromMinute: number;
  said: string;
}

export interface KeyReply {
  commit: string;
  deleteBefore: number;
  preedit: string;
  /** Where the cursor is in preedit. */
  preeditCursor: number;
  /** The syllables of preedit a tap lists, each one's first and last place (UTF-16) after the other. */
  codeSyllables: number[];
  /** Which of them is listed, -1 for none. */
  syllableListed: number;
  /** The pieces of preedit read other than as typed: each one's first and last place. */
  corrected: number[];
  candidates: string[];
  predicting: boolean;
  /** How many candidates there are, the first 16 at most in candidates; -1 not counted, more than these. */
  total: number;
  /** The one space commits, drawn as the first; -1 for none, as for the first leadIn ms. */
  lead: number;
  leadIn: number;
  handedBack: boolean;
  /** The nine keys' syllables offered for what is typed, and the list's id their picks name (syllableKey). */
  syllables: string[];
  syllablesId: number;
  /** syllables as the screen reader says them where that is not as shown (a key's letter as 字母 A); empty: as shown. */
  syllablesSaid: string[];
  /** Beside each candidate (a table's keys still to press), '' for none; as many as candidates, or none at all. */
  hints: string[];
  /** One per code point of each candidate (候选词注音, or a hint's reading), "" for none; [] when none has any. */
  readings: string[][];
  /** Those of candidates of variables; a pick names one by its text in candidates. */
  live: LiveWord[];
  /** Before preedit on the code row: 快速输入's name and hint. */
  aux: string;
  /** 快速输入 is open: candidates are its phrases. */
  quickPhrase: boolean;
  /** Its ＋添加 was picked. */
  addPhrase: boolean;
  /** A page's highlighted candidate, -1 for the whole list; vertical: the page laid out top to bottom. */
  pageCursor: number;
  vertical: boolean;
  /** 展开候选's bar: lone characters only, as the engine lists them. */
  singlesOnly: boolean;
  /** The candidate bar's 形: shown, and lit (an aux code being typed). */
  auxCodeOffered: boolean;
  auxCodeOn: boolean;
  /** preedit is written over the keys, not typed. */
  inking: boolean;
}

/** The keyboard shown for im (Pinyin14, EnglishNine, Text…); pinyin, shuangpin, english and a 码表's own as the settings store
 *  them. */
export function boardShown(im: string, pinyin: string, shuangpin: string, english: string, table: string, scheme: string, password: boolean): string;

/** The keyboard letters (boardShown's) gives way to while 快速输入 is open; itself where its keys type the keywords. */
export function quickInputLetters(letters: string): string;

/** The letters of 2–9 as t9_letters has them; anything not eight keys a phone's. */
export function nineLetters(text: string): string[];
/** The keyboards im may choose from, as the settings store them. */
export function boardChoices(im: string, scheme: string): string[];
/** The keyboard stored for 双拼 once scheme no longer offers the one chosen; null while it does. */
export function boardFallback(chosen: string, scheme: string): string | null;

/** Whether English's nine keys guess the word rather than cycle letters. */
export function nineSpells(predictive: boolean, suggests: boolean, password: boolean, address: boolean): boolean;

/** A key as drawn. */
export interface BoardKey {
  id: string;
  send: string;
  label: string;
  letters: string;
}

/** The typing as a press finds it; marks only read for the nine keys' 1. */
export interface BoardNow {
  time: number;
  composing: boolean;
  marks: Record<string, string>;
  /** The env's marks' nineOne. */
  nineOne: string[];
  upper: boolean;
  spells: boolean;
}

/** key through the engine (plain where that fails), or with none, text in place of replacing. started: Shift-once is used up. */
export interface BoardSent {
  key: string;
  plain: string;
  text: string;
  replacing: string;
  started: boolean;
}

/** The keys of a letter keyboard past the full one; null where a key is none of its. */
export class LetterBoard {
  /** layout: the user's drawn for it, its file's text; nineLetters: t9_letters, the nine keys' letters ('' a phone's). */
  static of(kind: string, scheme: string, multiTapMs: number, layout: string | undefined, nineLetters: string): LetterBoard | null;
  /** The marks the table typed reads (TableBoard's keys). */
  setTableKeys(keys: string): void;
  press(key: BoardKey, x: number, y: number, now: BoardNow): BoardSent | null;
  picked(text: string, spells: boolean): BoardSent | null;
  peek(send: string, time: number): string | null;
  typingChars(keys: BoardKey[]): string[];
  reset(): void;
}

/** The index-th of the syllables a reply offered in list id, as a key; null for none. */
export function syllableKey(index: number, id: number): string | null;

/** 笔画's screen key by its layout's name ('h', 's', 'p', 'n', 'z', 'any', 'split', 'clear', 'zero'), as a key; null for none. */
export function strokeKey(name: string): string | null;

/** A table's keyboard: labels what its keys show over each letter ('' the letter; none where they show letters), roots a
 *  letter's for its long press (where the keys show them all), keys those it reads besides letters. */
export interface TableBoard {
  labels: Record<string, string>;
  roots: Record<string, string>;
  keys: string;
  lookUpKey: boolean;
  lookingUp: boolean;
}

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

/** Where a finger pressed a typing key, in vp: chars what each of those keys types, boxes four numbers apiece (left,
 *  top, right, bottom), hit the one pressed. */
export interface KeyTap {
  chars: string;
  boxes: number[];
  hit: number;
  x: number;
  y: number;
}

/** inWord: the reading it has in the word it was opened from. */
export interface CardReading {
  pinyin: string;
  zhuyin: string;
  examples: string;
  inWord: boolean;
}

export interface CharCard {
  text: string;
  readings: CardReading[];
  lines: string[];
  /** The card read aloud. */
  spoken: string;
}

export interface WordCardRow {
  text: string;
  pinyin: string;
  zhuyin: string;
  /** Its radical and strokes. */
  about: string;
  spoken: string;
}

export interface WordCard {
  text: string;
  readings: string[];
  rows: WordCardRow[];
  spoken: string;
}

/** 改错后问要不要记住: the switch, and the field as it is now: sensitive a password's or one that must not be learned from,
 *  started where input goes on in one. */
export interface VoiceAskNow {
  on: boolean;
  sensitive: boolean;
  started: boolean;
}

/** A notice above the keyboard: action its button (voiceRemember by id); a hint has none, and that it was said is the
 *  caller's to keep. */
export interface VoiceAsked {
  id: number;
  hint: boolean;
  said: string;
  action: string;
}

/** What the button did: reply shown, said as a notice, with 撤销 (voiceForget) where undo. */
export interface VoiceRemembered {
  reply: KeyReply;
  said: string;
  undo: boolean;
}

/** character or word, else line beside text (wraps: under it); opens: what a tap on the line does, read aloud. */
export interface CardHead {
  text: string;
  line: string;
  wraps: boolean;
  opens: string;
  character?: CharCard | null;
  word?: WordCard | null;
  /** The word a character's card goes back to. */
  back?: string | null;
  backLine: string;
  commits: boolean;
  /** Empty on a line. */
  copy: string;
  copied: string;
}

/** A line of a candidate's menu: tapped, menuAct by id and then in the lines' place, none closing it. Not enabled: a
 *  line to read. */
export interface MenuLine {
  id: number;
  label: string;
  enabled: boolean;
  then: MenuLine[];
}

/** What a tap on one did: said a notice (empty for none), with 撤销 where undo is not 0; copy for the clipboard. */
export interface MenuDone {
  reply: KeyReply;
  said: string;
  undo: number;
  copy?: string;
}

/** The emoji, and the characters one at a time, that candidates may hold and a font may lack. */
export interface FontTexts {
  emoji: string[];
  text: string[];
}

/** A file the text pack lacks, lying in fd as getRawFdSync gives a HAP's rawfile. */
export interface LentFile {
  name: string;
  fd: number;
  offset: number;
  length: number;
}

/** One write in the field, in order: 'insert' text at the cursor or over the selection, 'delete' count as deleteForwardSync
 *  counts (the selection, where there is one), 'delete-after' count after the cursor, 'move' it count on, 'select' from
 *  count to to, 'action' the field's Return action, its enter key type count, 'preview' text as the field's preview
 *  text, 'preview-end' none left. */
export interface FieldEdit {
  kind: string;
  text: string;
  count: number;
  /** A 'select''s end, count its start. */
  to: number;
}

/** A key of the scene drawn: def is its id and what it does, hit and cell left, top, right and bottom in px. */
export interface TouchKey {
  def: string;
  hit: number[];
  cell: number[];
  /** 'space', 'backspace' or '' */
  kind: string;
  shortcut?: string;
  first: boolean;
  long: boolean;
  /** The long press's popup is picked from by the finger. */
  picks: boolean;
  doubleTap: boolean;
  bubble: boolean;
  /** What it types where a glide reads it, the nine keys' several. */
  letters: string;
  /** Handwriting writes on it: a letter's, Shift's, the nine keys' 1. */
  writes: boolean;
  /** A stroke starts on it too (九键's 1). */
  stroked?: boolean;
  disabled: boolean;
}

/** The settings and the field, as each touch finds them; now in uptime ms. */
export interface TouchLive {
  now: number;
  /** The local time as yyyyMMddHHmmss, for a swipe's text with variables. */
  clock?: number;
  longPressMs: number;
  up: boolean;
  down: boolean;
  spaceMoves: boolean;
  glide: boolean;
  /** 左滑, 右滑; none: off. */
  left?: boolean;
  right?: boolean;
  /** 按键绘制 is 滑行输入, whatever this keyboard reads: no left nor right swipe. */
  glideSetting?: boolean;
  /** 筛选灵敏度 as stored (High, Medium, Low) where strokes may be drawn in this field and input method; typed() tells when. */
  strokeLift?: string;
  /** 筛选方式 is tones and the input method has them; none: strokes. */
  tones?: boolean;
  /** 只从没有下滑命令的键起笔. */
  plainKeys?: boolean;
  /** 打字时不触发编辑类滑动; none: on. */
  guard?: boolean;
  /** The nine keys are shown. */
  nine: boolean;
  /** 手写 is on, and what is written would be read. */
  writes: boolean;
  /** Handwriting.written(). */
  written: boolean;
  composing: boolean;
  /** What is typed is in the field already (English's word). */
  inField: boolean;
  multiLine: boolean;
  password: boolean;
  /** 两指手势 as stored (two_finger_gestures); none: none, as with the screen reader on, which takes two fingers itself. */
  gestures?: string;
}

/** What the keyboard is to do, kind by kind of the Rust Act ('two-finger': a command's key in text, run as a swipe's). */
export interface TouchAct {
  key: number;
  kind: string;
  x: number;
  y: number;
  n: number;
  text: string;
  /** A 'trail''s line so far (empty: over) or a 'glided''s, x and y in turn; their key is 0. */
  path?: number[];
  /** A 'glided''s, for Engine.glide: each letter, then its key's centre. */
  centres?: number[];
  /** A menu's cells not to be picked. */
  disabled?: number[];
  /** A 'bubble-text''s of variables. */
  template?: string;
}

export interface TouchActs {
  acts: TouchAct[];
  /** Uptime ms to call wake at, -1 for none. */
  wakeAt: number;
}

/** A finger, in px. */
export interface TouchPoint {
  id: number;
  x: number;
  y: number;
}

/** The keys' fingers, by Android's rules (youmo-board's gestures). */
export interface TouchRules {
  /** The keys drawn now; each one's number in TouchAct.key, the same while it does the same. */
  keys(keys: TouchKey[]): number[];
  /** fingers: the ids of every finger down, this one too. time: the event's, in ms. */
  down(id: number, x: number, y: number, time: number, fingers: number[], live: TouchLive): TouchActs;
  /** One event: fingers where it has them, past the places since the last one, the older first. */
  moved(fingers: TouchPoint[], past: TouchPoint[], time: number, live: TouchLive): TouchActs;
  up(id: number, x: number, y: number, time: number, live: TouchLive): TouchActs;
  /** Every finger let go, nothing typed. */
  cancel(live: TouchLive): TouchActs;
  /** The window folded, unfolded or turned under the fingers: every touch ends as cancel's (board's resized). */
  resized(live: TouchLive): TouchActs;
  wake(live: TouchLive): TouchActs;
  /** A screen reader's actions on key (a number keys gave): each way whose swipe runs something now. */
  actions(key: number, live: TouchLive): SwipeAction[];
  /** One of actions picked: done as the swipe's lift would. */
  runAction(key: number, way: number, live: TouchLive): TouchActs;
}

/** A screen reader's action on a key: its swipe way (0 up, 1 down, 2 left, 3 right) and the words it is offered by. */
export interface SwipeAction {
  way: number;
  words: string;
}

export class KeyTouches implements TouchRules {
  constructor(density: number);
  /** The user's key_swipes. */
  setSwipes(text: string): void;
  keys(keys: TouchKey[]): number[];
  down(id: number, x: number, y: number, time: number, fingers: number[], live: TouchLive): TouchActs;
  moved(fingers: TouchPoint[], past: TouchPoint[], time: number, live: TouchLive): TouchActs;
  up(id: number, x: number, y: number, time: number, live: TouchLive): TouchActs;
  cancel(live: TouchLive): TouchActs;
  resized(live: TouchLive): TouchActs;
  wake(live: TouchLive): TouchActs;
  actions(key: number, live: TouchLive): SwipeAction[];
  runAction(key: number, way: number, live: TouchLive): TouchActs;
  /** The engine's report: something in the code area or not. */
  typed(composing: boolean): void;
  resetTyping(): void;
}

/** A key or the page, in px. */
export interface PopupFrame {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** The pencil among a PopupOpen's items: over a long press's list, it edits it. */
export function popupPencil(): number;
/** What a screen reader offers it by on its key. */
export function popupPencilWords(): string;
/** Whether the page has the long press of the key name to edit; tabbed: its board has a tab of its own there. */
export function editsList(name: string, tabbed: boolean): boolean;
/** The lists stored are a later version's, which nothing may change. */
export function keyListsNewer(lists: string): boolean;

/** A long press's keys (a KeyList's count, row, first and focus) before scenePopupKeys told their width; pencil: with it,
 *  where there is room. */
export class PopupKeys {
  constructor(count: number, row: number, first: number, focus: number, keyHeight: number, lift: number,
    outer: PopupFrame, trigger: PopupFrame, pencil: boolean, centred: boolean);
  columns(): number;
  room(): number | null;
  open(keyWidth: number): PopupOpen;
}

/** A popup under the finger that opened it, by Android's rules (youmo-board's popups). */
export class PopupOpen {
  /** A row of cells lift above the key's top, the start-th over the key; down: a swipe down opened it. */
  static menu(count: number, cellWidth: number, cellHeight: number, lift: number, start: number, down: boolean,
    outer: PopupFrame, trigger: PopupFrame, disabled: number[]): PopupOpen;
  left(): number;
  top(): number;
  /** Each row's items by column, -1 for none; the bottom one first. */
  rows(): number[][];
  /** The finger in the page; true where another item is in focus now. */
  moved(x: number, y: number): boolean;
  /** The item in focus, -1 for none. */
  selected(): number;
  /** What a lift here picks, -1 for nothing. */
  picked(): number;
  /** What a screen reader is told of it, labels its items'. */
  said(labels: string[]): string;
}

/** 选输入法's cells, 更多… after them: where the finger starts, and the one in use. */
export interface MethodMenu {
  methods: string[];
  start: number;
  current?: number;
}

/** What holding the space does now, of space_long_press_behavior as [stored]; null where the hold is not taken. */
export function spaceHeld(stored: string, talks: boolean): string | null;

export function methodMenu(enabled: string[], current: string, fit: number, toward: string | null): MethodMenu;

/** Shift (none, once, lock) as a field's capitals turn it on and off. */
export class ShiftRules {
  constructor();
  next(shift: string, wants: boolean): string;
  /** A letter used it up, or the user pressed it. */
  changed(): void;
}

/** Whether a field of capitalizeMode (numbered as ArkUI's AutoCapitalizationMode) wants a capital after before. */
export function capsWanted(mode: number, before: string): boolean;

export interface FieldCleared {
  edits: FieldEdit[];
  /** It can be put back. */
  kept: boolean;
}

export interface FieldRestored {
  edits: FieldEdit[];
  /** What was being typed is to be typed again: Engine.retype. */
  retype: boolean;
  nothing: boolean;
}

export interface TypedCleared {
  reply: KeyReply;
  /** Engine.retype types it again. */
  again: boolean;
}

/** A drawn key for the screen reader; named its a11y, states as KeyNode's, longPress its layout's long-press=. */
export interface DrawnKey {
  id: string;
  role?: string;
  label?: string;
  named: string;
  states: number[];
  bounds: number[];
  longPress?: string;
}

/** What is read out of it, by Android's rules and in its words; bounds in the keyboard's px. */
export interface KeySaid {
  words: string;
  state: string;
  bounds: number[];
  clicks: boolean;
}

export function keysSaid(keys: DrawnKey[], numberPad: boolean): KeySaid[];

export interface Asks {
  /** The text before the cursor, and the cursor. */
  before: boolean;
  after: boolean;
}

/** What the keyboard writes into the field and where that leaves the cursor (youmo-board's session). Each call gives the
 *  writes to make. */
/** What 复制 or 剪切 takes. */
export interface FieldTaken {
  /** selected, empty, wait (asked again), unread (left alone) or all. */
  kind: string;
  /** The whole field's, for all. */
  text: string;
}

export class Editing {
  constructor();
  /** takeOut's kind before the whole field is read, by the text's end: read where it is to be. */
  takes(near: string | null, cursor: number | null): string;
  /** Each side read up to [asked] units, and the cursor. */
  takeOut(before: string | null, after: string | null, cursor: number | null, asked: number): FieldTaken;
  /** 剪切 of the whole field, its text on the pasteboard. */
  cutAll(before: string, after: string): FieldEdit[];
  /** Text read before the cursor, by which sameField tells the field. */
  saw(before: string, cursor: number): void;
  /** The app started input again in a field like the one before: whether its text and cursor are as the writes left them. */
  sameField(before: string | null, cursor: number | null): boolean;
  /** Backspace's swipe begins, the cursor and the field as read: not sure where it is, the swipe does nothing. */
  beginSelect(at: number | null, before: string | null, selected: string, after: string | null): void;
  /** Something else acts on the field: neither swipe goes on. */
  stopSwipes(): void;
  /** The field told what a swipe selected: nothing to read at its lift. */
  swipeTold(): boolean;
  /** The swipe lifted last had selected nothing in the field. */
  refused(): boolean;
  /** 滑选 reached; it begins with beginSwipeSelect. */
  reachSwipeSelect(): void;
  /** 滑选 reached and not begun: the app has not made what was typed before it yet. */
  swipeWaits(): boolean;
  /** The cursor and the field as read; the selection the steps so far make. */
  beginSwipeSelect(at: number | null, before: string | null, selected: string, after: string | null): FieldEdit[];
  /** Lines down (up negative) while 滑选 waits, its finger down: kept till it begins; false where it does not wait. */
  waitLines(lines: number): boolean;
  /** Once it began, the lines kept while it waited, for the cursor to go now. */
  waitedLines(): number;
  /** Its free end steps characters right (left negative). */
  swipeSelect(steps: number): FieldEdit[];
  /** Before the cursor moves a line: it alone at the free end; null where no line can be moved now. */
  lineFrom(down: boolean): FieldEdit[] | null;
  /** The cursor moved from there to at: selected up to it. */
  lineTo(at: number | null, before: string | null, after: string | null): FieldEdit[];
  /** The finger lifted, the field read then (nothing where swipeTold). */
  endSwipeSelect(before: string | null, cursor: number | null): void;
  /** The swipe lifted: what it selected goes, the field read then (nothing where swipeTold). */
  deleteSelected(before: string | null, cursor: number | null): FieldEdit[];
  /** A swipe lifted before the field told its selection: ms till it is decided without (0 now); -1 with none. */
  swipeUnchecked(): number;
  /** That swipe's selection told, or its wait over: what it selected goes where it was ⌫'s, the field read then
   *  (nothing where swipeTold). */
  checkSwipe(before: string | null, cursor: number | null): FieldEdit[];
  /** The selection's start and end; null with none. */
  selected(): number[] | null;
  /** 清除 with nothing typed, the field as read. */
  clear(before: string | null, selected: string, after: string | null): FieldCleared;
  /** 清除 of a field not read (a password's). */
  clearUnread(): FieldCleared;
  /** 清除 took what was typed (Engine.clearTyped), the field now as given; whether 恢复 has it. */
  typedCleared(before: string | null, after: string | null, again: boolean): boolean;
  /** 恢复, the field as read. */
  restore(before: string | null, after: string | null, typing: boolean): FieldRestored;
  /** Whether deleting is to be given the field's text: a run of Backspaces' first press. */
  deletingReads(): boolean;
  /** Backspace is about to delete in the field. */
  deleting(before: string | null, after: string | null): void;
  /** 删除前一个词: the last units (Engine.wordBefore's) of before go, kept for 恢复. */
  deleteWord(units: number, before: string | null, after: string | null): FieldEdit[];
  /** The keyboard itself moves the cursor, left or up negative. */
  sliding(way: number): void;
  /** The last moved was that slide, told: what is typed since stays. */
  slid(): boolean;
  /** Another field, its cursor not known yet. */
  start(): void;
  /** False before the first edit, for which the cursor is read. */
  placed(): boolean;
  /** A field opened: [previews] its EditorAttribute's isTextPreviewSupported. */
  startCode(password: boolean, plain: boolean, previews: boolean): void;
  /** 编码行「输入框里」: the code (empty for none) in the field as preview text or out of it; [inField] the setting. */
  placeCode(inField: boolean, code: string): FieldEdit[];
  codeInField(): boolean;
  /** The strip shows the code: none is in the field, or it cannot show there the syllable [listed] or the [cursor] (-1: at its end). */
  codeOnStrip(listed: number, cursor: number): boolean;
  /** The field told [at], collapsed: the code point of the code there where only a tap puts the cursor, or -1. */
  codeTap(at: number): number;
  /** That tap taken: false where the field no longer has the code [around] it (an app emptied it). */
  codeTapped(at: number, around: string): boolean;
  /** A preview the field would not take: the code floats till the next field. */
  codeFellBack(): void;
  /** What the field gives before its cursor, without the code at its end. */
  withoutCode(before: string): string;
  /** The cursor the field gives, before the code. */
  placeWithoutCode(at: number): number;
  place(at: number): void;
  /** Backspace swiped across: the selection's start steps on, left negative. */
  select(steps: number): FieldEdit[];
  /** How much the engine's reply deletes, 0 for nothing: the field is then read for reply. */
  deletes(commit: string, deleteBefore: number, word: string): number;
  /** The engine's reply to the key typed ('backspace'; '' for a candidate), word the one being typed after it. before:
   *  the text before the cursor, cursor its place, null where not read. Where what would be deleted is not known to be
   *  there the key types itself, or ⌫ deletes one, and holds is false. */
  reply(commit: string, deleteBefore: number, word: string, typed: string, before: string | null,
    cursor: number | null): FieldEdit[];
  /** False where the last reply was not made as the engine thinks: it is to forget what it put in. */
  holds(): boolean;
  /** What the field is asked before answer, and before erase: each is a call into its app. */
  answerAsks(commit: string, deleteBefore: number, word: string, key: string, pairing: boolean): Asks;
  eraseAsks(pairing: boolean): Asks;
  /** reply to key, the mark it typed paired where pairing; text past the engine with key ''. after: the text after the
   *  cursor. */
  answer(commit: string, deleteBefore: number, word: string, key: string, typed: string, pairing: boolean,
    before: string | null, cursor: number | null, after: string | null): FieldEdit[];
  /** text in place of replacing, where that is what is before the cursor. */
  replace(text: string, replacing: string, pairing: boolean, before: string | null, cursor: number | null,
    after: string | null): FieldEdit[];
  /** The selection, or the character before the cursor, an empty pair's closer with it. */
  erase(pairing: boolean, before: string | null, cursor: number | null, after: string | null): FieldEdit[];
  /** A pair is put in, the cursor still after it: the field is read for step as it tells its cursor, and before Return. */
  steps(): boolean;
  /** A word waits for a slow field: step is to be asked again, though the field tells nothing more. */
  owes(): boolean;
  /** Into the pair, if the field shows it; typing: something is typed next. */
  step(before: string | null, cursor: number | null, typing: boolean): FieldEdit[];
  quoteOpen(): boolean;
  quoteLeftOpen(): boolean;
  /** Whether what the engine last put in is known to be in the field: else a key that may change it is not given it. */
  sure(before: string | null, cursor: number | null): boolean;
  /** The word being typed left in the field, its typing over. */
  leave(): void;
  /** False while the field has not told a write made here: its text read is then from before it. */
  settled(): boolean;
  /** A field started, on: checked (not a password's); same: what is kept stays. */
  checkField(on: boolean, same: boolean): void;
  /** Nothing kept of what the field did not take. */
  forgetUnwritten(): void;
  /** The text before the cursor is to be read before the next text is written, for checkRead: not again after a read that
   *  gave none, till the field tells its cursor. */
  checkAsks(): boolean;
  checkRead(before: string | null): void;
  /** IME Kit threw at a write, which the field may have made all the same: it waits as one not told does. */
  threw(): void;
  /** Return, a command or the app may have changed the field: what waits is not judged. */
  changedPast(): void;
  /** Whether text, the last thrown at, is to be offered elsewhere, the field as read right after: 'yes', 'no', or
   *  'aside' where it cannot be read, till asideNow says; gone: told to have ended. */
  turnedAway(text: string, before: string | null, cursor: number | null, gone: boolean): string;
  /** Milliseconds till judge is to be called with the field as read then; -1 where nothing waits. */
  waitLeft(): number;
  judge(before: string | null, cursor: number | null): void;
  /** The field may have made late what is kept: landed is to be told the text before the cursor, before moved. */
  mayLand(begin: number, end: number): boolean;
  landed(at: number, before: string | null): void;
  /** What the field did not take, as the code row shows it. */
  kept(): string | null;
  /** It was asked for while another write was waited for: writeKept now. */
  keptDue(): boolean;
  writeKept(before: string | null): FieldEdit[];
  /** text was written by edits not made here, in the place of [over] units before the cursor. */
  wrotePast(text: string, over: number): void;
  /** The field's enter key type; null for none: a new line. */
  enter(action: number | null): FieldEdit[];
  /** The field tells its selection: true where the user or the app moved it, not an edit made here. */
  moved(begin: number, end: number): boolean;
}

/** 'reading': deliver it and apply the reply as a key's; 'key': do the held one now, took first; 'unloadable': the text
 *  pack's recognizer cannot load: tell the user and turn 手写 off. Told once a pack, and again at each warmUp of it. */
export interface InkTurn {
  kind: string;
  key: number;
}

/** The toolbar's 手写 works with the input method and the field. */
export function handwritingOffered(method: string, password: boolean): boolean;
/** What is typed goes to quick input, Unicode or a lookup; the input method's label alone is none. */
export function tempMode(aux: string, codeEmpty: boolean, quickInput: boolean): boolean;
/** ... and the keys shown now are written on: tempMode quick input or Unicode, letters shown. */
export function handwritingWritable(method: string, password: boolean, tempMode: boolean, letters: boolean, touchExploring: boolean): boolean;

/** Handwriting on the keys. After up, press, took, deliver and each notice, take turn's steps until it gives null, but
 *  never from within a step (a flag round the loop, cleared in a finally). Each step in a try of its own, what it throws
 *  logged and the next one taken: the engine throws as it does a held key, and what a touch or key handler lets out ends
 *  the process. What notice itself throws is caught and logged, and a loop thrown out of is noticed again.
 *  followed after every answer of the engine's, setMethod's among them. An input method is switched by a key like any
 *  other (press, then took with 'other'), which puts in what is being read first; switched to past the keys, what is
 *  being read and the keys held are dropped.
 *  Nothing is loaded, nor a thread started, before warmUp or the first stroke. Times are in ms of one clock; strokes are
 *  x and y in turn, as given. engine is the one typed with, null for none. */
export class Handwriting {
  /** notice: turn may have something; on this thread, between its other work. */
  constructor(notice: () => void);
  /** An engine was opened, or closed (null): the models are its text pack's, and what was written is dropped. */
  engine(engine: Engine | null): void;
  /** 手写 was turned on, or the keyboard is shown or an engine was opened with it on. What could not load is not tried
   *  again: an 'unloadable' turn, noticed, says so again. */
  warmUp(): void;
  /** Whether the letters are written on now; open: 手写 is on. */
  writes(open: boolean, method: string, password: boolean, tempMode: boolean, touchExploring: boolean): boolean;
  /** The pen up for ms ends a character. */
  setPause(ms: number): void;
  down(engine: Engine | null, x: number, y: number): void;
  /** The points since the last call. */
  moved(points: number[]): void;
  up(now: number): void;
  cancel(now: number): void;
  /** When tick is due, -1 for never; asked again after up, cancel, took, tick and followed. */
  wakeAt(): number;
  /** The strokes of a character the pause ended, to fade. */
  tick(now: number): number[][] | null;
  /** Backspace would take a stroke back: a hold of it that begins now stops short of the field. */
  written(): boolean;
  /** A stroke is under the pen or not read yet, or the pause after the last is still on. */
  busy(): boolean;
  /** All to draw, the one under the pen last. */
  strokes(): number[][];
  /** The keys moved under the ink: it is gone, what it read stays typed. */
  wipe(): void;
  /** Another field, or the keyboard hidden: no reading or held key from before comes after it, so what the caller keeps
   *  of its held keys is forgotten at once (a password's may be among them). */
  restart(): void;
  /** True: do the key now, took first. False: held, a 'key' turn later in the order pressed, or never after a restart or
   *  an input method switched to past the keys (so once a key's turn comes, those before it are forgotten). Every key may
   *  ask: none is held in English, without an engine or where nothing is written. key: a whole number of the caller's, 0
   *  to 2^32 - 1. */
  press(engine: Engine | null, key: number): boolean;
  /** As a key is done: true where it took a stroke back, the engine then not told. action: 'backspace', 'engine' for
   *  another key the engine gets, 'other' for one it does not. */
  took(engine: Engine | null, action: string, now: number): boolean;
  turn(): InkTurn | null;
  /** The reading turn gave; null where the input method writes on no keys, or the engine failed (logged). */
  deliver(engine: Engine, learning: boolean): KeyReply | null;
  /** The same field's input restarting, before the engine's input ends: the ink goes on, its reading taken back from the
   *  engine till toldAgain. */
  goOn(engine: Engine, learning: boolean): KeyReply | null;
  toldAgain(engine: Engine, learning: boolean): KeyReply | null;
  /** The strokes of the piece the engine ended, to fade; null too where it failed (logged). */
  followed(engine: Engine): number[][] | null;
  /** The keyboard is gone; a run going is not waited for. Must be called: notice keeps this one and its models alive. */
  close(): void;
}

/** The user's input methods by Android's names and the one typed with, as Android's host switches them: pinyin and English
 *  at first, pinyin typed with. */
export class InputMethods {
  constructor();
  current(): string;
  enabled(): string[];
  /** The user's list, in order. */
  setListed(list: string[]): void;
  /** Engine.methods(): those listed but not here are passed over. */
  setAvailable(available: string[]): void;
  /** The next one, the first after the last; false with no other. */
  next(): boolean;
  /** One of enabled. */
  choose(name: string): void;
  /** 🌐 at nowMs, quick the setting: after a pause back to the one used before, pressed again soon the next; false with no other. */
  switchQuick(nowMs: number, quick: boolean): boolean;
  /** 中英切换; false with nothing to go to. */
  switchLanguage(): boolean;
  /** 长按空格's 在当前输入法和第一个输入法之间切换; false with no other to go to. */
  switchFirst(): boolean;
  /** The command [name]'s switch to an input method: whether it is in the user's list; null for another command. */
  switchNamed(name: string): boolean | null;
  /** Where 🌐 would go now, nothing changed. */
  quickTarget(nowMs: number, quick: boolean): string | null;
  /** The one in use before the current, kept across restarts. */
  previous(): string | null;
  restorePrevious(previous: string | null): void;
}

/** The input methods on the Rust engine, pinyin at first; every call on the thread that made it. */
export class Engine {
  /** Whether what it learns is kept (false: in memory, the learning directory not writable yet). */
  keeps(): boolean;
  /** Each punctuation key's first mark (the app's table), as the keys and their long presses show it. */
  punctuationKeys(): Record<string, string>;
  /** 清除 of what is typed. */
  clearTyped(learning: boolean): TypedCleared;
  /** It typed again; null where it cannot be. */
  retype(learning: boolean): KeyReply | null;
  /** key: a character as typed, or 'space', 'backspace', 'enter', 'pageUp', 'pageDown', 'left', 'right', 'keypad:<digit>'; tap where the
   *  finger touched it. */
  key(key: string, learning: boolean, tap?: KeyTap): KeyReply;
  /** A held candidate's menu, worded: index on the page shown if paged, else of the whole list. Empty for none. */
  menu(index: number, text: string, paged: boolean, learning: boolean): MenuLine[];
  /** The head of a held candidate's menu, index and paged as menu's; none where its title is all. */
  card(index: number, text: string, paged: boolean): CardHead | null;
  /** A tap on the card's line, on its word's row, and back to the word: what the head shows after it. */
  cardOpen(): CardHead | null;
  cardPick(row: number): CardHead | null;
  cardBack(): CardHead | null;
  /** A talk begins; ended, its text where all of it is in the field, for voiceTold. */
  voiceTalkBegan(): void;
  voiceTalkEnded(): string | null;
  /** Text of the talk's is on its way to the field: the talk, for voiceLanded with the text as it went in (null: dropped),
   *  which answers as voiceTalkEnded. */
  voicePosting(): number;
  voiceLanded(talk: number, text: string | null): string | null;
  /** Text of the talk's put in at once. */
  voiceWrote(text: string): void;
  /** The talk's text for the engine to follow, before the field's text before the cursor read then (null: not read), without
   *  the code; hinted: the hint was said before. */
  voiceTold(text: string, before: string | null, hinted: boolean, now: VoiceAskNow): void;
  /** Any other text put in, the engine's commits too: not null, the field is to be read for voiceAsks. */
  voiceAskPut(text: string, now: VoiceAskNow): number | null;
  /** What to ask, before and after the text around the cursor without the code (null: not read); null for nothing. */
  voiceAsks(window: number, before: string | null, after: string | null, hinted: boolean, now: VoiceAskNow): VoiceAsked | null;
  /** The button of the ask id, and its 撤销; null where another ask took its place. */
  voiceRemember(id: number): VoiceRemembered | null;
  voiceForget(id: number): void;
  /** Input finished in the field, or it became one that does not ask. */
  voiceAskReset(): void;
  /** A tap on the line id of the menu last asked for. */
  menuAct(id: number): MenuDone;
  /** 撤销 of the act whose undo was token. */
  undoAct(token: number): MenuDone;
  /** The index-th candidate, as candidates counts; nothing is picked where it no longer is text. */
  pick(index: number, text: string, learning: boolean): KeyReply;
  /** A tap on the code row, before its code point at. */
  moveCursor(at: number): KeyReply;
  /** A tap within the code: as moveCursor, the syllable there listed alone. */
  tapCode(at: number): KeyReply;
  /** 联想's words put away, what the engine knows of the text kept. */
  dropPredictions(): KeyReply;
  /** Whether to say now, this once, that the input method in use orders by the user's picks since the upgrade. */
  takeOrderNotice(learning: boolean): boolean;
  /** The input methods the text pack has the data for, by Android's names ('engine-pinyin', 'engine-wubi', …,
   *  'keyboard-us'; 'engine-t9' is pinyin's nine keys). */
  methods(): string[];
  /** Whether the text pack has 五笔 98's tables; without them WubiVersion 98 types 86's. */
  hasWubi98(): boolean;
  /** AuxCode's values whose table the text pack does not have (all but 自然码 before v5). */
  auxCodesLacking(): string[];
  /** Types with name (one of methods) from now on: what is typed goes in as Return commits it. Null where it was the
   *  input method already. */
  setMethod(name: string, learning: boolean): KeyReply | null;
  /** The input method typed with. */
  method(): string;
  /** The table typed with, as its keyboard shows it; null for another input method. */
  /** compact: 紧凑 height, which is too low for all the roots. */
  tableBoard(compact: boolean, shown: string, own: boolean): TableBoard | null;
  /** The text before the cursor where the engine did not put it: a field started, the cursor moved, text typed past the
   *  engine, another input method. 64 characters of it are enough; not for a field that must not be read. */
  field(before: string, after: string | null, selected: boolean, started: boolean, learning: boolean): void;
  /** The cursor moved, and [field] tells at once where to. */
  moved(): KeyReply;
  /** 自定义短语 and 常用词 deleted from a held candidate are written under the data group's [host] directory. */
  keepLists(host: string): void;
  /** Pinyin by the nine keys or by letters; what is typed is dropped. */
  setNine(nine: boolean): KeyReply;
  /** count candidates of the whole list from the from-th, fewer at its end: the expanded candidates. */
  candidates(from: number, count: number): string[];
  /** candidates with their readings and hints, as KeyReply's. */
  candidatesRead(from: number, count: number): CandidatePage;
  /** What the index-th of candidates says now, of variables; null for another. */
  candidateNow(index: number): string | null;
  /** 快速输入's open list's folders to view it by ('' 未分类): none where its entries are all in one, or a key is typed. */
  quickListFolders(): string[];
  /** The candidates (of the whole list) of folder's entries, ＋添加 last. */
  quickListRows(folder: string): number[];
  /** Whether the input method reads a glide. */
  glides(): boolean;
  /** Strokes drawn (the keys 'stroke:h' s p n z) keep some of what is offered: 笔画筛选. */
  filtersByStrokes(): boolean;
  glide(path: number[], centres: number[], shift: boolean, capsLock: boolean, learning: boolean): KeyReply | null;
  /** The whole list's first candidate committed and the rest of what is typed dropped. */
  commitFirst(learning: boolean): KeyReply;
  reset(): KeyReply;
  /** As reset, but what is written on the keys goes in: the user moved the cursor or put the keyboard away. */
  endInput(): KeyReply;
  setOffset(offsetMs: number): void;
  /** Off in a password's, a URL's or an email's field: English's keys type themselves there, the rest as anywhere. */
  setWordHints(on: boolean): void;
  /** The field is a terminal's (fieldIsTerminal): marks half width till turned there, nothing learned, English as it is. */
  setTerminal(on: boolean): void;
  /** Whether a space or a mark may put English's word in place of the one typed. */
  setCorrects(on: boolean): void;
  /** level 'LOW', 'MEDIUM' or 'HIGH' (which sentence models run where ModelLevel is Auto) and options by the settings
   *  schema's keys ('Fuzzy/Z_ZH', 'ShuangpinProfile', 'Wubi/Hint', …), a flag 'True' or 'False'; every other setting
   *  Android's default, and one whose key or value the schema does not have (logged). */
  setOptions(level: string, options: Record<string, string>): void;
  /** Android's 清空学到的: what was learned and the habits with it; with all, the user's words, pins and blocks too
   *  (back to as installed). False if there is nothing to clear yet (the learning not there before the first
   *  unlock); throws if the record could not be written. */
  clearLearned(all: boolean): boolean;
  /** 清掉最近: span TenMinutes, Hour or Today. The minute since the epoch cleared from and what to say; null where
   *  clearLearned answers false. */
  clearRecent(span: string): RecentCleared | null;
  /** All there is to test the system's fonts for. */
  fontAsks(): FontTexts;
  /** Those of fontAsks the fonts lack: no candidates from now on. */
  fontsLack(lacking: FontTexts): void;
  /** The user's custom phrases as formatPhrases wrote them (empty: none, the built-in ones alone), 常用词 as
   *  formatCommonWords did, and 生僻字屏蔽 as RareChars.updated did (empty: off). */
  setAdditions(phrases: string, commonWords: string, rareChars: string): void;
  /** 并入基础词库: the dictionaries in dir (host data's pinyin/dictionaries) as the app compiled them, read in when they changed; false when they did not. */
  setDictionaries(dir: string): boolean;
  /** The user's words of kind ('added', 'learned', 'blocked') as the word page lists them. */
  userWords(kind: string): UserWord[];
  /** The reading the dictionary gives text, null when it has none (Android's pinyinOf). */
  pinyinOf(text: string): string | null;
  /** 添加词, or with block 屏蔽一个词; pinyin blank reads the word's own. */
  putWord(text: string, pinyin: string, block: boolean): WordPutting;
  /** Deletes words as listed of kind: added ones untypeable, learned forgotten, blocked shown again. */
  removeWords(kind: string, words: UserWord[]): WordsRemoved;
  /** The words undo (WordsRemoved's) removed, back as they were: 'done', 'gone' (an hour on, or cleared), 'failed' or 'full'. */
  undoRemoval(undo: string): string;
  /** 编辑: word, listed of kind, made the added word text pinyin; the old one as it was unless 'put'. */
  editWord(kind: string, word: UserWord, text: string, pinyin: string): WordPutting;
  /** What the user set on words, of list ('pins', 'no_predict', 'demoted', 'table_blocks'), as Android lists it. */
  listItems(list: string): LearnedItem[];
  /** Takes items as listed off list. How many were there. */
  removeItems(list: string, items: LearnedItem[]): number;
  /** Android's 导出: the whole user library as a learning backup into the file to. */
  exportWords(to: string): Exported;
  /** Android's 退回恢复前: the learning as it was before the last restore was merged in. */
  revertWords(): void;
  /** Once a restore was merged as an engine opened on dir: its imported words past the keyboard's memory taken back, how
   *  many. */
  trimRestored(dir: string): number;
  /** Imports from, which prepareImport wrote of the file named name and said holds words (undefined: a backup). One
   *  that throws may have done part of it; importing it again does the rest. */
  importPrepared(from: string, name: string, words: number | undefined): ImportDone;
  /** 导入的词: the lists imported, the newest first, those with nothing left to undo left out. */
  importBatches(): ImportBatch[];
  /** 学习备份's 自动备份, told at an opening before anything is typed. */
  setAutoBackup(on: boolean): void;
  keptBackups(): KeptBackups;
  /** Merged with what is learned, as a backup's file is. */
  restoreKept(name: string): KeptRestored;
  deleteBackup(name: string): void;
  /** 英文词库: typed lately or kept, most typed first. */
  englishWords(): EnglishWord[];
  /** False for what English cannot type. */
  addEnglishWord(text: string): boolean;
  /** undoRemoval takes its undo. */
  forgetEnglishWords(texts: string[]): WordsRemoved;
  /** 恢复自动改. */
  restoreEnglishCorrection(texts: string[]): void;
  /** 退回恢复前: 'restored' or 'unsaved'. */
  revertRestore(): KeptRestored;
  /** 撤掉这批: batch as listed, the user's own words staying. How many went. */
  dropImport(batch: ImportBatch): number;
  /** 「用我的输入习惯」: off, nothing is learned and nothing learned is used, the blocks apart. An engine opens with it on. */
  setUseHabits(on: boolean): void;
  /** 九键's 按键字母, t9_letters as Android stores it: the nine keys type by them, quick input's keys too. Not mid-word. */
  setNineLetters(text: string): void;
  /** The letters' groups of pinyin's layout where they are its own, null for none. Not mid-word. */
  setOwnKeys(groups: string[] | null): void;
  /** 句首自动大写: whether a word offered at a sentence's start has a capital. Not mid-word. */
  setSentenceCaps(on: boolean): void;
  /** True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
   *  can be written: close it and open another, which reads the learning there. */
  userDirReady(): boolean;
  /** 快速输入 opened with the files as they are now; those it was last given where they do not read. */
  quickPhrase(phrases: QuickPhrases, learning: boolean): KeyReply;
  /** The menu of 快速输入's entry at index of its whole list; null for ＋添加. */
  phraseMenu(index: number): PhraseMenu | null;
  /** One deleted or put back from its open list: the list as it is now. */
  phrasesChanged(phrases: QuickPhrases): KeyReply;
  /** Whether learning was set aside unread since the last ask (Android's RecordStore.KeptAside). */
  takeKeptAside(): boolean;
  /** Whether the disk refused something learned or a list since the last ask. */
  takeUnkept(): boolean;
  /** The keyboard was put away: what was learned is given a moment to be written. */
  hidden(): void;
  /** Whether what is learned now is written to the disk. */
  learningSaved(): boolean;
  /** The changes the disk did not take so far: more after one than before it, and that one was not saved. */
  refused(): number;
  /** Unicode input opened: characters by code or name. */
  unicode(learning: boolean): KeyReply;
  /** After a pick in 快速输入: when its phrase was last used, written. */
  keepPhrases(phrases: QuickPhrases): void;
  /** As it opens: the settings files [phrases] has given to its host (简繁 as it was left). */
  giveConfs(phrases: QuickPhrases): void;
  /** The toggles the input method offers now (trad_simp, full_width, punctuation), in the bar's order; none in English. */
  barToggles(): BarToggle[];
  /** The toggle of that bar key turned over, null where it is not offered; keepPhrases writes what it keeps. */
  flipToggle(key: string): KeyReply | null;
  /** A hardware key (code the system's, mods HardwareKeys'); null for one the engine has no key for, the app's. */
  hardwareKey(code: number, mods: number, learning: boolean): HardwareReply | null;
  /** Candidates a page at a time while a hardware keyboard types, else the whole list. */
  hardwarePaging(paged: boolean): KeyReply;
  /** Shift+Delete: the highlighted candidate deleted or what it learned forgotten; null where it has none. */
  forgetHighlighted(learning: boolean): MenuDone | null;
  /** 切词 of a clip: its first most units, at the model's words. */
  clipPieces(text: string, most: number): ClipPieces;
  /** 删除前一个词: how many units of [before] go. */
  wordBefore(before: string): number;
  /** A search over clips, by the engine's readings. */
  clipSearch(): ClipSearch;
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

/** A 常用词 as its page lists it: keys what it is typed by, the last on full pinyin's 26 keys alone with fullOnly. */
export interface CommonWord {
  text: string;
  pinyin: string;
  replacements: string[];
  keys: string[];
  fullOnly: boolean;
}

/** A line not imported, by number from 1, with its CommonWords.Problem. */
export interface SkippedLine {
  line: number;
  text: string;
  problem: string;
}

/** The list as it would be, and what came of the file; full the words without room. */
export interface CommonImport {
  list: CommonWord[];
  added: number;
  updated: number;
  skipped: SkippedLine[];
  full: string[];
  /** How many lines and words in all; skipped and full have the first few. */
  passed: number;
}

/** The user's common words file (8 MB, 20,000 lines at most) laid over list off the calling thread, its words' pinyin from
 *  the pack in fd, as openRareChars takes it. Every fd is the caller's to close once this returns. */
export function importCommonWords(fd: number, offset: number, length: number, list: CommonWord[], file: number): Promise<CommonImport>;

/** A dialog's fields read: the word, or the CommonWords.Problem with them. */
export interface CommonChecked {
  word?: CommonWord | null;
  problem: string;
}

/** The common words file's words; null for a later version's, which is not to be shown, nor saved over. */
export function commonWords(text: string): CommonWord[] | null;

export function checkCommonWord(text: string, pinyin: string, replacements: string[]): CommonChecked;

/** list as the common words file, the lines file has that are not words kept. Throws for a later version's. */
export function formatCommonWords(list: CommonWord[], file: string): string;
/** 常用词's file ([common]) or 自定义短语's under [host], written over with a page's [text]: false, nothing written, where it is
 *  no longer [was], what the page read. */
export function putList(host: string, common: boolean, was: string, text: string): boolean;

/** The text of a file the user picked: UTF-8, GB18030 (GBK) or UTF-16. Throws for one that is no text, a picture say. */
export function pickedText(bytes: Uint8Array): string;

/** An import's phrases to go after the list, how many more had no room, and the most a list is filled to. */
export interface CustomPhrasesImport {
  added: CustomPhrase[];
  over: number;
  most: number;
}

/** bytes, a file the user picked, as far as list does not have its phrases yet. Throws for one that is no text. */
export function importCustomPhrases(list: CustomPhrase[], bytes: Uint8Array): CustomPhrasesImport;

/** The place typed in the phrase page's field: 1 for no number and for 0. */
export function phraseOrderTyped(typed: string): number;

/** phrases as the phrase file, for customPhrases and Engine.setAdditions. */
export function formatPhrases(phrases: CustomPhrase[]): string;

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

/** A word of 英文词库: neverCorrected no longer corrected (added, or put back once), added by hand. */
export interface EnglishWord {
  text: string;
  count: number;
  neverCorrected: boolean;
  added: boolean;
}

/** A word the user pinned, put back (往后排) or blocked under keys, or a prediction off after prev (empty: a whole phrase,
 *  off everywhere); form and scheme name the keyboard the keys (shown as the user reads them) are typed on, old one no
 *  longer read. */
export interface LearnedItem {
  text: string;
  reading: string;
  prev: string;
  kind: string;
  keys: string;
  shown: string;
  form: string;
  scheme: string;
  old: boolean;
}

/** What Engine.putWord did: outcome 'put' (pinyin the one used), 'unknown' (no reading found) or 'invalid'. */
export interface WordPutting {
  outcome: string;
  pinyin?: string;
}

/** How many words Engine.removeWords or forgetEnglishWords found; no undo where the disk refused it, nothing deleted. */
export interface WordsRemoved {
  count: number;
  undo?: string;
}

export interface WordListing {
  places: number[];
  said: string;
}

/** A word page's words of one kind, each told apart by its place. */
export class WordRows {
  /** When the keyboard listed them, 0 for never. */
  at(): number;
  listed(query: string, recentFirst: boolean, unusedOnly: boolean): WordListing;
  row(place: number): UserWord | null;
  /** Its lines; held: RareChars.heldIn of its text. */
  detail(place: number, held: string[]): string;
  editable(place: number): boolean;
  picked(places: number[]): UserWord[];
  /** Where the words at places of before are here. */
  followed(before: WordRows, places: number[]): number[];
  /** Finds the words the tables among ims cannot type, for detail, off the calling thread; the pack as Opener.within
   *  takes it, options as Engine.setOptions. Every fd is the caller's to close once this returns. */
  findCutShort(fd: number, offset: number, length: number, lent: LentFile[], ims: string[], options: string[][], rareChars: string): Promise<void>;
}

/** The words of kind in the lists the keyboard wrote, the app's ops past done as if done; off the calling thread. */
export function openWordRows(lists: string, ops: string, done: number, kind: string): Promise<WordRows>;

/** What the word form says of the characters held; '' for none. */
export function heldSaid(held: string[]): string;

/** Whether pinyin reads text, a syllable a character. */
export function wordReads(text: string, pinyin: string): boolean;

/** A list imported: day days since the epoch, left words not the user's yet. */
export interface ImportBatch {
  id: number;
  file: string;
  day: number;
  left: number;
}

/** An export made: install this install's id, as prepareImport gives a backup's; empty when the library had nothing in
 *  it. */
export interface Exported {
  install: string;
  empty: boolean;
}

/** What Engine.importPrepared did: outcome 'words' with the counts, 'restored' (a backup merged in, dropped of its
 *  imported words past the keyboard's memory), 'undropped' (those past it not let go), 'unsaved' (some of it in memory
 *  alone: open another engine before importing it again), 'full' (no room with those imported before) or 'gone' (no
 *  such file). */
export interface ImportDone {
  outcome: string;
  imported: number;
  added: number;
  blocked: number;
  unread: number;
  dropped: number;
}

/** A word list's layout by DictionaryFormat.Detected's names; charset empty for UTF-8. */
export interface PickedList {
  rime: boolean;
  charset: string;
  pinyinFirst: boolean;
  reading: string;
  weight: string;
  words: number;
  textOnly: number;
  unread: number;
}

/** What prepareImport found: outcome 'backup' (made then by that install, 0 and '' for an older build's), 'words' with
 *  how many, or 'refused' with the reason: a DictionaryFormat.Reason's name, 'BACKUP' (not a whole backup), 'WORDS' (too
 *  many) or 'IO' with the message. */
export interface PickedFile {
  outcome: string;
  reason: string;
  message: string;
  made: number;
  install: string;
  words: number;
  list?: PickedList | null;
}

/** Reads the picked file in fd, named name, through off this thread and writes out for Engine.importPrepared; refused,
 *  there is nothing at out. fd stays open until it settles, the caller's to close. */
export function prepareImport(fd: number, name: string, out: string): Promise<PickedFile>;

/** outcome: imported, cancelled or refused (said: why, for the user); newer: the version of the newer pack it took the place
 *  of, 0 for none. */
export interface PackImported {
  outcome: string;
  version: number;
  newer: number;
  said: string;
}

/** One import of a text pack, watched from the page while it runs. */
export class PackImport {
  constructor();
  /** The pack in fd (the caller's to close once this returns) into the data group's dir, free bytes free there, off this
   *  thread: every byte checked as Android's import does, then put in the old one's place in one step. Until then the old
   *  pack is as it was, whatever stops this; a kill leaves text.youmopack.part, the app's to delete at its start. One no
   *  newer than own, the version of the app's own pack (0: none that works), is refused. */
  run(fd: number, dir: string, free: number, own: number): Promise<PackImported>;
  /** From 0 to 1. */
  progress(): number;
  cancel(): void;
}

/** The newer text pack in the data group's dir the one in fd (the caller's to close) would replace, to be asked about before
 *  its import: the version there, then fd's; empty for nothing to ask, or one the import refuses. own as run's. */
export function packReplacing(fd: number, dir: string, own: number): number[];

/** Which pack fd (the caller's to close) has, by its signed manifest: 'text', 'voice', or '' for no pack of ours. */
export function packKind(fd: number, root: string): string;

/** Both packs in the data group's dir read through off this thread where that is due, once after an import, then every 30
 *  days while charging: whether either turned out damaged, which its state says from then on. */
export function verifyPacks(dir: string, charging: boolean): Promise<boolean>;

/** Whether verifyPacks found the text pack at path damaged. */
export function packDamaged(path: string): boolean;

/** gate: empty for a pack this build opens, else unsigned, needsUpdate, needsNewerApp (version: the one the gate names),
 *  damaged or later (it does not read now), and said why. standing: an imported one's beside the app's own, newer (used),
 *  spare (of no use, to be deleted) or kept (not used, left); empty for the app's own. */
export interface PackState {
  gate: string;
  version: number;
  size: number;
  said: string;
  standing: string;
}

/** The imported pack at path, its signature checked again by this build's keys, beside the version of the app's own (0: none
 *  that works). */
export function packState(path: string, own: number): PackState;

/** The app's own pack in fd from offset for length bytes, as getRawFdSync gives it, checked the same. */
export function packStateWithin(fd: number, offset: number, length: number): PackState;

export interface PacksSwept {
  pack: boolean;
  part: boolean;
  /** An import holds one of them: to be asked again. */
  held: boolean;
}

/** The imported pack in the data group's dir deleted if it is of no use beside the app's own version, and what an import killed
 *  left there: which of them were. Never one an import holds, which is not waited for. The keyboard's, once it has its engine. */
export function sweepPacks(dir: string, own: number): Promise<PacksSwept>;

/** Whether no engine is on the learning directory dir: one that opened while another still was (keeps() false) is then
 *  closed and opened again. */
export function learningFree(dir: string): boolean;
/** Whether a restored backup's learning in dir did not read and is still to be told: true once. */
export function restoreUnread(dir: string): boolean;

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
  /** How the bar's candidates and buttons look, and a picker's categories (side: the
   *  symbol panel's, else the emoji's in the bar); null where the theme does not read. block: 首选词加底色. */
  barLook(scenes?: string[], block?: boolean): SceneBarLook | null;
  /** What else it writes for the bar and the panels; scenes as barLook's. */
  shellLook(scenes: string[]): SceneShellLook | null;
  windowLook(scenes: string[], top: boolean): WindowLook | null;
  /** The system's row under the docked keyboard, whose ground is base; null where the theme does not read. */
  systemRowLook(scenes: string[], base: number): SystemRowLook | null;
  pickerLook(side: boolean, scenes?: string[]): ScenePickerLook | null;
  /** Handwriting on the keys; null for a theme not read. scenes as barBase's. */
  written(scenes: string[]): SceneWritten | null;
  /** The theme's key sounds by class, then each file of single keys once (fx_door.rs), each with whether its file may be loaded:
   *  read and checked off this thread. */
  sounds(): Promise<ThemeSound[]>;
}

/** One of a theme's sounds: letter, function, space, enter or backspace, or keys, a file of single keys. */
export interface ThemeSound {
  key: string;
  path: string;
  ok: boolean;
}

/** What a press plays: the key's own sound, else the theme's of class key, else the keyboard's click; volume 0–1, below 0 the stream's own. */
export interface SoundChoice {
  own: boolean;
  theme: boolean;
  key: string;
  volume: number;
}

/** What a press of a key of layout sound= layoutSound and kind plays: own whether its own sound is loaded (none where
 *  it has none), given the theme's classes (none unless 按键音音色 follows the theme), loaded those loaded, percent
 *  按键声音量 (0 the default). */
export function keySound(own: boolean | undefined, layoutSound: string, kind: string, given: string[], loaded: string[], percent: number): SoundChoice;

/** Each particle's flight from the press, x then y in px, as Android draws it for the same seed. */
export function particleEnds(count: number, spread: number, seed: number): number[];

/** The ink's colour as 0xAARRGGBB and width, and the alpha of the texts and icons of the keys written on. */
export interface SceneWritten {
  color: number;
  widthDp: number;
  faded: number;
}

/** Colours 0xAARRGGBB; radius (top left, top right, bottom right, bottom left; 1000: round) and inset (top, right, bottom,
 *  left) in dp. */
export interface BarWordLook {
  fill?: number;
  pressed: number;
  color: number;
  labelColor: number;
  commentColor: number;
  font?: string;
  weight: number;
  radius: number[];
  inset: number[];
}

/** labels: a number or a dot before each of the first 16, '' for none. panel: the expanded page's ground, absent where the
 *  keyboard's shows. keysPercent: the keys' height of the screen's, upright and turned, where the theme says. */
export interface BarIconPercent {
  name: string;
  percent: number;
}

export interface SceneBarLook {
  first: BarWordLook;
  plain: BarWordLook;
  labels: string[];
  padding?: number[];
  gapDp: number;
  heightPercent: number;
  divider?: number;
  panel?: number;
  preedit: number;
  icon: number;
  /** The buttons' icons, % of the app's size, and those of the ones set apart, by icon name. */
  iconPercent: number;
  iconPercents: BarIconPercent[];
  keysPercent?: number[];
  /** The theme's side and bottom paddings, dp upright and turned. */
  sideDp?: number[];
  bottomDp?: number[];
}

/** Absent where the theme writes nothing. Corners in vp as BarWordLook's; no sideRadius: a circle. */
export interface SceneShellLook {
  cursor?: number;
  toolFill?: number;
  toolOnFill?: number;
  toolOnIcon: number;
  toolRadius?: number[];
  toolPressed?: number;
  clipboardFill: number;
  clipboardColor: number;
  clipboardRadius?: number[];
  editingFill?: number;
  editingRadius?: number[];
  voiceFill?: number;
  voiceBlurDp?: number;
  /** The wave of a talk, and the pill it is in. */
  wave?: number;
  waveFill?: number;
  sideFill?: number;
  sideIcon?: number;
  sideRadius?: number[];
  sidePressed?: number;
}

export interface ScenePickerLook {
  fill?: number;
  side?: number;
  text: number;
  shownSide?: number;
  shownText: number;
  /** The theme writes some of it. */
  written: boolean;
}

/** Px from the bar's left, the text's from the cell's. cut: shown up to there with "…", -1 whole. scale: below 1 where the
 *  text is wider than its room. */
export interface BarCell {
  left: number;
  width: number;
  textLeft: number;
  textWidth: number;
  cut: number;
  scale: number;
}

/** words: where their room ends. ⌄ is button px wide at the bar's right end whether shown or not, 联想's × as wide left of
 *  it. more: behind ⌄. */
export interface BarRow {
  height: number;
  words: number;
  button: number;
  cells: BarCell[];
  more: boolean;
}

/** Lays out the bar in a theme's look. */
export class BarLayout {
  constructor(look: SceneBarLook, text?: BarText);
  /** The list's first words on a bar width px wide, total and lead as KeyReply's; handwriting: with its button. ask: the
   *  width in px of the word-th up to end, with its label and comment (line; "…" after it where it is cut) or alone; at
   *  -1, of its label and comment alone, or of "…". */
  row(width: number, density: number, predicting: boolean, handwriting: boolean, lead: number, english: boolean, words: string[],
    total: number, ask: (word: number, end: number, line: boolean) => number, petStart?: number, petEnd?: number): BarRow;
}

export interface GridPlace {
  left: number;
  width: number;
  row: number;
  divided: boolean;
}

/** The expanded page's cells. */
export class CandidateGrid {
  constructor(width: number, landscape: boolean, density: number, look: SceneBarLook, text?: BarText);
  /** The words from the from-th on, the first of a row, laid out and answered; ems: each one's width in its text size. */
  goOn(from: number, ems: number[]): GridPlace[];
  /** Whether the page keys, up and down, do something in a view height px tall scrolled by scrolled. */
  pages(scrolled: number, height: number): boolean[];
  /** Where the page key scrolls to. */
  paged(down: boolean, scrolled: number, height: number): number;
}

/** The expanded page's list in a page that wide, its keys after it. */
export const gridWidth: (page: number) => number;
/** The px of a bar button's icon drawn dp vp at 100%: percent of it, no more than a slot cell px wide in a row row px high
 *  holds. */
export const barIconSide: (dp: number, percent: number, cell: number, row: number, density: number) => number;
/** The expanded page's bar under the list and keys, the list's rows row px high. */
export const filterBarHeight: (row: number) => number;
/** What that bar filters im's candidates by: 0 none (no bar), 1 strokes, 2 tones and strokes, 3 lone characters alone. */
export const filterBar: (im: string) => number;

/** Which face the bar has (idle, candidate, title) and what its ⌄ does (opens, closes, hidden). */
export class BarFaces {
  typed(preeditEmpty: boolean, candidatesEmpty: boolean): void;
  panel(open: boolean): void;
  laidOut(more: boolean): void;
  expanded(open: boolean, more: boolean): void;
  face(): string;
  expand(): string;
}

/** Px: the keys' height, the bar's, the room over the keyboard for the code and a notice; side, bottom: px; compact:
 *  紧凑's smaller text and no corner marks. */
export interface KeyboardRoom {
  keys: number;
  bar: number;
  above: number;
  side: number;
  bottom: number;
  compact: boolean;
  /** The code row's in the keyboard, px: the bottom of above. */
  code: number;
}

/** 大小与样式's sizes as stored: % for the height, dp for a padding, each upright then turned. */
export interface SizeSettings {
  heightFollow: boolean;
  height: number[];
  sideFollow: boolean;
  side: number[];
  bottomFollow: boolean;
  bottom: number[];
  /** 贴底, or 自己调: bottom is counted from the screen's edge. */
  bottomFlush: boolean;
  /** A way up 自己调's slider was not moved for: what it keeps over the system's row, upright and turned; -1 none. */
  bottomOver?: number[];
  text?: BarText;
  /** 编码行 嵌在键盘里: its dp over the bar; none where it floats. */
  codeDp?: number;
}

/** 候选字号 in sp, 候选词注音 (Off, Pinyin, Zhuyin) and 候选栏最多显示几个词 (Auto, Three…; none: 自动) as stored. */
export interface BarText {
  textSp: number;
  reading: string;
  count?: string;
}

/** below: the system's row under the keys, px; sizes: none for their defaults; handle: the docked keyboard's strip
 *  (始终显示悬浮条), px. */
export const keyboardRoom: (wide: number, high: number, below: number, density: number, look?: SceneBarLook,
  sizes?: SizeSettings, handle?: number) => KeyboardRoom;
/** The code row's dp in the keyboard over the keyboard shown (boardShown's). */
export const codeStripDp: (shown: string) => number;
/** The dp of the code's strip over the app where the syllables are beside the code, over the keyboard shown
 *  (boardShown's); 0 where they are not in the row. */
export const syllableStripDp: (shown: string) => number;
/** A tap at UTF-16 offset of the code row (aux, then the code with its cursor drawn; cursor -1 for none): the code
 *  point the cursor goes before, for Keyboard.moveCursor. */
export const codeTapAt: (offset: number, cursor: number, aux: number, preedit: string) => number;
/** The code row grown for editing: touched now, or was with the cursor amid the code (cursor -1: at its end). */
export const codeRowEnlarged: (was: boolean, touched: boolean, empty: boolean, cursor: number) => boolean;
/** The toolbar as tall as the code row over it and the bar: the setting on, the row empty and the bar showing the
 *  toolbar. */
export const toolbarFills: (on: boolean, rowInKeyboard: boolean, rowEmpty: boolean, toolbarShown: boolean) => boolean;
/** The grown row's height (vp) and its text's size times the normal one's. */
export const codeRowEnlargedSize: () => number[];
/** What the magnifier shows before the cursor at code point cursor and after it. */
export const codeMagnified: (code: string, cursor: number) => string[];
/** The magnifier's left and top (vp): own its width and height, row the code row's top and bottom. */
export const codeMagnifierAt: (x: number, own: number[], row: number[], roomTop: number, width: number, gap: number) => number[];
/** The env's keyStyle (JSON) for the key_*_choice settings as stored; null when all follow the theme. */
export function keyStyle(border: string, across: string, upDown: string, radius: string): string | null;
/** The window's scenes the bar's look is asked with; keyStyle as keyStyle() gives it. */
export function windowScenes(landscape: boolean, compact: boolean, keyStyle?: string): string[];
/** Where a notice ends over the keyboard from above down, px, how many lines its words may take and its least height;
 *  code: typed on the floating strip. */
export interface NoticeRoom {
  bottom: number;
  lines: number;
  least: number;
}
// line: px of a line of the notice's words as drawn; codeDp: the code strip's height, 0 with none
export const noticeRoom: (density: number, above: number, codeDp: number, line: number) => NoticeRoom;
/** The floating strip's top where it holds a label width px wide alone, past the notice (left, top, right, bottom); null:
 *  not shown, no room there. */
export const labelTop: (density: number, above: number, width: number, notice: number[]) => number | null;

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
  /** The animated file it is cut from, where the theme has it move. */
  moving?: string;
}

/** A moving picture's frames: each one's time on the screen (ms), and how many times over they play (0 for ever). */
export interface MovingFrames {
  delays: number[];
  plays: number;
}

/** The frames of the animated WebP file by its header; null past a theme's limits, and it is drawn still. */
export function movingFrames(file: string): MovingFrames | null;
/** How much (%) what shows a moving picture at brightness % darkens the frames under it, themselves at board %. */
export function seeThroughDarken(board: number, brightness: number): number;

/** A layout and the fragments it includes (by id), each as its file's text. */
export class SceneLayout {
  constructor(layout: string, fragments: Record<string, string>);
  /** Its named keys' built-in long-press lists, the letters' as caps has them; semicolon: 双拼's scheme types ;. */
  keyLists(caps: boolean, semicolon: boolean): KeyList[];
  /** Its keys' corners as the env's `marks`, with the user's key_swipes at clock; null for a layout not read. */
  marks(punctuation: Record<string, string>, swipes?: string, clock?: number): string | null;
  /** What its keys are read with, as the env's `alts`; letters: a table's names or roots are on them; up, down: the swipes on. */
  readings(punctuation: Record<string, string>, swipes: string, caps: boolean, letters: boolean, up: boolean, down: boolean): Record<string, string>;
  /** A layout of the user's, its file's text, what it includes the app's. */
  static user(text: string): SceneLayout;
  /** The app's board `name` with its panel's place; null for a board with none. */
  static panel(name: string): SceneLayout | null;
}

/** The boards a theme brings layouts of, each read as it is asked for. */
export class ThemeBoards {
  constructor(dir: string);
  /** Its board `name` or layout of that id; null where the app's is drawn. */
  layout(name: string): SceneLayout | null;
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
  /** By item, the text of variables it was filled in from ('': none); none where no item has any. */
  templates?: string[];
  /** Its popup is the same left to right on every screen (九键's 1). */
  centred?: boolean;
}

/** What the keys depend on that changes while the keyboard shows: upAt/downAt KeyMarkPosition's names, roots a table's by
 * letter where the keys show them, clock yyyyMMddHHmmss. */
export interface KeysState {
  caps: boolean;
  punctuation: Record<string, string>;
  roots?: Record<string, string>;
  letterCorners: boolean;
  up: boolean;
  down: boolean;
  upAt: string;
  downAt: string;
  clock: number;
  /** 左滑, 右滑 as they take effect; none: off. */
  left?: boolean;
  right?: boolean;
  /** As upAt; none: Left, Right. */
  leftAt?: string;
  rightAt?: string;
  /** The nine keys' column, which 1 goes by: scroll_lists as stored, English's, the field (url, email or another). */
  scrollLists?: string;
  english?: boolean;
  field?: string;
}

/** A layout's keys with the user's key_lists and key_swipes (board's KeyResolver): long presses, swipe firsts, corners. */
export class KeyResolving {
  setState(state: KeysState): void;
  lists(): KeyList[];
  /** The variables texts of the marks drawn. */
  drawnTemplates(): string[];
  /** The env's marks, as JSON. */
  marks(): string;
  /** The env's alts. */
  readings(): Record<string, string>;
  /** The characters the keys are set to press, for tableExtra and 微软's `;`. */
  pressed(): string;
}

/** Null for a layout not read; lists undefined where key_lists is unset; semicolon: 双拼's scheme types ;. */
export function keyResolving(layout: SceneLayout, lists: string | undefined, swipes: string, semicolon: boolean, split: boolean): KeyResolving | null;

/** An item of variables' template filled in at clock (yyyyMMddHHmmss) as it is typed. */
export function fillIn(template: string, clock: number): string;

/** A scroll column's item: how (key, as-is, keypad, command) a tap types text. */
export interface ScrollCell {
  label: string;
  text: string;
  how: string;
  /** The list it is in and where in it: its menu's place. */
  list: string;
  index: number;
  /** The variables text label and text were filled in from, or '': what a tap types is filled in then. */
  template: string;
}

/** What is on screen filled in from variables, to redraw as it changes: clock yyyyMMddHHmmss, ms since the epoch. */
export class LiveTexts {
  constructor();
  /** by shows templates from now on, none for nothing of variables; clock as read before they were filled in. */
  show(by: string, templates: string[], clock: number): void;
  seen(seen: boolean): void;
  /** Those to draw again. */
  turn(clock: number): string[];
  /** From ms to when a text in sight may change; -1: no timer. */
  wait(ms: number): number;
}

/** A custom phrase's value as its editor shows it, 使用变量 ticked or not, and as it is stored again. */
export interface PhraseForm {
  text: string;
  ticked: boolean;
}

export function phraseForm(value: string): PhraseForm;
export function phraseValue(text: string, ticked: boolean): string;

/** A scroll column's items from scroll_lists; null for the syllables. kind: scroll or nine-side. */
export function scrollCells(store: string, kind: string, list: string | undefined, field: string, ime: string,
  composing: boolean, punctuation: Record<string, string>, password: boolean, clock: number): ScrollCell[] | null;

/** A scroll column's long press menu: op front, edit or remove; enabled false shown faded. */
export interface ScrollMenuEntry {
  op: string;
  enabled: boolean;
}

/** A pick's scroll_lists to write, and the whole text before and after it for its undo. */
export interface ScrollMenuChange {
  store: string;
  before: string;
  after: string;
}

/** The menu on list's item at index of store; empty where it is gone. */
export function scrollMenu(store: string, list: string, index: number, readOnly: boolean): ScrollMenuEntry[];

/** op picked in the menu opened over opened, done on now; null where nothing changes. */
export function scrollMenuChange(opened: string, now: string, list: string, index: number, shows: string | undefined,
  op: string, readOnly: boolean): ScrollMenuChange | null;

/** The change's undo on now; null where the list changed since. */
export function scrollMenuUndone(now: string, list: string, before: string, after: string, readOnly: boolean): string | null;

/** The item a scroll column comes to rest on, its first in view: the nearest whole one. */
export function scrollRestItem(scrolled: number, itemSize: number, count: number, show: number): number;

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

/** The scene of layout in theme for envJson (env_json's) as bytes, the encoding Android's SceneBytes reads: the format
 *  (1), then tag 0 and the scene, 1 and the problems that refused it, or 2 and the texts measurer is to be told before
 *  asking again. */
export function sceneBuild(theme: SceneTheme, layout: SceneLayout, envJson: string, measurer: SceneMeasurer): ArrayBuffer;
/** A theme's `@im=` and `@field=` scenes for the input method in use and the field (Env's `typed`), as Android has them. */
export function sceneTyped(uniqueName: string, field: string | null): string[];

/** The key preview bubble of text over a key keyWidth wide (size: its text's px, null for a symbol's): sceneBuild's
 *  answer, its tag 0 followed by the popup's own tag (0: a scene). */
export function scenePreview(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, text: string, keyWidth: number,
  size: number | null): ArrayBuffer;

/** scenePreview of what a swipe or a long press gives: words fitted, a character large. */
export function scenePreviewWords(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, text: string, keyWidth: number): ArrayBuffer;

/** A popup coming (faded in, from scale of its size and riseDp below its place) or going (faded out alone); curve: a cubic Bézier's two points. */
export interface PopupMove {
  ms: number;
  scale: number;
  riseDp: number;
  curve: number[];
}

/** Undefined: at once. */
export interface PopupMoves {
  coming?: PopupMove;
  going?: PopupMove;
}

/**
 * How widget (preview, one since ms after the last; popup, menu) comes and goes: the theme's way where themes lets it
 * play, else the app's own unless still.
 */
export function popupMoves(theme: SceneTheme, envJson: string, widget: string, since: number, themes: boolean, still: boolean): PopupMoves;

/** A key's bubble shown since ms ago whose key lifts: how long it stays still, 0 for gone now. */
export function bubbleStays(since: number): number;

/** A menu's cells' width, height and text size (tag 2: numbers), each cell its label and what it does. */
export function sceneMenuKeys(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[], commits: string[]): ArrayBuffer;

/** A menu's cells in one row: order the labels' indices, the disabled faded. */
export function sceneMenu(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[], commits: string[],
  order: number[], selected: number, disabled: number[]): ArrayBuffer;

/** A long press's keys' width, height and text size (popup tag 2: numbers) for labels in columns, within room px. */
export function scenePopupKeys(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[],
  columns: number, room: number | null, minWidth: number, height: number): ArrayBuffer;

/** A long press's keys: rows bottom first, each the labels' indices by column (-1: none), selected in focus. */
export function scenePopup(theme: SceneTheme, envJson: string, measurer: SceneMeasurer, labels: string[],
  rows: number[][], width: number, height: number, size: number, selected: number): ArrayBuffer;

export interface RareGroup {
  level: string;
  total: number;
  held: number;
  /** Characters with no reading, so no cell. */
  unread: number;
  undrawn: number;
}

export interface RareState {
  on: boolean;
  newer: boolean;
  held: number;
  canUndo: boolean;
  changes: number;
  groups: RareGroup[];
}

/** cell -1 on a letter's row (title the letter) and a group's (level and how many, title empty). */
export interface RareRow {
  cell: number;
  title: string;
  level: string;
  count: number;
}

/** kind 'rows', or what the character pasted (text) is: 'common', 'notOurs', 'noCell' (held with level). */
export interface RareFound {
  kind: string;
  text: string;
  level: string;
  rows: RareRow[];
}

export interface RareCell {
  text: string;
  readings: string[];
}

/** 生僻字屏蔽's page; every change throws for a later version's file. */
export class RareChars {
  state(): RareState;
  /** Every cell's character, by its number, then samples that are no cell. */
  chars(): string[];
  /** Those of chars the phone has no glyph for, left out from here on. */
  setUndrawn(cells: number[]): void;
  samples(level: string): string[];
  rows(level: string): RareRow[];
  search(query: string): RareFound;
  cell(i: number): RareCell | null;
  held(i: number): boolean;
  /** The characters of text held, each once. */
  heldIn(text: string): string[];
  /** 放行 on a word page: chars let through. */
  allow(chars: string[]): void;
  /** Not a step undo takes back. */
  setOn(on: boolean): void;
  set(cells: number[], held: boolean): void;
  /** A group's box pressed: all held, or none where all were. */
  checkGroup(level: string): void;
  reset(): void;
  /** The last step taken back; false where there is none. */
  undo(): boolean;
  /** The changes not saved laid over file, the file as it is now; no undo past it. Throws for a later version's. */
  updated(file: string): string;
  /** file was written with the first sent changes; no undo past it. */
  saved(file: string, sent: number): void;
}

/** 生僻字屏蔽's page over its file's text and the pack, as Opener.within takes them, off the calling thread; null where
 *  the levels do not read. Every fd is the caller's to close once this returns. */
export function openRareChars(fd: number, offset: number, length: number, lent: LentFile[], text: string): Promise<RareChars | null>;

/** youmo-replay's script of a layer (engine, host, scene, editing, touch, bar) over files laid out as the repository under root; a
 *  library built without the `replay` feature answers a `!` line. */
export function replay(layer: string, script: string, root: string): string;
/** Every replay case against its golden file; the last line reads `replay <n> cases, <m> failed`, then the
 *  doors not connected yet. */
export function replayCheck(root: string): string;

export enum BackupPlatform {
  Android = 'Android',
  Ios = 'Ios',
  Ohos = 'Ohos',
  Windows = 'Windows',
  Mac = 'Mac',
  Linux = 'Linux',
}

export enum BackupKind {
  Settings = 'Settings',
  InputMethods = 'InputMethods',
  Learning = 'Learning',
  EnglishBlocked = 'EnglishBlocked',
  CustomPhrase = 'CustomPhrase',
  CommonWords = 'CommonWords',
  RareChars = 'RareChars',
  VoiceWriting = 'VoiceWriting',
  AuxCode = 'AuxCode',
  Shuangpin = 'Shuangpin',
  QuickPhrase = 'QuickPhrase',
  QuickPhraseState = 'QuickPhraseState',
  Dictionary = 'Dictionary',
  FcitxConfig = 'FcitxConfig',
  Theme = 'Theme',
  Layout = 'Layout',
  Favorites = 'Favorites',
  Android = 'Android',
}

/** Replace: the phone's taken away, the backup's put in its place; Merge: the phone's others kept; Clear: the
 *  backup has none, the phone's cleared. */
export enum BackupHow {
  Replace = 'Replace',
  Merge = 'Merge',
  Clear = 'Clear',
}

export enum BackupSkipReason {
  NotOnThisPlatform = 'NotOnThisPlatform',
  NewerItem = 'NewerItem',
  BadItem = 'BadItem',
  TooMany = 'TooMany',
  SettingHidden = 'SettingHidden',
  UnknownSetting = 'UnknownSetting',
  BadValue = 'BadValue',
  ThemeMissing = 'ThemeMissing',
  NoLearningAccess = 'NoLearningAccess',
}

/** Why a restore of a backup just written will lack something. */
export enum BackupWhy {
  Name = 'Name',
  TooBig = 'TooBig',
  BadValue = 'BadValue',
  ThemeMissing = 'ThemeMissing',
}

/** What an undo does about the learning: None: the restore brought none; Pending: not merged yet, taken away;
 *  Latest: the engine goes back to its copy from before; NotUndone: it stays. */
export enum BackupLearningUndo {
  None = 'None',
  Pending = 'Pending',
  Latest = 'Latest',
  NotUndone = 'NotUndone',
}

/** A data directory; `volume`: the place in BackupRoots.volumes of the directory it renames within. */
export interface BackupRoot {
  path: string;
  volume: number;
}

/** Android's old entries' first directory (shared_prefs, databases, external) and where it is. */
export interface BackupExtraRoot {
  prefix: string;
  root: BackupRoot;
}

/** `volumes`: the first is the primary; none: a volume not there now, its place kept. */
export interface BackupRoots {
  engine: BackupRoot;
  hostData: BackupRoot;
  hostConfig: BackupRoot;
  themes: BackupRoot;
  layouts: BackupRoot;
  extra: BackupExtraRoot[];
  volumes: (string | null)[];
}

/** A built-in theme: `id` as a backup names it (`suya`), `here` as this phone's settings do (`素雅`). */
export interface BackupBuiltIn {
  id: string;
  here: string;
  light: boolean;
  dark: boolean;
}

/** The bytes left on a volume, by its directory; `disk`: one number for the volumes on one partition. */
export interface BackupRoom {
  volume: string;
  free: number;
  disk: number;
}

/** What this platform restores and owns (has an editor for), and what this phone has. */
export interface BackupCaps {
  platform: BackupPlatform;
  appVersion: string;
  restores: BackupKind[];
  owns: BackupKind[];
  themes: BackupBuiltIn[];
  /** every input method it has, in use or not */
  inputMethods: string[];
  free: BackupRoom[];
}

export interface BackupFavorite {
  text: string;
  time: number;
  /** not written */
  sensitive: boolean;
  /** the user's own folder it is in, '' for none */
  folder: string;
}

/** A theme made in Android's App, written as a pack; or a file or an empty directory by its name under `android/`. */
export interface BackupNamedPath {
  name: string;
  path: string;
}

/** What the platform hands an export, all else read from its roots. */
export interface BackupOwn {
  build: number;
  /** Android's alone */
  package?: string;
  /** UTC, in milliseconds */
  created: number;
  /** in the shape of a backup's, each theme as this phone writes it; one not stored is written at its default */
  settingsJson: string;
  inputMethodsJson: string;
  favorites: BackupFavorite[];
  /** the user's own folders of them, in their order */
  clipFolders: string[];
  customThemes: BackupNamedPath[];
  android: BackupNamedPath[];
}

export interface BackupCount {
  kind: BackupKind;
  count: number;
}

/** What a restore will lack: a file's name, a theme's or a setting's key. */
export interface BackupLacks {
  kind: BackupKind;
  why: BackupWhy;
  what: string;
}

export interface BackupSummary {
  items: BackupCount[];
  lacks: BackupLacks[];
}

export interface BackupRestore {
  kind: BackupKind;
  count: number;
  how: BackupHow;
}

export interface BackupSkip {
  /** none: the kinds this app does not know, together */
  kind?: BackupKind;
  reason: BackupSkipReason;
  count: number;
  /** at most three names, keys or ids, never what is in them */
  examples: string[];
}

export interface BackupPreview {
  /** who wrote it: `android`, `ios`, `ohos` or a later one */
  platform: string;
  version: string;
  created: number;
  /** Android's own on Android: its `android/` by the old restore's rules */
  androidSame: boolean;
  restore: BackupRestore[];
  skip: BackupSkip[];
}

/** The phone's settings and input methods in the shape of a backup's, each theme as this phone writes it. */
export interface BackupLocal {
  settingsJson: string;
  inputMethodsJson: string;
}

/** A step the platform adds to a restore: `src`, under the restore's own directory of the place's volume, put at
 *  `rel` under the root named (`engine`, `data`, `config`, `themes`, `layouts` or an extra root's prefix); with none,
 *  what is there taken away. */
export interface BackupStep {
  src?: string;
  root: string;
  rel: string;
}

/** What a committed restore leaves to the platform (`the Rust crate's Pending`). */
export interface BackupPending {
  /** `settings`, `input-methods`, `learning` (the engine's revert): each written whole, then told by its done */
  steps: string[];
  /** whose steps: told with each */
  turn: string;
  /** what to write, where its step is one of `steps` */
  settingsJson?: string;
  inputMethodsJson?: string;
  stillPending: boolean;
  /** the last failure: NoRoom, Unavailable or Io; none where only the platform's steps are left */
  reason?: string;
  /** the item Unavailable */
  reasonItem?: string;
  didSteps: boolean;
  fails: number;
  canAbandon: boolean;
  abandoning: boolean;
  /** given up: what stays as restored */
  notBack: string[];
  /** its journal does not read: given up, the phone stays as it is */
  unreadable: boolean;
  kept: string[];
}

export interface BackupUndoInfo {
  /** epoch millis */
  time: number;
  expires: number;
  learning: BackupLearningUndo;
  /** part of it is on a volume not there now: not to be undone until it is */
  unavailable: boolean;
}

/** Backups over one phone's directories, every call synchronous and waiting for another process's (in the keyboard's
 *  two seconds at most, then Busy): in a taskpool's task, which makes its own, never on the UI thread.
 *  An Error's message is the failure's name, then ':' and its item where it has one: NotABackup, NewerFormat, Corrupt
 *  (inspect's alone: the backup is damaged), TooBig, TooManyEntries, NoRoom, Io, BadPath, Busy, ReadAgain (prepare's and
 *  commit's: the backup is good, to be read again), NothingToUndo, CrossVolume, Unwritable (the phone's
 *  directory), Unavailable, Invalid. */
export class Backups {
  /** `launch`: the App process's own random name (`[a-z0-9_-]{1,64}`), another each time it starts; none in the
   *  keyboard's process, which only recovers. */
  constructor(roots: BackupRoots, launch: string | null);
  /** `learning`: the engine's copy of it; none where the App cannot reach the keyboard's. */
  export(caps: BackupCaps, own: BackupOwn, learning: Uint8Array | null, out: string): BackupSummary;
  /** The backup read into a staging of `owner`'s (a random name) and checked; the phone's data as it was. */
  inspect(file: string, caps: BackupCaps, owner: string): BackupPreview;
  /** A staging the platform fills itself (Android's old backups), its files named by `prepare`'s extra steps. */
  begin(owner: string): void;
  /** The App is still there, its preview or dialog open: each minute. */
  heartbeat(owner: string): void;
  /** Cancelled, or refused after the preview: `owner`'s staging let go of, unless committed. */
  discard(owner: string): void;
  /** A staged theme the platform cannot open, left out before prepare; the keys of the settings that chose it. */
  leaveTheme(owner: string, id: string): string[];
  prepare(owner: string, local: BackupLocal, extra: BackupStep[]): void;
  /** From here the restore is done, now or at a later start. */
  commit(owner: string): BackupPending;
  /** Right before the platform writes `step`, or the engine reverts; only where true. `turn`: the BackupPending's that
   *  gave the step, here and in the next two. */
  platformStepBegins(turn: string, step: string): boolean;
  platformStepDone(turn: string, step: string): BackupPending;
  /** The platform's step could not be written; it is handed back by the next recover. */
  platformStepFailed(turn: string, noRoom: boolean): void;
  /** At each start, and before a restore or an undo: what was committed is done. */
  recover(): BackupPending;
  /** The restore given up, the phone as before it; only where `canAbandon`. */
  abandon(): BackupPending;
  undoInfo(): BackupUndoInfo | null;
  /** The last restore undone; its steps as a commit's. */
  undo(owner: string, local: BackupLocal): BackupPending;
  /** The clipboard or the learning cleared by the user: no undo brings it back. */
  dropUndo(): void;
  dropKept(): void;
}

export interface LayoutFinding {
  line: number;
  key: string;
  args: string[];
}

/** A thumbnail's key: its sides as shares of the board; kind letter, space, enter or function. */
export interface LayoutCell {
  left: number;
  top: number;
  right: number;
  bottom: number;
  kind: string;
}

/** Whether slot's input method may be typed on a layout, and the keyboard it goes back to without it; scheme 双拼's that
 *  judge otherwise, '' for the others. */
export interface LayoutUse {
  scheme: string;
  slot: string;
  usable: boolean;
  back: string;
}

/** problems empty: drawn; basedOn the app's board drawn in its place where not. */
export interface UserLayout {
  id: string;
  name: string;
  family: string;
  basedOn?: string | null;
  problems: LayoutFinding[];
  author?: string | null;
  version?: string | null;
  license?: string | null;
  description?: string | null;
  cells: LayoutCell[];
  uses: LayoutUse[];
  /** The 码表 with every key of theirs on it. */
  tables: string[];
  /** The app's keyboard it is typed as. */
  typedAs: string;
  /** What a split does to it: split (in halves), side or none. */
  onSplit: string;
  /** Its letters' groups where they are no keyboard's of the app's. */
  ownKeys: string[];
}

/** The app's board id as its file's text, null for none. */
export function builtInLayout(id: string): string | null;
/** key_lists and key_swipes as they are to be stored. */
export interface LayoutGestures {
  lists: string;
  swipes: string;
}
/** key_lists (lists, '' where not stored) and key_swipes with what 0.8.0 took from the user's layouts in home moved in,
 *  those of used first; null where there is nothing to store. */
export function layoutGestures(home: string, used: string[], lists: string, swipes: string): LayoutGestures | null;
/** The layout of the user's file's text; null where it does not read. */
export function readLayout(text: string): UserLayout | null;

/** A setting to store, a text. */
export interface LayoutPut {
  key: string;
  value: string;
}

/** What to store after a change, in order, and what to say. */
export interface LayoutChange {
  puts: LayoutPut[];
  said: string;
}

/** A card of 布局's page; panel: 'number', 'symbols', or '' for the letters; action what its button says, '' for none;
 *  text its file's text where it is drawn. */
export interface LayoutCard {
  id: string;
  name: string;
  own: boolean;
  panel: string;
  used: string;
  action: string;
  cells: LayoutCell[];
  text?: string | null;
}

/** A slot asked about in 用在…. */
export interface LayoutSlot {
  id: string;
  name: string;
  on: boolean;
  /** Why it cannot be ticked, shown greyed; '' where it can. */
  refused: string;
}

/** slots empty with a title: only said. panel not '': yes or no, then usePanel. one: yes or no of the one slot. */
export interface LayoutAsk {
  title: string;
  slots: LayoutSlot[];
  panel: string;
  one: boolean;
}

/** An import read: id '' where refused. */
export interface LayoutOpened {
  id: string;
  title: string;
  said: string;
  /** The file's, decoded; '' where refused. */
  text: string;
}

export interface LayoutInfo {
  title: string;
  said: string;
}

export interface KeyboardChoice {
  value: string;
  name: string;
}

/** An input method's 键盘: its choices and the one set. */
export interface KeyboardChoices {
  choices: KeyboardChoice[];
  now: string;
  /** Typed on the nine keys, the app's or a layout of the user's. */
  nine: boolean;
}

/** A keyboard of 每个键盘单独设置: board its id in board_styles; splits: false for one that takes no split. */
export interface StyleBoard {
  board: string;
  name: string;
  splits: boolean;
}

/** 布局's page over the data directory's layouts/<id>.xml and the settings as they were when it was made: one for each
 *  listing, question or change. Writes go through .saving-<pid>.xml.tmp. */
export class LayoutPage {
  /** home the data directory; settings the stored text of each of the page's keys (the keyboards, the layouts,
   *  keyboard_layouts_offered), those not set left out; scheme 双拼's as stored. Throws where the files cannot
   *  be listed. */
  constructor(home: string, settings: Record<string, string>, scheme: string);
  /** The app's boards first, then the user's by name. */
  cards(): LayoutCard[];
  /** A picked file's bytes; nothing is stored. theme a theme's text (dark: in its dark colours), told of the keys it
   *  leaves blank; null for none. Every scene is built, off the calling thread. */
  open(bytes: Uint8Array, theme: string | null, dark: boolean): Promise<LayoutOpened>;
  /** What open took, as the user said yes to: judged again by what is there now, then written; its refusal thrown. */
  save(bytes: Uint8Array): Promise<LayoutChange>;
  /** Where to use id; imported: just now. */
  ask(id: string, imported: boolean): LayoutAsk;
  /** The slots asked of ask's, those ticked: what to store. */
  ticked(id: string, asked: string[], ticked: string[], imported: boolean): LayoutPut[];
  /** panel 'number' or 'symbols'; id '': the app's. */
  usePanel(panel: string, id: string): LayoutChange;
  info(id: string): LayoutInfo;
  exportName(id: string): string;
  deleteAsked(id: string): string;
  /** Its file deleted; what to store. */
  delete(id: string): LayoutPut[];
  /** im an input method: its 键盘's choices; null where there is nothing to choose. */
  keyboards(im: string): KeyboardChoices | null;
  choose(im: string, value: string): LayoutPut[];
  /** 每个键盘单独设置's keyboards, those the input methods `methods` are typed on marked. */
  styleBoards(methods: string[]): StyleBoard[];
  /** The ids of the user's layouts that take a split. */
  splitting(): string[];
}

export interface QuickPhrase {
  key: string;
  content: string;
  note: string;
  folder: string;
  /** 使用变量 ticked: content is filled in as it is shown and typed. */
  variables: boolean;
}

/** acts: its lines, 'commit', 'copy', 'edit' and 'delete'. */
export interface PhraseMenu {
  phrase: QuickPhrase;
  acts: string[];
}

/** entries the last used first; off: the built-in tables turned off. */
export interface QuickPhraseList {
  entries: QuickPhrase[];
  folders: string[];
  off: string[];
}

export interface RemovedPhrase {
  entry: QuickPhrase;
  index: number;
  usedAt?: number | null;
}

export interface ImportedPhrases {
  added: number;
  duplicates: number;
  tooLong: number;
  badKey: number;
  keyless: number;
  overLimit: number;
}

/** The user's quick phrases under the data group's host directory, Android's files; each change reads and writes them
 *  under a lock the other process waits for, and throws where they do not read. In the keyboard one for each engine. */
export class QuickPhrases {
  constructor(host: string);
  /** The keyboard's: with the host's settings files (`conf/chttrans.conf`) under [config]. */
  static withConfs(host: string, config: string): QuickPhrases;
  list(): QuickPhraseList;
  /** Whether 快速输入 last opened with none of the user's, as they did not read. */
  unread(): boolean;
  /** False for one whose key and content are another's. */
  put(old: QuickPhrase | null, phrase: QuickPhrase, now: number): boolean;
  remove(phrase: QuickPhrase): RemovedPhrase | null;
  /** False where one the same was added meanwhile. */
  restore(removed: RemovedPhrase): boolean;
  addFolder(name: string): boolean;
  renameFolder(old: string, name: string): boolean;
  /** Its phrases stay, out of any folder. */
  deleteFolder(name: string): boolean;
  importFile(bytes: Uint8Array): ImportedPhrases;
  exportFile(): string;
  setBuiltIn(name: string, on: boolean): void;
}

/** What of it cannot be saved: 'key', 'content' or 'note'. */
export function wrongPhrase(phrase: QuickPhrase): string | null;
/** A note as the file keeps it. */
export function phraseNote(text: string): string;
/** 'reserved' or 'invalid' for a name a folder cannot have. */
export function wrongFolder(name: string): string | null;

export interface Clip {
  id: number;
  text: string;
  favorite: boolean;
  time: number;
  /** Never here: HarmonyOS marks no copy so. */
  sensitive: boolean;
  /** A favourite's, '' for none. */
  folder: string;
}

/** What an undo puts back. */
export interface ClipUndo {
  clips: Clip[];
  movedAt?: number | null;
}

/** said: 'dropped', 'moved' or 'merged'. */
export interface UnfavoredClip {
  said: string;
  undo: ClipUndo;
}

/** A clip as its card shows it; its text by Clips.get. */
export interface ClipCard {
  id: number;
  shown: string;
  time: number;
  sensitive: boolean;
  masked: boolean;
  /** A favourite's, '' for none. */
  folder: string;
}

/** A page and 收藏's folders, of one read. */
export interface ClipPage {
  cards: ClipCard[];
  folders: string[];
}

/** said: what came of it; name: the folder's as it is kept, no spaces around it. */
export interface ClipFolderSaid {
  said: string;
  name: string;
}

/** What the undo of a folder's deletion puts back. */
export interface ClipFolderUndo {
  name: string;
  at: number;
  ids: number[];
  cleared: number;
}

/** `kinds`: a clip's by the filter's bits (1 号码, 2 链接, 4 地址), as `ids` go; `offered`: all there are. */
export interface ClipKinds {
  ids: number[];
  kinds: number[];
  offered: number;
}

export interface ClipsForBackup {
  all: BackupFavorite[];
  folders: string[];
}

/** What a failure of Clips, QuickPhrases or putList is, by its message: 'Busy', their lock held by another; 'Full', no space
 *  to write in; 'Unread', of a file broken, of a newer version or refused, the one a clear is the way out of; '' another. */
export function keptTrouble(message: string): string;

/** The clipboard's history and favourites in the data group's clipboard directory, changed as QuickPhrases is. */
export class Clips {
  constructor(dir: string);
  /** A restore's favourites that wait beside the clips put among them, as any read here does. */
  takeIn(): void;
  /** Whether they wait still, a read having not taken them in (no space). */
  restored(): boolean;
  /** Whether a restore's favourites did not read, told once. */
  lost(): boolean;
  /** Before an undo: those that wait still outlast it, and any later restore. */
  keepRestored(): void;
  /** For a backup: 收藏 alone, nothing of 最近. */
  favorites(): BackupFavorite[];
  list(favorites: boolean): ClipCard[];
  /** list and 收藏's folders, of one read. */
  page(favorites: boolean): ClipPage;
  folders(): string[];
  /** favorites and their folders, of one read. */
  forBackup(): ClipsForBackup;
  /** The kinds of a page's clips, told on libuv's thread. */
  kindsLater(favorites: boolean): Promise<ClipKinds>;
  get(id: number): Clip | null;
  /** Its id, the first of 最近; null for one not kept: blank, too long or no room for any. */
  add(text: string, now: number, limit: number): number | null;
  trim(limit: number): number;
  /** 'added', 'already' or 'gone'. */
  favorite(id: number, now: number): string;
  /** Into a folder: 'added', 'moved' (a favourite already, there now), 'already', 'gone', 'full', or 'no_folder': the clip is there, the folder is not, and nothing is changed. */
  favoriteTo(id: number, folder: string, now: number): string;
  /** A favourite into a folder, '' for none: 'moved', 'out', 'already', 'gone' or favoriteTo's 'no_folder'. */
  setFolder(id: number, folder: string): string;
  /** keep: the clip put into it, said being favoriteTo's then (with 'gone' and 'full' the folder is made too), else 'made'; 'there', 'reserved' or 'invalid': none made. */
  newFolder(name: string, keep: number | null, now: number): ClipFolderSaid;
  /** 'renamed', 'there', 'reserved', 'invalid' or 'gone'. */
  renameFolder(old: string, name: string): ClipFolderSaid;
  /** by places right, left below 0; false where it stays. */
  moveFolder(name: string, by: number): boolean;
  /** Its favourites stay, in none. */
  deleteFolder(name: string): ClipFolderUndo | null;
  /** Those put into another folder meanwhile stay there; false after a clearing: nothing is put back. */
  undoFolder(undo: ClipFolderUndo): boolean;
  unfavorite(id: number, now: number, keeps: boolean): UnfavoredClip | null;
  moveFirst(id: number, now: number): void;
  used(ids: number[], now: number): void;
  /** False where it is gone, or the text cannot be kept. */
  setText(id: number, text: string): boolean;
  /** One of 最近, or with no id all of it. */
  deleteRecent(id: number | null): ClipUndo;
  undo(undo: ClipUndo): void;
  /** The favourites too, and a file that does not read; no id is given again. */
  clear(now: number): void;
}

/** A clip cut into pieces; made by Engine.clipPieces, or plainClipPieces. */
export class ClipPieces {
  texts(): string[];
  /** Whether the text goes on past the pieces. */
  cut(): boolean;
  join(picked: number[]): string;
  /** The pieces picked once a sweep from anchor is at the piece at, before picked already. */
  swept(before: number[], anchor: number, at: number): number[];
}

/** A finger moved dx, dy from where it went down over the pieces: null under slop, true sideways (a sweep), false a scroll. */
export function sweepStarts(dx: number, dy: number, slop: number): boolean | null;
/** Which way a sweep at y scrolls pieces height high: -1 up, 1 down, 0 not; minY, maxY: the farthest it was, band an edge's
 *  height. */
export function sweepScrolls(y: number, minY: number, maxY: number, height: number, band: number, slop: number): number;

/** text with its link cleaned by rules (clearurls_rules.json), for 最近; as it is where it is no link. */
export function clearUrls(text: string, rules: string): string;

/** shown: the text around the match, which is from start to end of it. */
export interface ClipHit {
  id: number;
  shown: string;
  start: number;
  end: number;
  /** The id of its text's favourite. */
  favorite?: number | null;
  /** The folder its favourite is in, '' for none. */
  folder: string;
  /** Its long-press menu, as clipActions gives a card's. */
  actions: string[];
}

/** Made by Engine.clipSearch, or plainClipSearch. */
export class ClipSearch {
  /** The clips as they are now, those of the page it is opened on first. */
  begin(clips: Clips, favorites: boolean, listening: boolean): void;
  find(typed: string, before: number, chars: number): ClipHit[];
  /** find, off the UI thread; a begin meanwhile waits for it. */
  findLater(typed: string, before: number, chars: number): Promise<ClipHit[]>;
}

/** With no engine: 汉字 one by one. */
export function plainClipPieces(text: string, most: number): ClipPieces;
/** [Engine.wordBefore] with no engine: a 汉字 at a time. */
export function plainWordBefore(before: string): number;
/** The candidate the command [name] picks of what is typed, and not of English's words; null: none. */
export function commandPicks(name: string, typing: boolean, english: boolean): number | null;
/** With no engine: by letters, no pinyin. */
export function plainClipSearch(): ClipSearch;
/** A clip's long-press menu by Android's names ('Favorite', 'MoveFirst', …). */
export function clipActions(favorites: boolean, first: boolean): string[];
/** Whether the panel opens on 收藏: the page kept, unless something was copied since it was left. */
export function clipOpensFavorites(remembered: string, copiesAtLeave: number, copies: number, listening: boolean): boolean;
/** 'List', 'Empty' or 'EnableListening'. */
export function clipPageShows(favorites: boolean, listening: boolean, empty: boolean): string;
/** A button of the filter's row. what: 'All', 'Folder' (its name in folder), 'Kind' (its bit in kind) or 'New'. */
export interface ClipChip {
  what: string;
  folder: string;
  kind: number;
}
/** The filter's row, the user's folders of 收藏 in it; none of it where there is nothing to choose. */
export function clipChips(favorites: boolean, folders: string[], offered: number): ClipChip[];
/** What the filter shows: a folder, a kind by its bit, or with neither all. */
export interface ClipChosen {
  folder: string;
  kind: number;
}
/** What is still chosen once 收藏 is read again: a folder while it is there, a kind while any is of it. */
export function clipChosenKept(chosen: ClipChosen, folders: string[], offered: number): ClipChosen;
/** A line of the second menu. what: 'Out' (未分类), 'Folder' (its name in folder) or 'New'; on: ticked. */
export interface ClipTarget {
  what: string;
  folder: string;
  on: boolean;
}
/** now: 移到分类's, the folder the favourite is in ('' for none); null for 收藏到…. */
export function clipTargets(folders: string[], now: string | null): ClipTarget[];
/** A folder's long-press menu: 'Rename', 'Left', 'Right', 'Delete'. */
export function clipFolderMenu(folders: string[], name: string): string[];
/** The kind still chosen (0 全部) once a page's clips hold the kinds `offered`. */
export function clipKindKept(chosen: number, offered: number): number;
/** The filter's row in a panel `height` vp high; `reach`: how far below it a finger still means it. */
export interface ClipFilterRow {
  height: number;
  reach: number;
  stays: boolean;
}
export function clipFilterRow(height: number): ClipFilterRow;
export function clipShowsEnter(locked: boolean, returns: boolean): boolean;
export function quickListOpens(list: boolean, entered: boolean, typedEmpty: boolean): boolean;
export function quickListCloses(quick: boolean, typedEmpty: boolean): boolean;
/** 'LongPressARecent', 'TurnOnHistory' or 'LimitIsZero'. */
export function clipFavoritesEmpty(listening: boolean, limit: number): string;

// themes.rs: youmo-themes, 主题's page and the theme the keyboard draws. Each function throws its failure in the user's words
export interface ThemePack {
  // its directory's name, a setting's `user:<id>`
  id: string;
  name: string;
  light: boolean;
  dark: boolean;
  // its theme.xml's time in ms: a reimport is another
  stamp: number;
  info: string;
  preview?: string;
}

// unread: the directories of those that do not read or lack a file
export interface ThemePacks {
  packs: ThemePack[];
  unread: string[];
}

// checked in dir, to be placed or given up
export interface ThemeOpened {
  dir: string;
  name: string;
  said: string;
  preview?: string;
  fromSkin: boolean;
  layouts: boolean;
  /** How many of them; fewer made by placeTheme is to be told. */
  boards: number;
}

export interface ThemeLayoutMade {
  id: string;
  name: string;
  text: string;
  hash: string;
}

// the user's layouts' texts by id, and the hashes of those made of themes before
export interface ThemeLayouts {
  texts: Record<string, string>;
  made: Record<string, string>;
}

export interface ThemeFileNames {
  images: string[];
  fonts: string[];
}

export interface ThemeImageSize {
  width: number;
  height: number;
}

// pixels: BGRA, rows without padding
export interface ThemePixels {
  width: number;
  height: number;
  premultiplied: boolean;
  pixels: Uint8Array;
}

// the system's part of an import, each null or false where it does not read
export interface ThemeCodec {
  imageSize: (path: string) => ThemeImageSize | null;
  fontReads: (path: string) => boolean;
  pixels: (bytes: Uint8Array, max: number) => ThemePixels | null;
  // whether the user has left the import: a skin's conversion ends, and leaves nothing
  letGo: () => boolean;
}

export interface ThemeVersions {
  name: string;
  light: boolean;
  dark: boolean;
}

// builtIn: one of the app's own packs, which has a built-in's name
export const openTheme: (path: string, name: string, themes: string, builtIn: boolean, layouts: ThemeLayouts,
  codec: ThemeCodec) => ThemeOpened;
// id: else its name's; one at a time with sweepThemes and deleteTheme
export const placeTheme: (dir: string, themes: string, id: string | undefined, list: boolean, layouts: ThemeLayouts) => ThemeLayoutMade[];
export const giveUpTheme: (themes: string, dir: string) => void;
// once a process, before it opens, places or deletes any
export const sweepThemes: (themes: string) => void;
export const listThemes: (themes: string) => ThemePacks;
export const deleteTheme: (themes: string, id: string) => void;
export const exportTheme: (dir: string, out: string) => void;
export const themeFileNames: (dir: string) => ThemeFileNames | null;
export const themeVersions: (text: string) => ThemeVersions | null;

// a drawing of a theme in the app before it is taken: board, a built-in layout's name; lists: its long-press lists too
export interface ThemeTrial {
  board: string;
  env: string;
  pressed: boolean;
  lists: boolean;
}

// all the keyboard draws of a theme's version, in vp upright and turned
export const themeTrials: (width: number, height: number, turnedWidth: number, turnedHeight: number, density: number,
  dark: boolean) => ThemeTrial[];
export const themeTrialBubbles: () => string[];

// the settings follow_system_dark_mode, light_mode_theme, dark_mode_theme, normal_mode_theme, and the three's _kept
export interface ThemeSlots {
  follow?: boolean;
  light?: string;
  dark?: string;
  normal?: string;
  lightKept?: boolean;
  darkKept?: boolean;
  normalKept?: boolean;
}

// name: as the setting names it without its version; dir: its pack's ('' for one the engine has); key: that pack as it
// is now ('' for none)
export interface ThemeShown {
  name: string;
  dark: boolean;
  dir: string;
  key: string;
}

// home: the data directory
export const themeShown: (home: string, slots: ThemeSlots, systemDark: boolean) => ThemeShown;
export const stoppedThemes: (home: string) => string[];
export const settleThemes: (home: string, keys: string[]) => void;
export const themeKeyName: (key: string) => string;

// the keyboard's alone, made once the data directory is found
export class ThemeGuard {
  // picture: of the themes' moving pictures, each marked through its first loop
  constructor(home: string, picture: boolean);
  // ended the keyboard too often to be begun again
  stopped(key: string): boolean;
  // before the pack's files are read; true where its frame is to be waited for, then drew
  begin(key: string, landscape: boolean): boolean;
  drew(): void;
  hidden(): boolean;
}

// picker.rs: the emoji and symbol panels
export interface EmojiGroup {
  id: string;
  emoji: string[];
}

export class EmojiBook {
  constructor(text: string);
  groups(): EmojiGroup[];
  search(typed: string): string[];
}

// Passed: the key is the field's
export type QueryOutcome = 'Changed' | 'Passed' | 'Swallowed';

export class EmojiQuery {
  text(): string;
  clear(): void;
  letters(letters: string): QueryOutcome;
  backspace(repeat: boolean): QueryOutcome;
  // a key's: 清空, 删除前一个词 and 恢复 are the query's, any other the field's
  command(name: string): QueryOutcome;
}

// tone: 默认 0, then the five
export const emojiInTone: (emoji: string, tone: number) => string;
export const emojiTones: (emoji: string, tone: number) => string[];
export const symbolPopup: (symbol: string) => string[];

// toolbar.rs: the bar's buttons with nothing typed. icon: its name among the engine's icons
export interface BarButton {
  key: string;
  icon: string;
}

// cell: each one's width, as row; overflow: with no room, in ⋯'s panel; panel: all of it; moreOnly: the menu key is ⋯ itself;
// menu: the menu key has the first slot, left after it; pinned: at the right
export interface BarSlots {
  cell: number;
  toolbar: BarButton[];
  pinned: BarButton[];
  left: BarButton[];
  overflow: BarButton[];
  panel: BarButton[];
  moreOnly: boolean;
  // room at rest for the address suggestions
  addresses: boolean;
  menu: boolean;
}

// 工具栏按钮: the bar shut (left, pinned) and open (toolbar, ⋯ its last), what has no slot on it (overflow), all of ⋯'s
// panel and the hidden
export interface BarPage {
  cell: number;
  left: BarButton[];
  toolbar: BarButton[];
  pinned: BarButton[];
  overflow: BarButton[];
  panel: BarButton[];
  hidden: BarButton[];
}

// place: 'left', 'right', 'toolbar', 'panel' or 'hidden'; twoFree: no room for want of two free slots, of which one may
// be in view
export interface BarPlace {
  place: string;
  fits: boolean;
  twoFree: boolean;
}

// where a button goes, the same on the bar, in ⋯'s panel and on the settings page. here: where it is, none for a toolbar
// button with no slot; toLeft, toRight: whether it can step past the one beside it
export interface BarMenu {
  here?: string;
  places: BarPlace[];
  toLeft: boolean;
  toRight: boolean;
}

// the setting with a button moved, and the keys of those that lost their slot on the bar to it
export interface BarMoved {
  stored: string;
  displaced: string[];
}

export interface BarHeld {
  place: string;
  at: number;
}

// whether the toolbar is open, as the user left it
export class BarFold {
  open(moreOnly: boolean): boolean;
  /** 按钮均匀排开 now: told before open. */
  evenly(even: boolean): void;
  /** Other address suggestions than before, or none. */
  addresses(offered: boolean): void;
  /** Whether they cover the bar, after open: evenly spaced, it has no middle for them. */
  addressesShown(): boolean;
  /** now: uptime ms, which a clip's hint is timed by */
  menuTapped(now?: number): void;
  /** A swipe across the empty bar or the open toolbar: the menu key's tap there; whether it changed anything. */
  swiped(now?: number): boolean;
  // a password field is told as any: its toolbar opens only for a number row's button, which this keyboard has not
  fieldStarted(): void;
  /** After a write ending in a digit, ), % or =: before (read for sumRead() units) with a sum at its end, its = typed
   *  or not, offers its result while the cursor stays at at; the result, null where there is none or after, the text
   *  past the cursor, goes on with it (10*2|5). */
  offerSum(before: string, after: string | undefined | null, at: number): string | null;
  /** The result the bar shows now, null where it shows no sum. */
  sumShown(): string | null;
  /** The sum as written with the result after it, 3+3=6, null where the bar shows no sum. */
  sumWritten(): string | null;
  /** The sum's length in UTF-16 units, for the read before a tap; 0 with none. */
  sumLength(): number;
  /** The field told its cursor: whether the sum went with it. */
  sumCursor(start: number, end: number): boolean;
  /** 6 (replaces) or 3+3=6 tapped, before the text before the cursor as long as the sum (null where not read): what to
   *  put in, null where the sum is no longer there; the offer goes either way. */
  takeSum(before: string | null, replaces: boolean): SumTaken | null;
  /** No sum offered any more; false where none was. */
  dropSum(): boolean;
  /** A copy read at now (uptime ms); an empty one ends the hint before its time. */
  copied(empty: boolean, now: number): void;
  /** Whether the bar shows what was just copied, after open decided. */
  clipShown(): boolean;
  /** Uptime ms the clip's hint is to be dropped at, asked again after each change; null for none. */
  clipWakeAt(): number | null;
  /** Its time up, used, or the hint turned off. */
  dropClip(): void;
}

/** How much before the cursor a sum is looked for in (Android's CALCULATION_CHARS), for BarFold.offerSum's read. */
export const sumRead: () => number;

/** Copied at copiedAt (wall-clock ms), before the keyboard read it: still worth a hint at now. */
export const clipRecent: (copiedAt: number, now: number) => boolean;
/** The time (ms) Rust's own windows read from now on, till another is given; none: the process's own again. Only the
 * harness's VirtualClock gives one. Answers the windows' reading now, never back from the last. */
export const keyClockAt: (ms?: number | null) => number;
/** The clip hint's text, an emoji never cut in two; masked, dots. */
export const clipPreview: (text: string, masked: boolean) => string;

/** What a tap on the bar's sum puts in: text in place of the replacing before the cursor ('' for none). */
export interface SumTaken {
  text: string;
  replacing: string;
}

/** menuHidden: the menu key taken off and no screen reader on (barMenuShown). */
export const toolbarSlots: (stored: string, works: string[], row: number, preferred: number, reserved?: number,
  menuHidden?: boolean) => BarSlots;
/** The menu key on the bar: as set, and always for the screen reader. */
export const barMenuShown: (setting: boolean, screenReader: boolean) => boolean;
/** Whether a long press on the bar's button is the menu of where it goes, or, pinned, the button's own. */
export const barPressMenu: (stored: string, key: string) => boolean;
export const barPage: (stored: string, works: string[], row: number, preferred: number, menu: boolean) => BarPage;
/** null for what is no button of the bar's. reserved: the slots a pet takes. */
export const barMenu: (stored: string, works: string[], key: string, row: number, preferred: number, menu: boolean,
  reserved: number) => BarMenu | null;
/** key put in place, before the at-th there, with none where the menu puts it; null where the bar has no room. */
export const barMoved: (stored: string, works: string[], key: string, place: string, at: number | undefined | null, row: number,
  preferred: number, menu: boolean, reserved: number) => BarMoved | null;
/** key one to the left or the right on the settings page's bar; null at the end. */
export const barStepped: (stored: string, works: string[], key: string, right: boolean, row: number, preferred: number,
  menu: boolean) => BarMoved | null;
/** Where a button held over the settings page's bar would go, x (0 to 1) of the way along it; open: the lower one; even: the
 *  upper one's buttons evenly spaced. */
export const barHeld: (stored: string, works: string[], key: string, open: boolean, even: boolean, x: number, row: number,
  preferred: number, menu: boolean) => BarHeld | null;
/** 按钮均匀排开's button: its slot begins at, and a touch from from until to is its. */
export interface BarSpot {
  at: number;
  from: number;
  to: number;
}
/** The closed bar's left and right buttons over all of it, row wide, each cell; petStart and petEnd: how far in from the
 *  ends a pet in the bar reaches. */
export const barSpread: (row: number, cell: number, left: number, right: number, petStart: number, petEnd: number) => BarSpot[];
/** A finger moved x and y vp on the bar: a swipe across it. */
export const barSwipedAcross: (x: number, y: number, threshold: number) => boolean;
/** What each punctuation key types under a Chinese input method, as the keyboard's 中英文标点 was left under [config],
 *  as built in where none. */
export const punctuationMarks: (config?: string) => Record<string, string>;
/** The bar's button of [key] drawn [on] (简繁, …); the others as they are. */
export const barIcon: (key: string, on: boolean) => string;
export const menuIcon: (open: boolean) => string;
/** 按键音's or 振动's stored mode (FollowingSystem, Enabled, Disabled) a bar tap sets; systemOn the system's switch. */
export const feedbackFlipped: (mode: string, systemOn: boolean) => string;

/** The 候选词注音 command's CandidateReading: off, or back to [last]'s. */
export const readingFlipped: (now: string, last: string) => string;

/** The letter the 拆字 command picks on the keyboard [kind] (Layout's name); null where nothing opens it. */
export const chaiziPick: (im: string, kind: string, on: boolean) => string | null;
/** 按键音 or 振动 as the keys have it now (跟随系统 the system's switch, systemOn), lit on the bar. */
export const feedbackOn: (mode: string, systemOn: boolean) => boolean;

/** The locks held of what a restore's files take the place of: the learning's, so that no engine is on it, 快速输入's and
 *  the clipboard's. dir: the learning's, in the data group. */
export class LearningHold {
  constructor(dir: string);
  /** false: an engine has it, or a change to the phrases or the clipboard goes on */
  readonly held: boolean;
  /** why not, where it is the phrases' or the clipboard's lock: a message for keptTrouble */
  readonly why: string | null;
  release(): void;
}

/** A setting a backup carries; engine: one of the engine's options. */
export interface CarriedSetting {
  key: string;
  /** bool, number or text */
  kind: string;
  engine: boolean;
}

export function carriedSettings(): CarriedSetting[];

/** A command's or a button's key each, or `space:` and the long press's value; worksOn whose keyboard does them, a
 *  preview's platform. */
export interface RestoredUndone {
  commands: string[];
  worksOn: string;
}

/** What the settings' pages call the keys of a skip's examples; one with no row there has none. */
export function settingTitles(keys: string[]): string[];

/** What a restore brought that this keyboard does not do, settingsJson its `settings` step's, from the preview's
 *  platform, layouts where the user's are, buttons the bar's here. */
export function restoredUndone(settingsJson: string, from: string, layouts: string, buttons: string[]): RestoredUndone;

/** 连按两下空格: whether a space tapped sinceLastMs after the last one (negative: none, or another key between) is a
 *  pair's second; rawKeys: a field whose keys type themselves (a plain field). */
export function doubleSpaceTwice(sinceLastMs: number, english: boolean, rawKeys: boolean, address: boolean): boolean;

/** Whether key types itself in a URL's or a mail's field (a digit would pick, _ be ——), not one im types with: a 双拼
 *  scheme's ; and, while composing, the divider, the strokes' wildcard and a table's keys; im '': a keypad's. */
export function typesAsIs(key: string, im: string, semicolon: boolean, composing: boolean, tableKeys: string): boolean;
export const pressOffered: (slotKey: string, letters: boolean) => string[];
export const pressOf: (name: string) => string | null;
export const pressTaps: (form: string) => boolean;
export const pickedAsIs: (key: string) => boolean;
export const tableExtra: (keys: string, pressed: string, written: boolean) => string | null;

/** The scene's ime and composing on [board]; [typed]: a code is; [written]: on its keys, by hand. */
export interface DrawnInput {
  ime: string;
  composing: boolean;
}
export const drawnInput: (im: string, board: string, semicolon: boolean, typed: boolean, written: boolean) => DrawnInput;

/** Once the first space's commit landed (before: the UTF-16 unit before the cursor, negative for none): 'space',
 *  'replace' (the first's space taken back, the text in its place) or 'type' (the text instead of a space). */
export function doubleSpaceSecond(composing: boolean, before: number): string;

/** The text of the setting double_space's choice, half-width without chineseMarks (英文标点); '' for off. */
export function doubleSpaceText(choice: string, chineseMarks: boolean): string;

/** 回车键直接发送 in a field whose Return is a new line: the action Return runs instead (EnterKeyType), none to leave it. */
export function returnSends(pattern: number, app: string, placeholder: string): number | null;

/** Whether a field is a terminal's own, told by its app. */
export function fieldIsTerminal(pattern: number, app: string, placeholder: string): boolean;

/** Long-press Return's 换行 and the clipboard's ⏎ in a field of pattern whose Return is a new line, or sends: 'key'
 *  Return's key, 'text' '\n' typed (a chat's 发送 never run), each after what is typed is committed; 'return' Return's
 *  own (search, done, go, a field of code), a terminal's too. */
export function newlineBy(pattern: number, returnIsNewline: boolean, sends: boolean, terminal: boolean): string;

/** The action a function key's long press runs (unicode, quickphrase, ime-picker…), as every keyboard's on Android;
 *  '' for a key of none. */
export function functionLongPress(id: string): string;

/** What a tap runs of a layout's words this keyboard has no key of its own for: command by KeyboardActs.command's names,
 *  else key to the engine whatever Shift is, plain what goes in where no engine takes it. */
export interface LayoutTap {
  command: string;
  key: string;
  plain: string;
}

/** null: another action. */
export function layoutTap(action: string): LayoutTap | null;

/** A key's `<menu>` as its popup lists it: an action done nowhere here is left out. */
export interface KeyMenu {
  items: string[];
  commits: string[];
}

export function keyMenu(actions: string[]): KeyMenu;

/** Whether a key shows a bubble; preview: its layout's word on it. */
export function keyBubbles(role: string | undefined, kind: string, label: string | undefined, preview: string | undefined): boolean;

/** 性能档位 自动: 'LOW', 'MEDIUM' or 'HIGH', as Android's DeviceProfile decides from the CPU's facts (read once). */
export function autoModelLevel(): string;

/** 本机处理器: 「中档 · 8 核（4 大）· 有 dotprod · 内核 SDOT」, as Android's. */
export function deviceSummary(): string;

/** Whether the data of releases, their tags, is over half a year old at now; builtAt, the commit's time, stands in where no
 *  tag has a day. Epoch ms. */
export function dataStale(releases: string[], builtAt: number, now: number): boolean;

/** The log the user can share, kept in the data group's dir from now on, a file for each process: what happened, when, and
 *  numbers, never text of the user's. verbose: the debug lines too. Called again where that changed. */
export function journalOpen(dir: string, keyboard: boolean, verbose: boolean): void;

/** A line: event a fixed name, never anything typed, a word or a clip; numbers sizes, counts, codes and versions alone. */
export function journalNote(event: string, numbers: string): void;

/** Both processes' lines, oldest first. */
export function journalRead(dir: string): string;
export function journalClear(dir: string): void;

/** The engine's panics on this phone so far, both processes' together, since the log was last cleared. */
export function enginePanics(dir: string): number;

/** A toggle the input method offers now, by its bar key. */
export interface BarToggle {
  key: string;
  on: boolean;
}

/** 键盘高度's levels, 紧凑 to 很高, each its portrait % and landscape level. */
export function heightLevels(): number[][];

/** 自己调's sliders, each upright then turned, vp: where they start; and what is stored for one not moved, its number and
 *  what it keeps over the system's row (-1: none). */
export interface BottomEdge {
  from: number[];
  kept: number[];
  over: number[];
}

/** rows: the system's row upright and turned, vp. */
export function bottomEdge(sizes: SizeSettings, look: SceneBarLook | undefined, rows: number[]): BottomEdge;

/** 底部边距's 无, 少, 多, each upright then turned. */
export function bottomSteps(): number[][];

/** What 底部边距 not following the theme is: -1 贴底, -2 自己调, else which of bottomSteps. */
export function bottomLevel(portrait: number, landscape: number, flush: boolean): number;

/** The one of levels nearest held (a tie goes to the earlier), as the keyboard reads stored sizes; -1 where they are not all
 *  as long as held (two to four numbers: 振动强度's four). */
export function nearestLevel(held: number[], levels: number[][]): number;

/** time: ms since the epoch; own: 这次安装存的, else 别处来的. */
export interface KeptBackup {
  name: string;
  time: number;
  day: number;
  own: boolean;
}

/** revertTime: when what 退回恢复前 goes back to was made (ms, 0 unknown), undefined without one. */
export interface KeptBackups {
  backups: KeptBackup[];
  canRevert: boolean;
  revertTime?: number | null;
}

/** 'restored' (dropped of its imported words past the keyboard's memory), 'undropped' or 'unsaved'. */
export interface KeptRestored {
  outcome: string;
  dropped: number;
}

/** What prepareBase found: outcome 'words', or 'refused' with reason a DictionaryFormat.Reason's name, 'OWN' (the user
 *  dictionary's own export), 'NAME', 'TAKEN', 'EMPTY' (no words) or 'IO' with message; importBase and turnBase answer the same
 *  ('gone': turnBase found none of that name). */
export interface BasePicked {
  outcome: string;
  reason: string;
  message: string;
  rime: boolean;
  words: number;
  guessed: number;
  textOnly: number;
  unguessed: number;
  unread: number;
}

/** A base dictionary as the 基础词库 page lists it. */
export interface BaseDictionary {
  name: string;
  on: boolean;
  words: number;
  /** 'unreadable': its file is damaged; 'unconverted': an older build's text, not gzipped yet; else ''. */
  missing: string;
}

/** made false: nothing needed compiling. */
export interface BaseMade {
  made: boolean;
  words: number;
  inBase: number;
  unread: number;
}

/** The picked file in fd read through for the base into out, a word without pinyin read by an engine on the text pack in
 *  packFd (as getRawFdSync gives it). Every fd the caller's to close once this returns. */
export function prepareBase(fd: number, name: string, out: string, packFd: number, packOffset: number,
  packLength: number): Promise<BasePicked>;

/** The dictionaries in dir (the host data's pinyin/dictionaries), by name. */
export function baseDictionaries(dir: string): Promise<BaseDictionary[]>;

/** prepareBase's lines kept in dir as name, on; makeBase then compiles them in. */
export function importBase(dir: string, lines: string, name: string, words: number): Promise<BasePicked>;

export function turnBase(dir: string, name: string, on: boolean): Promise<BasePicked>;

/** false where one of its files stays. */
export function deleteBase(dir: string, name: string): Promise<boolean>;

/** The dictionaries on compiled for the text pack in packFd into merged.ymd, which the keyboard reads at its next field,
 *  and indexed for the code tables and 笔画 among ims, the input methods on. */
export function makeBase(dir: string, packFd: number, packOffset: number, packLength: number, ims: string[]): Promise<BaseMade>;

/** The compiled file behind its sources or for another pack: makeBase owed. unasked (not the user's own look at the
 *  dictionaries): not where it failed on them, or ended the app twice. */
export function baseOwed(dir: string, packFd: number, packOffset: number, packLength: number, ims: string[], unasked: boolean):
  Promise<boolean>;

/** Tapped: deleteBefore/deleteAfter UTF-16 units go, text in their place, the cursor cursor units into it. */
export interface AddressOffer {
  shown: string;
  text: string;
  cursor: number;
  deleteBefore: number;
  deleteAfter: number;
}

/** What was read around the cursor. */
export interface AddressRead {
  before: string;
  selected: string;
  after: string;
}

export interface RememberedAddress {
  address: string;
  count: number;
}

/** The keyboard's address suggestions and their learning, the book a file in the shared data directory. */
export class AddressStrip {
  constructor(dir: string);
  /** name as the context memory names the field, field the scene's; lists a line each, undefined for the default ones.
   * False where the book could not be read or written (before the first unlock). */
  start(name: string, field: string, around: AddressRead | undefined, learns: boolean, email: string | undefined,
    url: string | undefined, remember: boolean): boolean;
  seen(around: AddressRead | undefined): void;
  suggest(before: string, after: string, habits: boolean, remembers: boolean): AddressOffer[];
  /** Whether the field is an address's, read as the cursor moves. */
  readonly reads: boolean;
  end(remember: boolean): boolean;
}

/** For the app's page and backups, under the shared data directory. */
export function addressesRemembered(dir: string): RememberedAddress[];
/** One, or all where undefined; not learned again from a field open now. */
export function forgetAddresses(dir: string, address?: string): void;
/** The address book in [dir] rides in the learning backups of the engines on [userDir]: before an engine opens there, in each process. */
export function backUpAddresses(userDir: string, dir: string): void;
/** 按键字符和快捷键's settings as stored: lists undefined where key_lists is not; upAt/downAt KeyMarkPosition's names. */
export interface SwipeStored {
  swipes: string;
  lists?: string;
  up: boolean;
  down: boolean;
  upAt: string;
  downAt: string;
  scroll: string;
  pet: string;
  /** 左滑, 右滑 as they take effect and their marks' places, for the keys drawn: read, handed back as given. */
  left?: boolean;
  right?: boolean;
  leftAt?: string;
  rightAt?: string;
}

/** One way's slot: kind first, text, command, press or empty; label '' for none; command a KeyCommand key; key 按键's. */
export interface SwipeSlotData {
  kind: string;
  text: string;
  variables: boolean;
  label: string;
  command: string;
  asText: boolean;
  key: string;
}

/** longPress '' for none; elsewhere: edited on the function keys' tab; hint the long press's first where not label. */
export interface SwipeKey {
  label: string;
  name: string;
  slotKey: string;
  longPress: string;
  board: string;
  elsewhere: boolean;
  marked: boolean;
  off: boolean;
  hint: string;
  up: SwipeSlotData;
  down: SwipeSlotData;
  /** A character key's left and right (empty for another key); sideways: whether it has them. */
  left: SwipeSlotData;
  right: SwipeSlotData;
  sideways: boolean;
  /** A layout's tab: the form of another tab with the same key ('' for none). */
  shared: string;
}

/** title: a layout's name ('' for the app's tabs). */
export interface SwipeTab {
  form: string;
  title: string;
  rows: SwipeKey[][];
  leftAligned: boolean;
  edited: number;
  /** A letters layout of the user's. */
  letters: boolean;
}

/** list '' (no long press here), 'newer' (read-only) or 'edit' (the editor is open on it). */
export interface SwipeKeyOpen {
  up: SwipeSlotData;
  down: SwipeSlotData;
  /** A character key's left and right (empty for another key); sideways: whether it has them. */
  left: SwipeSlotData;
  right: SwipeSlotData;
  sideways: boolean;
  list: string;
  off: boolean;
  canReset: boolean;
}

/** command a KeyCommand key (text '' then); mark 'v', 'r' or ''. */
export interface SwipeItem {
  text: string;
  command: string;
  mark: string;
}

/** A long press being edited as it pops up, in px of the page: rows from the bottom, each place's item, -1 empty; each item's row from the top and its place from the left, from 1. */
export interface SwipeMenuGrid {
  left: number;
  top: number;
  rows: number[][];
  itemRows: number[];
  itemPlaces: number[];
}

/** first, selected and under -1 for none; under: what the long press let go at once types, the first or with none the one it opens on. */
export interface SwipeEditorState {
  items: SwipeItem[];
  first: number;
  under: number;
  selected: number;
  canMakeFirst: boolean;
  canLeft: boolean;
  canRight: boolean;
  canDelete: boolean;
  canVariables: boolean;
  canAsIs: boolean;
  canPress: boolean;
  max: number;
}

/** code: the key code refused, long: the item over 16 characters, nothing added for either; full: some did not fit. */
export interface SwipeAdded {
  code: string;
  long: string;
  full: boolean;
}

/** Of a command its key, name and short mark; of a group of them its key and name, no mark. */
export interface CommandName {
  key: string;
  name: string;
  mark: string;
}

export interface CommandNames {
  commands: CommandName[];
  groups: CommandName[];
}

/** Every command there is, those not done here too, and the groups. */
export function commandNames(): CommandNames;

/** KeyCommand's group (its key: 'edit', 'cursor', 'panel', 'keyboard', 'switch', 'stroke') and its commands' keys. */
export interface SwipeCommandGroup {
  group: string;
  commands: string[];
}

export interface SwipeScrollRow {
  id: string;
  set: boolean;
  items: SwipeItem[];
}

/** A layout given a tab: its id ('luan17', 'stroke', a user layout's), name and file's text; user: the user's layout. */
export interface SwipeLayoutTab {
  id: string;
  name: string;
  text: string;
  user: boolean;
}

/** One of 滑动图标位置's nine places (a swipe_*_position value). */
export interface MarkPlace {
  position: string;
  way: number;
}

/** 滑动图标位置's nine places; on and positions: up, down, left, right. way: the index of the way on there, -1 none. */
export function markPlaces(on: boolean[], positions: string[]): MarkPlace[];

/** board's SwipePage: each action true where it changed something (write stored() back then); the undo step is kept
 *  between pages. layouts: each board's scene file by name ('qwerty', 'nine', ...), fragments what they include. */
export class SwipePageDoor {
  constructor(stored: SwipeStored, layouts: Record<string, string>, fragments: Record<string, string>, tabs?: SwipeLayoutTab[]);
  stored(): SwipeStored;
  tabs(): SwipeTab[];
  /** The env's marks for a board's scene (board as a key's): the page's lists and swipes, variables at clock, marks as
   *  punctuation has them typed ({} in English). */
  marks(board: string, clock: number, punctuation: Record<string, string>): string | null;
  marksEditing(board: string, clock: number, punctuation: Record<string, string>): string | null;
  /** marks with slotKey's ways as the key dialog holds them, not yet saved; null also where one is no slot yet. */
  marksTrying(board: string, clock: number, punctuation: Record<string, string>, slotKey: string, up: SwipeSlotData, down: SwipeSlotData): string | null;
  /** Whether the key's way is the user's, not the preset's. */
  isSet(slotKey: string, up: boolean): boolean;
  /** isSet of up, then down, as the key dialog holds them. */
  wouldSet(slotKey: string, up: SwipeSlotData, down: SwipeSlotData): boolean[];
  listsNewer(): boolean;
  /** The swipes are a later version's: kept, not changed. */
  swipesNewer(): boolean;
  openKey(slotKey: string, longPress: string, board: string): SwipeKeyOpen;
  /** Where in tabs the key name, held on the user's layout given, is: its tab, row and place there. */
  placeOf(name: string, layout?: string): number[] | null;
  openScroll(id: string): boolean;
  closeEditor(): void;
  editorState(): SwipeEditorState | null;
  editorTap(i: number): void;
  editorMakeFirst(): void;
  /** The item changes places with the one next to it toward `left`, `right`, `up` or `down`; false where it cannot. */
  editorStep(item: number, toward: string): boolean;
  editorCanStep(item: number, toward: string): boolean;
  /** An item dragged and let go on another: a long press's two change places, false where they cannot; a scroll list's is put there. */
  editorDrop(from: number, to: number): boolean;
  /** How many columns the long press being edited pops up in over the key [trigger], to size its keys by; 0 for none. */
  menuColumns(outer: PopupFrame, trigger: PopupFrame, keyHeight: number, lift: number): number;
  menuRoom(outer: PopupFrame, trigger: PopupFrame, keyHeight: number, lift: number): number | null;
  menuShown(punctuation: Record<string, string>): string[];
  /** Where it pops up, its keys [keyWidth] wide; [editorState] after it, the order it is stored in may be another. */
  menuPlace(outer: PopupFrame, trigger: PopupFrame, keyHeight: number, lift: number, keyWidth: number): SwipeMenuGrid | null;
  editorDelete(): void;
  editorToggle(mark: string): void;
  editorAdd(text: string, mark: string): SwipeAdded;
  editorAddCommand(command: string): boolean;
  /** left, right: none where the dialog does not show them. */
  saveKey(slotKey: string, up: SwipeSlotData, down: SwipeSlotData, left?: SwipeSlotData | null, right?: SwipeSlotData | null): boolean;
  /** The scroll lists as stored now, before one is edited over them; the editor open keeps its own. */
  takeScroll(stored: string): void;
  saveScroll(): boolean;
  resetScroll(id: string): boolean;
  scrollNewer(): boolean;
  scrollRows(): SwipeScrollRow[];
  /** What a way's 命令 offers here; stored: the way's own as its dialog opened. */
  swipeCommands(stored?: string): string[];
  /** swipeCommands (or, scroll, what a wheel's 命令 offers) under their groups, in the order shown. */
  commandGroups(scroll: boolean, stored?: string): SwipeCommandGroup[];
  canUndo(): boolean;
  /** The last action was refused: key_swipes would have gone past what a backup restores. */
  tooLong(): boolean;
  undo(): boolean;
  applyPreset(firstUp: boolean): boolean;
  flipAll(): boolean;
  flip(keys: string[]): boolean;
  /** way 1 上滑, 0 下滑, -1 both; first: 长按首选, else 空. */
  setAll(keys: string[], way: number, first: boolean): boolean;
  resetKeys(keys: string[]): boolean;
  resetKey(slotKey: string, longPress: string): boolean;
  canResetAll(): boolean;
  /** 'all', 'scroll' or 'press'. */
  resetAllSays(): string;
  resetAll(): boolean;
}

/** A text's 使用变量: what it types now; each part not filled in (dropped: an unknown name, gone; else a $ typed as is). */
export interface SwipeVariables {
  now: string;
  problems: SwipeVariableProblem[];
}

export interface SwipeVariableProblem {
  written: string;
  dropped: boolean;
}

/** What a text with 使用变量 types at clock (yyyyMMddHHmmss, local); item: a long press's item, read as stored. */
export function swipeVariablesNow(text: string, clock: number, item: boolean): SwipeVariables;

/** A state's sheet of a theme's pet (pet_door.rs). */
export interface PetSheet {
  name: string;
  path: string;
}

/** A sheet as measured; width 0: it did not read. */
export interface PetSize {
  name: string;
  width: number;
  height: number;
  bytes: number;
  animated: boolean;
}

/** A sheet to decode at this size. */
export interface PetDecode {
  name: string;
  path: string;
  width: number;
  height: number;
}

/** The frame to draw: of sheet name, its rectangle s* there into d* of the box; smooth: with filtering. */
export interface PetDraw {
  name: string;
  sx: number;
  sy: number;
  sw: number;
  sh: number;
  dx: number;
  dy: number;
  dw: number;
  dh: number;
  smooth: boolean;
}

/** Px of the panel. */
export interface PetBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Placed standing above: above over the app, else at the bar's end at scale; the bar's words leave it room px at their
 *  start (roomStart) or end. */
export interface PetStand {
  left: number;
  top: number;
  scale: number;
  above: boolean;
  roomStart: boolean;
  room: number;
}

/** The user's spot (pet_spots): x across 0–1, y up 0–1, below 0 sunk into the bar's end. */
export interface PetSpot {
  x: number;
  y: number;
}

/** A finger lifted: act none, tap, double, swipe, wait or drop; dropped, the spot to keep. */
export interface PetUp {
  act: string;
  spot?: PetSpot | null;
}

/** Dragged: where its box goes; tick as it reaches a snap line. */
export interface PetMoved {
  left: number;
  top: number;
  tick: boolean;
}

/** Where it stands for a screen reader: across left, right or at; height sunk, standing or up. */
export interface PetSaid {
  across: string;
  xPercent: number;
  height: string;
  yPercent: number;
}

/** The theme's pet, as Android's PetHost holds it: the board's pet_host, pet_frames, pet_place, pet_touch and the scene's
 *  PetMachine. Times are ms. */
export class ScenePet {
  size(): number;
  above(): boolean;
  /** At the bar's end over the keys, the bar narrowed by this at its end. */
  barRoom(): number;
  /** Standing above, the room over the keyboard it needs. */
  roomNeeded(): number;
  drawn(bx: number, by: number): boolean;
  sheets(): PetSheet[];
  plan(sizes: PetSize[]): PetDecode[];
  loaded(decoded: string[]): boolean;
  hit(names: string[], widths: number[], heights: number[], rows: number[], pixels: Uint8Array[]): void;
  show(on: boolean, now: number): void;
  /** A key sent send: true where a waiting tap runs now. */
  key(send: string, now: number): boolean;
  /** A finger went 'down' or 'up' on the keys or the bar, or all were taken off them ('cancel'): true where a waiting tap runs now. */
  keysTouched(edge: string, now: number): boolean;
  frame(now: number): PetDraw | null;
  /** -1: none. */
  nextAt(now: number): number;
  overKeys(keys: PetBox, words: PetBox, ltr: boolean): number[];
  stand(keys: PetBox, top: number, ltr: boolean, saved: PetSpot | undefined | null, bar: PetBox, slot: number): PetStand;
  boxAbove(): PetBox | null;
  faded(x: number, top: number, bottom: number): boolean;
  takes(faded: boolean, writes: boolean, actions: string): boolean;
  lifted(): boolean;
  /** pass, keep or count. */
  down(now: number, x: number, y: number, bx: number, by: number, takes: boolean): string;
  held(now: number): boolean;
  moved(x: number, y: number): PetMoved | null;
  up(now: number, x: number, y: number, double: boolean): PetUp;
  timeout(now: number): string;
  cancel(now: number): boolean;
  /** A gesture (tap, double, swipe): the command it runs, as a key's swipe would. */
  perform(gesture: string, actions: string, password: boolean, now: number): string | null;
  /** Whether a double tap is set in actions (pet_actions). */
  doubleSet(actions: string): boolean;
  running(on: boolean): void;
  spotNow(saved: PetSpot | undefined | null): PetSpot | null;
  nudged(from: PetSpot, step: string): PetSpot | null;
}

/** The theme's pet; null where it has none. */
export function petOf(theme: SceneTheme, petAbove: boolean, barDp: number, density: number, lowMemory: boolean, slop: number,
  longMs: number, doubleMs: number): ScenePet | null;
export function petSpotIn(spots: string, landscape: boolean, floating: boolean): PetSpot | null;
export function petSpotSet(spots: string, landscape: boolean, floating: boolean, to: PetSpot | undefined | null): string;
export function petSaid(spot: PetSpot): PetSaid;


/** 网址和邮箱's two lists of endings: email's without @ (qq.com), url's with their dot (.com). */
export interface AddressSuffixes {
  email: string[];
  url: string[];
}

/** The lists as stored (address_email_suffixes, address_url_suffixes), undefined for the default ones. */
export function addressSuffixes(email?: string, url?: string): AddressSuffixes;
export function addressSuffixesDefault(): AddressSuffixes;
/** What typed is kept as on the email list (@QQ.com → qq.com), or the url list's (COM → .com); null where it is none. */
export function addressSuffixEntry(email: boolean, typed: string): string | null;

/** A phone's letters of 2–9. */
export function nineLettersStandard(): string[];
/** What 1 shows with nothing typed, with key_lists and scroll_lists as stored, marks as punctuation has them typed; empty: ,.?!. */
export function nineOne(punctuation: Record<string, string>, lists: string, scroll: string): string[];
/** t9_letters with key digit's (its character code) letters typed: a–z, each once, at most five; none typed, a phone's. */
export function nineLettersEdited(text: string, digit: number, typed: string): string;
/** The letters a–z on no key. */
export function nineLettersMissing(text: string): string;

/** 插入变量's rows: a variable's name bare (year, written ${year}) and what it types at clock (yyyyMMddHHmmss, local). */
export interface TextVariableRow {
  name: string;
  now: string;
}

export function textVariableRows(clock: number): TextVariableRow[];

/** 手势's page: two_finger_gestures read, each way (up, down, left, right) a command's key, 'none' or a later version's. */
export interface TwoFingerShown {
  on: boolean;
  ways: string[];
}

export function twoFingerShown(stored: string): TwoFingerShown;

/** stored with way ('up' and the others) set to key's command ('none': none); way '': turned on or off by key 'on'/'off'. */
export function twoFingerWith(stored: string, way: string, key: string): string;

/** The commands a way may run here, under the key swipes' groups, after 无. */
export function twoFingerOffered(): SwipeCommandGroup[];

/** 展开候选's page in two: the left part's share of the page's width, the mask's fade in, stay and fade out in ms. */
export interface ExpandedZones {
  share: number;
  fadeInMs: number;
  stayMs: number;
  fadeOutMs: number;
}

export function expandedZones(): ExpandedZones;

/** Whether the page is split: bars as filterBar gives it, something typing, 笔画筛选 on the keys, no screen reader. */
export function expandedSplit(bars: number, typing: boolean, strokesDrawn: boolean, screenReader: boolean): boolean;

/** Whether x of a page width wide (px) is in the part a line is drawn on. */
export function expandedDraws(x: number, width: number): boolean;

/** px a finger goes on the left before it draws: 筛选灵敏度 lift (its name), a row row px high, density px a vp. */
export function expandedLine(lift: string, row: number, density: number): number;

/** A line (x and y in turn, px) as the bar's key of its filter names it ('stroke-p', 'tone-4'); null where neither. */
export function expandedDrawn(tones: boolean, path: number[]): string | null;

/** Whether the mask shows as the page opens split, by its showings as stored. */
export function zonesHintDue(stored: string): boolean;

/** The showings once the mask showed: touched away goneMs after it came, undefined where it went by itself. */
export function zonesHintShown(stored: string, goneMs?: number): string;

/** Left fill, left text, right fill, right text, ARGB, from the theme's accent, key and the page's under. */
export function zonesHintColors(accent: number, key: number, under: number): number[];

/** The system's row under a docked keyboard: the ground drawn there, its buttons black or white, and what the bottom
 *  padding over it goes on in from the keys. */
export interface SystemRowLook {
  ground: number;
  underKeys: number;
  darkButtons: boolean;
}

/** pet_actions read: each gesture's command key (tap, double, swipe in turn), '' for none; newer: a later version's. */
export interface PetActionsRead {
  commands: string[];
  newer: boolean;
}

export function petActionsRead(text: string): PetActionsRead;
/** pet_actions with gesture index (0 tap, 1 double, 2 swipe) running command ('' for none); a later version's kept. */
export function petActionsSet(text: string, index: number, command: string): string;
/** The commands a pet can run here, as keys, in the picker's order; stored: the gesture's own. */
export function petActionsOffered(stored?: string): string[];
/** Whether pet_spots holds a place the pet was dragged to. */
export function petSpotsSet(text: string): boolean;
/** pet_spots with every place forgotten; a later version's kept. */
export function petSpotsCleared(text: string): string;

export interface HardwarePress {
  /** 0 none, 1 中/英, 2 the next input method, done after the key. */
  action: number;
  /** It goes neither to the engine nor to the app. */
  consumed: boolean;
}

export interface HardwareReply {
  reply: KeyReply;
  /** The engine took it; else the app has it. */
  taken: boolean;
}

/** A place on the screen, in px. */
export interface WindowSpot {
  x: number;
  y: number;
}

/** Where the hardware keyboard's window goes (float_door.rs): area the screen's width, height and the band clear of
 *  the bars (top, bottom); cursor x, top and bottom, empty for none. */
export class HardwarePlace {
  constructor();
  newField(): void;
  /** Something typed: under the cursor's line, or over it near the bottom. */
  typing(cursor: number[], w: number, h: number, area: number[], gap: number): WindowSpot;
  /** Nothing typed: the keyboard button alone after the cursor, moved by this field's drag. */
  alone(cursor: number[], w: number, h: number, area: number[], gap: number): WindowSpot;
  /** Mid-drag: kept on the screen. */
  dragged(x: number, y: number, w: number, h: number, area: number[]): WindowSpot;
  /** The place kept for a field that tells no cursor, fractions of the screen; a negative one for none. */
  kept(x: number, y: number): void;
  /** null where the drag was this field's alone, else what to keep. */
  drop(x: number, y: number, area: number[]): WindowSpot | null;
}

/** A hardware keyboard's shortcuts and keys held: mods 1 Ctrl, 2 Shift, 4 Alt, 8 Meta, 16 Caps Lock, 32 Num Lock, 64 up. */
export class HardwareKeys {
  constructor();
  press(code: number, mods: number, time: number, applies: boolean): HardwarePress;
  /** Whether the app does not get the key, the engine having answered took. */
  engineTook(code: number, up: boolean, took: boolean): boolean;
  forget(): void;
  changed(im: string, current: string, enabled: string[]): void;
  /** action as press's (1 toggle, 2 next); null for nowhere, and for 0. */
  switchTo(action: number, current: string, enabled: string[]): string | null;
}

/** 悬浮键盘 and 单手模式 (style_door.rs): a shape's 键盘样式 and what is under it, as stored. */
export interface StoredStyle {
  style: string;
  under: string;
}

/** The one-handed keys: at the left or not, and their width in vp. */
export interface HandPlace {
  left: boolean;
  width: number;
}

/** widthDp in vp, keysHeightPx the keys'; the scene scaled by textScale and resize; a resize from minDp to maxDp. */
export interface FloatSize {
  widthDp: number;
  keysHeightPx: number;
  textScale: number;
  resize: number;
  minDp: number;
  maxDp: number;
}

/** A share of the room each way (0 left or top, 1 right or bottom), or a place in px. */
export interface FloatSpot {
  x: number;
  y: number;
}

/** NORMAL, SPLIT, FLOATING or ONE_HANDED ("" for none stored) on a screen widthDp wide, landscape as screenLandscape says. */
export const keyboardStyleShown: (style: string, under: string, landscape: boolean, widthDp: number) => string;
/** to: FLOATING or ONE_HANDED; on, or back to what was under it. */
export const keyboardStyleToggled: (style: string, under: string, landscape: boolean, widthDp: number, to: string) => StoredStyle;
/** Turned, or wide enough to be laid out as turned (an unfolded foldable upright): screen_shape::landscape. */
export const screenLandscape: (widthDp: number, heightDp: number) => boolean;

/**
 * A split keyboard's keys docked at a side, in vp from the left (Android's InputView and WideSidePlacing): the keys'
 * place; the side area (areaKind Pad or Columns, none where areaWidth is 0); the room the swap button is
 * centred in (none where swapWidth is 0).
 */
export interface SplitPlace {
  boardX: number;
  boardWidth: number;
  areaKind: string;
  areaX: number;
  areaWidth: number;
  swapX: number;
  swapWidth: number;
}

/**
 * dock Right/Left/Full and side Pad/Columns/None as stored; window Letters, OtherLayout, Picker, Clipboard or
 * ExpandedCandidates (lettersLast: the letters under the expanded candidates); narrow: a narrow keyboard of keys shows.
 * cutLeft, cutRight: how far a cutout reaches in under the keys, which the side area keeps clear of. null: the keys take
 * the whole width.
 */
export const splitPlace: (dock: string, side: string, window: string, lettersLast: boolean, narrow: boolean,
  widthDp: number, cutLeft: number, cutRight: number) => SplitPlace | null;
/** 竖屏键盘样式, 横屏键盘样式 on a screen shortDp by longDp: NORMAL, SPLIT, FLOATING or ONE_HANDED; and what picking one stores. */
export const keyboardStyleRow: (stored: StoredStyle, landscape: boolean, shortDp: number, longDp: number) => string;
export const keyboardStylePicked: (stored: StoredStyle, landscape: boolean, shortDp: number, longDp: number, to: string) => StoredStyle;
/** Android's KeyboardStyles.splitDockOffered: either shape of a screen shortDp by longDp splits by its stored style, or a board by its own (boards: board_styles as stored;
 * users: the ids of the user's layouts that split, a line each). */
export const splitDockOffered: (portrait: StoredStyle, turned: StoredStyle, shortDp: number, longDp: number, boards: string,
  users: string) => boolean;
/** Whether the letter keyboard of layout id board splits, by its own style or the shape's; the panels over it as it. */
export const boardSplits: (stored: StoredStyle, landscape: boolean, widthDp: number, boards: string, board: string) => boolean;
/** A board's own style, NORMAL or SPLIT, '' for 跟着总的设置; and boards with another. */
export const boardOwnStyle: (boards: string, landscape: boolean, board: string) => string;
export const boardOwnStyled: (boards: string, landscape: boolean, board: string, to: string) => string;
/** The layout id a letter keyboard shown is drawn with (PinyinNine: nine). */
export const boardId: (shown: string) => string;

/** 重复上屏 (board's last_commit). */
export class LastCommit {
  constructor();
  /** text went in, a stretch of the voice talk talk; hidden: a password's, or a clip's shown as dots. */
  told(text: string, talk: number | null | undefined, hidden: boolean): void;
  /** Null where the key does nothing: in a password, or while something is typed. Empty: nothing to repeat, to be said. */
  repeat(password: boolean, typing: boolean): string | null;
  /** The keyboard put away. */
  forget(): void;
}

/** text in place of replacing, where that is still before the cursor. */
export interface MarkReplaced {
  text: string;
  replacing: string;
}

/** What the bar offers in place of the mark the nine keys' 1 typed (board's mark_offers). */
export class MarkOffers {
  constructor();
  /** The key typed mark; lists the user's, marks as the punctuation maps them. */
  typed(mark: string, lists: string, marks: Record<string, string>): void;
  shown(): string[];
  pick(index: number): MarkReplaced | null;
  /** Anything else pressed or written, the cursor moved, another field. False: none were offered. */
  end(): boolean;
}

/** The number keyboard kept across fields and its lock (board's StickyNumbers). */
export class NumbersKept {
  constructor();
  /**
   * At each field's start, in app: plain text, or a field with a number pad of its own; same: all it tells of itself is
   * the last one's. Whether the number keyboard shows, though the field has no pad.
   */
  started(app: string | null | undefined, plain: boolean, pad: boolean, same: boolean): boolean;
  /** The user's switch shown. */
  switched(numbers: boolean): void;
  hidden(): void;
  /** Shown again in the field it was hidden in, numbers on it. */
  shownAgain(numbers: boolean): void;
  toggleLock(): void;
  locked(): boolean;
}

/** A fold, an unfold or a turn: the code kept through an app's stop and start of its same field (board's resized::Kept). */
export class ResizeKept {
  constructor();
  /** Resized in field (resizeField's; none: no field) at now ms; composing: the engine holds code for it. */
  resized(field: string | null | undefined, composing: boolean, now: number): void;
  /** At inputStop: true where the code is kept. */
  finishing(now: number): boolean;
  /** At inputStart: keep (the same field), drop (another: what a stop left out is done now) or "". */
  started(field: string | null | undefined, now: number): string;
}
/** A field as resizeKept tells them apart: its app, pattern, Return's kind, placeholder, ability and capitalize mode. */
export const resizeField: (app: string, pattern: number, enter: number, placeholder: string, ability: string,
  capitalize: number) => string;
/** side Left or Right; null where too narrow to leave room beside. */
export const oneHandedPlace: (side: string, widthDp: number) => HandPlace | null;
export const floatingSize: (keptWidthDp: number, screenWidthDp: number, dockedWidthDp: number, dockedKeysPx: number,
  barsPx: number, roomPx: number) => FloatSize;
export const floatingKeptSpot: (x: number, y: number, old: FloatSpot) => FloatSpot;
export const floatingPlace: (spot: FloatSpot, w: number, h: number, roomW: number, roomH: number) => FloatSpot;
export const floatingRoom: (windowHeight: number, topInset: number, bottomInset: number, mark: number, overBar: boolean) => number;
export const floatingSpot: (left: number, top: number, w: number, h: number, roomW: number, roomH: number) => FloatSpot;
export const floatingGrowsDown: (handleBottom: boolean, top: number, bottom: number, roomTop: number, roomBottom: number) => boolean;

/** A resize by the strip's left button, its right corner staying. */
export class FloatingResize {
  constructor(widthDp: number, density: number, widthPx: number, heightPx: number, keysHeightPx: number, down: boolean,
    acrossPx: number, alongPx: number, minDp: number, maxDp: number);
  widthDp(dx: number, dy: number): number;
  /** The screen reader's 放大 or 缩小: a tenth. */
  step(nowDp: number, bigger: boolean): number;
  /** min, max or "". */
  limit(widthDp: number): string;
}

export interface DragStep {
  x: number;
  y: number;
  left: number;
  top: number;
  inZone: boolean;
  growsDown: boolean;
}

/** Dragging the floating keyboard: let go pushed past its lowest place, it docks. */
export class FloatingDragDoor {
  constructor(slop: number);
  start(slack: number): void;
  moved(left: number, top: number, dy: number, w: number, h: number, roomW: number, roomH: number, handleBottom: boolean): DragStep;
}

/** The docked strip's grip held for the long-press time floats the keyboard. */
export class GripPressDoor {
  constructor(slop: number, gripWidth: number);
  down(x: number, y: number, stripWidth: number): boolean;
  moved(x: number, y: number): void;
  end(): void;
  fire(): boolean;
}

export const floatingUnderFinger: (x: number, y: number, gripX: number, gripY: number, w: number, h: number, roomW: number,
  roomH: number) => FloatSpot;
/** [start scale, pivot px] along one axis. */
export const floatingShrink: (from: number, fromSize: number, to: number, toSize: number) => number[];

export interface WindowLook {
  radiusDp: number;
  round: boolean;
  borderDp: number;
  borderColor: number;
  elevationDp: number;
  /** Absent (N-API leaves a None field unset) for the default. */
  shadowColor?: number;
  handleFill?: number;
  gripColor: number;
  iconColor: number;
  gripWidthDp: number;
  gripHeightDp: number;
}

/** The voice pack under the data group's root: engine base or fun, its version, the models' directory. */
export interface VoicePack {
  engine: string;
  version: number;
  dir: string;
}

/** The voice pack installed under root, null without one this build takes. */
export function voicePack(root: string): VoicePack | null;

/** What the App's row and the microphone say of the voice pack: state missing, ready, needsUpdate, needsNewerApp or
 *  damaged; line the row's, tip the microphone's (empty: ready). */
export interface VoicePackState {
  state: string;
  engine: string;
  version: number;
  line: string;
  tip: string;
}

export function voicePackState(root: string): VoicePackState;

/** Changes whenever another voice pack, or none, is put in place. */
export function voiceStamp(root: string): string;

/** Where the last talk's models were loaded to run: allowed the cores ("0-15"), mhz their top clocks fastest first
 *  ("3100×1 2700×2", empty where unreadable), qos the voice threads' level (-1 unknown). */
export interface VoiceCpu {
  threads: number;
  allowed: string;
  mhz: string;
  qos: number;
}

/** null before a talk loaded its models in this process. */
export function voiceCpu(): VoiceCpu | null;

/** 测速 on threads threads, the helpers of the first one's QoS if asked (asks: how many of the recognizer's threads did,
 *  asksQos: the lowest level they then had, -1 where it did not take): load and decode (its middle one) in ms (decode
 *  below 0: cut short, too slow), parts the
 *  enhanced pack's encoder, prompt and words (zeros the basic one's), own and others what the decoding thread and the
 *  rest had of the cores (below 0 unread), memory GB/s (threads 1 alone), cpu its features. Of plain work: mhz the
 *  slowest thread's, round a small piece each till the slowest is done and wake from telling the sleeping helpers till
 *  all are at it, in µs. */
export interface VoiceSpeed {
  threads: number;
  asked: boolean;
  load: number;
  decode: number;
  parts: number[];
  own: number;
  others: number;
  mhz: number;
  round: number;
  wake: number;
  memory: number;
  asks: number;
  asksQos: number;
  cpu: string;
}

/** clip (16 kHz mono WAV) through the pack under root, then plain work, off this thread, once the models of others in
 *  this process are gone (a talk's kept ones are let go for it); rejects, saying why for the page, without a pack, or
 *  stopped: a talk's begin stops it too. */
export function voiceSpeed(root: string, clip: ArrayBuffer, threads: number, asked: boolean): Promise<VoiceSpeed>;

/** Every voiceSpeed called so far ends soon. */
export function voiceSpeedStop(): void;

/** What a talk whose field went ends with, kept for the next field; partly: some of it is in. */
export function voiceFieldLeft(partly: boolean): string;

/** What was done in a field since a text was thrown at it: typed and still there, characters deleted past those, anything
 *  else (Return, a command, the cursor moved), whether it had some text, then or since, what was thrown at after it, and
 *  whether the last read found the field without it, and whether the field was emptied or told a Return since. */
export interface AsideSince {
  typed: string;
  deleted: number;
  other: boolean;
  stood: boolean;
  thrown: string[];
  lacked: boolean;
  sent: boolean;
}

/** A text turnedAway put aside, rest of it to be offered: 'yes' where it is sure not to be in, 'no', 'unsure' (say its words, offer nothing), or 'aside'
 *  still; same: the field it was thrown at, before and after: its text as read, 1000 on each side of the cursor, pending: a preview or a word half typed stands
 *  in it. */
export function asideNow(text: string, rest: string, before: string | null, after: string | null, same: boolean, since: AsideSince,
  pending: boolean): string;

/** What of a talk's text is not in a field left with the preview shown, which stays there as text. */
export function voiceRestOf(text: string, shown: string): string;

/** What to ask before the pack in fd from offset replaces the one there; empty: nothing. fd the caller's to close. */
export function voiceReplacing(fd: number, offset: number, root: string): string;

/** 「估计：…」: whether the enhanced pack under root writes while one speaks here, by device's calibration kept at the path
 *  calibration; empty for another pack, or before a talk taught it. */
export function voiceEstimate(root: string, calibration: string, device: string): string;

/** The generations an import replaced, once no keyboard is to open them again. */
export function voiceSweep(root: string): void;

export function voiceDelete(root: string): void;

/** outcome imported, already (the same pack was there), cancelled or refused (said: why); replaced `<engine> <version>`
 *  or empty. */
export interface VoiceImportDone {
  outcome: string;
  engine: string;
  version: number;
  replaced: string;
  said: string;
}

/** One voice pack import, watched from the App's page while it runs. */
export class VoiceImport {
  constructor();
  /** The pack in fd (the caller's to close once this returns) from offset for length bytes (-1: to its end) onto the
   *  shelf under root, free bytes free there, off this thread. */
  run(fd: number, offset: number, length: number, root: string, free: number): Promise<VoiceImportDone>;
  /** From 0 to 1. */
  progress(): number;
  cancel(): void;
}

/** What the field's selection says of a talk's preview: the keyboard's own writes expected back, any other cursor
 *  taking the preview away, an emptied field taking it gone. */
export class VoicePreviewWatch {
  constructor();
  begin(field: string): void;
  /** The keyboard wrote: its preview len long from at (0: none), the cursor then at cursor. */
  wrote(at: number, len: number, cursor: number): void;
  /** Where a preview shown now starts: where the keyboard's last text left the cursor, no selection told since and read
   *  still the late read taken then; else read. Once. */
  startsAt(read: number): number;
  /** The preview that was at at (-1: none, or not all of it went in) replaced by len units typed, the cursor read read after. */
  typed(at: number, len: number, read: number): void;
  /** [begin, end] to select after a tap away took the preview off, now in ms; empty for none. */
  putBack(now: number): number[];
  /** Before moved: [begin, end] to select again (ArkUI moved the cursor back after a put), [0] no news, empty for moved. */
  bounced(begin: number, end: number, now: number): number[];
  /** In place of moved where the selection told is only the echo of what the keyboard wrote. */
  echo(begin: number, end: number): void;
  /** away, left (as text, counted as typed), gone, or empty for nothing. */
  moved(begin: number, end: number, empty: boolean): string;
  /** [the talk's field, its preview still in it]; started: the field started again, not its attributes changed. */
  restarted(field: string, started: boolean): boolean[];
  owns(field: string): boolean;
}

/** 怎么开始说话's line. */
export function voiceStartLine(holdTalks: boolean, toolbar: string): string;

export interface VoiceRule {
  said: string;
  written: string;
  afterNumber: boolean;
}

/** 语音写法's file read: unread the lines kept as they are, skipped how many did not read, newer a later version's. */
export interface VoiceWritingPage {
  rules: VoiceRule[];
  unread: string[];
  skipped: number;
  newer: boolean;
}

export function voiceWritingRead(text: string): VoiceWritingPage;

export function voiceWritingFormat(rules: VoiceRule[], unread: string[]): string;

/** rules as they then are, or problem and the field (said, written) it is under. */
export interface VoiceWritingEdit {
  rules?: VoiceRule[] | null;
  field: string;
  problem: string;
}

/** said → written in place of the rule was names (null: a new one). */
export function voiceWritingEdited(rules: VoiceRule[], was: string | null, said: string, written: string,
  afterNumber: boolean): VoiceWritingEdit;

export interface VoiceWritingImport {
  rules: VoiceRule[];
  said: string;
  changed: boolean;
}

export function voiceWritingImported(rules: VoiceRule[], file: string): VoiceWritingImport;

/** A talk's settings: endMark Auto, Keep or Drop; writing 语音写法's file; habits 用我的输入习惯; hold the space's
 *  cancel distance in px for a held talk, 0 for a tapped one. */
export interface VoiceTalk {
  endMark: string;
  /** 灵敏度: Normal, High or Higher. */
  sensitivity: string;
  /** 标点换成空格. */
  marksAsSpaces: boolean;
  unitSymbols: boolean;
  writing: string;
  habits: boolean;
  hold: number;
  /** 悬浮语音键盘's key pressed: the finger's alone to end till goesOn. */
  pressed?: boolean;
}

/** 悬浮语音键盘's rules (board's voice_board), one a keyboard. */
export class VoiceBoardRules {
  constructor();
  /** down, tick, moved (dy vp from the press), up, letGo, tapped, quiet, interrupted, key (key), ended, left. What to
   *  do, in order: 1 start, 2 goes on, 3 into the cancel zone, 4 out of it, 5 finish, 6 type what shows, 7 stop now,
   *  8 cut the tail, 9 drop; from 100 on a key. */
  told(event: string, now: number, dy: number, key: number): number[];
  /** idle, pressed, held, cancel, tapped, ending. */
  state(): string;
  began(selected: string): void;
  wrote(text: string): void;
  forget(): void;
  /** The characters to say were typed, -1 with nothing to take back. */
  count(): number;
  units(): number;
  undo(before: string): VoiceBoardUndone | null;
  mark(slot: string, before: string): boolean;
}

export interface VoiceBoardUndone {
  delete: number;
  put: string;
}

export interface VoiceBoardSituation {
  on: boolean;
  aside: boolean;
  voicePack: boolean;
  textPack: boolean;
  onScreen: boolean;
  password: boolean;
  number: boolean;
}

export function voiceBoardShown(s: VoiceBoardSituation): boolean;

/** The four slots, each its kind (t text, v with variables, c command) and then its text or command. */
export function voiceBoardSlots(raw: string): string[];

export function voiceBoardWith(raw: string, at: number, slot: string): string;

export function voiceBoardOffered(): SwipeCommandGroup[];

/** The icon the scene names a slot's command by. */
export function voiceBoardIcon(command: string): string;

export interface VoiceBoardSize {
  width: number;
  height: number;
}

/** vp. */
export function voiceBoardSize(width: number): VoiceBoardSize;

/** Shares of the room, x and y; px. kept below 0: never dragged. caret: the cursor's top and bottom in the room, or
 *  empty. */
export function voiceBoardSpot(kept: number[], size: number[], room: number[], density: number, caret: number[]): number[];

export function voiceBoardStepped(x: number, y: number, dx: number, dy: number): number[];

/** A voice pack imported: its version, or 0 and said why not. */
export interface VoiceImported {
  version: number;
  said: string;
}

/** The voice pack in fd (the caller's to close once this returns), from offset for length bytes (-1: to its end),
 *  unpacked under root, free bytes free there, off this thread. */
export function voiceImport(fd: number, offset: number, length: number, root: string, free: number): Promise<VoiceImported>;

/** The field a talk types into, as the editor says it. */
export interface VoiceField {
  search: boolean;
  uri: boolean;
  email: boolean;
  sends: boolean;
  shortMessage: boolean;
  multiLine: boolean;
  package: string;
}

/** What the keyboard does now: status (the card's line, text), show (the heard text), compose (text typed, then
 *  composing in the preview), commit, level (the wave, 0 to 1), stopMic, end (text: the notice bar's, empty for none). */
export interface VoiceTurn {
  kind: string;
  text: string;
  composing: string;
  level: number;
}

/** 灵敏度's 试一试: per sensitivity (Normal, High, Higher) whether it hears speech now, and whether it did since
 *  the probe opened; level the talk's meter's, 0 to 1. */
export interface VoiceProbeState {
  level: number;
  speaking: boolean[];
  heard: boolean[];
}

/** The microphone as a talk reads it, silero (the HAP's) scoring each window; one a page: its native memory is not the
 *  collector's to see. */
export class VoiceProbe {
  constructor(silero: ArrayBuffer);
  /** Nothing heard yet, for another try. */
  restart(): void;
  /** silero let go; pcm hears nothing after. */
  close(): void;
  /** 16-bit little-endian mono at 16 kHz, as read. */
  pcm(samples: ArrayBuffer): VoiceProbeState;
}

/** One keyboard's voice input, every call on the engine's thread. */
export class Voice {
  /** silero: the HAP's VAD model; notice: turn may have something, on this thread; Fun-ASR's calibration kept at the
   *  path calibration for device, taken over from the path before, an earlier version's place. */
  constructor(silero: ArrayBuffer, notice: () => void, calibration?: string, device?: string, before?: string);
  /** A talk with the pack under root, the microphone the caller's to open; false: no voice pack. composes: the field
   *  takes a preview. */
  begin(engine: Engine | null, root: string, field: VoiceField, composes: boolean, talk: VoiceTalk): boolean;
  /** What begin has to tell of 语音写法's file, once for each file; empty for nothing. */
  note(): string;
  /** The microphone's samples: 16-bit little-endian mono at 16 kHz. */
  pcm(samples: ArrayBuffer): void;
  /** The field about to be let go: the talk told to type what shows, its turns up to that commit waited for here a
   *  while at most, to be applied before the field goes. One turn "dropped" alone: the talk went with the field
   *  (held in the cancel zone), nothing of it typed. */
  leave(engine: Engine | null, now: VoiceAskNow): VoiceTurn[];
  /** mic, mask, outside, hidden, inputEnded, interrupted; held: lift, again, or dropped (the touch taken away). */
  press(press: string): void;
  /** The press the talk began by was a tap. */
  goesOn(): void;
  /** The space is held for the talk on. */
  holding(): boolean;
  /** The held finger dy px from where it went down: 1 now in the cancel zone, 0 back in the talk's, -1 unchanged. */
  holdMoved(dy: number): number;
  /** The last talk's numbers, a line each, for the voice settings page; toText: ms from the lift to the text in the
   *  field, below 0 for none. Empty before a talk ended. */
  talked(toText: number): string;
  /** Another pack, or none, in place: the models kept let go now. */
  letGo(): void;
  noMicrophone(): void;
  /** away, left or gone. */
  taken(how: string): void;
  /** The phone's ThermalLevel and DevicePowerMode now, below 0 unknown. */
  heat(level: number, powerMode: number): void;
  field(sameField: boolean, password: boolean, ownsComposing: boolean): void;
  cancel(): void;
  talking(): boolean;
  /** How far the talk's thread has got: the same looked at again and again, it hangs in a model's call and would never end
   *  the talk by itself. 0 with none on. */
  beats(): number;
  /** The tests' recording (16 kHz mono WAV) in place of the microphone, then the talk stopped as the
   *  quiet stops it. */
  clip(path: string): void;
  /** What to do now, the talk's questions answered by engine meanwhile; what was said handed to it only where the field
   *  asks now. */
  turn(engine: Engine | null, now: VoiceAskNow): VoiceTurn[];
}

/** An import's outcome: failure `too_large`, `not_text`, `empty` or `write` (the last table kept), else what it kept. */
export interface AuxImport {
  failure?: string | null;
  chars: number;
  codes: number;
  skipped: number;
  /** 乱序17 types it: its letters stand for initials. */
  onLuan17: boolean;
}

/** bytes, a file of characters and their codes the user chose, as the table userDir's engine reads for 辅助码. */
export function auxCodeImport(userDir: string, bytes: Uint8Array): AuxImport;

/** userDir's imported 辅助码 table: how many characters it has, 0 for none, and AuxImport's onLuan17. */
export interface AuxKept {
  chars: number;
  onLuan17: boolean;
}

export function auxCodeImported(userDir: string): AuxKept;

/** The 双拼 scheme typed with: stored its setting's value, scheme its name to the boards; missing, notice: one chosen that does not read. */
export interface SchemeInUse {
  stored: string;
  scheme: string;
  semicolon: boolean;
  missing?: string;
  notice?: string;
}

/** Reads the scheme for this process: before a board is made or asked about it, and again where its file may have changed. */
export function schemeInUse(userDir: string, stored: string): SchemeInUse;

/** A choice of 双拼方案: own, the user's; reads false: its file is broken. */
export interface SchemeRow {
  stored: string;
  name: string;
  own: boolean;
  inUse: boolean;
  reads: boolean;
}

/** The app's five, then the user's. */
export function schemeRows(userDir: string, stored: string): SchemeRow[];

/** Empty for one never here; a deleted one says so. */
export function schemeName(userDir: string, stored: string): string;

/** A scheme by its setting's value, and its name or what is said of it. */
export interface SchemeNamed {
  stored: string;
  said: string;
}

/** 现成的方案 not added yet. */
export function schemeReadyMade(userDir: string): SchemeNamed[];

/** A change's outcome: error what to say, else the scheme's id, and notes, what of its text went unused. */
export interface SchemeKept {
  error?: string;
  id: string;
  notes: string[];
}

export function schemeAddReady(userDir: string, id: string): SchemeKept;

export interface SchemeKey {
  key: string;
  initials: string;
  finals: string;
}

/** 键位图: the letter rows, and how a syllable with no initial is typed. */
export interface SchemeMap {
  rows: SchemeKey[][];
  zero: string;
}

export function schemeMap(userDir: string, stored: string): SchemeMap | null;

/** A file before it is imported; error: why it cannot be. sameAs: the app's own with the same keys; twin: the user's it would replace. */
export interface SchemeLook {
  error?: string;
  name: string;
  map: SchemeMap;
  notes: string[];
  sameAs?: SchemeNamed;
  twin?: SchemeNamed;
}

/** How much of a file openedFile looks at. */
export function openedFileHead(): number;

/** What a file another app opens with this one is, head its first openedFileHead bytes: pack, backup, theme, layout, scheme,
 *  dictionary; "" for nothing the app imports. */
export function openedFile(head: Uint8Array, name: string): string;

/** bytes, a file's of the name file, or a pasted text's. */
export function schemeLook(userDir: string, bytes: Uint8Array, file: string): SchemeLook;

/** over: the user's scheme it replaces, empty for a new one. */
export function schemeKeep(userDir: string, bytes: Uint8Array, name: string, over: string): SchemeKept;

export function schemeRename(userDir: string, id: string, name: string): SchemeKept;

export function schemeDelete(userDir: string, id: string): SchemeKept;

/** What is shared, saved and edited; null where it does not read. */
export function schemeText(userDir: string, id: string): string | null;

export function schemeFileName(userDir: string, id: string): string;

/** A layout's {sp-hint:q} by its name (`sp-hint:q`), for the scheme typed with: the boards' texts take them. */
export function schemeKeyHints(scheme: string): Record<string, string>;

/** A result of settings search: said goes under title; opening it opens page and points at row (empty: the page
 *  itself), or while that is hidden at the first of via that is shown, then says hint if any. pet_actions and
 *  keys/board/scroll are tabs of 按键字符和快捷键, to be selected. im: the input method it is of. */
export interface FoundSetting {
  id: string;
  title: string;
  said: string;
  page: string;
  row: string;
  via: string[];
  im: string;
  hint: string;
}

/** Made as the search page opens. autoLevel: autoModelLevel's. */
export class SettingsFinder {
  constructor(english: boolean, autoLevel: string);
  /** The best first; none for a blank query. added: the user's input methods, null while not known. */
  find(query: string, added: string[] | null): FoundSetting[];
  /** Every result there can be, for the tests, which open each. */
  all(): FoundSetting[];
}

/** introSeen: the newest version whose intro was shown, '' for none, not there while not judged (guideClassify). */
export interface GuideKept {
  introSeen?: string;
  introNever: boolean;
  guidePending: boolean;
  guideStep: string;
}

/** version: said over it where several versions' are shown. */
export interface IntroShown {
  id: string;
  version?: string;
}

/** What opening shows, kind: full (the guide, from the page startAt), intro (pages, then the system's two steps where
 *  system), system (those two alone) or none. seen, where there is one, is kept as introSeen: after the intro was shown,
 *  else at once. bySkip: nothing because the user skipped it in this process. */
export interface GuideShows {
  kind: string;
  startAt: string;
  pages: IntroShown[];
  system: boolean;
  seen?: string;
  bySkip: boolean;
}

/** picture: its file's name; alt: what a screen reader says of it. */
export interface GuideSaid {
  id: string;
  picture: string;
  title: string;
  body: string;
  alt: string;
}

/** ims in the order ticked, or all the user has enabled for what there is now; pinyin's keyboard and 双拼's scheme as
 *  their settings store them. */
export interface GuidePicks {
  ims: string[];
  keyboard: string;
  scheme: string;
}

/** What to write; not there for each left as it is. */
export interface GuideChange {
  enabled?: string[];
  keyboard?: string;
  scheme?: string;
}

export interface GuidePackSays {
  warns: boolean;
  restates: boolean;
}

/** The state to keep where the key introSeen is kept under is not there; an empty text is a state, seen none. used: the
 *  keyboard's word lists have answered (at over 0), or the keyboard is enabled. importedPack: a pack the user imported is
 *  there; never the app's own, which a new install has. */
export function guideClassify(used: boolean, importedPack: boolean): GuideKept;

/** by: what opened the app: launcher or keyboardRoute (a page the keyboard asked for). available: guideFeatures'. */
export function guideDecide(kept: GuideKept, enabled: boolean, selected: boolean, skipped: boolean, by: string,
  available: string[]): GuideShows;

/** Whether an intro may be due, asked before the input methods are read for guideDecide. */
export function guideMayShowIntro(kept: GuideKept, by: string): boolean;

/** The full guide's pages before the feature ones, in order. */
export function guideSetup(): string[];

/** The full guide's feature pages for this user, each or what stands in for it. */
export function guidePages(available: string[], english: boolean): GuideSaid[];

/** The pages of ids (IntroShown's), in order. */
export function guideSaid(ids: string[], english: boolean): GuideSaid[];

/** Where page lands among the pages shown now (welcome, f:chaizi), the ticks having changed them. */
export function guideLandOn(page: string, shown: string[]): number;

/** The versions with an intro, old to new. */
export function introVersions(): string[];

/** A version's intro opened from 关于: all of it, whoever asks. */
export function versionIntro(version: string, english: boolean): GuideSaid[];

/** 选中文输入法's rows, and pinyin's keyboards offered there. */
export function guideMethods(): string[];
export function guideKeyboards(): string[];

/** The ticks as the page opens. */
export function guidePicks(now: GuidePicks): GuidePicks;

/** im ticked last, or taken off; its number is its place in the ticks. */
export function guideToggled(picks: GuidePicks, im: string): GuidePicks;

/** What the ticks write over now; null for nothing. */
export function guideChange(picks: GuidePicks, now: GuidePicks): GuideChange | null;

/** The features a user of picks has, now where none is ticked. layout: pinyin's now, as boardShown names it. */
export function guideFeatures(picks: GuidePicks, now: GuidePicks, layout: string): string[];

/** ready: the text pack in use, null where none types; imported over replaced: the last import's. warns: say that the
 *  keyboard does not type without one; restates: the result only repeats the line above it. */
export function guidePackSays(ready: number | null, imported: number | null, replaced: number | null): GuidePackSays;
