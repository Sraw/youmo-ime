// The bar's buttons this keyboard has, as Android names them (ToolbarButtonLooks); a button that comes to work is put here
// and in Toolbar.ets's act. Where they go is the board crate's (barPage, barMenu, barMoved).

// a button's width on the bar (KawaiiBarComponent.MIN_TOUCH_DP)
export const BAR_BUTTON = 40;

export const BAR_NAMES: Map<string, string> = new Map([
  ['emoji', '表情'], ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['handwriting', '手写'], ['hide', '收起键盘'], ['theme', '主题'], ['input_method_settings', '输入法设置'],
  ['trad_simp', '简繁切换'], ['full_width', '全角'], ['punctuation', '中英文标点'], ['keyboard', '键盘'], ['word_hint', '单词提示'],
  ['cursor_move', '文本编辑'], ['habits', '不用我的输入习惯'], ['clear_recent', '清掉最近'],
  ['floating', '悬浮键盘'], ['one_handed', '单手模式'], ['cursor_left', '向左移动光标'], ['cursor_right', '向右移动光标'], ['key_sound', '按键音'],
  ['vibration', '振动'], ['voice', '语音输入'], ['globe', '切换输入法'], ['more', '「更多」按钮']
]);
export const BAR_WORKS: string[] = Array.from(BAR_NAMES.keys());

// where a button goes, in the same words on the keyboard and on 工具栏按钮
export const BAR_PLACES: Map<string, string> = new Map([
  ['left', '放到左边'], ['right', '放到右边'], ['toolbar', '展开后显示'], ['panel', '放回面板'], ['hidden', '隐藏']
]);

const BAR_WORDS_PAD = 4;

export function barName(key: string): string {
  return BAR_NAMES.get(key) ?? key;
}

// on the keyboard's menu; one with no room says so, as its line is grey
export function barChoice(place: string, fits: boolean): string {
  const said = place === 'panel' ? '从工具栏移除' : BAR_PLACES.get(place) ?? place;
  return fits ? said : `${said}（满了）`;
}

export function barNames(keys: string[]): string {
  return keys.map(barName).join('、');
}

// ⋯ has no panel to go to; would: as it is held there, not yet done
function displacing(said: string, displaced: string[], would: boolean = false): string {
  const others = displaced.filter((k: string) => k !== 'more');
  const moved = others.length === 0 ? said : `${said}，${barNames(others)}${would ? '会挪到面板' : '挪到了面板'}`;
  return others.length === displaced.length ? moved : `${moved}，${barName('more')}放不下，${would ? '会藏起来' : '藏起来了'}`;
}

// what letting go here does to them
export function barWouldSaid(displaced: string[]): string {
  return displacing('放在这里', displaced, true);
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
