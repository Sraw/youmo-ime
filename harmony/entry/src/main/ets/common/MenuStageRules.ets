// Where MenuStage shows what: pure, so the unit tests reach it.
import { SwipeEditorState, SwipeMenuGrid } from 'libyoumo_ohos.so';

export class StageBox {
  left: number;
  top: number;
  right: number;
  bottom: number;

  constructor(left: number, top: number, right: number, bottom: number) {
    this.left = left;
    this.top = top;
    this.right = right;
    this.bottom = bottom;
  }
}

/** The board's part shown, its corner in the board's px, drawn [scale] of its size [height] tall; each item's box in it. */
export class MenuCrop {
  scale: number = 1;
  left: number = 0;
  top: number = 0;
  height: number = 0;
  items: StageBox[] = [];
}

/** As much of the board as [width] has room for, about [key] and all of the popup [grid], [edge] round them. */
export function menuCrop(grid: SwipeMenuGrid, keyWidth: number, keyHeight: number, key: StageBox, board: number, width: number, edge: number): MenuCrop {
  const crop = new MenuCrop();
  const right = grid.left + grid.rows.reduce((most: number, r: number[]) => Math.max(most, r.length), 0) * keyWidth;
  crop.scale = Math.min(1, width / (right - grid.left + 2 * edge));
  const seen = width / crop.scale;
  const from = Math.min(Math.max(right + edge - seen, (key.left + key.right - seen) / 2), grid.left - edge);
  crop.left = Math.min(Math.max(from, Math.min(0, grid.left - edge)), Math.max(0, board - seen));
  crop.top = Math.min(grid.top, key.top) - edge;
  crop.height = Math.round((key.bottom + edge - crop.top) * crop.scale);
  crop.items = grid.itemRows.map((row: number, i: number) => {
    const slots = grid.rows[grid.rows.length - row];
    const x = grid.left + slots.indexOf(i) * keyWidth;
    const y = grid.top + (row - 1) * keyHeight;
    return new StageBox((x - crop.left) * crop.scale, (y - crop.top) * crop.scale, (x + keyWidth - crop.left) * crop.scale,
      (y + keyHeight - crop.top) * crop.scale);
  });
  return crop;
}

/** The item at a point of the stage, -1 for none. */
export function menuItemAt(boxes: StageBox[], x: number, y: number): number {
  return boxes.findIndex((b: StageBox) => x >= b.left && x < b.right && y >= b.top && y < b.bottom);
}

export function menuTag(mark: string): string {
  return mark === 'v' ? '变量' : mark === 'r' ? '原样' : '';
}

/** As a screen reader has an item: the character, its row and place, whether it is the first. */
export function menuSpot(editor: SwipeEditorState, item: number, grid: SwipeMenuGrid | undefined): string {
  const words = [editor.items[item]?.text ?? '', menuTag(editor.items[item]?.mark ?? '')];
  if (grid !== undefined && item < grid.itemRows.length) {
    words.push(`第 ${grid.itemRows[item]} 行`, `左起第 ${grid.itemPlaces[item]} 个`);
  }
  if (item === editor.first) {
    words.push('首选');
  }
  return words.filter((w: string) => w.length > 0).join('，');
}

/** The line under the popup: how the selected is dragged, or why a drag sprang back. */
export function menuLine(editor: SwipeEditorState, refused: boolean): string {
  if (refused) {
    return '字母和数字在最下面一行，符号在上面';
  }
  const chars = Array.from(editor.items[editor.selected]?.text ?? '');
  if (chars.length === 0) {
    return '和键盘上弹出的一样排，手指下的是首选';
  }
  return `选中了「${chars.length > 6 ? chars.slice(0, 6).join('') + '…' : chars.join('')}」。按住它拖到别的字上，两个字换位置`;
}
