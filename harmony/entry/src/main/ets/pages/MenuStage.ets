// A key's long press in its editor as it pops up over the key (Android's MenuStage): the keyboard's own popup, laid out and
// drawn by what the keyboard does both with, over its board drawn pale.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PopupFrame, scenePopup, scenePopupKeys, SceneMeasurer, SceneTheme, SwipeEditorState, SwipeItem, SwipeMenuGrid, SwipePageDoor } from 'libyoumo_ohos.so';
import { askPopup, KeyNode, Lacking, PopupAnswer, Scene } from '../ime/scene/SceneBytes';
import { css, IconData, measured, ScenePainter } from '../ime/scene/ScenePainter';
import { menuCrop, MenuCrop, menuItemAt, menuOrder, menuSpot, menuTag, StageBox } from '../common/MenuStageRules';
import { CapBoard } from './SwipeCaps';

const KEY_MIN_WIDTH_DP = 34;
const KEY_HEIGHT_DP = 40;
const LIFT_DP = 6;
const EDGE_DP = 6;
// the four rows a list has at most, and more
const ROOM_ROWS = 6;
const RING = '#0A59F7';
const TARGET = 'rgba(10,89,247,0.25)';
const PALE_LIGHT = 'rgba(255,255,255,0.7)';
const PALE_DARK = 'rgba(0,0,0,0.6)';
const BACK_MS = 16;
const BACK_STEPS = 9;

/** A tap selects; held, a character is carried onto another and the two change places. [onRefused]: a drag that sprang back;
 *  [onChanged] after any change. [made] with each change made elsewhere. */
@ComponentV2
export struct MenuStage {
  @Param @Require door: SwipePageDoor;
  @Param @Require theme: SceneTheme;
  @Param @Require board: CapBoard;
  @Param @Require cap: KeyNode;
  @Param @Require punctuation: Record<string, string>;
  /** Its board with the long press as it is edited; undefined where it does not build. */
  @Param @Require edited: () => CapBoard | undefined;
  @Param @Require icons: Map<string, IconData>;
  @Param @Require editor: SwipeEditorState;
  @Param dark: boolean = false;
  @Param ground: number = 0;
  @Event onChanged: () => void = () => {};
  @Event onRefused: () => void = () => {};
  @Local crop: MenuCrop = new MenuCrop();
  @Local boxes: StageBox[] = [];
  @Local order: number[] = [];
  private now: CapBoard | undefined = undefined;
  private items: string = '';
  private grid: SwipeMenuGrid | undefined = undefined;
  private keyWidth: number = 1;
  private popup: Scene | undefined = undefined;
  private measurer: SceneMeasurer = new SceneMeasurer();
  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private ready: boolean = false;
  private w: number = 0;
  private h: number = 0;
  // the item carried, where the finger is and where on it the finger took it, px of the stage
  private carried: number = -1;
  private fingerX: number = 0;
  private fingerY: number = 0;
  private tookX: number = 0;
  private tookY: number = 0;
  private back: number = -1;

  private px(dp: number): number {
    return Math.trunc(this.getUIContext().vp2px(1) * dp);
  }

  aboutToAppear(): void {
    this.lay();
  }

  aboutToDisappear(): void {
    this.settle();
  }

  @Monitor('editor')
  changedOutside(): void {
    this.lay();
    this.draw();
  }

  private ask(call: () => ArrayBuffer): PopupAnswer | undefined {
    try {
      return askPopup(call, this.measurer, (t: Lacking) => measured(this.ctx, t, ''));
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'menu editor: %{public}s', (e as Error).message);
      return undefined;
    }
  }

  // sized, placed and drawn as the keyboard's openPopup does; the placing may put a list just added to in another order
  private lay(): void {
    const k = this.cap;
    const keyHeight = this.px(KEY_HEIGHT_DP);
    const lift = this.px(LIFT_DP);
    const face = k.bounds;
    const outer: PopupFrame = { left: 0, top: -ROOM_ROWS * keyHeight, right: this.board.width, bottom: this.board.height };
    const trigger: PopupFrame = { left: Math.round(face.left), top: Math.round(face.top), right: Math.round(face.right), bottom: Math.round(face.bottom) };
    const env = this.board.env;
    const texts = (): string[] => (this.door.editorState() ?? this.editor).items.map((i: SwipeItem) => i.text);
    const columns = this.door.menuColumns(outer, trigger, keyHeight, lift);
    const room = this.door.menuRoom(outer, trigger, keyHeight, lift) ?? this.board.width;
    const sizes = this.ask(() => scenePopupKeys(this.theme, env, this.measurer, this.door.menuShown(this.punctuation), columns, room,
      this.px(KEY_MIN_WIDTH_DP), keyHeight))?.numbers ?? [];
    this.keyWidth = Math.max(1, Math.trunc(sizes[0] ?? this.px(KEY_MIN_WIDTH_DP)));
    const grid = this.door.menuPlace(outer, trigger, keyHeight, lift, this.keyWidth) ?? undefined;
    this.grid = grid;
    const items = texts();
    const now = this.door.editorState() ?? this.editor;
    this.popup = grid === undefined || sizes.length < 3 || items.length === 0 ? undefined : this.ask(() => scenePopup(this.theme, env, this.measurer, items,
      grid.rows, this.keyWidth, sizes[1], sizes[2], now.under))?.scene;
    this.redrawn(now);
    this.cropped();
    // what can be done with a list just added to is known once it is placed
    if (items.some((t: string, i: number) => t !== this.editor.items[i]?.text) || now.canLeft !== this.editor.canLeft ||
      now.canRight !== this.editor.canRight) {
      this.onChanged();
    }
  }

  // the key under it as the list now makes it: after the placing, which may put the list in another order
  private redrawn(now: SwipeEditorState): void {
    const items = JSON.stringify([now.first, now.items]);
    if (items !== this.items) {
      this.items = items;
      const board = this.edited();
      this.now = board !== undefined && board.all.length > 0 ? board : undefined;
    }
  }

  private cropped(): void {
    const g = this.grid;
    if (g === undefined || this.w <= 0) {
      return;
    }
    const b = this.cap.bounds;
    this.crop = menuCrop(g, this.keyWidth, this.px(KEY_HEIGHT_DP), new StageBox(b.left, b.top, b.right, b.bottom), this.board.width, this.w, this.px(EDGE_DP));
    this.boxes = this.crop.items;
    this.order = menuOrder(g);
  }

  private draw(): void {
    if (!this.ready || this.w <= 0 || this.h <= 0) {
      return;
    }
    const c = this.ctx;
    const density = this.getUIContext().vp2px(1);
    c.clearRect(0, 0, this.w, this.h);
    c.fillStyle = css(this.ground);
    c.fillRect(0, 0, this.w, this.h);
    const crop = this.crop;
    c.save();
    c.scale(crop.scale, crop.scale);
    c.translate(-crop.left, -crop.top);
    try {
      const painter = new ScenePainter(c, this.icons, density);
      painter.width = this.board.width;
      painter.height = this.board.height;
      painter.pictureHeight = this.board.height;
      const board = this.now ?? this.board;
      painter.drawAll(board.base);
      board.all.forEach((k: KeyNode) => painter.drawAll(k.ops(false)));
      c.fillStyle = this.dark ? PALE_DARK : PALE_LIGHT;
      c.fillRect(crop.left, crop.top, this.w / crop.scale, this.h / crop.scale);
      painter.drawAll((board.keys.get(this.cap.shortcut ?? '') ?? this.cap).ops(true));
      const g = this.grid;
      const p = this.popup;
      if (g !== undefined && p !== undefined) {
        c.save();
        c.translate(g.left, g.top);
        painter.drawAll(p.base);
        p.keys.forEach((k: KeyNode) => {
          if (k.id !== `popup/${this.carried}`) {
            painter.drawAll(k.ops(false));
          }
        });
        c.restore();
      }
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'menu editor: %{public}s', (e as Error).message);
    }
    c.restore();
    this.editor.items.forEach((item: SwipeItem, i: number) => {
      if (i !== this.carried) {
        this.tag(item, i, density);
      }
    });
    if (this.carried >= 0) {
      this.drawCarried(density);
    } else if (this.boxes[this.editor.selected] !== undefined) {
      this.ringed(this.boxes[this.editor.selected], 0, 0, density);
    }
  }

  private tag(item: SwipeItem, i: number, density: number): void {
    const words = menuTag(item.mark);
    const box = this.boxes[i];
    if (words.length === 0 || box === undefined) {
      return;
    }
    const c = this.ctx;
    const colors = this.theme.colors();
    c.font = `${Math.round(8 * density * this.crop.scale)}px sans-serif`;
    c.textAlign = 'center';
    c.fillStyle = css((i === this.editor.under ? colors['genericActiveForeground'] : colors['popupText']) ?? 0);
    c.fillText(words, (box.left + box.right) / 2, box.bottom - 3 * density * this.crop.scale, box.right - box.left);
  }

  private ringed(b: StageBox, x: number, y: number, density: number): void {
    const line = 2 * density;
    this.ctx.strokeStyle = RING;
    this.ctx.lineWidth = line;
    this.ctx.strokeRect(b.left + x + line / 2, b.top + y + line / 2, b.right - b.left - line, b.bottom - b.top - line);
  }

  private drawCarried(density: number): void {
    const c = this.ctx;
    const from = this.boxes[this.carried];
    if (from === undefined) {
      return;
    }
    const onto = menuItemAt(this.boxes, this.fingerX, this.fingerY);
    if (this.back < 0 && onto >= 0 && onto !== this.carried) {
      const b = this.boxes[onto];
      c.fillStyle = TARGET;
      c.fillRect(b.left, b.top, b.right - b.left, b.bottom - b.top);
    }
    const x = this.fingerX - this.tookX;
    const y = this.fingerY - this.tookY;
    c.fillStyle = css(this.theme.colors()['popupBackground'] ?? this.ground);
    c.fillRect(from.left + x, from.top + y, from.right - from.left, from.bottom - from.top);
    const g = this.grid;
    const node = this.popup?.keys.find((k: KeyNode) => k.id === `popup/${this.carried}`);
    if (g !== undefined && node !== undefined) {
      c.save();
      c.translate(x, y);
      c.scale(this.crop.scale, this.crop.scale);
      c.translate(g.left - this.crop.left, g.top - this.crop.top);
      new ScenePainter(c, this.icons, density).drawAll(node.ops(false));
      c.restore();
    }
    this.ringed(from, x, y, density);
  }

  private at(e: GestureEvent): void {
    const f = e.fingerList[0];
    if (f !== undefined) {
      this.fingerX = this.getUIContext().vp2px(f.localX);
      this.fingerY = this.getUIContext().vp2px(f.localY);
    }
  }

  private lifted(e: GestureEvent): void {
    this.settle();
    this.at(e);
    const item = menuItemAt(this.boxes, this.fingerX, this.fingerY);
    if (item < 0) {
      return;
    }
    this.carried = item;
    this.tookX = this.fingerX;
    this.tookY = this.fingerY;
    if (this.editor.selected !== item) {
      this.door.editorTap(item);
      this.onChanged();
    }
    this.draw();
  }

  private dropped(): void {
    if (this.carried < 0 || this.back >= 0) {
      return;
    }
    const onto = menuItemAt(this.boxes, this.fingerX, this.fingerY);
    if (onto < 0 || onto === this.carried) {
      this.springBack();
    } else if (this.door.editorDrop(this.carried, onto)) {
      this.carried = -1;
      this.onChanged();
    } else {
      this.springBack();
      this.onRefused();
    }
  }

  private springBack(): void {
    const x = this.fingerX - this.tookX;
    const y = this.fingerY - this.tookY;
    let left = BACK_STEPS;
    this.back = setInterval(() => {
      left--;
      this.fingerX = this.tookX + x * left / BACK_STEPS;
      this.fingerY = this.tookY + y * left / BACK_STEPS;
      if (left <= 0) {
        this.settle();
      }
      this.draw();
    }, BACK_MS);
  }

  private settle(): void {
    if (this.back >= 0) {
      clearInterval(this.back);
      this.back = -1;
    }
    this.carried = -1;
  }

  private vp(px: number): number {
    return this.getUIContext().px2vp(px);
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Canvas(this.ctx)
        .width('100%')
        .height('100%')
        .accessibilityLevel('no')
        .onReady(() => {
          this.ready = true;
          // the first sizes were asked before the canvas could measure, and the measurer keeps what it was told
          this.measurer = new SceneMeasurer();
          this.items = '';
          this.lay();
          this.draw();
        })
      ForEach(this.order.filter((i: number) => i < this.boxes.length), (i: number) => {
        Row()
          .width(this.vp(this.boxes[i].right - this.boxes[i].left))
          .height(this.vp(this.boxes[i].bottom - this.boxes[i].top))
          .position({ x: this.vp(this.boxes[i].left), y: this.vp(this.boxes[i].top) })
          .accessibilityText(menuSpot(this.editor, i, this.grid))
          .accessibilitySelected(i === this.editor.selected)
          .onClick(() => {
            this.door.editorTap(i);
            this.onChanged();
          })
          .id(`swipes-item-${i}`)
      }, (i: number) => `${i}|${this.boxes[i].left}|${this.boxes[i].top}|${this.boxes[i].right}|${this.boxes[i].bottom}|${menuSpot(this.editor, i, this.grid)}|${i === this.editor.selected}`)
    }
    .width('100%')
    .height(this.vp(Math.max(1, this.crop.height)))
    .borderRadius(12)
    .clip(true)
    .gesture(GestureGroup(GestureMode.Sequence,
      LongPressGesture({ duration: 400 }).onAction((e: GestureEvent) => this.lifted(e)),
      PanGesture({ distance: 1 })
        .onActionUpdate((e: GestureEvent) => {
          if (this.carried >= 0 && this.back < 0) {
            this.at(e);
            this.draw();
          }
        })
        .onActionEnd(() => this.dropped())
        .onActionCancel(() => {
          if (this.carried >= 0 && this.back < 0) {
            this.springBack();
          }
        }))
      .onCancel(() => {
        // held and let go without moving
        this.settle();
        this.draw();
      }))
    .onAreaChange((_old: Area, now: Area) => {
      const w = Math.round(this.getUIContext().vp2px(now.width as number));
      this.h = Math.round(this.getUIContext().vp2px(now.height as number));
      if (w !== this.w) {
        this.w = w;
        this.cropped();
      }
      this.draw();
    })
    .id('swipes-menu')
  }
}
