// Android's ScrollColumn menu: a column item's long press offers 移到最前, 编辑这一列… and 删除「…」, a change said with
// 撤销 above the keys; what each offers and does is board's ScrollListMenu in Rust, the keyboard writing scroll_lists
// as it writes 选键盘's picks (KeyboardPicks).
import { ScrollCell, scrollMenu, scrollMenuChange, ScrollMenuEntry, scrollMenuUndone } from 'libyoumo_ohos.so';
import { SCROLL_LISTS } from '../common/Settings';
import { KEY_SWIPES_PAGE } from '../common/InputMethods';
import { Typing } from './Typing';
import { Box } from './scene/SceneBytes';
import { css } from './scene/ScenePainter';

const MENU_WIDTH = 168;
const ROW_HEIGHT = 44;

/** The menu open on a column's item: [side] the column, [top] the item's top in the keyboard, in vp. */
@ObservedV2
export class ColumnMenu {
  @Trace cell: ScrollCell | undefined = undefined;
  @Trace entries: ScrollMenuEntry[] = [];
  @Trace side: number = -1;
  @Trace top: number = 0;
  // of a column scrolled sideways: the item's own box, which the menu goes beside
  @Trace item: Box | undefined = undefined;
  // scroll_lists as the menu opened: the item it is on is the one there then
  opened: string = '';

  open(cell: ScrollCell, side: number, top: number, item: Box | undefined = undefined): boolean {
    const store = Typing.keySettings().scrollLists;
    const entries = scrollMenu(store, cell.list, cell.index, readOnly());
    if (entries.length === 0) {
      return false;
    }
    this.opened = store;
    this.entries = entries;
    this.side = side;
    this.top = top;
    this.item = item;
    this.cell = cell;
    return true;
  }

  close(): void {
    this.cell = undefined;
    this.entries = [];
  }
}

// before the app's settings were read a change would be written over the unread file's
function readOnly(): boolean {
  return !Typing.keySettings().appOk;
}

export function entryLabel(e: ScrollMenuEntry, cell: ScrollCell): string {
  return e.op === 'front' ? '移到最前' : e.op === 'edit' ? '编辑这一列…' : `删除「${cell.label}」`;
}

function write(store: string): void {
  Typing.pickKeyboard([[SCROLL_LISTS, store]]);
}

/** [op] picked on the menu's item while the column shows [shows]; [changed] redraws the columns. */
export function runColumnMenu(menu: ColumnMenu, op: string, shows: string | undefined, changed: () => void): void {
  const cell = menu.cell;
  menu.close();
  if (cell === undefined) {
    return;
  }
  if (op === 'edit') {
    if (!readOnly()) {
      Typing.openApp(KEY_SWIPES_PAGE, { 'scroll': cell.list });
    }
    return;
  }
  const change = scrollMenuChange(menu.opened, Typing.keySettings().scrollLists, cell.list, cell.index, shows, op,
    readOnly());
  if (change === null) {
    return;
  }
  write(change.store);
  changed();
  Typing.tell(op === 'remove' ? `已删除「${cell.label}」` : '已移到最前', () => {
    const back = scrollMenuUndone(Typing.keySettings().scrollLists, cell.list, change.before, change.after, readOnly());
    if (back !== null) {
      write(back);
      changed();
    }
  });
}

/** The menu over the keyboard, beside column [at]: a touch outside only closes it, as Android's. */
@ComponentV2
export struct ColumnMenuView {
  @Param @Require menu: ColumnMenu;
  @Param @Require at: Box;
  @Param colors: Record<string, number> = {};
  @Event pick: (op: string) => void = () => {};
  @Local wide: number = 0;
  @Local high: number = 0;

  private color(name: string): string {
    return css(this.colors[name] ?? 0);
  }

  // on the column's wider side, the item's row first where it fits
  private x(): number {
    return this.at.left > this.wide - this.at.right ? Math.max(0, this.at.left - MENU_WIDTH) :
      Math.min(this.at.right, Math.max(0, this.wide - MENU_WIDTH));
  }

  private y(): number {
    return Math.max(0, Math.min(this.menu.top, this.high - ROW_HEIGHT * this.menu.entries.length));
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        ForEach(this.menu.entries, (e: ScrollMenuEntry) => {
          Text(this.menu.cell === undefined ? '' : entryLabel(e, this.menu.cell))
            .fontSize(16)
            .fontColor(this.color(e.enabled ? 'keyText' : 'candidateComment'))
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .height(ROW_HEIGHT)
            .width('100%')
            .padding({ left: 14, right: 14 })
            .enabled(e.enabled)
            .onClick(() => this.pick(e.op))
            .id(`column-menu-${e.op}`)
        }, (e: ScrollMenuEntry) => `${e.op}:${e.enabled}`)
      }
      .width(MENU_WIDTH)
      .backgroundColor(this.color('background'))
      .borderRadius(8)
      .shadow(ShadowStyle.OUTER_DEFAULT_SM)
      .position({ x: this.x(), y: this.y() })
      .onClick(() => {})
    }
    .width('100%')
    .height('100%')
    .onAreaChange((_: Area, now: Area) => {
      this.wide = Number(now.width);
      this.high = Number(now.height);
    })
    .onClick(() => this.menu.close())
  }
}
