// The bar's buttons this keyboard has, as Android names them (ToolbarButtonLooks); a button that comes to work is put here
// and in Toolbar.ets's act.
import type { BarItem } from 'libyoumo_ohos.so';

export const BAR_NAMES: Map<string, string> = new Map([
  ['emoji', '表情'], ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['handwriting', '手写'], ['hide', '收起键盘'], ['theme', '主题'], ['input_method_settings', '输入法设置'],
  ['trad_simp', '简繁切换'], ['full_width', '全角'], ['punctuation', '中英文标点'], ['keyboard', '键盘'], ['word_hint', '单词提示'],
  ['cursor_move', '文本编辑'], ['habits', '不用我的输入习惯'], ['clear_recent', '清掉最近'],
  ['floating', '悬浮键盘'], ['one_handed', '单手模式'], ['cursor_left', '向左移动光标'], ['cursor_right', '向右移动光标'], ['key_sound', '按键音'],
  ['vibration', '振动'], ['voice', '语音输入']
]);
export const BAR_WORKS: string[] = Array.from(BAR_NAMES.keys());

// a line of 工具栏按钮; '' for the divider
export class BarRow {
  readonly key: string;
  readonly shown: boolean;

  constructor(key: string, shown: boolean) {
    this.key = key;
    this.shown = shown;
  }
}

export function listed(items: BarItem[]): BarRow[] {
  const of = (pinned: boolean): BarRow[] => items.filter((i: BarItem) => i.pinned === pinned && BAR_WORKS.includes(i.button.key))
    .map((i: BarItem) => new BarRow(i.button.key, i.shown));
  return of(false).concat([new BarRow('', true)], of(true));
}

export function moved(rows: BarRow[], from: number, to: number): BarRow[] {
  const out = rows.slice();
  if (to >= 0 && to < out.length) {
    out.splice(to, 0, out.splice(from, 1)[0]);
  }
  return out;
}

// the setting with its working buttons as [rows] has them; the others in their places, each list's after the working ones
// it had before it
export function arranged(items: BarItem[], rows: BarRow[]): BarItem[] {
  const divider = rows.findIndex((r: BarRow) => r.key.length === 0);
  const of = (pinned: boolean): BarItem[] => {
    const mine = rows.slice(pinned ? divider + 1 : 0, pinned ? rows.length : divider).map((r: BarRow): BarItem => {
      const was = items.find((i: BarItem) => i.button.key === r.key) as BarItem;
      return { button: was.button, shown: r.shown, pinned: pinned };
    });
    const out: BarItem[] = [];
    items.filter((i: BarItem) => i.pinned === pinned).forEach((i: BarItem) => {
      const next = BAR_WORKS.includes(i.button.key) ? mine.shift() : i;
      if (next !== undefined) {
        out.push(next);
      }
    });
    return out.concat(mine);
  };
  return of(false).concat(of(true));
}
