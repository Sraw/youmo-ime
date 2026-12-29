// 按键字符和快捷键's words (Android's strings) and what the page writes back; every rule is board's, through
// SwipePageDoor.
import { preferences } from '@kit.ArkData';
import type {
  SwipeAdded, SwipeCommandGroup, SwipeLayoutTab, SwipeSlotData, SwipeStored, SwipeTab, SwipeVariableProblem, SwipeVariables
} from 'libyoumo_ohos.so';
import { commandKnown, commandName } from './CommandNames';
import { SHUANGPIN, STROKE } from './InputMethods';
import { LayoutEntry } from './Layouts';
import { PET_ACTIONS } from './FxSettings';
import { DRAWS_GLIDE, KEY_LISTS, KEY_SWIPES, SCROLL_LISTS, Settings, SWIPE_DOWN, SWIPE_DOWN_AT, SWIPE_UP, SWIPE_UP_AT } from './Settings';

// the tab [command] is on; -1: on none
export function tabOfCommand(groups: SwipeCommandGroup[], command: string): number {
  return groups.findIndex((g: SwipeCommandGroup) => g.commands.includes(command));
}

// a two-finger gesture's command as its page says it: [offered] what the keyboard does here, another platform's noted
export function gestureSaid(key: string, offered: string[]): string {
  if (key === 'none') {
    return '无';
  }
  if (!commandKnown(key)) {
    return '新版本的命令';
  }
  return offered.includes(key) ? commandName(key) : `${commandName(key)}（鸿蒙上用不了）`;
}

const TITLES: Map<string, string> = new Map([['full', '全键盘'], ['t9', '九键'], ['g14', '14 键'], ['g18', '18 键'],
  ['zy9', '注音九键'], ['zyfull', '注音全键盘'], ['num', '数字键盘'], ['fn', '功能键']]);

/** The scroll lists' card's form: no tab of board's, placed before the function keys'. */
export const SCROLL_FORM = 'scroll';
export const PET_FORM = 'pet';

export function tabTitle(form: string): string {
  return form === SCROLL_FORM ? '滑动列' : form === PET_FORM ? '宠物' : TITLES.get(form) ?? form;
}

const FUNCTION_LABELS: Map<string, string> = new Map([['space', '空格'], ['backspace', '退格'], ['return', '回车'],
  ['shift', '大小写'], ['comma', '，键'], ['period', '。键'], ['symbols', '符'], ['numbers', '123'], ['lang', '切换输入法'],
  ['retype', '重输（九键）'], ['zero', '0（九键）'], ['separator', '分词（14/18/26 键）']]);

// an unnamed function key shows its raw name
export function functionLabel(name: string): string {
  return FUNCTION_LABELS.get(name) ?? name;
}

export const SCROLL_NAMES: Map<string, string> = new Map([['nine', '九键'], ['nine-english', '九键英文'],
  ['number', '数字键盘'], ['url', '网址'], ['email', '邮箱']]);

/** SwipeSlotSection.shortLabel: undefined for 空. */
export function slotShort(slot: SwipeSlotData): string | undefined {
  switch (slot.kind) {
    case 'first':
      return '长按首选';
    case 'command':
      return commandName(slot.command);
    case 'text':
      return slot.text;
    case 'press':
      return `按键 ${slot.key}`;
    default:
      return undefined;
  }
}

/** A key's ways as a cap says them: 「上滑 全选，下滑 长按首选」; [left], [right] a character key's while on. */
export function waysSaid(up: SwipeSlotData, down: SwipeSlotData, left?: SwipeSlotData, right?: SwipeSlotData): string {
  const ways: string[] = [];
  const said: [string, SwipeSlotData | undefined][] = [['上滑', up], ['下滑', down], ['左滑', left], ['右滑', right]];
  said.forEach((w: [string, SwipeSlotData | undefined]) => {
    const short = w[1] === undefined ? undefined : slotShort(w[1]);
    if (short !== undefined) {
      ways.push(`${w[0]} ${short}`);
    }
  });
  return ways.join('，');
}

/** SwipeSlotSection.summary: what the card's fold says. */
export function slotSummary(slot: SwipeSlotData, first: string | undefined): string {
  const labelled = (name: string, label: string): string => label.trim().length === 0 ? name : `${name}（显示为「${label}」）`;
  switch (slot.kind) {
    case 'first':
      return first === undefined ? '长按首选' : `长按首选 ${first}`;
    case 'command': {
      const name = `命令：${commandName(slot.command)}`;
      return !slot.asText ? name : slot.label.trim().length > 0 ? labelled(name, slot.label) : `${name}（显示成文字）`;
    }
    case 'press':
      return `按键：${slot.key}`;
    case 'text':
      return labelled(`文字：${slot.text}`, slot.label);
    default:
      return '空';
  }
}

/** The layouts given a tab (PopupOverridesFragment's layoutPages): 乱序17's while 双拼 types on it, 笔画's while it is
 *  added, then each user layout drawn (pinyin's, 双拼's, English's) once; [text] a built-in board's file. */
export function layoutTabsOf(scheme: string, methods: string[], drawn: (LayoutEntry | undefined)[],
  text: (path: string) => string): SwipeLayoutTab[] {
  const tabs: SwipeLayoutTab[] = [];
  if (scheme === 'Luan17' && methods.includes(SHUANGPIN)) {
    tabs.push({ id: 'luan17', name: '乱序17', text: text('scene/luan17.xml'), user: false });
  }
  if (methods.includes(STROKE)) {
    tabs.push({ id: 'stroke', name: '笔画', text: text('scene/stroke.xml'), user: false });
  }
  drawn.forEach((e: LayoutEntry | undefined) => {
    if (e !== undefined && !tabs.some((t: SwipeLayoutTab) => t.user && t.id === e.id)) {
      tabs.push({ id: e.id, name: e.name, text: e.text, user: true });
    }
  });
  return tabs;
}

/** A row of caps as tall as its tallest key with its 共用 under it ([tagged], [tag] high), so the next row starts below both. */
export function capRowHeight(caps: number[], tagged: boolean[], tag: number): number {
  return Math.max(0, ...caps.map((h: number, i: number) => tagged[i] ? h + tag : h));
}

/** A tab's title: a layout's name, else the app's tab's. */
export function titleOf(tab: SwipeTab | undefined, form: string): string {
  return tab !== undefined && tab.title.length > 0 ? tab.title : tabTitle(form);
}

// SwipeFates.shown: a way drawn as set says nothing
function fateShown(f: string | undefined): string | undefined {
  return f === undefined || f === 'set' ? undefined : f;
}

/** SwipeFates.note: what the page tells of a way the keyboard draws otherwise, held upright and turned (KeyNode.fates);
 *  undefined where it is drawn as set both ways. */
export function fateSaid(upright: string | undefined, turned: string | undefined): string | undefined {
  const a = fateShown(upright);
  const b = fateShown(turned);
  if (a === undefined && b === undefined) {
    return undefined;
  }
  if (a === b) {
    return a!.startsWith('short:') ? `画不下，键上显示为「${a!.substring(6)}」` : a === 'sign' ? '画不下，键上显示为图标' :
      '画不下，键上不显示（滑动照常有效）';
  }
  const part = (f: string | undefined): string => f === undefined ? '照常显示' :
    f.startsWith('short:') ? `显示为「${f.substring(6)}」` : f === 'sign' ? '显示为图标' : '不显示（滑动照常有效）';
  return `竖拿${part(a)}，横拿${part(b)}`;
}

/** One keyboard an input method shows (SwipeFates.Seen): its keys' fates (KeyNode.fates) by shortcut name, held
 *  upright and turned; an empty map where its scene was not made. [roots]: keys a shape code's roots fill. */
export interface FatesOf {
  label: string;
  upright: Map<string, Map<boolean, string>>;
  turned: Map<string, Map<boolean, string>>;
  roots?: Set<string>;
}

const ROOTS_SAID = '字根占了位置，键上不显示（滑动照常有效）';

// SwipeFates.rank: distance from as set
function fateRank(f: string | undefined): number {
  return f === undefined || f === 'set' ? 0 : f.startsWith('short:') ? 1 : f === 'sign' ? 2 : 3;
}

/** SwipeFates.note over every keyboard the input methods show: undefined where each with the key draws it as set or a
 *  scene was not made; else the worst, named by its keyboard where they differ. */
export function fateNote(seen: FatesOf[], name: string, up: boolean): string | undefined {
  if (seen.some((s: FatesOf) => s.upright.size === 0 || s.turned.size === 0)) {
    return undefined;
  }
  const per: string[][] = [];
  seen.forEach((s: FatesOf) => {
    const roots = s.roots?.has(name) === true;
    // no fate: the engine gave the way none, so no claim; under the roots, which fill the key, it is theirs
    const upright = s.upright.get(name)?.get(up) ?? (roots ? 'dropped' : undefined);
    const turned = s.turned.get(name)?.get(up) ?? (roots ? 'dropped' : undefined);
    if (upright !== undefined || turned !== undefined) {
      per.push([s.label, upright ?? '', turned ?? '', roots ? 'roots' : '']);
    }
  });
  if (per.length === 0) {
    return undefined;
  }
  const or = (f: string): string | undefined => f.length === 0 ? undefined : f;
  const rank = (p: string[]): number => fateRank(or(p[1])) * 4 + fateRank(or(p[2]));
  const worst = per.reduce((a: string[], b: string[]) => rank(b) > rank(a) ? b : a);
  // the roots fill the key: not drawn as the user chose, not for want of room
  const text = worst[3] === 'roots' ? ROOTS_SAID : fateSaid(or(worst[1]), or(worst[2]));
  if (text === undefined) {
    return undefined;
  }
  const kinds = new Set<string>(per.map((p: string[]) =>
    `${fateShown(or(p[1])) ?? ''}|${fateShown(or(p[2])) ?? ''}|${p[3]}`));
  return kinds.size > 1 ? `${worst[0]}：${text}` : text;
}

/** TextVariableHelp's lines: what the text types now, then each part not filled in. */
export function variablesSaid(v: SwipeVariables): string[] {
  const now = v.now.length === 0 ? '现在什么也打不出' : `现在打出：${v.now}`;
  return [now].concat(v.problems.map((p: SwipeVariableProblem) =>
    p.dropped ? `不认识 ${p.written}，会被去掉；要打出 $ 就写 $$` : `${p.written} 会原样打出；要打出 $ 就写 $$`));
}

export function storedOf(s: Settings): SwipeStored {
  return {
    swipes: s.keySwipes, lists: s.keyLists, up: s.swipeUp, down: s.swipeDown, upAt: s.swipeUpAt, downAt: s.swipeDownAt,
    scroll: s.scrollLists, pet: s.petActions,
    // 滑行输入 takes every sideways move (youmo-board's Ways.effective), as the keyboard's keysState
    left: s.swipeLeft && s.drawing !== DRAWS_GLIDE, right: s.swipeRight && s.drawing !== DRAWS_GLIDE,
    leftAt: s.swipeLeftAt, rightAt: s.swipeRightAt
  };
}

// what an add to a key's long press, or ([scroll]) to a list, says under its field; '' where all of it went in. An item
// is KeyLists.MAX_ITEM's sixteen characters at most, said as Android's popup_overrides_too_long
export function addedSaid(added: SwipeAdded, scroll: boolean, max: number): string {
  if (added.code.length > 0) {
    return `${added.code} 是键盘内部用的按键码，不能设成按键字符。`;
  }
  if (added.long.length > 0) {
    return '每项最多 16 个字，没有加上；长的请用滑动的文字。';
  }
  return !added.full ? '' : scroll ? `一列最多 ${max} 项，多出的没有加上。` : `一个键最多 ${max} 个字符，多出的没有加上。`;
}

// what the page's door holds now put back into [s], so that all that reads the settings after an action reads its change.
// 左滑 and 右滑 are not the door's to change, and storedOf gives them as they take effect
export function storedIn(s: Settings, now: SwipeStored): void {
  s.keySwipes = now.swipes;
  s.keyLists = now.lists;
  s.swipeUp = now.up;
  s.swipeDown = now.down;
  s.swipeUpAt = now.upAt;
  s.swipeDownAt = now.downAt;
  s.scrollLists = now.scroll;
  s.petActions = now.pet;
}

export class SwipeWrites {
  puts: [string, preferences.ValueType][] = [];
  removes: string[] = [];
}

/** Only what an action changed, so what was not read (a position of a later version's) stays as it was. */
export function swipeWrites(was: SwipeStored, now: SwipeStored): SwipeWrites {
  const w = new SwipeWrites();
  const put = (changed: boolean, key: string, value: preferences.ValueType): void => {
    if (changed) {
      w.puts.push([key, value]);
    }
  };
  put(was.swipes !== now.swipes, KEY_SWIPES, now.swipes);
  if (was.lists !== now.lists) {
    if (now.lists === undefined) {
      w.removes.push(KEY_LISTS);
    } else {
      w.puts.push([KEY_LISTS, now.lists]);
    }
  }
  put(was.up !== now.up, SWIPE_UP, now.up);
  put(was.down !== now.down, SWIPE_DOWN, now.down);
  put(was.upAt !== now.upAt, SWIPE_UP_AT, now.upAt);
  put(was.downAt !== now.downAt, SWIPE_DOWN_AT, now.downAt);
  put(was.scroll !== now.scroll, SCROLL_LISTS, now.scroll);
  put(was.pet !== now.pet, PET_ACTIONS, now.pet);
  return w;
}
