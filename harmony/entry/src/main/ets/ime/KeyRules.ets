// The keyboard's choices of board, scene input and key sends that need no canvas nor engine, apart so they are tested.
import type { KeyTap } from 'libyoumo_ohos.so';
import { PINYIN, SHUANGPIN } from '../common/InputMethods';

/** The board drawn where the letters are shown: [letters], the one boardShown chose. */
export function shownBoard(board: string, letters: string): string {
  return board !== 'Text' ? board : letters === 'PinyinNine' ? 'Nine' : letters === 'Shuangpin17' ? 'Luan17' : letters;
}

/** Handwriting writes on the letters typed with: not on the emoji search's, 笔画's nor English's nine keys (as Android's). */
export function writtenOn(board: string): boolean {
  return ['Text', 'Nine', 'Luan17', 'Pinyin14', 'Pinyin18', 'Shuangpin14', 'Shuangpin18', 'ShuangpinNine', 'ZhuyinNine', 'ZhuyinFull']
    .includes(board);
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
  firstUp?: boolean;
  user?: string[];
}

/** yyyyMMddHHmmss, a text's variables' time. */
export function clockOf(d: Date): number {
  return [d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds()]
    .reduce((n: number, part: number) => n * 100 + part, d.getFullYear());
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
  return { shortcuts: shortcuts, charShortcuts: !all, firstUp: marks.firstUp, user: marks.user };
}

/** No mark for a way that is off: its swipe does nothing. */
export function marksOfWays(marks: Marks, up: boolean, down: boolean): Marks {
  const shortcuts: Record<string, Record<string, string>> = {};
  const none: Record<string, string> = {};
  Object.keys(marks.shortcuts).forEach((name: string) => {
    const off = (name.endsWith(':up') && !up) || (name.endsWith(':down') && !down);
    shortcuts[name] = off ? none : marks.shortcuts[name];
  });
  return { shortcuts: shortcuts, charShortcuts: marks.charShortcuts, firstUp: marks.firstUp, user: marks.user };
}

/**
 * ShiftSeparator.on: 分词 takes Shift's place while pinyin or 双拼 is typed (the scene's `composing`); not while the keys
 * are written on, where a stroke may start at Shift with the character half read.
 */
export function separating(im: string, preedit: string, writing: boolean): boolean {
  return !writing && (im === PINYIN || im === SHUANGPIN) && preedit.length > 0;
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

/** A letter key's send= on the full keyboard (双拼's ; where semicolon). */
export function letterSends(semicolon: boolean): RegExp {
  return semicolon ? /^[a-z;]$/ : /^[a-z]$/;
}

/** Android's typingKeys with the finger's place: the keys whose send is [typing]; undefined where the key pressed is none
 *  of them. density: px a vp. */
export function tapOn(keys: TypingKey[], pressed: number, x: number, y: number, density: number, typing: RegExp): KeyTap | undefined {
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

/** The engine's name for what a number board's key types. */
export function keypadKey(text: string): string {
  return /^\d$/.test(text) ? `keypad:${text}` : text;
}

/** Whether the number board's column types [item] as a keypad's key (ScrollLists.Typed.Keypad), not as it is. */
export function keypadItem(item: string): boolean {
  return Array.from(KEYPAD.values()).includes(item);
}

/** The number board's `sym:KP_` keys, the engine's in 快速输入 alone. */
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
