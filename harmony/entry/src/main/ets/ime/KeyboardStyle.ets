// 分体, 悬浮键盘 and 单手模式 as Android's (KeyboardStyles, FloatingController, InputView's side buttons and WideSidePlacing):
// board's keyboard_style over the settings, each shape its own; floating, the panel FLG_FLOATING at the size
// floating::size gives, where its strip drags it; one-handed, the keys at a side; split, the letters in halves (the
// scene's) and the other keys docked at a side, the side area beside them (split_keyboard's places).
import { inputMethodEngine } from '@kit.IMEKit';
import { curves, display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { boardSplits, DragStep, FloatingDragDoor, FloatingResize, FloatSize, FloatSpot, floatingGrowsDown, floatingKeptSpot, floatingPlace,
  floatingRoom, floatingShrink, floatingSize, floatingSpot, floatingUnderFinger, HandPlace, keyboardStyleShown, keyboardStyleToggled, oneHandedPlace, SceneTheme,
  screenLandscape, SplitPlace, splitPlace, StoredStyle, WindowLook } from 'libyoumo_ohos.so';
import { BOARD_STYLES, ONE_HANDED_SIDE, SPLIT_DOCK, spotKeys, styleKey, underKey, widthKey } from '../common/StyleSettings';
import { KeyFeedback } from './KeyFeedback';
import { PANEL_ROOM } from './PanelRoom';
import { TouchGuide } from './Speech';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
export const FLOATING = 'FLOATING';
export const ONE_HANDED = 'ONE_HANDED';
// FloatingHandle.HEIGHT_DP and DOCK_WIDTH_DP
export const STRIP_DP = 24;
export const STRIP_BUTTON_DP = 56;
// the status bar's height, which an input method is not told: the floating keyboard stays under it
const STATUS_DP = 40;
// FloatingPlacer's: the docking zone's mark under the lowest place, and how far a push past it goes into the zone
export const DOCK_MARK_DP = 32;
// Android's ViewConfiguration.getLongPressTimeout (its default), which its pet and floating grip both wait for
export const SYSTEM_LONG_PRESS_MS = 400;
const DOCK_SLOP_DP = 8;
// the panel's most, of the screen's height (Panel.resize)
const MOST_HEIGHT = 0.7;
// the system's shadow where the theme gives no colour
const SHADOW = 0x40000000;
// Motion.Long, and a frame
const MOTION_MS = 150;
const FRAME_MS = 16;
const ENDS_MOST = 3;

/** 悬浮语音键盘 in the keyboard's place: a size and a spot of its own, nothing to dock to. */
export interface SmallBoard {
  /** Width and height for a screen [wide] vp. */
  sizeVp(wide: number): number[];
  /** px; [room] its width and height, beginning at [top] of the screen. */
  spot(landscape: boolean, size: number[], room: number[], top: number, density: number): FloatSpot;
  keep(landscape: boolean, spot: FloatSpot): void;
}

@ObservedV2
export class KeyboardStyle {
  @Trace small: SmallBoard | undefined = undefined;
  @Trace floating: boolean = false;
  // where the scene puts the keys, as its env names it: full, left or right
  @Trace dock: string = 'full';
  // the letter keyboard in use splits: the letters in halves, the other keys docked at a side (split)
  @Trace splits: boolean = false;
  // the style and each board's own, as last settled
  @Trace settled: string = '';
  // the docked keys' place and the side area, in vp; undefined where the keys take the whole width
  @Trace split: SplitPlace | undefined = undefined;
  // the keyboard's whole width in vp, which one-handed narrows
  @Trace wide: number = 0;
  // folds, unfolds and turns told: the page lets go of what a finger held
  @Trace resizes: number = 0;
  // moving it to a side or back: the hand's shift across, or its scale about a pivot, px
  @Trace handShift: number = 0;
  @Trace handScale: number = 1;
  @Trace handPivot: number = 0;
  private handFrom: number[] = [];
  // the scene's text and its vp, floating (FloatSize)
  @Trace textScale: number = 1;
  @Trace resize: number = 1;
  // floating: the keyboard's place across the panel, which is the screen's width, and its size, in px
  @Trace left: number = 0;
  @Trace frameWidth: number = 0;
  @Trace frameHeight: number = 0;
  // opening: the frame below the panel's top, and its scale (x, y) about its pivot, px
  @Trace frameTop: number = 0;
  @Trace scaled: number[] = [1, 1];
  @Trace pivot: number[] = [0, 0];
  // a drag let go now would dock it
  @Trace inZone: boolean = false;
  // dragged or resized: the code strip over it hides till it stops
  @Trace moving: boolean = false;
  // which way a resize by the strip's button grows it: its arrow points that way
  @Trace growsDown: boolean = true;
  // the theme's frame and strip (Android's WindowLooks) for a strip at the bottom and at the top, read as the theme is
  @Trace looks: WindowLook[] = [];
  // the strip over the bar (悬浮键盘拖动条: 上面), and on the docked keyboard too (始终显示悬浮条)
  @Trace handleTop: boolean = false;
  @Trace dockedHandle: boolean = false;
  private panel: inputMethodEngine.Panel | undefined = undefined;
  // the flag the panel has, as made fixed; '' where another (the hardware keyboard's window) took it since
  private flag: string = 'FIXED';
  // floating, its size and place in px of the screen
  private size: number[] = [0, 0];
  private at: number[] = [0, 0];
  // the finger's last place in a drag, px of the screen
  private dragFrom: number[] = [];
  private dragDoor: FloatingDragDoor | undefined = undefined;
  private resizing: FloatingResize | undefined = undefined;
  // the resize's staying corner, the bars' height, whether it grows down (1) and where the finger went down
  private stay: number[] = [];
  private resizedDp: number = -1;
  private limit: string = '';
  // floated by the docked strip's grip: the finger, px of the screen, the keyboard placed under it once it has its size
  private grabbed: number[] = [];
  private turn: number = 0;

  constructor() {
    PANEL_ROOM.refloat = () => this.place();
  }

  setPanel(panel: inputMethodEngine.Panel): void {
    this.panel = panel;
  }

  /** The hardware keyboard's window has the panel. */
  taken(): void {
    this.flag = '';
  }

  private screen(): display.Display {
    return display.getDefaultDisplaySync();
  }

  // the screen in vp
  protected screenVp(): number[] {
    const s = this.screen();
    return [Math.floor(s.width / s.densityPixels + 1e-6), Math.floor(s.height / s.densityPixels + 1e-6)];
  }

  // as Android's KeyboardArea.landscape: turned, or an unfolded foldable upright as wide
  landscape(): boolean {
    const vp = this.screenVp();
    return screenLandscape(vp[0], vp[1]);
  }

  /** Floating: the keys its width, x and y are kept by, for the screen's shape as the style's (Android's FloatingStore). */
  floatKeys(): string[] {
    const landscape = this.landscape();
    return [widthKey(landscape)].concat(spotKeys(landscape));
  }

  private stored(landscape: boolean): StoredStyle {
    const s = Typing.styleSettings();
    return { style: s.text(styleKey(landscape)), under: s.text(underKey(landscape)) };
  }

  /** NORMAL, SPLIT, FLOATING or ONE_HANDED for the screen's shape now. */
  shown(): string {
    const landscape = this.landscape();
    const s = this.stored(landscape);
    return keyboardStyleShown(s.style, s.under, landscape, this.screenVp()[0]);
  }

  /** Whether the letter keyboard of layout id [board] splits now (KeyboardStyles.splits). */
  splitsFor(board: string): boolean {
    const landscape = this.landscape();
    return boardSplits(this.stored(landscape), landscape, this.screenVp()[0], Typing.styleSettings().text(BOARD_STYLES), board);
  }

  /** The toolbar's or ⋯'s 悬浮键盘 ([to] FLOATING) or 单手模式 (ONE_HANDED). */
  toggle(to: string): void {
    // the ordinary keyboard under it, for when it is back
    if (this.small !== undefined) {
      this.toggleNow(to);
      return;
    }
    if (to === ONE_HANDED) {
      this.handFrom = this.handBounds();
    }
    // docking slides it down to the bottom first; opening shrinks it from the docked keyboard
    if (to === FLOATING && this.floating && this.slideDown(() => this.toggleNow(to))) {
      return;
    }
    if (to === FLOATING && !this.floating) {
      this.opening = this.dockedRect();
    }
    this.toggleNow(to);
  }

  private toggleNow(to: string): void {
    const landscape = this.landscape();
    const was = this.stored(landscape);
    const now = keyboardStyleToggled(was.style, was.under, landscape, this.screenVp()[0], to);
    Typing.putStyle(styleKey(landscape), now.style);
    Typing.putStyle(underKey(landscape), now.under);
    this.settleNow();
  }

  /**
   * Split: where the keys go for [window] shown (KeyboardActs.splitWindow; [lettersLast] the letters under the expanded
   * candidates, [narrow] a narrow keyboard of keys, [board] the letter keyboard in use), as
   * Android's InputView.placement and WideSidePlacing; none else.
   */
  placeSplit(window: string, lettersLast: boolean, narrow: boolean, board: string): void {
    this.splits = this.small === undefined && this.splitsFor(board);
    const p = !this.splits || this.wide <= 0 ? undefined :
      splitPlace(Typing.styleSettings().dock(), Typing.styleSettings().wideSide, window, lettersLast, narrow,
        Math.floor(this.wide + 1e-6), PANEL_ROOM.underLeft, PANEL_ROOM.underRight) ?? undefined;
    const was = this.split;
    if (p === undefined ? was !== undefined : was === undefined || JSON.stringify(p) !== JSON.stringify(was)) {
      this.split = p;
    }
  }

  /** The room left and right of the docked keys, px. */
  splitLeft(): number {
    return this.split === undefined ? 0 : vp2px(this.split.boardX);
  }

  splitRight(): number {
    const p = this.split;
    return p === undefined ? 0 : vp2px(this.wide - p.boardX - p.boardWidth);
  }

  /** The swap button between the docked keys and their side: the keys and the side area change sides. */
  moveDock(): void {
    const p = this.split;
    if (p !== undefined) {
      Typing.putStyle(SPLIT_DOCK, p.boardX === 0 ? 'Right' : 'Left');
    }
  }

  /** ← or →: the one-handed keys to the other side. */
  moveOver(): void {
    Typing.putStyle(ONE_HANDED_SIDE, this.dock === 'left' ? 'Right' : 'Left');
    this.handFrom = this.handBounds();
    this.settleNow();
  }

  // the one-handed keyboard's left and width, px: the whole width two-handed
  private handBounds(): number[] {
    return [this.handLeft(), vp2px(this.wide) - this.handLeft() - this.handRight()];
  }

  // BoardMover's: moved to the other side or one-handed it slides from where it was; two-handed again it widens from
  // there. Not by a turn of the screen, nor before it is shown
  private moveHand(was: number[]): void {
    this.endTween();
    const now = this.handBounds();
    if (this.wide <= 0 || (was[0] === now[0] && was[1] === now[1])) {
      return;
    }
    if (this.dock === 'full') {
      const s = floatingShrink(was[0], was[1], now[0], now[1]);
      this.handPivot = s[1];
      this.handScale = s[0];
      this.tween((t: number) => this.handScale = s[0] + (1 - s[0]) * t, () => {});
    } else {
      const from = was[0] - now[0];
      this.handShift = from;
      this.tween((t: number) => this.handShift = from * (1 - t), () => {});
    }
  }

  settleNow(): void {
    if (this.panel !== undefined) {
      this.settle(this.panel).catch((e: Object) => hilog.error(DOMAIN, TAG, 'style: %{public}s', JSON.stringify(e)));
    }
  }

  /** The touch keyboard as the settings say for the screen's shape: docked, one-handed or floating. */
  async settle(panel: inputMethodEngine.Panel): Promise<void> {
    this.panel = panel;
    const shown = this.shown();
    const small = this.small !== undefined;
    const floating = shown === FLOATING || small;
    this.dock = shown !== ONE_HANDED || small ? 'full' : Typing.styleSettings().side() === 'Left' ? 'left' : 'right';
    this.settled = `${shown} ${small} ${this.landscape()} ${Typing.styleSettings().text(BOARD_STYLES)}`;
    const handFrom = this.handFrom;
    this.handFrom = [];
    if (handFrom.length > 0 && !floating) {
      this.moveHand(handFrom);
    }
    const flag = floating ? FLOATING : 'FIXED';
    if (flag !== this.flag) {
      panel.changeFlag(floating ? inputMethodEngine.PanelFlag.FLG_FLOATING : inputMethodEngine.PanelFlag.FLG_FIXED);
      this.flag = flag;
      this.size = [0, 0];
      PANEL_ROOM.float(floating);
    }
    this.floating = floating;
    const kept = Typing.styleSettings();
    this.handleTop = kept.handleTop;
    this.dockedHandle = !floating && kept.alwaysHandle;
    PANEL_ROOM.handle = this.dockedHandle ? Math.round(STRIP_DP * this.screen().densityPixels) : 0;
    if (!floating) {
      this.textScale = 1;
      this.resize = 1;
      this.left = 0;
      this.frameWidth = 0;
      this.frameHeight = 0;
    }
    // floating, the fit places it (refloat)
    await PANEL_ROOM.fit(panel);
  }

  // the band the floating keyboard moves in, its notice band under the status bar and it over the system's gesture bar:
  // its top and height in px
  private room(screen: display.Display): number[] {
    const top = Math.max(Math.round(STATUS_DP * screen.densityPixels), PANEL_ROOM.above);
    // the system row is the input method's own (hide and switch at its ends), as Android's under gestures: the mark goes over it
    return [top, floatingRoom(screen.height, top, PANEL_ROOM.system, this.markPx(screen), true)];
  }

  private markPx(screen: display.Display): number {
    return Math.round(DOCK_MARK_DP * screen.densityPixels);
  }

  private sizeOf(screen: display.Display, widthDp: number): FloatSize {
    const screenDp = Math.floor(screen.width / screen.densityPixels);
    const strip = Math.round(STRIP_DP * screen.densityPixels);
    return floatingSize(widthDp, screenDp, screenDp, PANEL_ROOM.dockedKeys, PANEL_ROOM.bar + strip, this.room(screen)[1]);
  }

  private heightOf(screen: display.Display, size: FloatSize): number {
    return PANEL_ROOM.bar + size.keysHeightPx + Math.round(STRIP_DP * screen.densityPixels);
  }

  /** Floating: its size and place as kept for the screen's shape. */
  place(): void {
    if (!this.floating || this.panel === undefined || this.dragFrom.length > 0 || this.resizing !== undefined || this.sliding >= 0) {
      return;
    }
    const screen = this.screen();
    if (this.small !== undefined) {
      this.placeSmall(this.small, screen);
      return;
    }
    const keys = this.floatKeys();
    const kept = Typing.styleSettings();
    const size = this.sizeOf(screen, kept.number(keys[0]));
    const w = Math.round(size.widthDp * screen.densityPixels);
    const h = this.heightOf(screen, size);
    const old = kept.oldSpot();
    const spot = floatingKeptSpot(kept.number(keys[1]), kept.number(keys[2]), { x: old[0], y: old[1] });
    const room = this.room(screen);
    const grabbed = this.grabbed;
    this.grabbed = [];
    // the grip under the finger, which drags on from there; the finger lower than it can go is taken up first
    const gripY = this.handleTop ? STRIP_PX(screen) / 2 : h - STRIP_PX(screen) / 2;
    const under = grabbed.length === 0 ? undefined : floatingUnderFinger(grabbed[0], grabbed[1] - room[0], w / 2, gripY, w, h, screen.width,
      room[1]);
    const at = floatingPlace(under ?? spot, w, h, screen.width, room[1]);
    if (under !== undefined) {
      Typing.putStyle(keys[1], under.x);
      Typing.putStyle(keys[2], under.y);
      if (this.grabHeld) {
        this.dragFrom = [grabbed[0], grabbed[1]];
        this.moving = true;
        const door = this.dragDoor ?? new FloatingDragDoor(DOCK_SLOP_DP * screen.densityPixels);
        this.dragDoor = door;
        door.start(grabbed[1] - (room[0] + at.y + gripY));
      }
    }
    this.textScale = size.textScale;
    this.resize = size.resize;
    const opening = this.opening;
    this.opening = [];
    if (opening.length === 0 || under !== undefined || !this.shrinkFrom(opening, w, h, at.x, room[0] + at.y)) {
      this.show(w, h, at.x, room[0] + at.y);
    }
    this.showGrowth();
  }

  private placeSmall(small: SmallBoard, screen: display.Display): void {
    this.textScale = 1;
    this.resize = 1;
    this.grabbed = [];
    this.opening = [];
    const size = small.sizeVp(this.screenVp()[0]).map((vp: number) => Math.round(vp * screen.densityPixels));
    const room = this.room(screen);
    const at = floatingPlace(small.spot(this.landscape(), size, [screen.width, room[1]], room[0], screen.densityPixels), size[0], size[1],
      screen.width, room[1]);
    this.show(size[0], size[1], at.x, room[0] + at.y);
  }

  /** Where [small] is. */
  smallSpot(): FloatSpot {
    const screen = this.screen();
    const room = this.room(screen);
    return floatingSpot(this.at[0], this.at[1] - room[0], this.size[0], this.size[1], screen.width, room[1]);
  }

  // the keyboard w by h at x, y. The panel is the screen's width, from the band over the keyboard to the docking zone's
  // mark under it: its frame's shadow and the mark are drawn there, and a move across is the page's alone
  private show(w: number, h: number, x: number, y: number): void {
    const panel = this.panel;
    if (panel === undefined) {
      return;
    }
    const turn = ++this.turn;
    const screen = this.screen();
    const resized = w !== this.size[0] || h !== this.size[1];
    this.size = [Math.round(w), Math.round(h)];
    this.at = [Math.round(x), Math.round(y)];
    const above = PANEL_ROOM.above;
    this.left = this.at[0];
    this.frameWidth = this.size[0];
    this.frameHeight = this.size[1];
    PANEL_ROOM.floated(this.at[0], this.size[0], this.size[1]);
    const under = Math.max(0, Math.min(this.markPx(screen), Math.floor(screen.height * MOST_HEIGHT) - above - this.size[1]));
    const sized = resized ? panel.resize(screen.width, this.size[1] + above + under) : Promise.resolve();
    sized.then(() => turn === this.turn ? panel.moveTo(0, this.at[1] - above) : undefined)
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'floating: %{public}s', JSON.stringify(e)));
  }

  /** One-handed (Android's InputView): the keys and bars at a side, as wide as split_keyboard says; or none. */
  handPlace(): HandPlace | undefined {
    return this.dock === 'full' || this.floating ? undefined :
      oneHandedPlace(this.dock === 'left' ? 'Left' : 'Right', Math.floor(this.wide + 1e-6)) ?? undefined;
  }

  /** The room left of the one-handed keyboard, px. */
  handLeft(): number {
    const p = this.handPlace();
    return p === undefined || p.left ? 0 : vp2px(this.wide - p.width);
  }

  handRight(): number {
    const p = this.handPlace();
    return p === undefined || !p.left ? 0 : vp2px(this.wide - p.width);
  }

  /** The theme read: its floating frame and strip. */
  themed(theme: SceneTheme, dark: boolean): void {
    const scenes = dark ? ['floating', 'dark'] : ['floating'];
    const bottom = theme.windowLook(scenes, false);
    const top = theme.windowLook(scenes, true);
    this.looks = bottom !== null && top !== null ? [bottom, top] : [];
  }

  /** The frame's look, and the strip's where it is now. */
  get look(): WindowLook | undefined {
    return this.looks.length === 2 ? this.looks[this.handleTop ? 1 : 0] : undefined;
  }

  /** The strip over the bar, floating or docked: none else. */
  stripAt(top: boolean): boolean {
    return this.small === undefined && (this.floating || this.dockedHandle) && this.handleTop === top;
  }

  /** The bar right under the code row in the keyboard: floating, that row is outside the frame; a docked strip on top is
   *  between the two. */
  barUnderRow(): boolean {
    return !this.floating && !this.stripAt(true);
  }

  /** Floating, lifted over the app by the theme's shadow (none where it says none), black where it gives no colour. */
  frameShadow(): ShadowOptions {
    const look = this.look;
    if (!this.floating || look === undefined || look.elevationDp <= 0) {
      return { radius: 0 };
    }
    const px = look.elevationDp * this.screen().densityPixels;
    return { radius: px * 2, offsetY: px / 2, color: argb(look.shadowColor ?? SHADOW) };
  }

  frameBorder(): BorderOptions {
    const look = this.look;
    if (!this.floating || look === undefined || look.borderDp <= 0) {
      return { width: 0 };
    }
    return { width: `${look.borderDp}vp`, color: argb(look.borderColor), radius: `${this.cornerVp()}vp` };
  }

  /** The frame's corner in vp: half its height where the theme says round, else the theme's scaled as the keys are. */
  cornerVp(): number {
    const look = this.look;
    if (look === undefined) {
      return 0;
    }
    return look.round ? Math.min(this.frameWidth, this.frameHeight) / 2 / this.screen().densityPixels : look.radiusDp * this.resize;
  }

  // the docked keyboard's bars and keys in px of the screen, as floating begins: it shrinks from there
  private opening: number[] = [];
  private sliding: number = -1;
  // the running tween's last step and done
  private ending: (() => void) | undefined = undefined;

  private dockedRect(): number[] {
    const screen = this.screen();
    const h = PANEL_ROOM.bar + PANEL_ROOM.dockedKeys + PANEL_ROOM.handle;
    return [0, screen.height - PANEL_ROOM.system - h, screen.width, h];
  }

  // one cut short ends where it was going (a hand mid-way, a docking not done), before the next sets its start: its end
  // would put back what that set. An end that starts another ends it too
  private endTween(): void {
    for (let i = 0; i < ENDS_MOST && this.ending !== undefined; i++) {
      const end = this.ending;
      this.ending = undefined;
      clearInterval(this.sliding);
      this.sliding = -1;
      end();
    }
  }

  // Motion.Long's 150 ms on the move curve, a frame at a time: the panel moves only by moveTo
  private tween(step: (t: number) => void, done: () => void): void {
    this.endTween();
    const start = Date.now();
    const curve = curves.cubicBezierCurve(0.4, 0, 0.2, 1);
    clearInterval(this.sliding);
    this.ending = () => {
      step(1);
      done();
    };
    this.sliding = setInterval(() => {
      const t = Math.min(1, (Date.now() - start) / MOTION_MS);
      step(curve.interpolate(t));
      if (t >= 1) {
        clearInterval(this.sliding);
        this.sliding = -1;
        this.ending = undefined;
        done();
      }
    }, FRAME_MS);
  }

  // false where it cannot (not shown yet): docked at once
  private slideDown(then: () => void): boolean {
    if (this.panel === undefined || this.size[0] <= 0 || this.sliding >= 0) {
      return false;
    }
    const screen = this.screen();
    const room = this.room(screen);
    const to = floatingPlace({ x: 0.5, y: 1 }, this.size[0], this.size[1], screen.width, room[1]);
    const from = [this.at[0], this.at[1]];
    // its bottom on the system bar, where the docked keyboard's is
    const end = [to.x, screen.height - PANEL_ROOM.system - this.size[1]];
    this.tween((t: number) => this.show(this.size[0], this.size[1], from[0] + (end[0] - from[0]) * t, from[1] + (end[1] - from[1]) * t),
      then);
    return true;
  }

  // placed: from the docked keyboard's bounds to its own, scaled about the pivot that keeps the two lined up, in a panel
  // tall enough for both (none where that is over the panel's most)
  private shrinkFrom(docked: number[], w: number, h: number, x: number, y: number): boolean {
    const screen = this.screen();
    const above = PANEL_ROOM.above;
    const top = Math.min(docked[1], y);
    const bottom = Math.max(docked[1] + docked[3], y + h);
    const panel = this.panel;
    if (panel === undefined || bottom - top + above > Math.floor(screen.height * MOST_HEIGHT)) {
      return false;
    }
    this.endTween();
    const sx = floatingShrink(docked[0], docked[2], x, w);
    const sy = floatingShrink(docked[1], docked[3], y, h);
    this.size = [Math.round(w), Math.round(h)];
    this.at = [Math.round(x), Math.round(y)];
    this.left = this.at[0];
    this.frameTop = this.at[1] - top;
    this.frameWidth = this.size[0];
    this.frameHeight = this.size[1];
    this.pivot = [sx[1], sy[1]];
    this.scaled = [sx[0], sy[0]];
    PANEL_ROOM.floated(this.at[0], this.size[0], this.size[1]);
    const turn = ++this.turn;
    panel.resize(screen.width, bottom - top + above)
      .then(() => turn === this.turn ? panel.moveTo(0, top - above) : undefined)
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'floating: %{public}s', JSON.stringify(e)));
    const from = [sx[0], sy[0]];
    this.tween((t: number) => this.scaled = [from[0] + (1 - from[0]) * t, from[1] + (1 - from[1]) * t], () => {
      this.frameTop = 0;
      this.size = [0, 0];
      this.show(w, h, x, y);
    });
    return true;
  }

  // the docked grip's finger is still down: the drag goes on with it
  private grabHeld: boolean = false;

  /** The docked strip's grip held: floating under the finger at x, y (vp of the screen); [held] the finger still down. */
  detach(x: number, y: number, held: boolean): void {
    if (this.floating) {
      return;
    }
    KeyFeedback.buzz(true);
    this.grabbed = [vp2px(x), vp2px(y)];
    this.grabHeld = held;
    this.toggle(FLOATING);
  }

  /** A finger down on the strip, at x, y in vp of the screen. */
  dragStart(x: number, y: number): void {
    if (this.floating && this.resizing === undefined && this.dragFrom.length === 0) {
      this.dragFrom = [vp2px(x), vp2px(y)];
      this.moving = true;
      const door = this.dragDoor ?? new FloatingDragDoor(DOCK_SLOP_DP * this.screen().densityPixels);
      this.dragDoor = door;
      door.start(0);
    }
  }

  dragTo(x: number, y: number): void {
    const door = this.dragDoor;
    if (this.dragFrom.length === 0 || door === undefined) {
      return;
    }
    const screen = this.screen();
    const room = this.room(screen);
    const dx = vp2px(x) - this.dragFrom[0];
    const dy = vp2px(y) - this.dragFrom[1];
    this.dragFrom = [vp2px(x), vp2px(y)];
    const step: DragStep = door.moved(this.at[0] + dx, this.at[1] - room[0], dy, this.size[0], this.size[1], screen.width, room[1], !this.handleTop);
    this.growsDown = step.growsDown;
    if (this.small === undefined && step.inZone !== this.inZone) {
      this.inZone = step.inZone;
      if (step.inZone) {
        KeyFeedback.tick();
      }
    }
    this.show(this.size[0], this.size[1], step.left, room[0] + step.top);
  }

  /**
   * Let go: [lifted] in the docking zone, docked, the place kept the one it had before; else that place kept. A drag
   * the system took, or a second finger, never docks: the zone is just over the gesture bar.
   */
  dragEnd(lifted: boolean): void {
    // let go before the panel floats: place() is not to go on with a drag nothing ends
    this.grabHeld = false;
    if (this.dragFrom.length === 0) {
      return;
    }
    this.dragFrom = [];
    this.moving = false;
    const docks = lifted && this.inZone;
    this.inZone = false;
    if (docks) {
      this.toggle(FLOATING);
    } else {
      this.keepSpot();
    }
  }

  private keepSpot(): void {
    if (this.small !== undefined) {
      this.small.keep(this.landscape(), this.smallSpot());
      // back out of the zone it does not dock in
      this.place();
      return;
    }
    const screen = this.screen();
    const room = this.room(screen);
    const spot: FloatSpot = floatingSpot(this.at[0], this.at[1] - room[0], this.size[0], this.size[1], screen.width, room[1]);
    const keys = this.floatKeys();
    Typing.putStyle(keys[1], spot.x);
    Typing.putStyle(keys[2], spot.y);
  }

  /** A finger down on the strip's left button: a resize, its right corner staying. */
  resizeStart(x: number, y: number): void {
    if (!this.floating || this.dragFrom.length > 0 || this.size[0] <= 0) {
      return;
    }
    const screen = this.screen();
    const size = this.sizeOf(screen, Typing.styleSettings().number(this.floatKeys()[0]));
    const room = this.room(screen);
    const w = this.size[0];
    const h = this.size[1];
    const down = floatingGrowsDown(!this.handleTop, this.at[1], this.at[1] + h, room[0], room[0] + room[1]);
    const along = down ? room[0] + room[1] - this.at[1] : this.at[1] + h - room[0];
    this.stay = [this.at[0] + w, down ? this.at[1] : this.at[1] + h, h - size.keysHeightPx, down ? 1 : 0, vp2px(x), vp2px(y)];
    this.resizing = new FloatingResize(size.widthDp, screen.densityPixels, w, h, size.keysHeightPx, down, this.stay[0], along,
      size.minDp, size.maxDp);
    this.resizedDp = size.widthDp;
    this.limit = this.resizing.limit(size.widthDp);
    this.moving = true;
  }

  resizeTo(x: number, y: number): void {
    const r = this.resizing;
    if (r !== undefined) {
      this.resizeToDp(r, r.widthDp(vp2px(x) - this.stay[4], vp2px(y) - this.stay[5]));
    }
  }

  // reaching its least or most buzzes once
  private resizeToDp(r: FloatingResize, dp: number): void {
    const limit = r.limit(dp);
    if (limit !== this.limit && limit !== '') {
      KeyFeedback.tick();
    }
    this.limit = limit;
    if (dp === this.resizedDp) {
      return;
    }
    this.resizedDp = dp;
    const screen = this.screen();
    const size = this.sizeOf(screen, dp);
    const w = Math.round(size.widthDp * screen.densityPixels);
    const h = this.stay[2] + size.keysHeightPx;
    this.textScale = size.textScale;
    this.resize = size.resize;
    this.show(w, h, this.stay[0] - w, this.stay[3] === 1 ? this.stay[1] : this.stay[1] - h);
  }

  resizeEnd(): void {
    if (this.resizing === undefined) {
      return;
    }
    this.resizing = undefined;
    this.moving = false;
    Typing.putStyle(this.floatKeys()[0], this.resizedDp);
    this.keepSpot();
    this.showGrowth();
  }

  /** The screen reader's 放大 or 缩小 (no finger): a tenth at once; at the end it says so. */
  resizeStep(bigger: boolean): void {
    this.resizeStart(0, 0);
    const r = this.resizing;
    if (r === undefined) {
      return;
    }
    const dp = r.step(this.resizedDp, bigger);
    const changed = dp !== this.resizedDp;
    this.resizeToDp(r, dp);
    this.resizeEnd();
    if (r.limit(dp) !== '') {
      if (!changed) {
        KeyFeedback.tick();
      }
      TouchGuide.announce(bigger ? '已是最大' : '已是最小');
    }
  }

  // not while one is under way: the way it grows is set as it begins
  private showGrowth(): void {
    if (this.resizing !== undefined || !this.floating) {
      return;
    }
    const room = this.room(this.screen());
    this.growsDown = floatingGrowsDown(!this.handleTop, this.at[1], this.at[1] + this.size[1], room[0], room[0] + room[1]);
  }
}

function STRIP_PX(screen: display.Display): number {
  return Math.round(STRIP_DP * screen.densityPixels);
}

function argb(c: number): string {
  return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255})`;
}

function vp2px(vp: number): number {
  return vp * display.getDefaultDisplaySync().densityPixels;
}

export const STYLE: KeyboardStyle = new KeyboardStyle();
