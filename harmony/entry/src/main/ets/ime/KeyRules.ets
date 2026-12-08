// The keyboard's choices of board, scene input and key sends that need no canvas nor engine, apart so they are tested.
import type { KeyTap } from 'libyoumo_ohos.so';
import { PINYIN, SHUANGPIN, STROKE } from '../common/InputMethods';

/**
 * The board drawn for [im]'s letters: the nine keys for pinyin where chosen, but the 26 where keys type themselves (a
 * password's, an email's or an address's field, or no engine), as Android turns to its full English keyboard there.
 */
export function shownBoard(board: string, im: string, nine: boolean, scheme: string, plain: boolean): string {
  if (board !== 'Text' || plain) {
    return board;
  }
  if (im === PINYIN && nine) {
    return 'Nine';
  }
  if (im === STROKE) {
    return 'Stroke';
  }
  // ImKeyboards.ownKeyboard: 乱序17's keys are its own
  return im === SHUANGPIN && scheme === 'Luan17' ? 'Luan17' : board;
}

/** SemicolonKey: 微软 双拼 types a final on `;`. */
export function semicolonKey(im: string, scheme: string): boolean {
  return im === SHUANGPIN && scheme === 'MS';
}

// TextKeyboard.EXTRA_SLOTS, the first wanted first, by the layout's names
const EXTRA_KEYS: string[][] = [[';', 'semicolon'], ['*', 'star']];

/**
 * TableKeyboard.extraKey: the key beside the letters for one of a table's [keys] the face has nowhere else ([corners]:
 * the letters' swipes, which roots on the keys hide), by the layout's name; undefined for none.
 */
export function extraKey(keys: string, corners: string[], labelled: boolean): string | undefined {
  return EXTRA_KEYS.find((k: string[]) => keys.includes(k[0]) && (labelled || !corners.includes(k[0])))?.[1];
}

export interface Marks {
  shortcuts: Record<string, Record<string, string>>;
  charShortcuts?: boolean;
}

/** The keys' corners where a table's names or roots are on them: the letter itself; [all] its roots: no other mark. */
export function labelledMarks(marks: Marks, all: boolean): Marks {
  const shortcuts: Record<string, Record<string, string>> = {};
  Object.keys(marks.shortcuts).forEach((name: string) => {
    const letter = /^full\/([a-z]):/.exec(name);
    const mark = marks.shortcuts[name];
    const first: Record<string, string> = { 'symbol': letter?.[1] ?? '' };
    shortcuts[name] = letter !== null && mark['symbol'] !== undefined ? first : mark;
  });
  return { shortcuts: shortcuts, charShortcuts: !all };
}

/** ShiftSeparator.on: 分词 takes Shift's place while pinyin or 双拼 is typed (the scene's `composing`). */
export function separating(im: string, preedit: string): boolean {
  return (im === PINYIN || im === SHUANGPIN) && preedit.length > 0;
}

/**
 * T9Keyboard.resolve and coded: while typing every digit is its code (`code`, the engine's) and 1 the separator;
 * idle, 2–9 start the spelling and 1, 0 type themselves (1 its first mark); a plain field's digits are digits.
 */
export function nineSend(digit: string, composing: boolean, plain: boolean,
  code: (digit: number) => string | null): string {
  if (!plain && digit === '1') {
    return composing ? "'" : ',';
  }
  const coded = plain || (digit === '0' && !composing) ? null : code(Number(digit));
  return coded ?? digit;
}

// ArkUI's AutoCapitalizationMode, 2 its sentences: its fields' come so (measured on the emulator), where IME Kit's
// CapitalizeMode has 1 for sentences and 2 for words
const WORDS = 1;
const CHARACTERS = 3;
const OPENING = /^["'\p{Ps}]$/u;
const CLOSING = /^["'\p{Pe}]$/u;

/** TextUtils.getCapsMode: whether a field of [mode] wants a capital after [before]. */
export function capsWanted(mode: number, before: string): boolean {
  if (mode <= 0 || mode > CHARACTERS) {
    return false;
  }
  if (mode === CHARACTERS) {
    return true;
  }
  let word = before.length;
  while (word > 0 && OPENING.test(before[word - 1])) {
    word--;
  }
  let end = word;
  while (end > 0 && (before[end - 1] === ' ' || before[end - 1] === '\t')) {
    end--;
  }
  if (end === 0 || before[end - 1] === '\n') {
    return true;
  }
  if (mode === WORDS || word === end) {
    return word !== end;
  }
  while (end > 0 && CLOSING.test(before[end - 1])) {
    end--;
  }
  const mark = end > 0 ? before[end - 1] : '';
  // not after an abbreviation's: a word with another period in it
  return mark === '?' || mark === '!' || (mark === '.' && !/\.\p{L}*$/u.test(before.substring(0, end - 1)));
}

/** Android's AutoCaps: Shift, on at a sentence's start, goes off again as the cursor leaves it; the user's stays. */
export class AutoCaps {
  private turnedOn: boolean = false;

  next(shift: string, wants: boolean): string {
    if (shift === 'none' && wants) {
      this.turnedOn = true;
      return 'once';
    }
    if (shift === 'once' && this.turnedOn && !wants) {
      this.turnedOn = false;
      return 'none';
    }
    return shift;
  }

  /** A letter used it up, or the user pressed it. */
  changed(): void {
    this.turnedOn = false;
  }
}

/** One code point: not by Array.from, which ArkTS's runtime takes a pair's halves from one by one. */
export function oneCharacter(text: string): boolean {
  return text.length === 1 || (text.length === 2 && (text.codePointAt(0) as number) > 0xFFFF);
}

/** What a press types: a key the engine is given by name (`plain` where there is no engine), or text past the engine. */
export class Typed {
  readonly key: string | undefined;
  readonly plain: string;

  constructor(key: string | undefined, plain: string) {
    this.key = key;
    this.plain = plain;
  }
}

/**
 * A long press's or a swipe's pick, as Android's PopupKeyboardUi.onTrigger gives it: one character goes through the
 * engine as a key, more as text, a keypad's digit as a keypad key; the nine keys' letters, and 笔画's (h s p n z would be
 * strokes), go in as they are, after the first candidate (T9Keyboard.chosen).
 */
export function typedOf(text: string, commit: string, nine: boolean): Typed {
  if (commit.startsWith('keypad:')) {
    return new Typed(commit, commit.substring('keypad:'.length));
  }
  const key = commit === 'key' && oneCharacter(text) && !(nine && /^[0-9A-Za-z]$/.test(text));
  return new Typed(key ? text : undefined, text);
}

// sym: keys by the engine's names
const SYMS: Map<string, string> = new Map([['sym:BackSpace', 'backspace'], ['sym:space', 'space'], ['sym:Return', 'enter']]);
const KEYPAD: Map<string, string> = new Map([['Decimal', '.'], ['Equal', '='], ['Add', '+'], ['Subtract', '-'],
  ['Multiply', '*'], ['Divide', '/'], ['Separator', ',']]);

/**
 * What a layout's action types (SceneAction's one character, `commit:`, `keypad:`, `sym:` keys), undefined for one that
 * types nothing here. By the action alone: the file may be another's, and its check holds what a key does to its
 * send=, not to its role=.
 */
export function typedBy(action: string): Typed | undefined {
  const sym = SYMS.get(action);
  if (sym !== undefined) {
    return new Typed(sym, sym);
  }
  if (action.startsWith('commit:')) {
    return new Typed(undefined, action.substring('commit:'.length));
  }
  // a screen key's code (a table's 拼), the engine's alone
  const code = /^code:U\+([0-9A-F]{4,6})$/.exec(action);
  if (code !== null) {
    const key = String.fromCodePoint(parseInt(code[1], 16));
    return new Typed(key, '');
  }
  const digit = /^(keypad|sym):(\d)$/.exec(action);
  return digit !== null ? new Typed(digit[1] === 'sym' ? digit[2] : action, digit[2]) : oneCharacter(action) ? new Typed(action, action) : undefined;
}

/** A typing key's box as drawn, in px, and its send action. */
export interface TypingKey {
  send: string;
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Android's typingKeys with the finger's place: the letters (双拼's ; where semicolon), or the nine keys' 2 to 9;
 *  undefined where the key pressed is none of them. density: px a vp. */
export function tapOn(keys: TypingKey[], pressed: number, x: number, y: number, density: number, nine: boolean,
  semicolon: boolean): KeyTap | undefined {
  const typing = nine ? /^[2-9]$/ : semicolon ? /^[a-z;]$/ : /^[a-z]$/;
  const tap: KeyTap = { chars: '', boxes: [], hit: -1, x: x / density, y: y / density };
  keys.forEach((k: TypingKey, i: number) => {
    if (typing.test(k.send)) {
      if (i === pressed) {
        tap.hit = tap.chars.length;
      }
      tap.chars += k.send;
      // in whole pixels, as the cells drawn are
      tap.boxes.push(...[k.left, k.top, k.right, k.bottom].map((v: number) => Math.round(v) / density));
    }
  });
  return tap.hit < 0 ? undefined : tap;
}

/** StrokeKeyboard.placeholder: a key of 笔画's by its name for strokeKey; undefined for another action. */
export function strokeBy(action: string): string | undefined {
  return /^action:stroke-([a-z]+)$/.exec(action)?.[1];
}

/** The number board's `sym:KP_` keys, never the engine's. */
export function keypadBy(action: string): string | undefined {
  if (!action.startsWith('sym:KP_')) {
    return undefined;
  }
  const name = action.substring('sym:KP_'.length);
  return /^\d$/.test(name) ? name : KEYPAD.get(name);
}

const COMMANDS: string[] = ['caps', 'caps:lock', 'panel-lock', 'panel-back', 'lang', 'sym:Escape', 'layout:Text', 'layout:Number',
  'layout:Symbol'];

/** Whether this keyboard does [action] on [gesture] (LayoutAction's), as KeyboardPage.act and firstOf do. */
export function acts(gesture: string, action: string): boolean {
  switch (gesture) {
    case 'send': return COMMANDS.includes(action) || typedBy(action) !== undefined || keypadBy(action) !== undefined;
    case 'swipe-up': return swipedBy(action) !== undefined;
    case 'double-tap': return action === 'caps:lock';
    default: return false;
  }
}

/** A swipe up's text: an action that is no text (a command's name) types nothing. */
export function swipedBy(action: string): Typed | undefined {
  return SYMS.has(action) ? undefined : typedBy(action);
}

// a layout's file may write thousands, all measured and drawn at each move of the finger
const MOST_ITEMS = 64;

export function listShown(items: string[]): string[] {
  return items.slice(0, MOST_ITEMS);
}

// ScrollDefaults' built-in lists of a `scroll` slot, top to bottom: the number pad's, and those a user's layout may name
const NUMBER_SIDE: string[] = ['+', '-', '*', '/', '%', ',', ':', '(', ')', '#'];
// ScrollDefaults' nine side list, the idle nine keys' marks (typed through the engine, which maps them)
export const NINE_SIDE: string[] = [',', '.', '?', '!', '…', '、', ':', '~', '@'];
const SCROLL_LISTS: Map<string, string[]> = new Map([
  ['number', NUMBER_SIDE], ['phone', NUMBER_SIDE], ['datetime', NUMBER_SIDE], ['nine', NINE_SIDE],
  ['nine-english', [',', '.', '?', '!', '\'', '-', ':', ';', '@']],
  ['url', ['/', '.', '.com', ':', '-', '_', '?', '=', '&', '#', '.cn', '.net', '.org']],
  ['email', ['@', '.', '.com', '-', '_', '+', '.cn', '.net', '.org']]
]);

/** scroll_lists::shown: an address's or an email's field has its own list, whatever the layout names. */
export function scrollList(list: string | undefined, field: string): string[] {
  return SCROLL_LISTS.get(field === 'url' || field === 'email' ? field : list ?? 'nine') ?? [];
}

export class ReturnFace {
  readonly icon: string;
  readonly label: string;

  constructor(icon: string, label: string) {
    this.icon = icon;
    this.label = label;
  }
}

const ENTER = new ReturnFace('enter', '回车');
// ReturnKeyAppearance by the field's action, SceneIcons' names
const RETURNS: Map<string, ReturnFace> = new Map([
  ['go', new ReturnFace('go', '前往')], ['search', new ReturnFace('search', '搜索')],
  ['send', new ReturnFace('send', '发送')], ['next', new ReturnFace('next', '下一项')],
  ['done', new ReturnFace('done', '完成')], ['previous', new ReturnFace('previous', '上一项')]
]);

/** ReturnKeyDrawableComponent: the field's action on Return, but plain Return while something is typed. */
export function returnFace(action: string, composing: boolean): ReturnFace {
  return composing ? ENTER : RETURNS.get(action) ?? ENTER;
}
