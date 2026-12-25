// Android's KeyResolving and ScrollColumns for the keyboard: the keys' long presses, swipe firsts and corners from the
// user's 按键字符和快捷键 settings, and the scroll columns' items from theirs; the rules are Rust's.
import { fillIn, KeyList, KeyResolving, keyResolving, KeysState, SceneLayout, ScrollCell, scrollCells } from 'libyoumo_ohos.so';
import { DRAWS_GLIDE, Settings } from '../common/Settings';
import { clockOf } from './KeyRules';

/** One resolver while the layout, key_lists, key_swipes and 双拼's `;` stay: it keeps what it made for each state. */
export class KeyResolvings {
  private layout: SceneLayout | undefined = undefined;
  private lists: string | undefined = undefined;
  private swipes: string = '';
  private semicolon: boolean = false;
  private keys: KeyResolving | null = null;

  of(layout: SceneLayout, s: Settings, semicolon: boolean): KeyResolving | null {
    if (layout !== this.layout || s.keyLists !== this.lists || s.keySwipes !== this.swipes || semicolon !== this.semicolon) {
      this.layout = layout;
      this.lists = s.keyLists;
      this.swipes = s.keySwipes;
      this.semicolon = semicolon;
      this.keys = keyResolving(layout, s.keyLists, s.keySwipes, semicolon);
    }
    return this.keys;
  }
}

/** TextKeyboard.keyState: [roots] where the keys show a table's roots, [labelled] where they show its names or roots. */
export function keysState(s: Settings, caps: boolean, punctuation: Record<string, string>, labelled: boolean,
  roots: Record<string, string> | undefined, english: boolean = false, field: string = ''): KeysState {
  return {
    caps: caps,
    punctuation: punctuation,
    roots: roots,
    letterCorners: labelled,
    up: s.swipeUp,
    down: s.swipeDown,
    upAt: s.swipeUpAt,
    downAt: s.swipeDownAt,
    // 滑行输入 takes every sideways move (youmo-board's Ways.effective)
    left: s.swipeLeft && s.drawing !== DRAWS_GLIDE,
    right: s.swipeRight && s.drawing !== DRAWS_GLIDE,
    leftAt: s.swipeLeftAt,
    rightAt: s.swipeRightAt,
    scrollLists: s.scrollLists,
    english: english,
    field: field,
    clock: clockOf(new Date())
  };
}

/** The list as it types now: an item of variables filled in again, so one drawn before midnight types the date after. */
export function filledIn(l: KeyList): KeyList {
  const templates = l.templates;
  if (templates === undefined) {
    return l;
  }
  const clock = clockOf(new Date());
  const items = l.items.map((item: string, i: number) => (templates[i] ?? '') === '' ? item : fillIn(templates[i], clock));
  return { name: l.name, items: items, commits: l.commits, row: l.row, first: l.first, focus: l.focus };
}

/** ScrollColumns.update: a column's items, undefined for the syllables (the typing's). */
export function scrollShown(s: Settings, kind: string, list: string | undefined, field: string, ime: string,
  composing: boolean, punctuation: Record<string, string>, password: boolean): ScrollCell[] | undefined {
  return scrollCells(s.scrollLists, kind, list, field, ime, composing, punctuation, password) ?? undefined;
}

/** A cell's tap as a list item's commit (`key`, `as-is`, a command by name); a number pad key's is Typing.keypad's. */
export function cellCommit(cell: ScrollCell): string {
  return cell.how === 'command' ? `command:${cell.text}` : cell.how;
}
