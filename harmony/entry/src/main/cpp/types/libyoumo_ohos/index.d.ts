// lib/engine-rs/ffi-ohos/src/ohos.rs, by hand: napi-ohos writes none without its CLI.

/** What one key or pick does: delete deleteBefore code points before the cursor, insert commit, then show preedit
 *  and candidates. handedBack: the engine left the key; after that the keyboard does what it does in the field
 *  (Enter: the field's action; Backspace: delete the character before the cursor). */
export interface KeyReply {
  commit: string;
  deleteBefore: number;
  preedit: string;
  /** Where the cursor is in preedit. */
  preeditCursor: number;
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
  /** Beside each candidate (a table's keys still to press), '' for none; as many as candidates, or none at all. */
  hints: string[];
  /** A table's or 笔画's words to remember, shown after a pause; absent: the last is withdrawn. */
  wordOffer?: WordOffer | null;
  /** The word just remembered, told with 撤销. */
  remembered?: OfferedWord | null;
  /** Before preedit on the code row: 快速输入's name and hint. */
  aux: string;
  /** 快速输入 is open: candidates are its phrases. */
  quickPhrase: boolean;
  /** Its ＋添加 was picked. */
  addPhrase: boolean;
}

/** code: what a table types it by; 笔画's is not to be shown. */
export interface OfferedWord {
  text: string;
  code: string;
}

export interface WordOffer {
  id: number;
  words: OfferedWord[];
}

/** The keyboard shown for im (Pinyin14, EnglishNine, Text…); pinyin, shuangpin and english as the settings store them. */
export function boardShown(im: string, pinyin: string, shuangpin: string, english: string, scheme: string, password: boolean): string;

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
  /** layout: the user's drawn for it, its file's text. */
  static of(kind: string, scheme: string, multiTapMs: number, layout?: string): LetterBoard | null;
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

/** A file the text pack lacks, lying in fd as getRawFdSync gives a HAP's rawfile. */
export interface LentFile {
  name: string;
  fd: number;
  offset: number;
  length: number;
}

/** One write in the field, in order: 'insert' text at the cursor or over the selection, 'delete' count as deleteForwardSync
 *  counts (the selection, where there is one), 'action' the field's Return action, its enter key type count. */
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
  /** 笔画筛选灵敏度 in dp, where strokes are drawn now. */
  strokeLift?: number;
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
}

/** What the keyboard is to do, kind by kind of the Rust Act. */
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
  wake(live: TouchLive): TouchActs;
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
  wake(live: TouchLive): TouchActs;
}

/** A key or the page, in px. */
export interface PopupFrame {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** A long press's keys (a KeyList's count, row, first and focus) before scenePopupKeys told their width. */
export class PopupKeys {
  constructor(count: number, row: number, first: number, focus: number, keyHeight: number, lift: number,
    outer: PopupFrame, trigger: PopupFrame);
  columns(): number;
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

/** Shift (none, once, lock) as a field's capitals turn it on and off. */
/** 选输入法's cells, 更多… after them: where the finger starts, and the one in use. */
export interface MethodMenu {
  methods: string[];
  start: number;
  current?: number;
}

export function methodMenu(enabled: string[], current: string, fit: number): MethodMenu;

export class ShiftRules {
  constructor();
  next(shift: string, wants: boolean): string;
  /** A letter used it up, or the user pressed it. */
  changed(): void;
}

/** Whether a field of IME Kit's capitalizeMode wants a capital after before. */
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
export class Editing {
  constructor();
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
  lineFrom(): FieldEdit[] | null;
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
  /** The keyboard itself moves the cursor, left or up negative. */
  sliding(way: number): void;
  /** The last moved was that slide, told: what is typed since stays. */
  slid(): boolean;
  /** Another field, its cursor not known yet. */
  start(): void;
  /** False before the first edit, for which the cursor is read. */
  placed(): boolean;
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
  replace(text: string, replacing: string, before: string | null, cursor: number | null): FieldEdit[];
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
  /** False once the text pack's recognizer could not load, until another text pack. */
  loadable(): boolean;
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
  /** A tap on the line id of the menu last asked for. */
  menuAct(id: number): MenuDone;
  /** 撤销 of the act whose undo was token. */
  undoAct(token: number): MenuDone;
  /** The index-th candidate, as candidates counts; nothing is picked where it no longer is text. */
  pick(index: number, text: string, learning: boolean): KeyReply;
  /** 联想's words put away, what the engine knows of the text kept. */
  dropPredictions(): KeyReply;
  /** The input methods the text pack has the data for, by Android's names ('engine-pinyin', 'engine-wubi', …,
   *  'keyboard-us'; 'engine-t9' is pinyin's nine keys). */
  methods(): string[];
  /** Whether the text pack has 五笔 98's tables; without them WubiVersion 98 types 86's. */
  hasWubi98(): boolean;
  /** Types with name (one of methods) from now on: what is typed goes in as Return commits it. Null where it was the
   *  input method already. */
  setMethod(name: string, learning: boolean): KeyReply | null;
  /** The input method typed with. */
  method(): string;
  /** The table typed with, as its keyboard shows it; null for another input method. */
  tableBoard(): TableBoard | null;
  /** The text before the cursor where the engine did not put it: a field started, the cursor moved, text typed past the
   *  engine, another input method. 64 characters of it are enough; not for a field that must not be read. */
  field(before: string, started: boolean, learning: boolean): void;
  /** The index-th word of the offer id remembered; before as field's. */
  remember(id: number, index: number, before: string): KeyReply;
  /** 撤销 of the word just remembered, in the input method it was. */
  unremember(text: string, code: string): KeyReply;
  /** The offer id stayed up long enough to read: left, it is not made again in this field. */
  offerShown(id: number): KeyReply;
  /** Pinyin by the nine keys or by letters; what is typed is dropped. */
  setNine(nine: boolean): KeyReply;
  /** count candidates of the whole list from the from-th, fewer at its end: the expanded candidates. */
  candidates(from: number, count: number): string[];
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
  /** level 'LOW', 'MEDIUM' or 'HIGH' (which sentence models run where ModelLevel is Auto) and options by the settings
   *  schema's keys ('Fuzzy/Z_ZH', 'ShuangpinProfile', 'Wubi/Hint', …), a flag 'True' or 'False'; every other setting
   *  Android's default, and one whose key or value the schema does not have (logged). */
  setOptions(level: string, options: Record<string, string>): void;
  /** Android's 清空学到的: what was learned and the habits with it; with all, the user's words, pins and blocks too
   *  (back to as installed). False if there is nothing to clear yet (the learning not there before the first
   *  unlock); throws if the record could not be written. */
  clearLearned(all: boolean): boolean;
  /** The user's custom phrases as formatPhrases wrote them (empty: none, the built-in ones alone), 常用词 as
   *  formatCommonWords did, and 生僻字屏蔽 as RareChars.updated did (empty: off). */
  setAdditions(phrases: string, commonWords: string, rareChars: string): void;
  /** The user's words of kind ('added', 'learned', 'blocked') as the word page lists them. */
  userWords(kind: string): UserWord[];
  /** The reading the dictionary gives text, null when it has none (Android's pinyinOf). */
  pinyinOf(text: string): string | null;
  /** 添加词, or with block 屏蔽一个词; pinyin blank reads the word's own. */
  putWord(text: string, pinyin: string, block: boolean): WordPutting;
  /** Deletes words as listed of kind: added ones untypeable, learned forgotten, blocked shown again. How many were there. */
  removeWords(kind: string, words: UserWord[]): number;
  /** What the user set on words, of list ('pins', 'no_predict', 'demoted', 'table_blocks'), as Android lists it. */
  listItems(list: string): LearnedItem[];
  /** Takes items as listed off list. How many were there. */
  removeItems(list: string, items: LearnedItem[]): number;
  /** Android's 导出: the whole user library as a learning backup into the file to. */
  exportWords(to: string): Exported;
  /** Android's 退回恢复前: the learning as it was before the last restore was merged in. */
  revertWords(): void;
  /** Imports from, which prepareImport wrote of the file named name and said holds words (undefined: a backup). One
   *  that throws may have done part of it; importing it again does the rest. */
  importPrepared(from: string, name: string, words: number | undefined): ImportDone;
  /** 导入的词: the lists imported, the newest first, those with nothing left to undo left out. */
  importBatches(): ImportBatch[];
  /** 撤掉这批: batch as listed, the user's own words staying. How many went. */
  dropImport(batch: ImportBatch): number;
  /** 「用我的输入习惯」: off, nothing is learned and nothing learned is used, the blocks apart. An engine opens with it on. */
  setUseHabits(on: boolean): void;
  /** The letters' groups of pinyin's layout where they are its own, null for none. Not mid-word. */
  setOwnKeys(groups: string[] | null): void;
  /** True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
   *  can be written: close it and open another, which reads the learning there. */
  userDirReady(): boolean;
  /** The messages since the last take, oldest first; each went to hilog as it came. */
  takeLogs(): string[];
  /** 快速输入 opened with the files as they are now; those it was last given where they do not read. */
  quickPhrase(phrases: QuickPhrases, learning: boolean): KeyReply;
  /** After a pick in 快速输入: when its phrase was last used, written. */
  keepPhrases(phrases: QuickPhrases): void;
  /** As it opens: the settings files [phrases] has given to its host (简繁 as it was left). */
  giveConfs(phrases: QuickPhrases): void;
  /** Whether the input method converts to 繁體 now; null where it has no 简繁 (English). */
  tradSimp(): boolean | null;
  /** 简繁 turned over, null where there is none; keepPhrases writes it. */
  flipTradSimp(): KeyReply | null;
  /** 切词 of a clip: its first most units, at the model's words. */
  clipPieces(text: string, most: number): ClipPieces;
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

/** phrases as the phrase file, for customPhrases and Engine.setAdditions. */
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

/** What Engine.importPrepared did: outcome 'words' with the counts, 'restored' (a backup merged in), 'unsaved' (some
 *  of it in memory alone: open another engine before importing it again), 'full' (no room with those imported before)
 *  or 'gone' (no such file). */
export interface ImportDone {
  outcome: string;
  imported: number;
  added: number;
  blocked: number;
  unread: number;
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

/** outcome: imported, cancelled or refused (said: why, for the user). */
export interface PackImported {
  outcome: string;
  version: number;
  said: string;
}

/** One import of a text pack, watched from the page while it runs. */
export class PackImport {
  constructor();
  /** The pack in fd (the caller's to close once this returns) into the data group's dir, free bytes free there, off this
   *  thread: every byte checked as Android's import does, then put in the old one's place in one step. Until then the old
   *  pack is as it was, whatever stops this; a kill leaves text.youmopack.part, the app's to delete at its start. */
  run(fd: number, dir: string, free: number): Promise<PackImported>;
  /** From 0 to 1. */
  progress(): number;
  cancel(): void;
}

/** gate: empty for a pack this build opens, else unsigned, needsUpdate, needsNewerApp (version: the one the gate names)
 *  or damaged, and said why. */
export interface PackState {
  gate: string;
  version: number;
  size: number;
  said: string;
}

/** The pack at path, its signature checked again by this build's keys. */
export function packState(path: string): PackState;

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
   *  symbol panel's, else the emoji's in the bar); null where the theme does not read. */
  barLook(scenes?: string[]): SceneBarLook | null;
  pickerLook(side: boolean, scenes?: string[]): ScenePickerLook | null;
  /** Handwriting on the keys; null for a theme not read. scenes as barBase's. */
  written(scenes: string[]): SceneWritten | null;
}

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
  keysPercent?: number[];
}

export interface ScenePickerLook {
  fill?: number;
  side?: number;
  text: number;
  shownSide?: number;
  shownText: number;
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
  constructor(look: SceneBarLook);
  /** The list's first words on a bar width px wide, total and lead as KeyReply's; handwriting: with its button. ask: the
   *  width in px of the word-th up to end, with its label and comment (line; "…" after it where it is cut) or alone; at
   *  -1, of its label and comment alone, or of "…". */
  row(width: number, density: number, predicting: boolean, handwriting: boolean, lead: number, english: boolean, words: string[],
    total: number, ask: (word: number, end: number, line: boolean) => number): BarRow;
}

export interface GridPlace {
  left: number;
  width: number;
  row: number;
  divided: boolean;
}

/** The expanded page's cells; ems: each word's width in its text size. */
export class CandidateGrid {
  constructor(width: number, landscape: boolean, density: number, look: SceneBarLook, ems: number[]);
  /** From the from-th on. */
  places(from: number): GridPlace[];
  /** Whether the page keys, up and down, do something in a view height px tall scrolled by scrolled. */
  pages(scrolled: number, height: number): boolean[];
  /** Where the page key scrolls to. */
  paged(down: boolean, scrolled: number, height: number): number;
}

/** The expanded page's list in a page that wide, its keys after it. */
export const gridWidth: (page: number) => number;

/** Which face the bar has (idle, candidate, title) and what its ⌄ does (opens, closes, hidden). */
export class BarFaces {
  typed(preeditEmpty: boolean, candidatesEmpty: boolean): void;
  panel(open: boolean): void;
  laidOut(more: boolean): void;
  expanded(open: boolean, more: boolean): void;
  face(): string;
  expand(): string;
}

/** Px: the keys' height, the bar's, the room over the keyboard for the code and a notice. */
export interface KeyboardRoom {
  keys: number;
  bar: number;
  above: number;
}

/** below: the system's row under the keys, px. */
export const keyboardRoom: (wide: number, high: number, below: number, density: number, look?: SceneBarLook) => KeyboardRoom;
export const noticeTop: (density: number, above: number, candidates: boolean, code: boolean) => number;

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
  /** Its named keys' built-in long-press lists, the letters' as caps has them; semicolon: 双拼's scheme types ;. */
  keyLists(caps: boolean, semicolon: boolean): KeyList[];
  /** Its keys' corners as the env's `marks`, with the user's key_swipes at clock; null for a layout not read. */
  marks(punctuation: Record<string, string>, swipes?: string, clock?: number): string | null;
  /** What its keys are read with, as the env's `alts`; letters: a table's names or roots are on them; up, down: the swipes on. */
  readings(punctuation: Record<string, string>, swipes: string, caps: boolean, letters: boolean, up: boolean, down: boolean): Record<string, string>;
  /** A layout of the user's, its file's text, what it includes the app's. */
  static user(text: string): SceneLayout;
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
  QuickPhrase = 'QuickPhrase',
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

/** A step the platform adds to a restore: `src`, under tokenDirs' directory of the place's volume, put at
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
  /** `owner`'s directory on each volume, none for one not there. What an inspect read is by its names in the backup
   *  under `staging/` of the volume it goes to; only all of them together tell what the backup lacks. */
  tokenDirs(owner: string): (string | null)[];
  /** The App is still there, its preview or dialog open: each minute. */
  heartbeat(owner: string): void;
  /** Cancelled, or refused after the preview: `owner`'s staging let go of, unless committed. */
  discard(owner: string): void;
  /** A theme an inspect staged that the system's decoders cannot open, left out: before prepare. The keys of the settings left out with it. */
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
  /** The directories of old files that restores given up unread left. */
  keptAside(): string[];
  dropKept(): void;
}

/** A theme's id in a backup, by its name. */
export function backupThemeId(name: string): string;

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

/** problems empty: drawn; basedOn the app's board drawn in its place where not. */
/** Whether slot's input method may be typed on a layout, and the keyboard it goes back to without it; scheme 双拼's that
 *  judge otherwise, '' for the others. */
export interface LayoutUse {
  scheme: string;
  slot: string;
  usable: boolean;
  back: string;
}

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
  /** The app's keyboard it is typed as. */
  typedAs: string;
  /** Its letters' groups where they are no keyboard's of the app's. */
  ownKeys: string[];
}

export interface LayoutReport {
  errors: LayoutFinding[];
  warnings: LayoutFinding[];
  family?: string | null;
  ims: string[];
  commits: string[];
  actions: LayoutAction[];
}

/** What a key (its label, else its id) does that its base's of its id does not; gesture send, swipe-up, swipe-down, long-press,
 *  double-tap, item (of a long press's list) or menu. */
export interface LayoutAction {
  key: string;
  gesture: string;
  action: string;
}

/** The app's board id as its file's text, null for none. */
export function builtInLayout(id: string): string | null;
/** The layout of the user's file's text; null where it does not read. */
export function readLayout(text: string): UserLayout | null;
/** text checked off the calling thread, every scene of it built: as an import (strict), or as one already taken. theme a
 *  theme's text, told of the keys it leaves blank (dark: in its dark colours). */
export function checkLayout(text: string, theme: string, dark: boolean, strict: boolean): Promise<LayoutReport>;

export interface QuickPhrase {
  key: string;
  content: string;
  note: string;
  folder: string;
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

/** The clipboard's history and favourites in the data group's clipboard directory, changed as QuickPhrases is. */
/** A clip as its card shows it; its text by Clips.get. */
export interface ClipCard {
  id: number;
  shown: string;
  time: number;
}

export class Clips {
  constructor(dir: string);
  /** For a backup: 收藏 alone, nothing of 最近. */
  favorites(): BackupFavorite[];
  list(favorites: boolean): ClipCard[];
  get(id: number): Clip | null;
  /** False for one not kept: blank, too long or no room for any. */
  add(text: string, now: number, limit: number): boolean;
  trim(limit: number): number;
  /** 'added', 'already' or 'gone'. */
  favorite(id: number, now: number): string;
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
}

/** shown: the text around the match, which is from start to end of it. */
export interface ClipHit {
  id: number;
  shown: string;
  start: number;
  end: number;
  favorite: boolean;
}

/** Made by Engine.clipSearch, or plainClipSearch. */
export class ClipSearch {
  /** The clips as they are now, those of the page it is opened on first. */
  begin(clips: Clips, favorites: boolean, listening: boolean): void;
  find(typed: string, before: number, chars: number): ClipHit[];
}

/** With no engine: 汉字 one by one. */
export function plainClipPieces(text: string, most: number): ClipPieces;
/** With no engine: by letters, no pinyin. */
export function plainClipSearch(): ClipSearch;
/** A clip's long-press menu by Android's names ('Favorite', 'MoveFirst', …). */
export function clipActions(favorites: boolean, first: boolean): string[];
/** 'List', 'Empty' or 'EnableListening'. */
export function clipPageShows(favorites: boolean, listening: boolean, empty: boolean): string;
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
  aesCbc: (key: Uint8Array, iv: Uint8Array, sealed: Uint8Array) => Uint8Array | null;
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

// the settings follow_system_dark_mode, light_mode_theme, dark_mode_theme, normal_mode_theme
export interface ThemeSlots {
  follow?: boolean;
  light?: string;
  dark?: string;
  normal?: string;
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
  constructor(home: string);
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
  // 清空, and 恢复 of what it cleared
  clearAll(): QueryOutcome;
  restore(): QueryOutcome;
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

// one of the setting's, in its order; pinned: at the bar's right
export interface BarItem {
  button: BarButton;
  shown: boolean;
  pinned: boolean;
}

// cell: each one's width, as row; overflow: with no room, in ⋯'s panel; moreOnly: the menu key is ⋯ itself
export interface BarSlots {
  cell: number;
  toolbar: BarButton[];
  pinned: BarButton[];
  overflow: BarButton[];
  moreOnly: boolean;
}

// whether the toolbar is open, as the user left it
export class BarFold {
  open(moreOnly: boolean): boolean;
  menuTapped(): void;
  // a password field is told as any: its toolbar opens only for a number row's button, which this keyboard has not
  fieldStarted(): void;
}

export const toolbarItems: (stored: string) => BarItem[];
export const toolbarStored: (items: BarItem[]) => string;
export const toolbarSlots: (stored: string, works: string[], row: number, preferred: number) => BarSlots;
/** The bar's button of [key] drawn [on] (简繁, …); the others as they are. */
export const barIcon: (key: string, on: boolean) => string;
export const menuIcon: (open: boolean) => string;

/** The locks held of what a restore's files take the place of: the learning's, so that no engine is on it, 快速输入's and
 *  the clipboard's. dir: the learning's, in the data group. */
export class LearningHold {
  constructor(dir: string);
  /** false: an engine has it, or a change to the phrases or the clipboard goes on */
  readonly held: boolean;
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
