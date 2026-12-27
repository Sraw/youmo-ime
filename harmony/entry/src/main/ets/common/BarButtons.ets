// The bar's buttons this keyboard has, as Android names them (ToolbarButtonLooks); a button that comes to work is put here
// and in Toolbar.ets's act. Where they go is the board crate's (barPage, barMenu, barMoved).
import type { BarPlace } from 'libyoumo_ohos.so';

// a button's width on the bar (KawaiiBarComponent.MIN_TOUCH_DP)
export const BAR_BUTTON = 40;

export const BAR_NAMES: Map<string, string> = new Map([
  ['emoji', '表情'], ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['handwriting', '手写'], ['hide', '收起键盘'], ['theme', '主题'], ['input_method_settings', '输入法设置'], ['key_settings', '按键设置'],
  ['trad_simp', '简繁切换'], ['full_width', '全角'], ['punctuation', '中英文标点'], ['keyboard', '切键盘'], ['word_hint', '单词提示'],
  ['cursor_move', '文本编辑'], ['habits', '不用我的输入习惯'], ['clear_recent', '清掉最近'],
  ['floating', '悬浮键盘'], ['one_handed', '单手模式'], ['voice_board', '悬浮语音键盘'], ['cursor_left', '向左移动光标'], ['cursor_right', '向右移动光标'], ['key_sound', '按键音'],
  ['vibration', '振动'], ['voice', '语音输入'], ['globe', '切换输入法'], ['more', '「更多」按钮']
]);
export const BAR_WORKS: string[] = Array.from(BAR_NAMES.keys());

// has: those here now, and the pins away for now (快速输入 in a password field), which want their slots back
export function barWithPins(has: string[], pins: string[]): string[] {
  return has.concat(pins.filter((k: string) => !has.includes(k)));
}

// where a button goes, in the same words on the keyboard and on 工具栏按钮
export const BAR_PLACES: Map<string, string> = new Map([
  ['left', '放到左边'], ['right', '放到右边'], ['toolbar', '展开后显示'], ['panel', '放回面板'], ['hidden', '隐藏']
]);

const BAR_WORDS_PAD = 4;

export function barName(key: string): string {
  return BAR_NAMES.get(key) ?? key;
}

// the engine's toggles, in the bar's order (youmo-typist's bar_toggles::BUTTONS)
export const BAR_TOGGLES: string[] = ['trad_simp', 'full_width', 'punctuation'];

/** Whether the bar draws a button that is [on] lit: an engine's toggle is told there by its icon alone, and lit in ⋯ only. */
export function barLit(key: string, on: boolean): boolean {
  return on && !BAR_TOGGLES.includes(key);
}

// ⋯'s panel, in vp: a row as ever, the ground of a button on in it and in a low one, the room around that and the name
export const MORE_ROW = 72;
export const MORE_LIT = 36;
const MORE_LOW_LIT = 30;
export const MORE_GAP = 2;
export const MORE_ACROSS = 4;

/**
 * How high a row of ⋯'s [cells] is in [high], by Android's rule (StatusAreaGrid): as ever where all fit, lower to fit
 * them, but never under what a name of one [line] takes, else as ever and scrolled.
 */
export function moreRow(high: number, cells: number, line: number): number {
  // whole: rounded up to pixels, the rows would be a pixel too high together
  const each = Math.floor(high / Math.max(1, Math.ceil(cells / MORE_ACROSS)));
  return each >= MORE_LOW_LIT + 3 * MORE_GAP + line && each < MORE_ROW ? each : MORE_ROW;
}

/** The ground of a button on, in a [row] that high. */
export function moreLit(row: number, line: number): number {
  return row >= MORE_LIT + 3 * MORE_GAP + line ? MORE_LIT : MORE_LOW_LIT;
}

/** What a screen reader says of a button that is a switch, wherever it stands. */
export function barStateSaid(name: string, on: boolean): string {
  return `${name}，${on ? '已开' : '已关'}`;
}

// why a place does not fit; twoFree: the opened bar needs two free slots, of which one may be in view
export function barNoRoom(twoFree: boolean): string {
  return twoFree ? '要空出两格' : '满了';
}

// whether a refused place asks for two
export function barWantsTwo(places: BarPlace[], place: string): boolean {
  return places.some((p: BarPlace) => p.place === place && p.twoFree);
}

// the row that turns red for a refused place: the opened bar's or the shut one's
export function barRefusedRow(place: string, open: boolean): boolean {
  return open === (place === 'toolbar');
}

export function barDropRefused(twoFree: boolean): string {
  return twoFree ? '展开后放不下，要空出两格' : '两边满了，先拿一个下来';
}

// on the keyboard's menu; one with no room says so, as its line is grey
export function barChoice(place: string, fits: boolean, twoFree: boolean = false): string {
  const said = place === 'panel' ? '从工具栏移除' : BAR_PLACES.get(place) ?? place;
  return fits ? said : `${said}（${barNoRoom(twoFree)}）`;
}

export function barNames(keys: string[]): string {
  return keys.map(barName).join('、');
}

function displacing(said: string, displaced: string[]): string {
  return displaced.length === 0 ? said : `${said}，${barNames(displaced)}挪到了面板`;
}

// key now in place, and whom it sent to the panel; onPage: a hidden one is found again right there
export function barMovedSaid(key: string, place: string, displaced: string[], onPage: boolean = false): string {
  const said: Map<string, string> = new Map([
    ['left', '在左边了'], ['right', '在右边了'], ['toolbar', '放进展开栏了'], ['panel', '在「⋯」面板里了'],
    ['hidden', onPage ? '藏起来了' : '藏起来了，在「工具栏按钮」设置里找回']
  ]);
  return displacing(`${barName(key)}${said.get(place) ?? ''}`, displaced);
}

export function barSteppedSaid(key: string, right: boolean, displaced: string[]): string {
  return displacing(`${barName(key)}往${right ? '右' : '左'}挪了`, displaced);
}

// words in room left free on a bar: whole on one line, or not drawn at all
export function barWordsFit(words: number, room: number): boolean {
  return words + 2 * BAR_WORDS_PAD <= room;
}

// of a button not always there, why the keyboard may not show it
export const BAR_NOTES: Map<string, string> = new Map([
  ['word_hint', '只在英文里出现'], ['trad_simp', '只在有这个开关的输入法里出现'], ['full_width', '只在有这个开关的输入法里出现'],
  ['punctuation', '只在有这个开关的输入法里出现'], ['keyboard', '有几种键盘可选时才出现'], ['one_handed', '键盘悬浮时不出现'],
  ['handwriting', '英文和密码框里是灰的'], ['quick_input', '密码框里不出现']
]);
