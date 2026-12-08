// The keyboard: the bar (letters typed, candidates, the pages before and after) over the Rust engine's scene of the
// 26-key, symbol or number layout in the built-in theme, drawn on a canvas. A tap goes to the key whose box it lands in, and on to Typing.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { util } from '@kit.ArkTS';
import { systemDateTime } from '@kit.BasicServicesKit';
import { fileIo } from '@kit.CoreFileKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { KeyList, SceneBarBase, SceneLayout, SceneMeasurer, SceneSize, SceneTheme, scenePopup, scenePopupKeys,
  scenePreview, nineKey, syllableKey } from 'libyoumo_ohos.so';
import { KeyFeedback } from './KeyFeedback';
import { CANCELLED, PopupFocus, PopupGrid, bubbles, placesOf } from './KeyPopups';
import { Box, Built, KeyNode, Lacking, PictureOp, PopupAnswer, Scene, askPopup, buildScene } from './scene/SceneBytes';
import { FAMILY, IconData, ScenePainter, css, font, measured } from './scene/ScenePainter';
import { ThemeFiles } from './scene/ThemeFiles';
import { nineSend, returnFace, separating, shownBoard } from './KeyRules';
import { RECENT, RECENT_CATEGORY, SYMBOLS, SymbolCategory, SymbolPanel, SymbolStore, prefsOf } from './Symbols';
import { Fingers, KeyRepeat, SystemTimers } from './Touches';
import { LayoutEntry } from '../common/Layouts';
import { Shown, Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// in the HAP's rawfile, put there by tools/build-hap.sh from keyboard-scene and the theme maker's icons
// the boards `layout:` names, as Android's KeyboardWindow
const LAYOUTS: Map<string, string> = new Map([
  ['Text', 'scene/qwerty.xml'], ['Symbol', 'scene/symbols.xml'], ['Number', 'scene/number.xml'], ['Nine', 'scene/nine.xml']
]);
// ScrollDefaults' nine side list, the idle nine keys' marks (typed through the engine, which maps them)
const NINE_SIDE: string[] = [',', '.', '?', '!', '…', '、', ':', '~', '@'];
const NINE_SIDE_SHOW = 4;
// TextKeyboard's ADDRESS_NAMES
const ADDRESS_ROLES = ['slash', 'at', 'dot', 'domain', 'semicolon', 'star'];
const ICONS = 'scene/youmo-engine-icons.json';
// the expanded candidates' side keys (page up and down, Backspace, Return), as Android's ExpandedCandidateLayout
const SIDE = 'scene/expanded-side.xml';
const SIDE_SHARE = 0.15;
// KeyState::ALL's index of Disabled: a faded key takes no touch
const DISABLED = 4;
// GridExpandedCandidateWindow: 6 spans a row upright, a word of three letters or one Chinese character a span,
// fetched so many at a time as the grid scrolls on
const GRID_SPANS = 6;
const GRID_EM_A_SPAN = 1.5;
const GRID_TEXT = 20;
const GRID_BATCH = 60;
const THEME_DIR = 'theme';
// Backspace held: the first repeat after this, then one every REPEAT_MS
const REPEAT_AFTER_MS = 400;
const REPEAT_MS = 60;
// Android's ViewConfiguration.getDoubleTapTimeout(), Shift's double tap to lock
const DOUBLE_TAP_MS = 300;
// the number board's keypad keys type themselves (KP_ keys never pick a candidate)
const KEYPAD: Map<string, string> = new Map([['KP_Decimal', '.'], ['KP_Equal', '=']]);
// the symbol panel's grid, as Android's PickerGridView.Density.Panel: 4 by 3 a screen, a longer symbol smaller
const SYMBOL_COLUMNS = 4;
const SYMBOL_ROWS = 3;
const SYMBOL_SIZE = 24;
const SYMBOL_LONG = 0.6;
// ScenePanels.picker's default: the categories' text the keys' faded, the one shown opaque on the keyboard's colour
const SIDE_FADE = 153;
// ScrollDefaults' built-in lists of a `scroll` slot, top to bottom: the number pad's, and those a user's layout may name
const NUMBER_SIDE: string[] = ['+', '-', '*', '/', '%', ',', ':', '(', ')', '#'];
const SCROLL_LISTS: Map<string, string[]> = new Map([
  ['number', NUMBER_SIDE], ['phone', NUMBER_SIDE], ['datetime', NUMBER_SIDE], ['nine', NINE_SIDE],
  ['nine-english', [',', '.', '?', '!', '\'', '-', ':', ';', '@']],
  ['url', ['/', '.', '.com', ':', '-', '_', '?', '=', '&', '#', '.cn', '.net', '.org']],
  ['email', ['@', '.', '.com', '-', '_', '+', '.cn', '.net', '.org']]
]);
// Android's ScrollColumn.ITEM_TEXT_DP
const SCROLL_TEXT = 16;
// Android's keyboard_long_press_delay default and BaseKeyboard's inputSwipeThreshold
const LONG_PRESS_MS = 300;
const SWIPE_DP = 36;
// youmo-scene's popups.rs: a long press's keys' least width and height, and how far above the key they float
const POPUP_KEY_MIN_WIDTH_DP = 34;
const POPUP_KEY_HEIGHT_DP = 40;
const POPUP_LIFT_DP = 6;
// SceneWindow.scenes as the board's env has them (none: no landscape, floating or one-handed window here yet), so the
// bar's styles match the board's; dark comes with the theme
const WINDOW_SCENES: string[] = [];

@Entry
@ComponentV2
struct KeyboardPage {
  @Local shown: Shown = Typing.shown;
  private candidates: Scroller = new Scroller();
  private readonly repeat: KeyRepeat = new KeyRepeat(new SystemTimers(), REPEAT_AFTER_MS, REPEAT_MS);
  // the side's own: a finger on one canvas neither stops nor is stopped by the other's
  private readonly sideRepeat: KeyRepeat = new KeyRepeat(new SystemTimers(), REPEAT_AFTER_MS, REPEAT_MS);
  // the keys' fingers and the expanded side's
  private readonly fingers: Fingers = new Fingers();
  private readonly sideFingers: Fingers = new Fingers();

  // a new page starts at its first candidate, not where the last one was scrolled to; the grid shows the new list,
  // and goes with the last candidate (GridExpandedCandidateWindow.onPreeditEmptyStateUpdate)
  @Monitor('shown.candidates')
  candidatesChanged(): void {
    this.candidates.scrollTo({ xOffset: 0, yOffset: 0 });
    if (this.expanded) {
      if (this.shown.candidates.length === 0) {
        this.expanded = false;
      } else {
        this.openGrid();
      }
    }
  }

  @Local expanded: boolean = false;

  // the side's canvas goes with the grid, and a finger held on it is never seen lifted
  @Monitor('expanded')
  expandedChanged(): void {
    if (!this.expanded) {
      this.sideRepeat.stop();
      this.sideFingers.cancel();
      this.sidePressed = undefined;
    }
  }
  @Local gridRows: GridRow[] = [];
  @Local barRowVp: number = 0;
  private gridItems: string[] = [];
  private gridFrom: number = 0;
  private gridDone: boolean = false;
  private readonly grid: ListScroller = new ListScroller();
  private sideLayout: SceneLayout | undefined = undefined;
  private readonly sideCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private sidePainter: ScenePainter | undefined = undefined;
  private sideScene: Scene | undefined = undefined;
  private sidePressed: KeyNode | undefined = undefined;
  private sidePxWidth: number = 0;
  private sidePxHeight: number = 0;
  private gridAtTop: boolean = true;
  private gridAtEnd: boolean = false;

  private toggleGrid(): void {
    this.expanded = !this.expanded;
    if (this.expanded) {
      this.openGrid();
    }
  }

  // the grid goes on from the bar's candidates, as Android's from those its bar shows
  private openGrid(): void {
    this.gridFrom = this.shown.hasPreviousPage ? 0 : this.shown.candidates.length;
    this.gridItems = [];
    this.gridDone = false;
    this.gridAtTop = true;
    this.gridAtEnd = false;
    this.moreGrid();
    this.grid.scrollToIndex(0);
    this.buildSide();
  }

  private moreGrid(): void {
    if (this.gridDone) {
      return;
    }
    const more = Typing.candidatesFrom(this.gridFrom + this.gridItems.length, GRID_BATCH);
    this.gridDone = more.length < GRID_BATCH;
    this.gridItems = this.gridItems.concat(more);
    this.gridRows = this.rowsOf(this.gridItems);
  }

  // SpanHelper: each word its spans by its width, one that leaves too little for the next stretched to the row's end
  private rowsOf(items: string[]): GridRow[] {
    const c = this.ctx;
    const px = this.getUIContext().vp2px(GRID_TEXT);
    c.font = font(400, px, FAMILY);
    c.letterSpacing = '0px';
    const spans = items.map((t) => Math.min(Math.max(1, Math.ceil(c.measureText(t).width / px / GRID_EM_A_SPAN)), GRID_SPANS));
    const rows: GridRow[] = [];
    let row = new GridRow();
    let used = 0;
    for (let i = 0; i < items.length; i++) {
      let size = spans[i];
      if (i + 1 < items.length && used + size + spans[i + 1] > GRID_SPANS) {
        size = GRID_SPANS - used;
      }
      row.cells.push(new GridCell(this.gridFrom + i, items[i], size));
      used += size;
      if (used >= GRID_SPANS) {
        rows.push(row);
        row = new GridRow();
        used = 0;
      }
    }
    if (row.cells.length > 0) {
      rows.push(row);
    }
    return rows;
  }

  // ExpandedCandidateLayout.Keyboard: its page keys faded where the grid goes no further that way
  private buildSide(): void {
    const theme = this.theme;
    const layout = this.sideLayout;
    if (!this.expanded || theme === undefined || layout === undefined || this.sidePxWidth <= 0 || this.sidePxHeight <= 0) {
      return;
    }
    const env = new Env(this.sidePxWidth, this.sidePxHeight, this.getUIContext().vp2px(1), this.shown.dark, 'none',
      '', false, undefined);
    if (this.gridAtTop) {
      env.states['page-up'] = ['disabled'];
    }
    if (this.gridAtEnd) {
      env.states['page-down'] = ['disabled'];
    }
    try {
      const built = buildScene(theme, layout, JSON.stringify(env), this.measurer, (t: Lacking) => this.measure(t));
      built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'side refused: %{public}d %{public}s', p.line, p.message));
      this.sideScene = built.scene;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'side: %{public}s', (e as Error).message);
    }
    this.drawSide();
  }

  private drawSide(): void {
    const scene = this.sideScene;
    const painter = this.sidePainter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    painter.width = this.sidePxWidth;
    painter.height = this.sidePxHeight;
    this.sideCtx.clearRect(0, 0, this.sidePxWidth, this.sidePxHeight);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(k === this.sidePressed));
    }
  }

  private sideTouched(event: TouchEvent): void {
    const t = event.changedTouches.length > 0 ? event.changedTouches[0] : event.touches[0];
    if (t === undefined) {
      return;
    }
    const x = this.getUIContext().vp2px(t.x);
    const y = this.getUIContext().vp2px(t.y);
    if (event.type === TouchType.Down) {
      if (this.sideFingers.down(t.id)) {
        this.sideLetGo(false);
      }
      const key = this.sideScene?.keys.find((k) => k.hit.bounds.left <= x && x < k.hit.bounds.right &&
        k.hit.bounds.top <= y && y < k.hit.bounds.bottom && !k.states.includes(DISABLED));
      this.sidePressed = key;
      this.drawSide();
      if (key !== undefined) {
        KeyFeedback.press();
      }
      if (key?.role === 'backspace') {
        this.sideRepeat.start(() => Typing.key('backspace'), this.inThisField());
      }
    } else if (event.type === TouchType.Up && this.sideFingers.up(t.id)) {
      this.sideLetGo(false);
    } else if (event.type === TouchType.Cancel && this.sideFingers.cancel()) {
      this.sideLetGo(true);
    }
  }

  private sideLetGo(cancelled: boolean): void {
    this.sideRepeat.stop();
    const key = this.sidePressed;
    this.sidePressed = undefined;
    this.drawSide();
    if (key === undefined || cancelled) {
      return;
    }
    if (key.id === 'page-up' || key.id === 'page-down') {
      this.grid.scrollPage({ next: key.id === 'page-down', animation: true });
    } else if (key.role === 'enter') {
      Typing.key('enter');
    }
  }

  // the page keys follow where the grid is
  private gridScrolled(): void {
    const top = this.grid.currentOffset().yOffset <= 0;
    const end = this.grid.isAtEnd() && this.gridDone;
    if (top !== this.gridAtTop || end !== this.gridAtEnd) {
      this.gridAtTop = top;
      this.gridAtEnd = end;
      this.buildSide();
    }
  }

  @Builder
  expandedGrid() {
    Row() {
      List({ scroller: this.grid }) {
        ForEach(this.gridRows, (row: GridRow) => {
          ListItem() {
            Row() {
              ForEach(row.cells, (cell: GridCell) => {
                Text(cell.text)
                  .fontSize(GRID_TEXT)
                  .fontColor(this.color('candidateText'))
                  .textAlign(TextAlign.Center)
                  .maxLines(1)
                  .textOverflow({ overflow: TextOverflow.Ellipsis })
                  .height('100%')
                  .layoutWeight(cell.span)
                  .border({ width: { right: 0.5, bottom: 0.5 }, color: this.color('divider') })
                  .stateStyles({
                    pressed: { .backgroundColor(this.color('keyPressHighlight')) },
                    normal: { .backgroundColor(Color.Transparent) }
                  })
                  .onClick(() => Typing.pickAt(cell.index))
              }, (cell: GridCell) => `${cell.index}:${cell.text}`)
            }
            .width('100%')
            .height(this.barRowVp)
          }
        }, (row: GridRow) => row.cells.map((c) => `${c.index}:${c.text}`).join('|'))
      }
      .layoutWeight(1)
      .height('100%')
      .scrollBar(BarState.Off)
      .edgeEffect(EdgeEffect.None)
      .onReachEnd(() => this.moreGrid())
      .onDidScroll(() => this.gridScrolled())
      Canvas(this.sideCtx)
        .width(`${SIDE_SHARE * 100}%`)
        .height('100%')
        .onReady(() => this.buildSide())
        .onAreaChange((_old: Area, now: Area) => {
          this.sidePxWidth = Math.round(this.getUIContext().vp2px(now.width as number));
          this.sidePxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
          this.buildSide();
        })
        .onTouch((event: TouchEvent) => this.sideTouched(event))
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('bar'))
  }

  aboutToDisappear(): void {
    this.repeat.stop();
    this.sideRepeat.stop();
    this.stopLongPress();
  }

  // a repeat goes on while the field it began in does
  private inThisField(): () => boolean {
    const starts = this.shown.fieldStarts;
    const stops = this.shown.fieldStops;
    return () => this.shown.fieldStarts === starts && this.shown.fieldStops === stops;
  }

  // what a finger held is let go of, unacted: the field under it ended or changed
  private letGoAll(): void {
    this.repeat.stop();
    this.sideRepeat.stop();
    this.stopLongPress();
    this.closePopup();
    this.fingers.cancel();
    this.sideFingers.cancel();
    this.pressed = undefined;
    this.sidePressed = undefined;
    this.expanded = false;
    this.draw();
  }

  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private ready: boolean = false;
  // under the bar: the keyboard's ground and the bar's own, as Android's board and SceneBar.background
  private readonly barCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private barPxHeight: number = 0;
  private barBase: SceneBarBase | null = null;
  private pxWidth: number = 0;
  private pxHeight: number = 0;
  private themeText: string = '';
  // the built-in theme themeText is, rawfile/scene/<name>.xml
  private themeName: string = '';
  private themeFiles: string | undefined = undefined;
  private theme: SceneTheme | undefined = undefined;
  private readonly layouts: Map<string, SceneLayout> = new Map();
  // the user's, by the file read
  private readonly userLayouts: Map<LayoutEntry, SceneLayout> = new Map();
  // those the engine would not build: the app's is drawn
  private readonly refused: Set<LayoutEntry> = new Set();
  private board: string = 'Text';
  // the nine keys' side column in vp, its face the scene's
  @Local nineSlot: Box | undefined = undefined;
  // TextKeyboard's CapsState, as the env's shift
  private shift: string = 'none';
  // the keys' marks as typed now (BaseKeyboard.keysPunctuation): what labels, bubbles and long presses show
  private punctuation: Record<string, string> = {};
  private english: boolean = false;
  private lastShift: number = 0;
  // the sizes told stay known to it: a later build measures only new texts
  private readonly measurer: SceneMeasurer = new SceneMeasurer();
  private painter: ScenePainter | undefined = undefined;
  private themeAssets: ThemeFiles | undefined = undefined;
  private scene: Scene | undefined = undefined;
  private loggedKeys: string = '';
  private pressed: KeyNode | undefined = undefined;
  // over the bar and the keys: the pressed key's bubble or its long press's keys, drawn by their own painter
  private readonly popCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private popPainter: ScenePainter | undefined = undefined;
  private envJson: string = '';
  // the board's named keys' lists, by name, as Shift has the letters
  private lists: Map<string, KeyList> = new Map();
  private longPress: number = -1;
  private downY: number = 0;
  private swiped: boolean = false;
  private popup: OpenPopup | undefined = undefined;
  // the symbol panel's two slots in vp, where the scene left them empty to be drawn here; undefined on another board
  @Local categoriesSlot: Box | undefined = undefined;
  @Local gridSlot: Box | undefined = undefined;
  // a `scroll` slot's list in vp (the number pad's side column), its face the scene's
  @Local scrollSlot: Box | undefined = undefined;
  @Local scrollItems: string[] = [];
  @Local scrollShow: number = 1;
  // the side's categories, the recently used first (SymbolPanel.RECENT); the one shown and its symbols, the recently
  // used as they were when it was shown, so a pick does not move them under the finger
  private readonly categories: SymbolCategory[] = [RECENT_CATEGORY, ...SYMBOLS];
  @Local category: number = 0;
  @Local shownSymbols: string[] = [];
  @Local recentEmpty: boolean = true;
  private symbolPanel: SymbolPanel | undefined = undefined;
  private symbolStore: SymbolStore | undefined = undefined;
  @Local colors: Record<string, number> = {};
  // SymbolPanel.returnsAfterPick: one symbol is what is wanted most often, unless locked
  private locked: boolean = false;
  private readonly symbols: ListScroller = new ListScroller();

  aboutToAppear(): void {
    const res = Typing.resourcesOf();
    if (res === undefined) {
      hilog.error(DOMAIN, TAG, 'scene: no resources');
      return;
    }
    // all from the HAP, so before the first unlock too; what is in el2 (a theme copied out, the symbols' store)
    // comes after, apart, or later
    try {
      const raw = JSON.parse(textOf(res, ICONS)) as Record<string, IconData>;
      const icons = new Map<string, IconData>();
      Object.keys(raw).forEach((k: string) => icons.set(k, raw[k]));
      this.painter = new ScenePainter(this.ctx, icons, this.getUIContext().vp2px(1));
      this.popPainter = new ScenePainter(this.popCtx, icons, this.getUIContext().vp2px(1));
      this.sidePainter = new ScenePainter(this.sideCtx, icons, this.getUIContext().vp2px(1));
      const fragments: Record<string, string> = {};
      LAYOUTS.forEach((path: string, name: string) => this.layouts.set(name, new SceneLayout(textOf(res, path), fragments)));
      this.sideLayout = new SceneLayout(textOf(res, SIDE), fragments);
      this.board = this.shown.numberField ? 'Number' : 'Text';
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s %{public}s', (e as Error).message, (e as Error).stack);
    }
    try {
      this.themeFiles = themeIn(res);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'theme files: %{public}s', (e as Error).message);
    }
    try {
      if (this.themeFiles !== undefined) {
        try {
          this.themeText = fileIo.readTextSync(`${this.themeFiles}/theme.xml`);
        } catch (e) {
          hilog.error(DOMAIN, TAG, 'theme files: %{public}s', (e as Error).message);
          this.themeFiles = undefined;
        }
      }
      if (this.themeFiles === undefined) {
        this.themeName = this.shown.theme;
        this.themeText = textOf(res, `scene/${this.themeName}.xml`);
      }
      this.theme = this.themeFor(this.shown.dark);
      this.colors = this.theme.colors();
      this.barBase = this.theme.barBase(WINDOW_SCENES);
      if (this.themeFiles !== undefined && this.painter !== undefined && this.popPainter !== undefined &&
        this.sidePainter !== undefined) {
        const fonts = this.getUIContext().getFont();
        this.themeAssets = new ThemeFiles(this.theme.fonts(), this.theme.icons(), (family: string, file: string) => {
          fonts.registerFont({ familyName: family, familySrc: `file://${file}` });
        });
        this.themeAssets.show(this.theme.picture());
        this.painter.assets = this.themeAssets;
        this.popPainter.assets = this.themeAssets;
        this.sidePainter.assets = this.themeAssets;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s %{public}s', (e as Error).message, (e as Error).stack);
    }
  }

  private themeFor(dark: boolean): SceneTheme {
    const none: Record<string, number> = {};
    return new SceneTheme(this.themeText, dark, none, none, this.themeFiles);
  }

  // the theme's colours are picked for light or dark when it is read; a theme in the HAP stands for the settings' one
  @Monitor('shown.theme', 'shown.dark')
  themeChanged(): void {
    const res = Typing.resourcesOf();
    if (this.theme === undefined || res === undefined) {
      return;
    }
    try {
      if (this.themeFiles === undefined && this.shown.theme !== this.themeName) {
        this.themeText = textOf(res, `scene/${this.shown.theme}.xml`);
        this.themeName = this.shown.theme;
      }
      this.theme = this.themeFor(this.shown.dark);
      this.colors = this.theme.colors();
      this.barBase = this.theme.barBase(WINDOW_SCENES);
      this.themeAssets?.show(this.theme.picture());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s', (e as Error).message);
      return;
    }
    this.rebuild();
    this.buildSide();
  }

  private measure(t: Lacking): SceneSize {
    return measured(this.ctx, t, this.painter?.assets.family(t.font) ?? FAMILY);
  }

  // the user's layout drawn for the board shown
  private userLayout(): LayoutEntry | undefined {
    const own = Typing.layouts.drawn(this.shownBoard(), this.english || this.shown.plain);
    if (own === undefined || this.refused.has(own)) {
      return undefined;
    }
    if (!this.userLayouts.has(own)) {
      this.userLayouts.set(own, SceneLayout.user(own.text));
    }
    return own;
  }

  private refuse(own: LayoutEntry | undefined): void {
    if (own !== undefined) {
      this.refused.add(own);
      this.rebuild();
    }
  }

  @Monitor('shown.layouts')
  layoutsChanged(): void {
    this.userLayouts.clear();
    this.refused.clear();
    this.closePopup();
    this.rebuild();
  }

  // the canvas in px, as Android's: the scene's sizes and the theme's dp are the engine's to work out from density
  private rebuild(): void {
    const theme = this.theme;
    const own = this.userLayout();
    const layout = own === undefined ? this.layouts.get(this.shownBoard()) : this.userLayouts.get(own);
    if (!this.ready || this.pxWidth <= 0 || this.pxHeight <= 0 || theme === undefined || layout === undefined) {
      return;
    }
    const caps = this.shift !== 'none';
    this.lists = new Map();
    layout.keyLists(caps).forEach((l: KeyList) => this.lists.set(l.name, l));
    const punctuation = Typing.punctuation();
    this.punctuation = punctuation;
    const marks = layout.marks(punctuation);
    const envOf = new Env(this.pxWidth, this.pxHeight, this.getUIContext().vp2px(1), this.shown.dark, this.shift,
      this.english ? '英文' : '拼音', this.locked, marks === null ? undefined : JSON.parse(marks) as Object);
    envOf.texts.shows(punctuation);
    envOf.input.ime = this.english ? 'english' : 'pinyin';
    const composing = separating(this.english, this.shown.preedit);
    envOf.input.composing = composing;
    envOf.input.field = this.shown.field;
    envOf.input.pad = this.shownBoard() === 'Number' ? 'full' : undefined;
    const face = returnFace(this.shown.action, composing);
    envOf.texts.returnIcon = face.icon;
    envOf.texts.returnLabel = face.label;
    const env = JSON.stringify(envOf);
    this.envJson = env;
    const started = nowMs();
    let built: Built;
    try {
      built = buildScene(theme, layout, env, this.measurer, (t: Lacking) => this.measure(t));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s %{public}s', (e as Error).message, (e as Error).stack);
      this.refuse(own);
      return;
    }
    if (built.scene === undefined) {
      built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'scene refused: %{public}d %{public}s', p.line, p.message));
      this.refuse(own);
      return;
    }
    this.scene = built.scene;
    // a debug build's alone: a release says nothing in the system log of when a layout (a password's, numbers) shows
    if (BuildProfile.DEBUG) {
      this.logKeys(built.scene);
    }
    // only once built: a scene that failed leaves the old one, and the next preedit change must try again
    this.builtComposing = composing;
    const vp = (b: Box): Box => {
      const ui = this.getUIContext();
      return new Box(ui.px2vp(b.left), ui.px2vp(b.top), ui.px2vp(b.right), ui.px2vp(b.bottom));
    };
    const slot = (kind: string): Box | undefined => {
      const s = built.scene?.slots.find((s) => s.kind === kind);
      return s === undefined ? undefined : vp(s.bounds);
    };
    this.categoriesSlot = slot('symbol-categories');
    this.nineSlot = slot('nine-side');
    this.gridSlot = slot('symbol-grid');
    const scroll = built.scene.slots.find((s) => s.kind === 'scroll' && SCROLL_LISTS.has(s.list ?? ''));
    this.scrollSlot = scroll === undefined ? undefined : vp(scroll.bounds);
    this.scrollItems = scroll === undefined ? [] : SCROLL_LISTS.get(scroll.list ?? '') ?? [];
    this.scrollShow = Math.max(1, scroll?.show ?? 1);
    const builtAt = nowMs();
    this.draw();
    this.drawBar();
    hilog.info(DOMAIN, TAG, 'scene: %{public}d keys built in %{public}s ms, drawn in %{public}s ms',
      built.scene.keys.length, (builtAt - started).toFixed(2), (nowMs() - builtAt).toFixed(2));
  }

  private draw(): void {
    const scene = this.scene;
    const painter = this.painter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    const started = nowMs();
    painter.width = this.pxWidth;
    painter.height = this.pxHeight;
    painter.pictureTop = this.barPxHeight;
    painter.pictureHeight = this.barPxHeight + this.pxHeight;
    this.ctx.clearRect(0, 0, this.pxWidth, this.pxHeight);
    painter.drawAll(scene.base);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(k === this.pressed));
    }
    for (const s of scene.slots) {
      painter.drawAll(s.ops);
    }
    // the canvas's commands recorded, not yet rasterised: that is the render thread's
    hilog.debug(DOMAIN, TAG, 'scene: drawn in %{public}s ms', (nowMs() - started).toFixed(2));
  }

  // Android's bar over its board: the keyboard's picture where the scene fills the keyboard with it (else the
  // background colour), then the bar's own ground over that, if any
  private drawBar(): void {
    const c = this.barCtx;
    const w = this.pxWidth;
    const h = this.barPxHeight;
    if (w <= 0 || h <= 0) {
      return;
    }
    c.clearRect(0, 0, w, h);
    c.fillStyle = css(this.colors['background'] ?? 0);
    c.fillRect(0, 0, w, h);
    const board = this.scene?.base.find((op) => op instanceof PictureOp) as PictureOp | undefined;
    if (board !== undefined) {
      this.drawPicture(board.blurDp, board.brightness, board.over);
    }
    const b = this.barBase;
    if (b === null) {
      return;
    }
    if (!b.picture || !this.drawPicture(b.blurDp, b.brightness, b.over)) {
      c.fillStyle = css(b.color);
      c.fillRect(0, 0, w, h);
    }
  }

  // the bar's part of the picture over the whole keyboard; false with none to draw
  private drawPicture(blurDp: number | undefined, brightness: number | undefined, over: number | undefined): boolean {
    const whole = this.barPxHeight + this.pxHeight;
    const p = this.themeAssets?.picture(blurDp, brightness, this.pxWidth, whole, this.getUIContext().vp2px(1));
    if (p === undefined) {
      return false;
    }
    const c = this.barCtx;
    c.drawImage(p, 0, 0, this.pxWidth, whole);
    if (over !== undefined) {
      c.fillStyle = css(over);
      c.fillRect(0, 0, this.pxWidth, this.barPxHeight);
    }
    return true;
  }

  // the keys' places for the UAT driver (uat.py's HarmonyDriver): the canvas has no node a key apart
  private logKeys(scene: Scene): void {
    const line = scene.keys.map((k) => {
      const b = k.hit.bounds;
      return `${k.id}=${Math.round(b.left)},${Math.round(b.top)},${Math.round(b.right)},${Math.round(b.bottom)}`;
    }).join(' ');
    if (line !== this.loggedKeys) {
      this.loggedKeys = line;
      // a line apiece: hilog drops a long one
      hilog.info(DOMAIN, TAG, 'keys: %{public}d', scene.keys.length);
      line.split(' ').forEach((k) => hilog.info(DOMAIN, TAG, 'key %{public}s', k));
    }
  }

  private keyAt(x: number, y: number): KeyNode | undefined {
    const scene = this.scene;
    if (scene === undefined) {
      return undefined;
    }
    // a path's box stands for the path: no layout of the first board has one
    return scene.keys.find((k) => {
      const b = k.hit.bounds;
      return x >= b.left && x < b.right && y >= b.top && y < b.bottom;
    });
  }

  private px(dp: number): number {
    return Math.floor(dp * this.getUIContext().vp2px(1));
  }

  // each finger by its id (Fingers): a second one down lets the first one's key go as lifted, so two thumbs typing
  // over each other lose no key
  private touched(event: TouchEvent): void {
    const changed = event.changedTouches.length > 0 ? event.changedTouches : event.touches.slice(0, 1);
    const ui = this.getUIContext();
    if (event.type === TouchType.Down) {
      for (const t of changed) {
        // a long press's popup is the first finger's to choose from, as on Android: another finger does nothing
        if (this.popup !== undefined) {
          continue;
        }
        if (this.fingers.down(t.id)) {
          this.letGo(false);
          // that key may have turned Shift into 分词: the new finger presses what is drawn now, not what was
          this.preeditChanged();
        }
        this.press(ui.vp2px(t.x), ui.vp2px(t.y));
      }
    } else if (event.type === TouchType.Move) {
      const t = event.touches.find((t: TouchObject) => this.fingers.holds(t.id)) ??
        changed.find((t: TouchObject) => this.fingers.holds(t.id));
      if (t !== undefined) {
        this.moveTo(ui.vp2px(t.x), ui.vp2px(t.y));
      }
    } else if (event.type === TouchType.Up) {
      for (const t of changed) {
        if (this.fingers.up(t.id)) {
          this.letGo(false);
        }
      }
    } else if (event.type === TouchType.Cancel && this.fingers.cancel()) {
      this.letGo(true);
    }
  }

  private press(x: number, y: number): void {
    this.repeat.stop();
    this.stopLongPress();
    this.closePopup();
    const found = this.keyAt(x, y);
    // a faded key takes no touch, as the expanded side's
    const key = found !== undefined && found.states.includes(DISABLED) ? undefined : found;
    this.pressed = key;
    this.downY = y;
    this.swiped = false;
    this.draw();
    if (key === undefined) {
      return;
    }
    KeyFeedback.press();
    // Backspace deletes on the press and repeats while held, as Android's
    if (nameOf(key) === 'backspace') {
      this.repeat.start(() => Typing.key('backspace'), this.inThisField());
      return;
    }
    this.showBubble(key, this.bubbleText(key));
    if (this.listOf(key) !== undefined) {
      this.longPress = setTimeout(() => {
        this.longPress = -1;
        KeyFeedback.buzz(true);
        this.openPopup(key);
      }, LONG_PRESS_MS);
    }
  }

  private moveTo(x: number, y: number): void {
    const key = this.pressed;
    if (key === undefined) {
      return;
    }
    const popup = this.popup;
    if (popup !== undefined) {
      const at = popup.focus.moveTo(x - popup.grid.left, y + this.barPxHeight - popup.grid.top);
      if (at !== popup.selected) {
        popup.selected = at;
        if (at !== CANCELLED) {
          KeyFeedback.buzz(false);
        }
        this.drawPopup();
      }
      return;
    }
    const first = this.firstOf(key);
    const swiped = first !== undefined && this.downY - y > this.px(SWIPE_DP);
    if (swiped !== this.swiped) {
      this.swiped = swiped;
      this.stopLongPress();
      this.showBubble(key, swiped && first !== undefined ? this.previewOf(key, first.text) : this.bubbleText(key));
    }
  }

  // the held key's finger lifted (or another came down): its popup's pick, its swipe's first, or the key itself
  private letGo(cancelled: boolean): void {
    this.repeat.stop();
    this.stopLongPress();
    const key = this.pressed;
    const popup = this.popup;
    this.pressed = undefined;
    this.closePopup();
    this.draw();
    if (key === undefined || cancelled) {
      return;
    }
    if (popup !== undefined) {
      if (popup.selected !== CANCELLED) {
        this.typeItem(popup.items[popup.selected], popup.commits[popup.selected]);
      }
      return;
    }
    const first = this.swiped ? this.firstOf(key) : undefined;
    if (first !== undefined) {
      this.typeItem(first.text, first.commit);
      return;
    }
    this.act(key);
  }

  private stopLongPress(): void {
    if (this.longPress !== -1) {
      clearTimeout(this.longPress);
      this.longPress = -1;
    }
  }

  // SceneBehavior's long press: a named key's is its list (KeyResolver's, the built-in one here), another's its
  // layout's `<popup from="list">`; Shift and the like act by name, not by a list
  private listOf(key: KeyNode): KeyList | undefined {
    if (this.scene?.popups === false) {
      return undefined;
    }
    if (key.shortcut !== undefined) {
      const l = this.lists.get(key.shortcut);
      return l !== undefined && l.items.length > 0 ? l : undefined;
    }
    if (key.popupFrom === 'list' && key.popupItems.length > 0) {
      const l: KeyList = {
        name: key.id, items: key.popupItems, commits: key.popupItems.map(() => 'key'), row: 0, first: -1, focus: 0
      };
      return l;
    }
    return undefined;
  }

  // what a swipe up types: a named key's first, else its layout's swipe-up=
  private firstOf(key: KeyNode): Item | undefined {
    if (key.shortcut !== undefined) {
      const l = this.lists.get(key.shortcut);
      return l === undefined || l.first < 0 ? undefined : new Item(l.items[l.first], l.commits[l.first]);
    }
    const up = key.actions.get('swipe-up');
    return up === undefined ? undefined : new Item(up.startsWith('commit:') ? up.substring('commit:'.length) : up, 'key');
  }

  // SceneBehavior.content: a letter's face, another typing key's character
  private bubbleText(key: KeyNode): string | undefined {
    if (this.scene?.preview === false || !bubbles(key)) {
      return undefined;
    }
    if (key.kind === 'letter') {
      return key.label;
    }
    const name = nameOf(key);
    return name === undefined ? key.label : this.previewOf(key, name);
  }

  // TextKeyboard.previewOf: a mark as the engine types it, but an address's keys show what they commit (. not 。)
  private previewOf(key: KeyNode, text: string): string {
    return text.length !== 1 || ADDRESS_ROLES.includes(key.role ?? '') ? text : this.punctuation[text] ?? text;
  }

  // what Android's PopupKeyboardUi.onTrigger gives: one character goes through the engine as a key, more as text
  private typeItem(text: string, commit: string): void {
    if (commit.startsWith('action:')) {
      hilog.info(DOMAIN, TAG, 'scene: the action %{public}s does nothing yet', commit);
      return;
    }
    const digit = commit.startsWith('keypad:') ? commit.substring('keypad:'.length) : undefined;
    // T9Keyboard.chosen: a nine key's letter or digit goes in as it is, after the first candidate
    if (this.shownBoard() === 'Nine' && digit === undefined && /^[0-9A-Za-z]$/.test(text)) {
      Typing.text(text);
      return;
    }
    if (digit !== undefined) {
      Typing.key(digit);
    } else if (commit === 'key' && Array.from(text).length === 1) {
      Typing.key(text);
    } else {
      Typing.text(text);
    }
    if (this.shift === 'once') {
      this.shift = 'none';
      this.rebuild();
    }
  }

  private popupMeasure(): (t: Lacking) => SceneSize {
    return (t: Lacking) => this.measure(t);
  }

  // PopupComponent.place: centred over the key, kept inside the keyboard, its foot on the key's
  private showBubble(key: KeyNode, text: string | undefined): void {
    const theme = this.theme;
    this.clearPop();
    if (text === undefined || text.length === 0 || theme === undefined) {
      return;
    }
    const b = key.bounds;
    const a = this.ask(() => scenePreview(theme, this.envJson, this.measurer, text, b.right - b.left, null));
    const scene = a?.scene;
    if (scene === undefined) {
      return;
    }
    const left = Math.min(Math.max((b.left + b.right - scene.width) / 2, 0), Math.max(0, this.pxWidth - scene.width));
    this.drawPop(scene, left, b.bottom + this.barPxHeight - scene.height);
  }

  private ask(call: () => ArrayBuffer): PopupAnswer | undefined {
    try {
      const a = askPopup(call, this.measurer, this.popupMeasure());
      a.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'popup refused: %{public}s', p.message));
      return a;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'popup: %{public}s', (e as Error).message);
      return undefined;
    }
  }

  // PopupComponent.showKeyboard with PopupKeyboardUi: the list's keys over the key, the first under the finger
  private openPopup(key: KeyNode): void {
    const list = this.listOf(key);
    const theme = this.theme;
    if (list === undefined || theme === undefined || this.pressed !== key) {
      return;
    }
    const places = placesOf(list.row, list.first, list.focus, list.items.length);
    const outer = new Box(0, 0, this.pxWidth, this.barPxHeight + this.pxHeight);
    const b = key.bounds;
    const trigger = new Box(b.left, b.top + this.barPxHeight, b.right, b.bottom + this.barPxHeight);
    const keyHeight = this.px(POPUP_KEY_HEIGHT_DP);
    const lift = this.px(POPUP_LIFT_DP);
    const grid = new PopupGrid(list.items.length, places.split, places.inRow, places.focus, keyHeight, lift, outer, trigger);
    const sizes = this.ask(() => scenePopupKeys(theme, this.envJson, this.measurer, list.items, grid.columns,
      outer.right - outer.left, this.px(POPUP_KEY_MIN_WIDTH_DP), keyHeight))?.numbers ?? [];
    if (sizes.length < 3) {
      return;
    }
    grid.place(sizes[0], sizes[1], lift, outer, trigger);
    // PopupComponent.explicitLabels: a key's mark as the engine types it (letters and digits are in no map)
    const labels = list.items.map((t: string, i: number) => list.commits[i] === 'key' ? this.punctuation[t] ?? t : t);
    this.popup = new OpenPopup(list.items, labels, list.commits, grid, grid.focus(sizes[0], sizes[1], trigger), sizes,
      grid.opened);
    if (!this.drawPopup()) {
      this.popup = undefined;
      this.clearPop();
    }
  }

  private drawPopup(): boolean {
    const p = this.popup;
    const theme = this.theme;
    if (p === undefined || theme === undefined) {
      return false;
    }
    const scene = this.ask(() => scenePopup(theme, this.envJson, this.measurer, p.labels, p.grid.keyOrders, p.sizes[0],
      p.sizes[1], p.sizes[2], p.selected))?.scene;
    if (scene === undefined) {
      return false;
    }
    this.clearPop();
    this.drawPop(scene, p.grid.left, p.grid.top);
    return true;
  }

  private closePopup(): void {
    this.popup = undefined;
    this.clearPop();
  }

  private clearPop(): void {
    this.popCtx.clearRect(0, 0, this.pxWidth, this.barPxHeight + this.pxHeight);
  }

  private drawPop(scene: Scene, left: number, top: number): void {
    const painter = this.popPainter;
    if (painter === undefined) {
      return;
    }
    painter.width = scene.width;
    painter.height = scene.height;
    this.popCtx.save();
    this.popCtx.translate(left, top);
    painter.drawAll(scene.base);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(false));
    }
    this.popCtx.restore();
  }

  // what Android's TextKeyboard and KeyboardWindow do with a key's send, for what this board has
  private act(key: KeyNode): void {
    const send = key.actions.get('send') ?? '';
    if (send === 'caps' || send === 'caps:lock') {
      const now = Date.now();
      const twice = key.actions.get('double-tap');
      const double = twice !== undefined && now - this.lastShift <= DOUBLE_TAP_MS;
      this.lastShift = double ? 0 : now;
      this.caps((double ? twice : send) === 'caps:lock');
      return;
    }
    this.lastShift = 0;
    if (send === 'panel-lock') {
      this.locked = !this.locked;
      this.rebuild();
      return;
    }
    if (send.startsWith('layout:') || send === 'panel-back') {
      const board = send === 'panel-back' ? 'Text' : send.substring('layout:'.length);
      if (this.layouts.has(board)) {
        this.board = board;
        this.shift = 'none';
        if (board === 'Symbol') {
          this.openSymbols();
        }
        this.rebuild();
      }
      return;
    }
    if (send === 'lang') {
      this.english = !this.english;
      Typing.setEnglish(this.english);
      this.rebuild();
      return;
    }
    if (key.role === 'reset') {
      Typing.retype();
      return;
    }
    if (this.shownBoard() === 'Nine' && send.length === 1 && send >= '0' && send <= '9') {
      this.nineKey(send);
      return;
    }
    if (send.startsWith('sym:KP_')) {
      const k = send.substring('sym:'.length);
      Typing.plain(KEYPAD.get(k) ?? k.substring('KP_'.length));
      return;
    }
    const name = nameOf(key);
    // a user's layout's key of more than one character
    if (name === undefined && send.startsWith('commit:')) {
      this.typeItem(send.substring('commit:'.length), 'key');
      return;
    }
    if (name === undefined) {
      hilog.info(DOMAIN, TAG, 'scene: the key %{public}s does nothing yet', key.id);
      return;
    }
    if (name === 'backspace') {
      return;
    }
    // 分词 idle (drawn before the typing ended) would type the engine's ‘
    if (key.role === 'apostrophe' && !Typing.composing()) {
      return;
    }
    if (name.length === 1 && name >= 'a' && name <= 'z' && this.shift !== 'none') {
      Typing.key(name.toUpperCase());
      if (this.shift === 'once') {
        this.shift = 'none';
        this.rebuild();
      }
      return;
    }
    Typing.key(name);
  }

  // the settings' pinyin keyboard, read as a field starts
  // an email's or a URL's field types its marks as they are, and so shows them
  // and where keys type themselves the letters are the 26 (shownBoard)
  @Monitor('shown.plain')
  plainChanged(): void {
    this.closePopup();
    this.rebuild();
  }

  // the engine's marks on the keys once it opens (it may open after the field's first build)
  @Monitor('shown.opens')
  engineOpened(): void {
    this.rebuild();
  }

  @Monitor('shown.nine')
  nineChanged(): void {
    if (this.board === 'Text') {
      this.closePopup();
      this.expanded = false;
      this.rebuild();
    }
  }

  // NumberPad.of: a number's field opens on the pad, any other on the letters; not remembered as the user's choice
  // a field's start or end lets go of what a finger held; a new field's kind and Return are its own, and a Shift
  // tapped once in the last one is not carried over (a lock is)
  @Monitor('shown.fieldStarts')
  fieldStarted(): void {
    this.letGoAll();
    const board = this.shown.numberField ? 'Number' : 'Text';
    if (board !== this.board) {
      this.board = board;
      this.shift = 'none';
    }
    if (this.shift === 'once') {
      this.shift = 'none';
    }
    this.rebuild();
  }

  @Monitor('shown.fieldStops')
  fieldStopped(): void {
    this.letGoAll();
  }

  // the letters board is the nine keys for pinyin where chosen; English keeps the 26 (its nine keys are not here)
  private shownBoard(): string {
    return shownBoard(this.board, this.shown.nine, this.english, this.shown.plain);
  }

  // what the scene drew is as typing was then: 分词 in Shift's place (the nine keys' 1) and Return's face follow it
  @Monitor('shown.preedit')
  preeditChanged(): void {
    if (separating(this.english, this.shown.preedit) !== this.builtComposing) {
      this.rebuild();
    }
  }

  private builtComposing: boolean = false;

  // T9Keyboard.resolve and coded: while typing every digit is its code and 1 the separator; idle, 2–9 start the
  // spelling and 1, 0 type themselves (1 its first mark, no 连按 here)
  private nineKey(d: string): void {
    Typing.key(nineSend(d, Typing.composing(), this.shown.plain, nineKey));
  }

  // Android's ScrollColumn on the nine side: the syllables offered while typing, the marks else
  private nineSideItems(): string[] {
    return this.shown.preedit.length > 0 && this.shown.syllables.length > 0 ? this.shown.syllables : NINE_SIDE;
  }

  private nineSidePicked(i: number, item: string): void {
    if (this.shown.preedit.length > 0 && this.shown.syllables.length > 0) {
      const k = syllableKey(i, this.shown.syllablesId);
      if (k !== null) {
        Typing.key(k);
      }
      return;
    }
    Typing.key(item);
  }

  @Builder
  nineSide(at: Box) {
    List() {
      ForEach(this.nineSideItems(), (item: string, i: number) => {
        ListItem() {
          Text(this.punctuation[item] ?? item)
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('keyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width('100%')
            .height((at.bottom - at.top) / NINE_SIDE_SHOW)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => this.nineSidePicked(i, item))
        }
      }, (item: string, i: number) => `${this.shown.syllablesId}:${i}:${item}`)
    }
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
  }

  // TextKeyboard.switchCapsState
  private caps(lock: boolean): void {
    if (lock) {
      this.shift = this.shift === 'lock' ? 'none' : 'lock';
    } else {
      this.shift = this.shift === 'none' ? 'once' : 'none';
    }
    this.rebuild();
  }

  @Builder
  bar() {
    Stack() {
      Canvas(this.barCtx)
        .width('100%')
        .height('100%')
        .onAreaChange((_old: Area, now: Area) => {
          this.barPxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
          // the keys' part of the picture moves with the bar's height
          this.draw();
          this.drawBar();
        })
      Column() {
        Text(this.shown.status.length > 0 ? this.shown.status : this.shown.preedit)
          .id('preedit')
          .fontSize(13)
          .fontColor(this.color('candidateComment'))
          .height('35%')
          .width('100%')
          .padding({ left: 10 })
        Row() {
          if (this.shown.hasPreviousPage) {
            Text('‹')
              .fontSize(24)
              .fontColor(this.color('candidateText'))
              .padding({ left: 12, right: 12 })
              .onClick(() => Typing.key('pageUp'))
          }
          Scroll(this.candidates) {
            Row() {
              ForEach(this.shown.candidates, (c: string, i: number) => {
                Text(c)
                  .id(`cand-${i}`)
                  .fontSize(20)
                  .fontColor(i === 0 && !this.shown.predicting ? this.color('accentKey') : this.color('candidateText'))
                  .padding({ left: 12, right: 12 })
                  .height('100%')
                  .onClick(() => Typing.pick(i))
              }, (c: string, i: number) => `${i}:${c}`)
            }
          }
          .scrollable(ScrollDirection.Horizontal)
          .scrollBar(BarState.Off)
          .layoutWeight(1)
          if (this.shown.hasNextPage && !this.expanded) {
            Text('›')
              .fontSize(24)
              .fontColor(this.color('candidateText'))
              .padding({ left: 12, right: 12 })
              .onClick(() => Typing.key('pageDown'))
          }
          // Android's bar: the grid of the rest opens under it, while there is more than the bar shows
          if ((this.shown.hasNextPage && !this.shown.hasPreviousPage) || this.expanded) {
            Text(this.expanded ? '⌃' : '⌄')
              .fontSize(22)
              .fontColor(this.color('candidateText'))
              .padding({ left: 12, right: 12 })
              .height('100%')
              .onClick(() => this.toggleGrid())
          }
        }
        .height('65%')
        .width('100%')
        .onAreaChange((_old: Area, now: Area) => {
          this.barRowVp = now.height as number;
        })
      }
      .height('100%')
      .width('100%')
    }
    .height('20%')
    .width('100%')
  }

  private color(name: string, alpha?: number): string {
    const c = this.colors[name] ?? 0xFF808080;
    const a = alpha ?? ((c >>> 24) & 0xFF);
    const argb = ((a << 24) | (c & 0xFFFFFF)) >>> 0;
    return `#${argb.toString(16).padStart(8, '0')}`;
  }

  // Android's PickerSideUi: the categories in words down the side, the one shown in the list beside it as its tab
  @Builder
  symbolCategories(at: Box) {
    List() {
      ForEach(this.categories, (c: SymbolCategory, i: number) => {
        if (this.symbolPanel?.shows(i, this.recentEmpty) ?? i !== RECENT) {
          ListItem() {
            Text(c.name)
              .fontSize(15)
              .fontWeight(i === this.category ? FontWeight.Bold : FontWeight.Normal)
              .fontColor(i === this.category ? this.color('keyText') : this.color('keyText', SIDE_FADE))
              .textAlign(TextAlign.Center)
              .width('100%')
              .height(44)
              .backgroundColor(i === this.category ? this.color('keyboard') : Color.Transparent)
              .onClick(() => this.showCategory(i))
          }
        }
      }, (c: SymbolCategory) => c.id)
    }
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .scrollBar(BarState.Off)
    .backgroundColor(this.color('bar'))
  }

  // Android's PickerGridView at Density.Panel, the category shown alone (PickerWindow.showOnly)
  @Builder
  symbolGrid(at: Box) {
    List({ scroller: this.symbols }) {
      ForEach(this.shownSymbols, (symbol: string, j: number) => {
        ListItem() {
          Text(symbol)
            .fontSize(SYMBOL_SIZE * (Array.from(symbol).length > 1 ? SYMBOL_LONG : 1))
            .fontColor(this.color('keyText'))
            .textAlign(TextAlign.Center)
            .width('100%')
            .height((at.bottom - at.top) / SYMBOL_ROWS)
            .onClick(() => this.pickSymbol(symbol))
        }
      }, (symbol: string, j: number) => `${this.category}:${j}:${symbol}`)
    }
    .lanes(SYMBOL_COLUMNS)
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .scrollBar(BarState.Off)
    .backgroundColor(this.color('keyboard'))
  }

  // PickerWindow.onAttached: the panel opens where SymbolPanel says
  // the store opens here, not with the page: before the first unlock its files are not there, and it is memory's
  // until they are (opened again at each panel)
  private openSymbols(): void {
    const context = this.getUIContext().getHostContext();
    if (context !== undefined && (this.symbolStore === undefined || !this.symbolStore.onDisk())) {
      this.symbolStore = SymbolStore.open(prefsOf(context), this.symbolStore);
    }
    if (this.symbolPanel === undefined) {
      const picked = this.symbolStore?.picked() ?? '';
      const remembered = this.categories.findIndex((c: SymbolCategory) => c.id === picked);
      this.symbolPanel = new SymbolPanel(this.categories.length, remembered >= 0 ? remembered : undefined);
    }
    const panel = this.symbolPanel;
    this.recentEmpty = this.recentShown().length === 0;
    panel.open(this.recentEmpty);
    this.showOnly(panel.selected);
  }

  // a category tapped: shown, and opened on next time
  private showCategory(i: number): void {
    this.symbolPanel?.select(i);
    this.symbolStore?.pick(this.categories[i].id);
    this.showOnly(i);
  }

  private showOnly(i: number): void {
    this.category = i;
    this.shownSymbols = i === RECENT ? this.recentShown() : this.categories[i].symbols;
    this.symbols.scrollToIndex(0);
  }

  private recentShown(): string[] {
    return this.symbolStore?.shown(Typing.habits()) ?? [];
  }

  // Android's ScrollColumn: the items in the alt keys' text, so many in view, a tap types one as it is
  @Builder
  scrollColumn(at: Box) {
    List() {
      ForEach(this.scrollItems, (item: string) => {
        ListItem() {
          Text(item)
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width('100%')
            .height((at.bottom - at.top) / this.scrollShow)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => this.shownBoard() === 'Number' ? Typing.text(item) : this.typeItem(item, 'key'))
        }
      }, (item: string, i: number) => `${i}:${item}`)
    }
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
  }

  private pickSymbol(symbol: string): void {
    if (!Typing.inPassword()) {
      this.symbolStore?.use(symbol, Typing.habits());
      // locked, the panel stays: the recently used are there to go to now
      this.recentEmpty = this.recentShown().length === 0;
    }
    Typing.text(symbol);
    if (!this.locked) {
      this.board = 'Text';
      this.rebuild();
    }
  }

  build() {
    Stack() {
      Column() {
        this.bar()
        Stack() {
          this.keys()
          if (this.expanded) {
            this.expandedGrid()
          }
          if (this.categoriesSlot !== undefined && this.gridSlot !== undefined) {
            this.symbolCategories(this.categoriesSlot)
            this.symbolGrid(this.gridSlot)
          }
          if (this.scrollSlot !== undefined) {
            this.scrollColumn(this.scrollSlot)
          }
          if (this.nineSlot !== undefined) {
            this.nineSide(this.nineSlot)
          }
        }
        .width('100%')
        .layoutWeight(1)
      }
      .width('100%')
      .height('100%')
      Canvas(this.popCtx)
        .width('100%')
        .height('100%')
        .hitTestBehavior(HitTestMode.None)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('background'))
  }

  @Builder
  keys() {
    Canvas(this.ctx)
      .id('keyboard')
      .width('100%')
      .height('100%')
      .onReady(() => {
        this.ready = true;
        this.rebuild();
      })
      .onAreaChange((_old: Area, now: Area) => {
        this.pxWidth = Math.round(this.getUIContext().vp2px(now.width as number));
        this.pxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
        this.rebuild();
      })
      .onTouch((event: TouchEvent) => this.touched(event))
  }
}

// the env JSON's fields this board sets (SceneEnvJson's names); the rest are the engine's defaults
class Env {
  width: number;
  height: number;
  density: number;
  dark: boolean;
  shift: string;
  input: EnvInput = new EnvInput();
  texts: EnvTexts;
  // the symbol panel's lock key shows whether it is locked
  states: Record<string, string[]> = {};
  // the keys' corners, DefaultMarks' with no setting of the user's
  marks: Object | undefined;

  constructor(width: number, height: number, density: number, dark: boolean, shift: string, imeName: string,
    locked: boolean, marks: Object | undefined) {
    this.marks = marks;
    this.width = width;
    this.height = height;
    this.density = density;
    this.dark = dark;
    this.shift = shift;
    this.texts = new EnvTexts(imeName);
    if (locked) {
      this.states['lock'] = ['locked'];
    }
  }
}

// Android's show_lang_switch_key defaults on
class EnvInput {
  langKey: boolean = true;
  ime: string = 'pinyin';
  composing: boolean = false;
  field: string = 'text';
  pad: string | undefined = undefined;
}

class EnvTexts {
  imeName: string;
  back: string = '返回';
  comma: string = ',';
  period: string = '.';
  returnIcon: string = 'enter';
  returnLabel: string = '回车';
  punctuation: Record<string, string> = {};

  constructor(imeName: string) {
    this.imeName = imeName;
  }

  // TextKeyboard's comma and period, and KeyState's punctuation
  shows(punctuation: Record<string, string>): void {
    this.comma = punctuation[','] ?? ',';
    this.period = punctuation['.'] ?? '.';
    this.punctuation = punctuation;
  }
}

class GridCell {
  index: number;
  text: string;
  span: number;

  constructor(index: number, text: string, span: number) {
    this.index = index;
    this.text = text;
    this.span = span;
  }
}

class GridRow {
  cells: GridCell[] = [];
}

class Item {
  text: string;
  commit: string;

  constructor(text: string, commit: string) {
    this.text = text;
    this.commit = commit;
  }
}

// a long press's keys as shown: its items, where they are, the finger's focus and the keys' width, height, text size
class OpenPopup {
  items: string[];
  labels: string[];
  commits: string[];
  grid: PopupGrid;
  focus: PopupFocus;
  sizes: number[];
  selected: number;

  constructor(items: string[], labels: string[], commits: string[], grid: PopupGrid, focus: PopupFocus, sizes: number[],
    selected: number) {
    this.items = items;
    this.labels = labels;
    this.commits = commits;
    this.grid = grid;
    this.focus = focus;
    this.sizes = sizes;
    this.selected = selected;
  }
}

// a theme put in the HAP (build-hap.sh's THEME_DIR) until themes can be imported here: its images and fonts are read
// from files, so they are copied out of the HAP into the keyboard's own
function themeIn(res: resourceManager.ResourceManager): string | undefined {
  let names: string[];
  try {
    names = res.getRawFileListSync(THEME_DIR);
  } catch (e) {
    return undefined;
  }
  if (!names.includes('theme.xml')) {
    return undefined;
  }
  const dir = `${Typing.filesOf()}/${THEME_DIR}`;
  if (!fileIo.accessSync(dir)) {
    fileIo.mkdirSync(dir);
  }
  for (const name of names) {
    const f = fileIo.openSync(`${dir}/${name}`, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.TRUNC);
    try {
      fileIo.writeSync(f.fd, res.getRawFileContentSync(`${THEME_DIR}/${name}`).buffer);
    } finally {
      fileIo.closeSync(f);
    }
  }
  hilog.info(DOMAIN, TAG, 'scene: the theme in the HAP, %{public}d files', names.length);
  return dir;
}

function nowMs(): number {
  return systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, true) / 1e6;
}

function textOf(res: resourceManager.ResourceManager, path: string): string {
  return util.TextDecoder.create('utf-8').decodeToString(res.getRawFileContentSync(path));
}

// Typing's key names; undefined for what it takes no key for
function nameOf(key: KeyNode): string | undefined {
  const role = key.role ?? '';
  if (role === 'backspace' || role === 'space' || role === 'enter') {
    return role;
  }
  if (role === 'confirm') {
    return 'enter';
  }
  const send = key.actions.get('send') ?? '';
  const sent = send.startsWith('commit:') ? send.substring('commit:'.length) : send;
  return sent.length === 1 ? sent : undefined;
}
