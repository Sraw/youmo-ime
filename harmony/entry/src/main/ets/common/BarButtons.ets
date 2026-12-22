// The bar's buttons this keyboard has, as Android names them (ToolbarButtonLooks); a button that comes to work is put here
// and in Toolbar.ets's act. Where they go is the board crate's (toolbarRows, toolbarArranged, barEdited).

// a button's width on the bar (KawaiiBarComponent.MIN_TOUCH_DP)
export const BAR_BUTTON = 40;

export const BAR_NAMES: Map<string, string> = new Map([
  ['emoji', '表情'], ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['handwriting', '手写'], ['hide', '收起键盘'], ['theme', '主题'], ['input_method_settings', '输入法设置'],
  ['trad_simp', '简繁切换'], ['full_width', '全角'], ['punctuation', '中英文标点'], ['keyboard', '键盘'], ['word_hint', '单词提示'],
  ['cursor_move', '文本编辑'], ['habits', '不用我的输入习惯'], ['clear_recent', '清掉最近'],
  ['floating', '悬浮键盘'], ['one_handed', '单手模式'], ['cursor_left', '向左移动光标'], ['cursor_right', '向右移动光标'], ['key_sound', '按键音'],
  ['vibration', '振动'], ['voice', '语音输入'], ['globe', '切换输入法']
]);
export const BAR_WORKS: string[] = Array.from(BAR_NAMES.keys());

// 工具栏按钮's three headings, by the keys toolbarRows gives them
export const BAR_HEADINGS: Map<string, string> = new Map([
  ['|left', '左侧固定（一直显示）'], ['|toolbar', '展开后显示'], ['|right', '右侧固定（一直显示）']
]);

// a long press's choices (the board crate's Choice keys), and what is said once one is made
export const BAR_CHOICES: Map<string, string> = new Map([
  ['pin_left', '固定到左侧'], ['pin_right', '固定到右侧'], ['unpin', '取消固定'], ['remove', '从工具栏移除'], ['settings', '工具栏设置…'],
  ['show', '放到展开栏']
]);
export const BAR_DONE: Map<string, string> = new Map([
  ['pin_left', '已固定到左侧'], ['pin_right', '已固定到右侧'], ['unpin', '已取消固定'], ['remove', '已从工具栏移除'],
  ['show', '已放到展开栏']
]);

// what a choice says once made; put on a full toolbar, the button whose slot it took named. None for 工具栏设置…
export function barDone(choice: string, instead?: string | null): string | undefined {
  const said = BAR_DONE.get(choice);
  return choice === 'show' && instead ? `${said}，「${BAR_NAMES.get(instead) ?? instead}」挪到面板里了` : said;
}

// a line of 工具栏按钮: a button, or a heading (BAR_HEADINGS' keys)
export class BarRow {
  readonly key: string;
  readonly shown: boolean;

  constructor(key: string, shown: boolean) {
    this.key = key;
    this.shown = shown;
  }
}

export function heading(key: string): boolean {
  return BAR_HEADINGS.has(key);
}

// a button one line up or down, over a heading into the next section; the headings stay in their order
export function moved(rows: BarRow[], from: number, to: number): BarRow[] {
  const out = rows.slice();
  if (to >= 0 && to < out.length && !heading(out[from].key)) {
    out.splice(to, 0, out.splice(from, 1)[0]);
  }
  return out;
}

// [key]'s button one line up (-1) or down (1) from where it is in [rows]; the same rows where it goes no further
export function movedBy(rows: BarRow[], key: string, by: number): BarRow[] {
  const at = rows.findIndex((r: BarRow) => r.key === key);
  return at < 1 || at + by < 1 || at + by >= rows.length ? rows : moved(rows, at, at + by);
}
