// Android's KeyResolving and ScrollColumns for the keyboard: the keys' long presses, swipe firsts and corners from the
// user's 按键字符和快捷键 settings, and the scroll columns' items from theirs; the rules are Rust's.
import { fillIn, KeyList, KeyResolving, keyResolving, KeysState, SceneLayout, ScrollCell, scrollCells } from 'libyoumo_ohos.so';
import { DRAWS_GLIDE, Settings } from '../common/Settings';
import { Env } from './KeyboardActs';
import { clockOf, Marks } from './KeyRules';
import { LiveVariables } from './LiveVariables';
import { KeyNode, Scene } from './scene/SceneBytes';

/** One resolver while the layout, key_lists, key_swipes, 双拼's `;` and the halves stay: it keeps what it made for each state. */
export class KeyResolvings {
  private layout: SceneLayout | undefined = undefined;
  private lists: string | undefined = undefined;
  private swipes: string = '';
  private semicolon: boolean = false;
  private split: boolean = false;
  private keys: KeyResolving | null = null;

  of(layout: SceneLayout, s: Settings, semicolon: boolean, split: boolean): KeyResolving | null {
    if (layout !== this.layout || s.keyLists !== this.lists || s.keySwipes !== this.swipes || semicolon !== this.semicolon ||
      split !== this.split) {
      this.layout = layout;
      this.lists = s.keyLists;
      this.swipes = s.keySwipes;
      this.semicolon = semicolon;
      this.split = split;
      this.keys = keyResolving(layout, s.keyLists, s.keySwipes, semicolon, split);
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
    clock: LiveVariables.clock()
  };
}

/** A scene's keys to draw again as their corners' variables change. */
export class CornerTurns {
  private readonly keys: KeyResolving;
  private readonly state: KeysState;
  private readonly env: Env;
  private readonly build: (env: string) => Scene | undefined;

  constructor(keys: KeyResolving, state: KeysState, env: Env, build: (env: string) => Scene | undefined) {
    this.keys = keys;
    this.state = state;
    this.env = env;
    this.build = build;
  }

  /** The variables texts drawn, filled in at [clock]. */
  templates(): string[] {
    return this.keys.drawnTemplates();
  }

  get clock(): number {
    return this.state.clock;
  }

  /** [scene]'s keys whose corners say another now, their faces already the new ones; the env they were built with. */
  turned(scene: Scene, built: (env: string) => void): KeyNode[] {
    this.state.clock = LiveVariables.clock();
    this.keys.setState(this.state);
    const was = this.env.marks as Marks | undefined;
    const now = JSON.parse(this.keys.marks()) as Marks;
    this.env.marks = now;
    const other = scene.keys.filter((k: KeyNode) => k.shortcut !== undefined && ['up', 'down', 'left', 'right'].some((way: string) =>
      JSON.stringify(was?.shortcuts[`${k.shortcut}:${way}`]) !== JSON.stringify(now.shortcuts[`${k.shortcut}:${way}`])));
    if (other.length === 0) {
      return [];
    }
    this.env.texts.alts = this.keys.readings();
    const env = JSON.stringify(this.env);
    const again = this.build(env);
    if (again === undefined || again.keys.length !== scene.keys.length) {
      return [];
    }
    built(env);
    scene.keys.forEach((k: KeyNode, i: number) => {
      if (other.includes(k)) {
        k.faces = again.keys[i].faces;
        k.fates = again.keys[i].fates;
        k.a11y = again.keys[i].a11y;
      }
    });
    return other;
  }
}

/** The list as it types now: an item of variables filled in again, so one drawn before midnight types the date after. */
export function filledIn(l: KeyList): KeyList {
  const templates = l.templates;
  if (templates === undefined) {
    return l;
  }
  const items = l.items.map((item: string, i: number) => nowTyped(item, templates[i]));
  return { name: l.name, items: items, commits: l.commits, row: l.row, first: l.first, focus: l.focus, templates: templates };
}

/** [text] as typed now: filled in again from [template] where it is of variables. */
export function nowTyped(text: string, template: string | undefined): string {
  return (template ?? '') === '' ? text : fillIn(template!, LiveVariables.clock());
}

/** ScrollColumns.update: a column's items, undefined for the syllables (the typing's). */
export function scrollShown(s: Settings, kind: string, list: string | undefined, field: string, ime: string,
  composing: boolean, punctuation: Record<string, string>, password: boolean): ScrollCell[] | undefined {
  return scrollCells(s.scrollLists, kind, list, field, ime, composing, punctuation, password, LiveVariables.clock()) ?? undefined;
}

/** A cell's tap as a list item's commit (`key`, `as-is`, a command by name); a number pad key's is Typing.keypad's. */
export function cellCommit(cell: ScrollCell): string {
  return cell.how === 'command' ? `command:${cell.text}` : cell.how;
}
