// The keyboard: the bar (candidates, the toolbar, a panel's title) over the Rust engine's scene of the
// 26-key, symbol or number layout in the built-in theme, drawn on a canvas. A tap goes to the key whose box it lands in, and on to Typing.
import { FrameCallback, LengthMetricsUnit, display } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { CardHead, Engine, gridWidth, KeyTouches, MenuLine, SceneBarBase, SceneLayout, ScrollCell, SceneMeasurer,
  ScenePickerLook, SceneSize, SceneTheme, SceneWritten, TouchAct, TouchLive, TouchPoint, symbolPopup, syllableKey,
  scrollRestItem, filterBarHeight, SplitPlace, SwipeAction, expandedLine, expandedSplit, expandedZones, popupPencilWords, zonesHintColors,
  zonesHintDue, zonesHintShown, toolbarFills } from 'libyoumo_ohos.so';
import { CandidateCard } from './CandidateCard';
import { ClipboardBar, ClipboardPanel } from './ClipboardPanel';
import { KeyFeedback } from './KeyFeedback';
import { chooseTones, tonesChosen } from './FilterBar';
import { cellCommit, CornerTurns, KeyResolvings, keysState, nowTyped, scrollShown } from './KeyResolvings';
import { LIVE, NOW, NowShown } from './LiveVariables';
import { ColumnMenu, ColumnMenuView, runColumnMenu } from './ScrollMenu';
import { ThemeSounds } from './ThemeSounds';
import { KEY_EFFECTS, KeyEffectsLayer } from './KeyEffects';
import { KEY_MOTION, Moved } from './KeyPressMotion';
import { MOVING, MovingGround } from './MovingPicture';
import { Box, KeyNode, Lacking, PictureOp, Scene, buildScene, reachOf } from './scene/SceneBytes';
import { FAMILY, IconData, NoAssets, ScenePainter, css, font, measured } from './scene/ScenePainter';
import { ThemeFiles } from './scene/ThemeFiles';
import { nameOf } from '../common/InputMethods';
import { openSystemKeyboards } from '../common/SystemKeyboards';
import { OtherKeyboard, otherKeyboards, switchKeyboard } from './OtherKeyboards';
import { cellSaid } from './KeyRules';
import { RECENT, RECENT_CATEGORY, SYMBOLS, SymbolCategory, SymbolPanel, SymbolStore, prefsOf } from './Symbols';
import { SpokenAction, SpokenKey, SpokenKeys, TouchGuide, spoken } from './Speech';
import { Clock, KeyFingers, TouchDoors } from './Touches';
import { DrawnTheme } from '../common/DrawnTheme';
import { KEYBOARD_PICKER, KeyboardPickerState, KeyboardPickerView } from './KeyboardPicker';
import { MorePanel, togglePanel, Toolbar, toolbarBare, TOOLBAR, ToolbarState } from './Toolbar';
import { isPanel } from './EmojiData';
import { Choices, EMOJI_PANEL, EmojiPanel, EmojiState, EmojiTabs } from './EmojiPanel';
import { QuickListPanel } from './QuickListPanel';
import { Shown, Typing } from './Typing';
import { CANDIDATE_TEXT, CANDIDATES, CandidateBar, holdMs } from './CandidateBar';
import { ExpandedGrid, GRID, GridZones } from './ExpandedGrid';
import { codeLine, codeSyllables, OverApp, TitleRow, stripGround } from './OverApp';
import { EDITING, EditingState, EditTitle, TextEditPanel } from './TextEditPanel';
import { VOICE_SHOWN, VoiceLayer, VoiceShown } from './Voice';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { PET, PetHost, PetLayer } from './Pet';
import { KeyboardStyle, STYLE } from './KeyboardStyle';
import { VOICE_BOARD, VoiceBoard } from './VoiceBoard';
import { VoiceBoardView } from './VoiceBoardView';
import { DockMark, FloatingStrip, OneHandedSide } from './StyleViews';
import { TextWidths } from './TextWidths';
import { gapItem as columnGapItem, inGap } from './ColumnGap';
import { DrawnPop, Env, KeyboardActs, nowMs, textOf, WIDE_COLUMNS, WIDE_PAD } from './KeyboardActs';
import { Settings } from '../common/Settings';
import { SYMBOL_KEY, SideCategory, SymbolBoard } from './SymbolBoard';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const NINE_SIDE_SHOW = 4;
// a column's last bit of travel onto a whole item
const COLUMN_REST_MS = 120;
// the column menu's side for the nine keys' column
const NINE_COLUMN = -1;
// the wide side area's columns are the menu's sides from here
const WIDE_COLUMN = 1000;
const THEME_FRAME_MS = 100;
const ICONS = 'scene/youmo-engine-icons.json';
const BAR_ICONS = 'scene/youmo-bar-icons.json';
// the expanded candidates' side keys (page up and down, Backspace, Return), as Android's ExpandedCandidateLayout
const SIDE = 'scene/expanded-side.xml';
// and the bar of filters under them both
const FILTER_BAR = 'scene/expanded-bottom.xml';
const TONE = 'action:tone-';
const STROKE = 'action:stroke-';

// the engine's filter by a tone's or a stroke's key of the bar; empty for another's
function filterOf(send: string): string {
  return send.startsWith(TONE) ? `tone:${send.substring(TONE.length)}` :
    send.startsWith(STROKE) ? `stroke:${send.substring(STROKE.length)}` : '';
}
// Android's ScrollColumn.ITEM_TEXT_DP
const SCROLL_TEXT = 16;
// InputView's SIDE_BUTTON_DP: the swap button between the docked keys and their side
const SWAP_DP = 56;
const NO_SPLIT: SplitPlace = { boardX: 0, boardWidth: 0, areaKind: '', areaX: 0, areaWidth: 0, swapX: 0, swapWidth: 0 };
const TRAIL_DP = 6;
const INK_DOT = 0.1;
const TRAIL_ALPHA = 0xB0 / 0xFF;

@Entry
@ComponentV2
struct KeyboardPage {
  @Local shown: Shown = Typing.shown;
  @Local voiceShown: VoiceShown = VOICE_SHOWN;
  @Local editing: EditingState = EDITING;
  private sideFingers: KeyFingers<KeyNode> | undefined = undefined;

  private typing: boolean = false;

  // the grid goes with what was typed (GridExpandedCandidateWindow.onPreeditEmptyStateUpdate), and with the last candidate
  @Monitor('shown.candidates', 'shown.hints', 'shown.preedit', 'shown.predicting', 'shown.lead', 'shown.handwriting', 'shown.handwritingHere',
    'shown.singlesOnly')
  candidatesChanged(): void {
    const typed = this.typing;
    this.typing = this.shown.preedit.length > 0;
    // filtered all away, pinyin typed still: the page stays, its bar or ⌫ takes the filter back
    if (typed && !this.typing || this.shown.candidates.length === 0 && (!this.typing || this.filters === 0)) {
      this.expanded = false;
    }
    // the word held is gone with its list: 上屏 would pick nothing, or the same place of the next list. Not at each
    // change: a line of the menu answers with a list of its own (屏蔽's asking again)
    if (this.shown.candidates.length === 0) {
      this.closeMenu();
    }
    this.layOutBar();
  }

  // and the grid, which goes on from it
  private layOutBar(): void {
    this.scenesMoved();
    CANDIDATES.layOut(this.shown, this.acts.english() && !this.shown.quick, this.barPxWidth(), this.textWidth,
      this.pet.reachStart, this.pet.reachEnd);
    if (this.expanded) {
      this.openGrid();
    }
  }

  private readonly family = (named?: string): string => this.painter?.assets.family(named ?? '') ?? FAMILY;

  private readonly widths: TextWidths = new TextWidths();

  private readonly textWidth = (text: string, px: number, weight: number, named?: string): number =>
    this.widths.of(text, `${px} ${weight} ${named}`, () => {
      this.ctx.font = font(weight, px, this.family(named));
      this.ctx.letterSpacing = '0px';
      return this.ctx.measureText(text).width;
    });

  @Local expanded: boolean = false;

  // the side's canvas goes with the grid, and a finger held on it is never seen lifted
  @Monitor('expanded')
  expandedChanged(): void {
    CANDIDATES.expanded(this.expanded);
    if (!this.expanded) {
      this.sideFingers?.cancel();
      this.filterFingers?.cancel();
    } else {
      Typing.ink?.wipe();
    }
  }
  private sideLayout: SceneLayout | undefined = undefined;
  private readonly sideCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private sidePainter: ScenePainter | undefined = undefined;
  private sideScene: Scene | undefined = undefined;
  private sidePressed: KeyNode | undefined = undefined;
  private sidePxWidth: number = 0;
  private sidePxHeight: number = 0;
  // in vp as laid out: a density's change alone, which no area change tells, makes their px anew
  private sideVp: number[] = [0, 0];
  private gridPages: boolean[] = [false, false];

  private toggleGrid(): void {
    this.expanded = !this.expanded;
    if (this.expanded) {
      this.openGrid();
    }
  }

  // the grid goes on from the bar's candidates, as Android's from those its bar shows
  private openGrid(): void {
    GRID.open(CANDIDATES.row?.cells.length ?? 0, gridWidth(this.acts.pxWidth), this.landscape(), this.textWidth);
    this.gridPages = GRID.pages();
    this.filters = Typing.filterBar();
    this.buildSide();
    this.buildFilters();
    this.zones = this.gridZones();
    this.showZonesHint();
  }

  // the page in two (ExpandedGrid's GridZones), and the mask naming its parts the first times it opens so
  @Local zones: GridZones | undefined = undefined;
  @Local zonesMask: boolean = false;
  @Local zonesMaskOpacity: number = 0;
  @Local zonesMaskColors: number[] = [];
  private zonesMaskAt: number = 0;
  private zonesMaskTimer: number = -1;
  private zonesMaskStored: string = '';
  // fading out: a touch then is told no more
  private zonesMaskLeaving: boolean = false;

  // split while strokes or tones filter what is typed and 笔画筛选 draws on the keys; a screen reader's finger explores
  private gridZones(): GridZones | undefined {
    const lift = Typing.zoneLift();
    if (lift === undefined || !expandedSplit(this.filters, this.typing && !this.shown.predicting, true, TouchGuide.on())) {
      return undefined;
    }
    return {
      line: expandedLine(lift, CANDIDATES.row?.height ?? 0, PANEL_ROOM.density),
      wide: this.acts.pxWidth,
      ink: () => this.colors[this.tonesShown() ? 'keyText' : 'accentKey'] ?? 0xFF808080,
      tones: () => this.tonesShown(),
      drawn: (key: string) => {
        this.acts.inTurn('engine', () => Typing.key(`filter:${filterOf(`action:${key}`)}`, ''));
      }
    };
  }

  private showZonesHint(): void {
    const stored = Typing.zonesHint();
    if (this.zones === undefined || this.zonesMask || !zonesHintDue(stored)) {
      return;
    }
    Typing.keepZonesHint(zonesHintShown(stored));
    this.zonesMaskStored = stored;
    this.zonesMaskColors = zonesHintColors(this.colors['accentKey'] ?? 0xFF1A73E8, this.colors['key'] ?? 0xFFFFFFFF,
      CANDIDATES.look?.panel ?? this.colors['background'] ?? 0xFFF1F3F4);
    const times = expandedZones();
    this.zonesMask = true;
    this.zonesMaskLeaving = false;
    this.zonesMaskAt = Clock.now();
    this.zonesMaskOpacity = this.animates() ? 0 : 1;
    if (this.animates()) {
      this.getUIContext().animateTo({ duration: times.fadeInMs }, () => {
        this.zonesMaskOpacity = 1;
      });
    }
    this.zonesMaskTimer = Clock.later(() => this.zonesMaskGone(false), times.fadeInMs + times.stayMs);
  }

  // 禁用动画, or the system's animations off (动画时长缩放 0): the mask comes and goes at once
  private animates(): boolean {
    if (Typing.settingsNow().fx.noAnimation) {
      return false;
    }
    return !KeyFeedback.systemStill;
  }

  // gone by itself, or at a touch, which still does what it does
  private zonesMaskGone(touched: boolean): void {
    if (!this.zonesMask || this.zonesMaskLeaving) {
      return;
    }
    this.zonesMaskLeaving = true;
    Clock.stop(this.zonesMaskTimer);
    if (touched) {
      Typing.keepZonesHint(zonesHintShown(this.zonesMaskStored, Clock.now() - this.zonesMaskAt));
    }
    if (!this.animates()) {
      this.zonesMask = false;
      return;
    }
    this.getUIContext().animateTo({
      duration: expandedZones().fadeOutMs, onFinish: () => {
        this.zonesMask = false;
      }
    }, () => {
      this.zonesMaskOpacity = 0;
    });
  }

  @Builder
  zonesMaskView() {
    Row() {
      ForEach([0, 1], (i: number) => {
        Text(i === 1 ? '↕ 滑动\n翻页' : this.tonesShown() ? '✎ 划声调筛选\n（ˋ → 只剩四声）' : '✎ 划笔画筛选\n（丿 → 只剩首笔撇的字）')
          .fontColor(css(this.zonesMaskColors[2 * i + 1] ?? 0xFF000000))
          .backgroundColor(css(this.zonesMaskColors[2 * i] ?? 0xFFFFFFFF))
          .textAlign(TextAlign.Center)
          .minFontSize(12)
          .maxFontSize(20)
          .padding(8)
          .height('100%')
          .width(i === 0 ? `${Math.round(this.acts.pxWidth * expandedZones().share)}px` : undefined)
          .layoutWeight(i === 1 ? 1 : undefined)
          .hitTestBehavior(HitTestMode.None)
          .id(`zones-mask-${i}`)
      }, (i: number) => `${i}`)
    }
    .width('100%')
    .height('100%')
    .opacity(this.zonesMaskOpacity)
    .hitTestBehavior(HitTestMode.None)
    .accessibilityLevel('no-hide-descendants')
    .id('zones-mask')
  }

  // the bar's: what it filters by, 单, and whether tones show beside 调/笔 (strokes else)
  @Local filters: number = 0;
  private filterLayout: SceneLayout | undefined = undefined;
  private readonly filterCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private filterPainter: ScenePainter | undefined = undefined;
  private filterScene: Scene | undefined = undefined;
  private filterPressed: KeyNode | undefined = undefined;
  private filterFingers: KeyFingers<KeyNode> | undefined = undefined;
  private filterPxWidth: number = 0;
  private filterPxHeight: number = 0;
  private filterVp: number[] = [0, 0];

  private tonesShown(): boolean {
    const context = Typing.contextOf();
    return this.filters === 3 || context === undefined || tonesChosen(context);
  }

  private buildFilters(): void {
    if (!this.expanded || this.filters === 0 || this.acts.theme === undefined || this.filterPxWidth <= 0 || this.filterPxHeight <= 0) {
      return;
    }
    const env = new Env(this.filterPxWidth, this.filterPxHeight, this.getUIContext().vp2px(1), this.shown.dark, 'none',
      '', false, undefined);
    env.input.composing = this.typing && !this.shown.predicting;
    env.input.filterKinds = this.filters === 2;
    env.input.filterStrokes = true;
    env.input.filterTones = this.tonesShown();
    env.input.filterSingles = this.shown.singlesOnly;
    this.filterScene = this.acts.areaScene('expanded-bottom', this.filterLayout, () => env);
    const keys = this.filterScene?.keys ?? [];
    this.filterFingers?.keys(keys, keys.map((k: KeyNode) => this.acts.touchKey(k, '', undefined)));
    this.speak();
    this.drawFilters();
  }

  private drawFilters(): void {
    const scene = this.filterScene;
    const painter = this.filterPainter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    painter.width = this.filterPxWidth;
    painter.height = this.filterPxHeight;
    this.filterCtx.clearRect(0, 0, this.filterPxWidth, this.filterPxHeight);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(k === this.filterPressed));
    }
  }

  // each to the engine as a key of the host's own: the filter is the session's
  private filterAct(key: KeyNode, act: TouchAct): void {
    switch (act.kind) {
      case 'pressed':
        this.filterPressed = act.n === 1 ? key : undefined;
        break;
      case 'feel':
        KeyFeedback.press(key.sound, key.kind, key.ownSound);
        break;
      case 'click': {
        // by the key's action, as Android and iOS go: a theme's bar may name its keys otherwise
        const send = key.actions.get('send') ?? '';
        if (send === 'action:filter-kind') {
          const context = Typing.contextOf();
          if (context !== undefined) {
            chooseTones(context, !this.tonesShown());
          }
          CANDIDATES.tones = this.acts.tonesDrawn();
          this.buildFilters();
          break;
        }
        if (send === 'action:filter-singles') {
          this.acts.inTurn('engine', () => this.acts.flipSingles());
          break;
        }
        const filter = send === 'action:filter-clear' ? 'clear' : filterOf(send);
        if (filter !== '') {
          this.acts.inTurn('engine', () => Typing.key(`filter:${filter}`, ''));
        }
        break;
      }
      default:
        break;
    }
  }

  private landscape(): boolean {
    const screen = display.getDefaultDisplaySync();
    return screen.width > screen.height;
  }

  // ExpandedCandidateLayout.Keyboard: its page keys faded where the grid goes no further that way
  private buildSide(): void {
    if (!this.expanded || this.acts.theme === undefined || this.sidePxWidth <= 0 || this.sidePxHeight <= 0) {
      return;
    }
    const env = this.acts.sideEnv(this.sidePxWidth, this.sidePxHeight, this.getUIContext().vp2px(1), this.gridPages);
    this.sideScene = this.acts.areaScene('expanded-side', this.sideLayout, () => env);
    const keys = this.sideScene?.keys ?? [];
    this.sideFingers?.keys(keys, keys.map((k: KeyNode) => this.acts.touchKey(k, k.role === 'backspace' ? 'backspace' : '', undefined)));
    this.speak();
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

  private sideAct(key: KeyNode, act: TouchAct): void {
    switch (act.kind) {
      case 'pressed':
        this.sidePressed = act.n === 1 ? key : undefined;
        this.acts.pressedOn(this.acts.sideDown, act);
        break;
      case 'feel':
        KeyFeedback.press(key.sound, key.kind, key.ownSound);
        break;
      case 'click':
        if (key.id === 'page-up' || key.id === 'page-down') {
          GRID.page(key.id === 'page-down');
        } else {
          const back = key.role === 'backspace';
          this.acts.inTurn(back ? 'backspace' : 'engine', () => Typing.key(back ? 'backspace' : 'enter'));
        }
        break;
      default:
        this.acts.selectAct(act);
    }
  }

  // the page keys follow where the grid is
  private gridScrolled(): void {
    const pages = GRID.pages();
    if (pages[0] !== this.gridPages[0] || pages[1] !== this.gridPages[1]) {
      this.gridPages = pages;
      this.buildSide();
    }
  }

  @Builder
  expandedGrid() {
    Column() {
      Stack({ alignContent: Alignment.TopStart }) {
        this.expandedTop()
        if (this.zonesMask) {
          this.zonesMaskView()
        }
      }
      .width('100%')
      .layoutWeight(1)
      // any finger down takes the mask away and goes on to what is under it
      .onTouch((e: TouchEvent) => {
        if (e.type === TouchType.Down) {
          this.zonesMaskGone(true);
        }
      })
      if (this.filters !== 0) {
        Canvas(this.filterCtx)
          .width('100%')
          .height(`${filterBarHeight(CANDIDATES.row?.height ?? 0)}px`)
          .onReady(() => this.buildFilters())
          .onAreaChange((_old: Area, now: Area) => {
            this.filterVp = [now.width as number, now.height as number];
            this.filtersSized();
            this.buildFilters();
          })
          .onTouch((event: TouchEvent) => this.touched(event, this.filterFingers))
          .id('filter-bar')
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.panelGround())
  }

  @Builder
  expandedTop() {
    Row() {
      Stack() {
        ExpandedGrid({
          measure: this.textWidth, family: this.family, moved: () => this.gridScrolled(), zones: this.zones,
          held: (index: number, text: string) => this.held(index, text, false)
        })
        // filtered all away, the page stays for the bar or ⌫ to take the filter back: said so, not a blank page
        if (this.filters !== 0 && this.shown.preedit.length > 0 && this.shown.candidates.length === 0) {
          Text('没有符合的候选')
            .fontColor(this.color('altKeyText'))
            .id('nothing-left')
        }
      }
      .width(`${gridWidth(this.acts.pxWidth)}px`)
      .height('100%')
      Canvas(this.sideCtx)
        .layoutWeight(1)
        .height('100%')
        .onReady(() => this.buildSide())
        .onAreaChange((_old: Area, now: Area) => {
          this.sideVp = [now.width as number, now.height as number];
          this.sideSized();
          this.buildSide();
        })
        .onTouch((event: TouchEvent) => this.touched(event, this.sideFingers))
    }
    .width('100%')
    .height('100%')
  }

  // over the keys, so none of them shows through
  private panelGround(): string {
    const panel = CANDIDATES.look?.panel;
    return panel !== undefined && (panel >>> 24) === 0xFF ? css(panel) : this.color('background');
  }

  aboutToDisappear(): void {
    // Typing's, which outlives the page: another took its place with the menu open or a finger down
    Typing.menuOpen = false;
    Typing.pageGone();
    KEY_MOTION.clear();
    MOVING.end();
    this.acts.closePopup();
    this.acts.fingers?.cancel();
    this.sideFingers?.cancel();
    this.filterFingers?.cancel();
    this.wideFingers?.cancel();
    LIVE.gone();
  }

  // the side area beside the docked keys (Android's WideSideKeyboard): a board of its own, its own fingers
  private readonly wideCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private widePainter: ScenePainter | undefined = undefined;
  private wideFingers: KeyFingers<KeyNode> | undefined = undefined;
  private wideTouches: KeyTouches | undefined = undefined;
  private wideScene: Scene | undefined = undefined;
  private readonly wideResolvings: KeyResolvings = new KeyResolvings();
  private wideTurns: CornerTurns | undefined = undefined;
  private widePressed: KeyNode | undefined = undefined;
  private widePx: number[] = [0, 0];
  private wideVp: number[] = [0, 0];
  @Local wideColumns: ScrollSide[] = [];

  // what shows decides where the keys go (InputView.placement): the window, the letters last, a narrow keyboard
  private placeSplit(): void {
    const over = this.moreShown() || this.editing.open || this.shown.quickList && !this.shown.clipboard;
    const window = this.acts.splitWindow(this.expanded, this.shown.clipboard, over);
    STYLE.placeSplit(window, this.acts.lettersShown(), this.acts.narrowShown(window), this.acts.styleBoard());
  }

  @Monitor('expanded', 'shown.clipboard', 'barState.more', 'editing.open', 'shown.quickList', 'style.settled', 'style.wide',
    'room.underLeft', 'room.underRight')
  splitShownChanged(): void {
    this.placeSplit();
  }

  @Monitor('style.split')
  splitPlaced(): void {
    this.wideFingers?.cancel();
    if (this.columnMenu.side >= WIDE_COLUMN) {
      this.columnMenu.close();
    }
    this.buildWide();
    this.layOutBar();
    this.drawBar();
  }

  private buildWide(): void {
    const p = this.style.split;
    const name = p?.areaKind === 'Pad' ? WIDE_PAD : p?.areaKind === 'Columns' ? WIDE_COLUMNS : '';
    const apps = this.acts.layouts.get(name);
    const theme = this.acts.theme;
    if (apps === undefined || theme === undefined || this.widePx[0] <= 0 || this.widePx[1] <= 0) {
      this.wideScene = undefined;
      this.wideColumns.forEach((_: ScrollSide, i: number) => LIVE.none(`column:${WIDE_COLUMN + i}`));
      this.wideColumns = [];
      LIVE.none('wide');
      return;
    }
    const settings = Typing.keySettings();
    const punctuation = this.acts.punctuation;
    this.wideScene = this.acts.areaScene(name, apps, (layout: SceneLayout) => {
      // its keys' marks and the user's swipes on them, as any board's (num/7 is the number pad's 7)
      const keys = this.wideResolvings.of(layout, settings, false, false);
      const state = keysState(settings, false, punctuation, false, undefined);
      keys?.setState(state);
      const env = new Env(this.widePx[0], this.widePx[1], this.getUIContext().vp2px(1), this.shown.dark, 'none',
        nameOf(this.shown.im), false, keys === null ? undefined : JSON.parse(keys.marks()) as Object);
      env.texts.shows(punctuation);
      env.texts.alts = keys?.readings() ?? {};
      env.compact = PANEL_ROOM.compact;
      this.wideTurns = keys === null ? undefined : new CornerTurns(keys, state, env,
        (json: string) => buildScene(theme, layout, json, this.acts.measurer, (t: Lacking) => this.measure(t)).scene);
      return env;
    });
    const nodes = this.wideScene?.keys ?? [];
    this.wideTouches?.setSwipes(settings.keySwipes);
    this.wideFingers?.keys(nodes, nodes.map((k: KeyNode) => this.acts.touchKey(k, '', k.shortcut)));
    const ui = this.getUIContext();
    const vp = (b: Box): Box => new Box(ui.px2vp(b.left), ui.px2vp(b.top), ui.px2vp(b.right), ui.px2vp(b.bottom));
    this.wideColumns = (this.wideScene?.slots ?? []).filter((s) => s.kind === 'scroll')
      .map((s) => new ScrollSide(vp(s.bounds), vp(s.face(nodes)), scrollShown(settings, 'scroll', s.list,
        this.shown.field, '', false, punctuation, Typing.inPassword()) ?? [], Math.max(1, s.show ?? 1), s.across));
    this.speak();
    this.drawWide();
    LIVE.show('wide', this.wideTurns?.templates() ?? [], this.wideTurns?.clock ?? 0, () => {
      if (this.wideScene !== undefined && this.wideTurns !== undefined && this.wideTurns.turned(this.wideScene, () => {}).length > 0) {
        this.speak();
        this.drawWide();
      }
    });
    this.wideColumns.forEach((_: ScrollSide, i: number) => this.tellColumn(WIDE_COLUMN + i));
  }

  private drawWide(): void {
    const scene = this.wideScene;
    const painter = this.widePainter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    painter.width = this.widePx[0];
    painter.height = this.widePx[1];
    this.wideCtx.clearRect(0, 0, this.widePx[0], this.widePx[1]);
    painter.drawAll(scene.base);
    // the columns' middle is the keyboard's, which this canvas lies over
    const sides = this.wideSides();
    if (sides.length > 1) {
      const px = (vp: number): number => this.getUIContext().vp2px(vp);
      this.wideCtx.clearRect(px(sides[0]), 0, px(sides[1] - sides[0]), this.widePx[1]);
    }
    for (const k of scene.keys) {
      painter.drawAll(k.ops(k === this.widePressed));
    }
    for (const sl of scene.slots) {
      painter.drawAll(sl.ops);
    }
  }

  // ordinary keys: a tap is the board's own key's (the pad's 7 the number pad's), a swipe its command or text
  private wideAct(key: KeyNode, act: TouchAct): void {
    switch (act.kind) {
      case 'pressed':
        this.widePressed = act.n === 1 ? key : undefined;
        this.acts.pressedOn(this.acts.wideDown, act);
        break;
      case 'feel':
        if (act.n === 1) {
          KeyFeedback.buzz(true);
        } else {
          KeyFeedback.press(key.sound, key.kind, key.ownSound);
        }
        break;
      case 'click': {
        const send = key.actions.get('send') ?? '';
        this.acts.inTurn(this.acts.inkAction(send), () => this.acts.act(key, send));
        break;
      }
      case 'command':
        this.acts.inTurn('other', () => this.acts.command(act.text));
        break;
      case 'press':
        this.acts.inTurn('engine', () => this.acts.press(act.text));
        break;
      case 'text':
        this.acts.itemInTurn(act.text, 'as-is');
        break;
      default:
        break;
    }
  }


  // the page's own part of letting go: KeyboardActs lets go of the keys' fingers and popup
  private letGoPage(): void {
    this.sideFingers?.cancel();
    this.filterFingers?.cancel();
    this.wideFingers?.cancel();
    this.expanded = false;
    this.picker = [];
    KEYBOARD_PICKER.close();
    this.closeMenu();
    this.columnMenu.close();
    this.draw();
  }

  // the keys' scene and what they do, drawn here
  private readonly acts: KeyboardActs = new KeyboardActs({
    built: (scene: Scene, settings: Settings, ime: string, punctuation: Record<string, string>) => {
      this.built(scene, settings, ime, punctuation);
      this.tellPanel();
    },
    draw: (around?: Box) => {
      this.draw(around);
      if (around !== undefined) {
        this.speak();
      }
    },
    bare: () => this.columnsBare() && !this.shown.quickList,
    drawPops: (pops: DrawnPop[]) => this.drawPops(pops),
    clearPop: () => this.clearPop(),
    trail: (line: number[]) => this.trail(line),
    pick: (rows: string[], adds: boolean) => {
      this.otherKeyboards = adds || rows.length === 0 ? [] : otherKeyboards();
      this.pickerAdds = adds;
      this.picker = rows;
    },
    openSymbols: () => this.openSymbols(),
    barHeight: () => this.barPxHeight,
    measure: (t: Lacking) => this.measure(t),
    image: (file: string) => this.themeAssets?.image(file),
    heard: () => {}
  });
  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  // under the bar: the keyboard's ground and the bar's own, as Android's board and SceneBar.background
  private readonly barCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  // the code row's part of the bar's ground, for the toolbar over both
  private readonly rowCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  @Local emoji: EmojiState = EMOJI_PANEL;
  private barPxHeight: number = 0;
  @Local barBase: SceneBarBase | null = null;
  @Local pickerLook: ScenePickerLook | undefined = undefined;
  @Local room: PanelRoom = PANEL_ROOM;
  // the keys' canvas as last laid out, in vp
  private areaVp: number[] = [0, 0];
  @Local pet: PetHost = PET;
  @Local style: KeyboardStyle = STYLE;
  @Local voiceBoard: VoiceBoard = VOICE_BOARD;
  @Local now: NowShown = NOW;
  private themeText: string = '';
  // the theme themeText is (DrawnTheme.key)
  private themeKey: string = '';
  // the nine keys' side column in vp, its face the scene's
  @Local nineSlot: Box | undefined = undefined;
  @Local nineFace: Box | undefined = undefined;
  // what the nine keys' column shows (the syllables, or which list): another starts it from its first item
  private nineShows: string = '';
  private painter: ScenePainter | undefined = undefined;
  private themeAssets: ThemeFiles | undefined = undefined;
  private loggedKeys: string = '';
  // over the keys while they are written on
  private readonly inkCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private written: SceneWritten | null = null;
  // over the bar and the keys: the pressed key's bubble or its long press's keys, drawn by their own painter
  private readonly popCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private popPainter: ScenePainter | undefined = undefined;
  // the symbol panel's two slots in vp, where the scene left them empty to be drawn here; undefined on another board
  @Local heldSymbols: string[] = [];
  @Local barState: ToolbarState = TOOLBAR;
  @Local barIcons: Map<string, IconData> = new Map();
  private icons: Map<string, IconData> = new Map();
  // the bar's own pictures where the theme has none of the name
  private readonly barOnly: Map<string, IconData> = new Map();
  @Local categoriesSlot: Box | undefined = undefined;
  @Local gridSlot: Box | undefined = undefined;
  // the `scroll` slots' lists in vp (the number pad's side column), their faces the scene's
  @Local scrollColumns: ScrollSide[] = [];
  @Local columnMenu: ColumnMenu = new ColumnMenu();
  private readonly columnScrollers: Scroller[] = [];
  private readonly wideScrollers: Scroller[] = [];
  // the side's categories, the recently used first (SymbolPanel.RECENT); the one shown and its symbols, the recently
  // used as they were when it was shown, so a pick does not move them under the finger
  private readonly categories: SymbolCategory[] = [RECENT_CATEGORY, ...SYMBOLS];
  @Local category: number = 0;
  @Local shownSymbols: string[] = [];
  @Local recentEmpty: boolean = true;
  private readonly symbolKey: SceneLayout = new SceneLayout(SYMBOL_KEY, {});
  private symbolPanel: SymbolPanel | undefined = undefined;
  private symbolStore: SymbolStore | undefined = undefined;
  @Local colors: Record<string, number> = {};
  private readonly symbols: Scroller = new Scroller();

  // what the screen reader finds on the keys drawn, none while there is none
  @Local spokenKeys: SpokenKey[] = [];

  @Monitor('expanded')
  speak(): void {
    const scene = this.expanded ? this.sideScene : this.acts.scene;
    if (!TouchGuide.on() || scene === undefined) {
      if (this.spokenKeys.length > 0) {
        this.spokenKeys = [];
      }
      return;
    }
    const side = this.expanded;
    const click = (key: KeyNode): void => {
      const b = key.bounds;
      const act: TouchAct = { key: 0, kind: 'click', x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2, n: 0, text: '' };
      KeyFeedback.press(key.sound, key.kind, key.ownSound);
      if (side) {
        this.sideAct(key, act);
      } else {
        this.acts.keyAct(key, act);
      }
    };
    const filters = side ? this.filterScene : undefined;
    try {
      // a side's keys have no swipes of their own
      const actions = (key: KeyNode): SpokenAction[] => side ? [] : (this.acts.fingers?.actions(key) ?? []).map((a: SwipeAction) => {
        const action: SpokenAction = { words: a.words, run: () => this.acts.fingers?.runAction(key, a.way) };
        return action;
      }).concat(side || !this.acts.listEdited(key) || this.acts.listOf(key) === undefined ? [] :
        [{ words: popupPencilWords(), run: () => this.acts.editList(key.shortcut ?? '') }]);
      // docked keys start past the room the split leaves at their left
      const left = this.style.splitLeft();
      const keys = spoken(this.spokenKeys, scene.keys, this.acts.shownBoard() === 'Number',
        (side ? this.acts.pxWidth - this.sidePxWidth : 0) + left, this.barPxHeight, click, actions);
      const filtered = filters === undefined || this.filters === 0 ? keys : keys.concat(spoken(this.spokenKeys, filters.keys,
        false, left, this.barPxHeight + this.sidePxHeight, (key: KeyNode): void => {
          const b = key.bounds;
          KeyFeedback.press(key.sound, key.kind, key.ownSound);
          this.filterAct(key, { key: 0, kind: 'click', x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2, n: 0, text: '' });
        }, () => [], 'filter:'));
      const wide = this.wideScene;
      const area = this.style.split;
      this.spokenKeys = side || wide === undefined || area === undefined ? filtered : filtered.concat(spoken(this.spokenKeys,
        wide.keys, false, this.getUIContext().vp2px(area.areaX), this.barPxHeight, (key: KeyNode): void => {
          const b = key.bounds;
          KeyFeedback.press(key.sound, key.kind, key.ownSound);
          this.wideAct(key, { key: 0, kind: 'click', x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2, n: 0, text: '' });
        }, () => [], 'wide:'));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'speech: %{public}s', (e as Error).message);
    }
  }

  aboutToAppear(): void {
    TouchGuide.follow(() => {
      this.speak();
      Typing.tellWriting();
    });
    Typing.inkDrawn = () => this.drawInk();
    KEY_MOTION.redraw = (around: Box) => this.draw(around);
    MOVING.changed = () => this.pictureMoves();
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
      this.icons = icons;
      this.paintersAt(this.getUIContext().vp2px(1));
      const bar = JSON.parse(textOf(res, BAR_ICONS)) as BarIconsFile;
      Object.keys(bar.toolbarFallback).forEach((k: string) => this.barOnly.set(k, bar.toolbarFallback[k]));
      this.acts.load(res);
      const fragments = this.acts.fragments;
      this.sideLayout = new SceneLayout(textOf(res, SIDE), fragments);
      this.filterLayout = new SceneLayout(textOf(res, FILTER_BAR), fragments);
      const density = this.getUIContext().vp2px(1);
      this.acts.start(density);
      this.fingersAt(density);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s %{public}s', (e as Error).message, (e as Error).stack);
    }
    this.loadTheme();
  }

  // the painters' density: a fold may change it, and the theme's pictures are cut for it
  private paintersAt(density: number): void {
    const icons = this.icons;
    this.painter = new ScenePainter(this.ctx, icons, density);
    this.popPainter = new ScenePainter(this.popCtx, icons, density);
    this.sidePainter = new ScenePainter(this.sideCtx, icons, density);
    this.filterPainter = new ScenePainter(this.filterCtx, icons, density);
    this.widePainter = new ScenePainter(this.wideCtx, icons, density);
    [this.painter, this.popPainter, this.sidePainter, this.filterPainter, this.widePainter].forEach((p: ScenePainter) => {
      p.assets = this.themeAssets ?? new NoAssets();
    });
  }

  // the other boards' fingers, whose slop is in px of the density they are made at
  private fingersAt(density: number): void {
    this.sideFingers?.cancel();
    this.filterFingers?.cancel();
    this.wideFingers?.cancel();
    try {
      const live = (): TouchLive => this.acts.live();
      const field = (): string => this.acts.fieldNow();
      // what failed can quote what was typed
      const failed = (e: Object): void => {
        hilog.error(DOMAIN, TAG, 'touch: %{private}s', (e as Error).message);
      };
      const side: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.sideAct(key, act),
        board: () => {},
        field: field,
        failed: failed,
        done: () => this.drawSide()
      };
      this.sideFingers = new KeyFingers<KeyNode>(new KeyTouches(density), Clock.current, side);
      const filters: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.filterAct(key, act),
        board: () => {},
        field: field,
        failed: failed,
        done: () => this.drawFilters()
      };
      this.filterFingers = new KeyFingers<KeyNode>(new KeyTouches(density), Clock.current, filters);
      const wide: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.wideAct(key, act),
        board: () => {},
        field: field,
        failed: failed,
        done: () => this.drawWide()
      };
      this.wideTouches = new KeyTouches(density);
      this.wideFingers = new KeyFingers<KeyNode>(this.wideTouches, Clock.current, wide);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'touch: %{public}s', (e as Error).message);
    }
  }

  // the theme's colours are picked for light or dark when it is read
  // the bar's words leave a pet its room
  @Monitor('pet.reachStart', 'pet.reachEnd')
  petRoomChanged(): void {
    this.layOutBar();
  }

  @Monitor('shown.theme', 'shown.dark')
  themeChanged(): void {
    if (this.acts.theme !== undefined && this.loadTheme()) {
      this.acts.rebuild();
      this.buildSide();
      this.buildFilters();
      this.buildWide();
      this.drawInk();
    }
  }

  // one that does not load leaves the theme before it, or the built-in one
  private loadTheme(): boolean {
    const drawn = Typing.drawnTheme;
    try {
      this.useTheme(drawn);
      return true;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'theme: %{public}s', (e as Error).message);
    }
    if (this.acts.theme === undefined && drawn.dir.length > 0) {
      try {
        this.useTheme(new DrawnTheme('pixel', drawn.dark, '', 'pixel'));
        return true;
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'theme: %{public}s', (e as Error).message);
      }
    }
    return false;
  }

  // what the bar and the panels take from the theme in the window as it is
  private sceneLooks(theme: SceneTheme): void {
    const scenes = CANDIDATES.scened(theme, this.landscape());
    this.barBase = theme.barBase(scenes);
    PANEL_ROOM.rowLook(theme.systemRowLook(scenes, this.colors['background'] ?? 0) ?? undefined);
    this.written = theme.written(scenes);
    this.pickerLook = theme.pickerLook(true, scenes) ?? undefined;
  }

  private scenesMoved(): void {
    if (this.acts.theme === undefined || !CANDIDATES.scenesMoved(this.landscape())) {
      return;
    }
    this.sceneLooks(this.acts.theme);
    this.widths.clear();
    PANEL_ROOM.themed(CANDIDATES.look);
  }

  private useTheme(drawn: DrawnTheme): void {
    const own = drawn.dir.length > 0;
    if (drawn.key !== this.themeKey) {
      const res = Typing.resourcesOf();
      this.themeText = own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) :
        res === undefined ? '' : textOf(res, `scene/${drawn.name}.xml`);
    }
    const theme = new SceneTheme(this.themeText, drawn.dark, {}, {}, own ? drawn.dir : undefined);
    const colors = theme.colors();
    const loading = drawn.key !== this.themeKey;
    if (loading) {
      // the system's image and font code reads the pack's files from here on; a keyboard loaded unseen (the system's
      // restart after a stop) marks nothing: reclaimed so, it did not end drawing, and awaitThemeFrame marks it as it shows
      if (Typing.shown.showing) {
        Typing.themes.begin(drawn, this.landscape());
      }
      // a size is told by the font's name, which is another font in another theme
      this.acts.measurer = new SceneMeasurer();
      const fonts = this.getUIContext().getFont();
      const before = this.themeAssets;
      this.themeAssets = own ? new ThemeFiles(theme.fonts(), theme.icons(), (family: string, file: string) => {
        fonts.registerFont({ familyName: family, familySrc: `file://${file}` });
      }) : undefined;
      [this.painter, this.popPainter, this.sidePainter, this.filterPainter, this.widePainter].forEach((p: ScenePainter | undefined) => {
        if (p !== undefined) {
          p.assets = this.themeAssets ?? new NoAssets();
        }
      });
      before?.release();
      this.themeKey = drawn.key;
      this.acts.brings(own ? drawn.dir : undefined);
      ThemeSounds.use(drawn.key, () => theme.sounds());
      this.readySoundsDrawn();
      KEY_EFFECTS.stop();
    }
    const picture = theme.picture();
    this.themeAssets?.show(picture);
    MOVING.use(drawn.key, picture?.moving, picture?.brightness ?? 100);
    const named = new Map<string, IconData>();
    this.icons.forEach((icon: IconData, name: string) =>
      named.set(name, this.themeAssets?.outline(name) ?? this.barOnly.get(name) ?? icon));
    this.barIcons = named;
    this.acts.useTheme(theme);
    PET.run = (command: string) => this.acts.command(command);
    PET.use(theme, drawn.key, this.landscape());
    this.colors = colors;
    this.sceneLooks(theme);
    STYLE.themed(theme, drawn.dark);
    this.widths.clear();
    PANEL_ROOM.themed(CANDIDATES.look);
    this.layOutBar();
  }

  private themeDrawn(key: string, shown: boolean): void {
    if (Typing.drawnTheme.key === key) {
      Typing.themes.done(shown);
    }
  }

  // the canvas's commands are rasterised by the frames after they are given; a hidden keyboard may have none, and an
  // end then is not the theme's
  private awaitThemeFrame(): void {
    const drawn = Typing.drawnTheme;
    if (drawn.key === this.themeKey && Typing.shown.showing && Typing.themes.begin(drawn, this.landscape())) {
      const ui = this.getUIContext();
      ui.postDelayedFrameCallback(new AfterFrame(() => this.themeDrawn(drawn.key, true)), THEME_FRAME_MS);
    }
  }

  // after the theme's first frame, not before or in it; a hidden keyboard has none, and is not waited for
  private readySoundsDrawn(): void {
    if (Typing.shown.showing) {
      this.getUIContext().postDelayedFrameCallback(new AfterFrame(() => KeyFeedback.readySounds()), THEME_FRAME_MS);
    } else {
      setTimeout(() => KeyFeedback.readySounds(), 0);
    }
  }

  private measure(t: Lacking): SceneSize {
    return measured(this.ctx, t, this.painter?.assets.family(t.font) ?? FAMILY);
  }

  // a fold can change the screen's density and leave the keys' size in vp as it was, which no area change tells
  @Monitor('room.density')
  densityChanged(): void {
    if (this.areaVp[0] > 0) {
      this.sized();
    }
  }

  // 悬浮语音键盘 stands aside for whatever opens in the keys' place
  @Monitor('shown.clipboard', 'shown.quick', 'shown.quickList', 'editing.open', 'barState.more', 'picker', 'keyboardPicker.rows')
  tellPanel(): void {
    const board = this.acts.board;
    VOICE_BOARD.panelChanged(this.shown.clipboard || this.shown.quick || this.shown.quickList || this.editing.open || this.moreShown() ||
      this.picker.length > 0 || this.keyboardPicker.rows.length > 0 || isPanel(board) || board === 'Symbol' ||
      board === 'Number' && !this.shown.numberField);
  }

  private sized(): void {
    // gone under 悬浮语音键盘
    if (this.areaVp[0] <= 0) {
      return;
    }
    const density = this.getUIContext().vp2px(1);
    const anew = density !== this.acts.density && this.painter !== undefined;
    if (anew) {
      this.paintersAt(density);
      this.fingersAt(density);
    }
    this.acts.densityIs(density);
    this.acts.pxWidth = Math.round(this.getUIContext().vp2px(this.areaVp[0]));
    this.acts.pxHeight = Math.round(this.getUIContext().vp2px(this.areaVp[1]));
    this.layOutBar();
    this.acts.rebuild();
    // the other boards' new fingers have no keys until built, and their canvases' px are the old density's
    if (anew) {
      this.sideSized();
      this.filtersSized();
      this.widePx = this.pxOf(this.wideVp);
      this.buildSide();
      this.buildFilters();
      this.buildWide();
    }
  }

  private pxOf(vp: number[]): number[] {
    const ui = this.getUIContext();
    return [Math.round(ui.vp2px(vp[0])), Math.round(ui.vp2px(vp[1]))];
  }

  private sideSized(): void {
    const px = this.pxOf(this.sideVp);
    this.sidePxWidth = px[0];
    this.sidePxHeight = px[1];
  }

  private filtersSized(): void {
    const px = this.pxOf(this.filterVp);
    this.filterPxWidth = px[0];
    this.filterPxHeight = px[1];
  }

  @Monitor('style.floating', 'style.textScale', 'style.resize', 'style.settled')
  styleChanged(): void {
    this.acts.rebuild();
  }

  @Monitor('shown.layouts')
  layoutsChanged(): void {
    this.acts.layoutsChanged();
  }

  /** The keys, or those reaching into [around] (px) with the rest left as drawn: a press's motion each frame. */
  private draw(around?: Box): void {
    const scene = this.acts.scene;
    const painter = this.painter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    const started = nowMs();
    if (around === undefined) {
      this.awaitThemeFrame();
    }
    painter.width = this.acts.pxWidth;
    painter.height = this.acts.pxHeight;
    painter.pictureTop = this.rowPx() + this.barPxHeight;
    painter.pictureHeight = painter.pictureTop + this.acts.pxHeight;
    painter.alpha = 1;
    const c = this.ctx;
    const into = (b: Box, reach: number): boolean => around === undefined ||
      (b.right + reach > around.left && b.left - reach < around.right &&
        b.bottom + reach > around.top && b.top - reach < around.bottom);
    if (around !== undefined) {
      c.save();
      c.beginPath();
      c.rect(around.left, around.top, around.width, around.height);
      c.clip();
      c.clearRect(around.left, around.top, around.width, around.height);
    } else {
      c.clearRect(0, 0, this.acts.pxWidth, this.acts.pxHeight);
    }
    painter.drawAll(scene.base);
    const pressed = Array.from(this.acts.pressed.values());
    const allowed = KEY_EFFECTS.on(Typing.settingsNow().fx);
    const now = Date.now();
    for (const k of scene.keys) {
      if (!into(k.bounds, k.reach())) {
        continue;
      }
      const fade = this.shown.writing && this.acts.writesOn(k) ? this.written?.faded ?? 1 : 1;
      painter.faded = fade;
      const down = pressed.some((p: KeyNode) => p.id === k.id && p.bounds.left === k.bounds.left);
      const m = allowed ? KEY_MOTION.at(k, now) : undefined;
      if (m === undefined) {
        painter.drawAll(k.ops(down));
        continue;
      }
      if (!down) {
        painter.drawAll(k.ops(false));
      }
      if (down || m.releasing) {
        this.drawMoved(painter, k, m, fade);
      }
    }
    painter.faded = 1;
    for (const s of scene.slots) {
      if (into(s.bounds, reachOf(s.bounds, s.ops))) {
        painter.drawAll(s.ops);
      }
    }
    if (around !== undefined) {
      c.restore();
    }
    // the canvas's commands recorded, not yet rasterised: that is the render thread's
    hilog.debug(DOMAIN, TAG, 'scene: drawn in %{public}s ms', (nowMs() - started).toFixed(2));
  }

  // its pressed face scaled about the key's centre, sunk and faded as [m] says, as Android's applyMotion
  private drawMoved(painter: ScenePainter, k: KeyNode, m: Moved, fade: number): void {
    const c = this.ctx;
    const x = k.bounds.centerX;
    const y = k.bounds.centerY;
    c.save();
    c.translate(x, y + m.sink);
    c.scale(m.scale, m.scale);
    c.translate(-x, -y);
    c.globalAlpha = m.alpha;
    painter.faded = fade * m.alpha;
    painter.alpha = m.alpha;
    painter.drawAll(k.ops(true));
    c.restore();
    painter.faded = fade;
    painter.alpha = 1;
  }

  // over the moving picture all that shows it is see-through (Android's PictureHost.play)
  private pictureMoves(): void {
    this.themeAssets?.seeThrough(MOVING.on);
    this.drawBar();
    this.draw();
    this.drawSide();
    this.drawFilters();
    this.drawWide();
  }

  // Android's bar over its board: the keyboard's picture where the scene fills the keyboard with it (else the
  // background colour), then the bar's own ground over that, if any
  private drawBar(): void {
    this.drawGround(this.barCtx, this.rowPx(), this.barPxHeight);
    this.drawGround(this.rowCtx, 0, this.rowPx());
  }

  // [h] px of it from [top] down
  private drawGround(c: CanvasRenderingContext2D, top: number, h: number): void {
    const w = this.barPxWidth();
    if (w <= 0 || h <= 0) {
      return;
    }
    c.clearRect(0, 0, w, h);
    if (!MOVING.on) {
      c.fillStyle = css(this.colors['background'] ?? 0);
      c.fillRect(0, 0, w, h);
    }
    const board = this.acts.scene?.base.find((op) => op instanceof PictureOp) as PictureOp | undefined;
    if (board !== undefined) {
      this.drawPicture(c, top, h, [board.blurDp, board.brightness, board.over]);
    }
    const b = this.barBase;
    if (b === null) {
      return;
    }
    if (!b.picture || !this.drawPicture(c, top, h, [b.blurDp, b.brightness, b.over])) {
      c.fillStyle = css(b.color);
      c.fillRect(0, 0, w, h);
    }
  }

  // the bar's part of the picture over the whole keyboard; false with none to draw
  private drawPicture(c: CanvasRenderingContext2D, top: number, h: number, how: (number | undefined)[]): boolean {
    const whole = this.rowPx() + this.barPxHeight + this.acts.pxHeight;
    const w = this.barPxWidth();
    const p = this.themeAssets?.picture(how[0], how[1], w, whole, this.getUIContext().vp2px(1));
    if (p === undefined) {
      return false;
    }
    c.drawImage(p, 0, -top, w, whole);
    if (how[2] !== undefined) {
      c.fillStyle = css(how[2]);
      c.fillRect(0, 0, w, h);
    }
    return true;
  }

  // the bar spans the keyboard where split docks the keys at a side
  private barPxWidth(): number {
    return this.acts.pxWidth + this.style.splitLeft() + this.style.splitRight();
  }

  // what the scene leaves to the page: its slots in vp, the screen reader's keys, the keys and the bar drawn
  private built(scene: Scene, settings: Settings, ime: string, punctuation: Record<string, string>): void {
    // a debug build's alone: a release says nothing in the system log of when a layout (a password's, numbers) shows
    if (BuildProfile.DEBUG) {
      this.logKeys(scene);
    }
    const ui = this.getUIContext();
    const vp = (b: Box): Box => new Box(ui.px2vp(b.left), ui.px2vp(b.top), ui.px2vp(b.right), ui.px2vp(b.bottom));
    const slot = (kind: string): Box | undefined => {
      const s = scene.slots.find((s) => s.kind === kind);
      return s === undefined ? undefined : vp(s.bounds);
    };
    const nine = scene.slots.find((s) => s.kind === 'nine-side');
    this.categoriesSlot = slot('symbol-categories');
    const nineCame = this.nineSlot === undefined && nine !== undefined;
    this.nineSlot = slot('nine-side');
    if (nineCame) {
      this.nineSideChanged();
    }
    this.nineFace = nine === undefined ? undefined : vp(nine.face(scene.keys));
    this.gridSlot = slot('symbol-grid');
    CANDIDATES.panel(this.gridSlot !== undefined);
    this.scrollColumns = scene.slots.filter((s) => s.kind === 'scroll')
      .map((s) => new ScrollSide(vp(s.bounds), vp(s.face(scene.keys)), scrollShown(settings, 'scroll', s.list,
        this.shown.field, ime, false, punctuation, Typing.inPassword()) ?? [], Math.max(1, s.show ?? 1), s.across));
    this.tellColumns();
    this.placeSplit();
    this.speak();
    this.draw();
    this.drawBar();
  }

  // GlideInput's trail, over the bar and the keys
  private trail(line: number[]): void {
    this.clearPop();
    if (line.length === 0) {
      return;
    }
    const c = this.popCtx;
    c.save();
    c.globalAlpha = TRAIL_ALPHA;
    c.strokeStyle = css(this.colors[this.acts.tonesDrawn() ? 'keyText' : 'accentKey'] ?? 0);
    c.lineWidth = this.acts.px(TRAIL_DP);
    c.lineCap = 'round';
    c.lineJoin = 'round';
    c.beginPath();
    c.moveTo(line[0], line[1] + this.room.above + this.barPxHeight);
    for (let i = 2; i < line.length; i += 2) {
      c.lineTo(line[i], line[i + 1] + this.room.above + this.barPxHeight);
    }
    c.stroke();
    c.restore();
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

  private touched(event: TouchEvent, fingers: KeyFingers<KeyNode> | undefined): void {
    const ui = this.getUIContext();
    const time = event.timestamp / 1e6;
    const changed = event.changedTouches.length > 0 ? event.changedTouches : event.touches.slice(0, 1);
    const each = (touches: TouchObject[], f: (id: number, x: number, y: number) => void): void =>
      touches.forEach((t: TouchObject) => f(t.id, ui.vp2px(t.x), ui.vp2px(t.y)));
    if (event.type === TouchType.Down) {
      this.acts.beforeDown(nowMs() - time);
      const all = event.touches.map((t: TouchObject) => t.id);
      each(changed, (id, x, y) => {
        if (fingers === this.acts.fingers) {
          KEY_EFFECTS.touchedAt(x, y);
        }
        fingers?.down({ id: id, x: x, y: y }, time, all);
      });
    } else if (event.type === TouchType.Move) {
      const points = (touches: TouchObject[]): TouchPoint[] => {
        const at: TouchPoint[] = [];
        each(touches, (id, x, y) => at.push({ id: id, x: x, y: y }));
        return at;
      };
      const past = this.acts.glides || this.acts.strokeLift !== undefined || this.shown.writing ?
        event.getHistoricalPoints().map((h: HistoricalPoint) => h.touchObject) : [];
      fingers?.moved(points(event.touches), points(past), time);
    } else if (event.type === TouchType.Up) {
      each(changed, (id, x, y) => fingers?.up({ id: id, x: x, y: y }, time));
    } else if (event.type === TouchType.Cancel) {
      fingers?.cancel();
    }
    if (this.acts.inkStale) {
      this.drawInk();
    }
  }

  @Monitor('shown.writing', 'shown.plain', 'shown.tables')
  shapeChanged(): void {
    this.acts.shapeChanged();
  }

  // the scene's columns are part of its keys, as Android's ScrollColumn is of the keyboard view: a panel over the keys
  // (⋯'s, the expanded candidates, the clipboard, text editing) hides them too
  private columnsBare(): boolean {
    return !this.shown.clipboard && !this.expanded && !this.moreShown() && !this.editing.open;
  }

  // a column's menu hidden under a panel would come back stale when the panel closes
  @Monitor('shown.clipboard', 'expanded', 'barState.more', 'editing.open')
  columnsCovered(): void {
    if (!this.columnsBare()) {
      this.columnMenu.close();
    }
  }

  // no panel over them
  private lettersBare(): boolean {
    return !this.shown.clipboard && !this.expanded && this.gridSlot === undefined && !this.moreShown();
  }

  private drawInk(): void {
    this.acts.inkStale = false;
    const w = this.written;
    if (w === null) {
      return;
    }
    const c = this.inkCtx;
    c.clearRect(0, 0, this.acts.pxWidth, this.acts.pxHeight);
    c.strokeStyle = css(w.color);
    c.lineWidth = w.widthDp * this.getUIContext().vp2px(1);
    c.lineCap = 'round';
    c.lineJoin = 'round';
    Typing.ink?.shown((strokes: number[][], alpha: number) => {
      c.globalAlpha = alpha;
      c.beginPath();
      for (const s of strokes) {
        c.moveTo(s[0], s[1]);
        if (s.length === 2) {
          // a tap a dot
          c.lineTo(s[0] + INK_DOT, s[1]);
        }
        for (let i = 2; i < s.length; i += 2) {
          c.lineTo(s[i], s[i + 1]);
        }
      }
      c.stroke();
    });
  }

  // each finger's, as Android's; a popup over another finger's bubble
  private drawPops(pops: DrawnPop[]): void {
    this.clearPop();
    pops.forEach((p: DrawnPop) => this.drawPop(p));
  }

  private clearPop(): void {
    this.popCtx.clearRect(0, 0, this.acts.pxWidth, this.room.above + this.barPxHeight + this.acts.pxHeight);
  }

  private drawPop(pop: DrawnPop): void {
    const scene = pop.scene;
    const painter = this.popPainter;
    if (painter === undefined) {
      return;
    }
    painter.width = scene.width;
    painter.height = scene.height;
    this.popCtx.save();
    this.popCtx.translate(0, this.room.above);
    const m = pop.motion;
    if (m !== undefined) {
      const at = m.at(Clock.now());
      this.popCtx.translate(m.x, m.y + this.acts.px(at[1]));
      this.popCtx.scale(at[0], at[0]);
      this.popCtx.translate(-m.x, -m.y);
      this.popCtx.globalAlpha = at[2];
      painter.faded = at[2];
      painter.alpha = at[2];
    }
    this.popCtx.translate(pop.left, pop.top);
    painter.drawAll(scene.base);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(false));
    }
    painter.faded = 1;
    painter.alpha = 1;
    this.popCtx.restore();
  }

  private idle(): boolean {
    return CANDIDATES.face === 'idle' && !this.expanded && !this.shown.quick && !this.shown.clipboard;
  }

  // px of the code row the toolbar may stand over
  private rowPx(): number {
    return this.room.toolbarFills && this.style.barUnderRow() ? this.room.code : 0;
  }

  // typed or not, the picture runs through the row the toolbar may take
  @Monitor('room.toolbarFills', 'room.code', 'style.floating', 'style.dockedHandle', 'style.handleTop')
  rowChanged(): void {
    this.draw();
    this.drawBar();
  }

  // the toolbar over the empty code row and the bar
  private filled(): boolean {
    const toolbar = this.idle() && !this.editing.open && !(this.barState.moreTitled && this.moreShown()) &&
      this.emoji.board !== 'Emoji' && this.emoji.board !== 'Emoticon' && toolbarBare();
    const empty = codeLine(this.shown).length === 0 && codeSyllables(this.shown).length === 0;
    return toolbarFills(this.room.toolbarFills, this.rowPx() > 0, empty, toolbar);
  }

  // ⋯'s panel, over the keys: by its button in an idle bar, by its command whatever is on it
  private moreShown(): boolean {
    return this.barState.more && (this.barState.moreTitled && !this.shown.clipboard || this.idle());
  }

  @Monitor('barState.more', 'barState.moreTitled')
  moreCommanded(): void {
    if (!this.barState.more) {
      this.barState.moreTitled = false;
    } else if (this.barState.moreTitled) {
      this.expanded = false;
    }
  }

  @Monitor('shown.opens', 'shown.flips')
  engineOpened(): void {
    this.acts.engineOpened();
  }

  @Monitor('shown.quick')
  quickChanged(): void {
    this.acts.quickChanged();
  }

  @Monitor('shown.letters', 'shown.scheme', 'shown.schemeHints')
  nineChanged(): void {
    if (this.acts.board === 'Text') {
      this.expanded = false;
      this.acts.lettersChanged();
    }
  }

  // a field's start or end lets go of what a finger held
  @Monitor('shown.fieldStarts')
  fieldStarted(): void {
    this.letGoPage();
    this.acts.fieldStarted();
    // here, not in Toolbar: it is not there while the bar shows words
    this.barState.fold.fieldStarted();
    this.barState.fold.dropSum();
    this.barState.more = false;
    this.barState.turns++;
    this.widths.clear();
    // Android's ScrollColumns.toStart: a new field's columns from their first item, its marks the same list or not
    this.nineShows = '';
    this.columnScrollers.forEach((c: Scroller): void => c.scrollTo({ xOffset: 0, yOffset: 0 }));
    this.wideScrollers.forEach((c: Scroller): void => c.scrollTo({ xOffset: 0, yOffset: 0 }));
    // told again: the driver clears the log, and this process may be from before
    this.loggedKeys = '';
    this.acts.rebuild();
  }

  // folded, unfolded or turned: the keys change size under the finger, so it lets go; the code stays (Typing.resized)
  @Monitor('style.resizes')
  resized(): void {
    this.letGoPage();
    this.acts.resized();
  }

  @Monitor('shown.fieldStops', 'shown.hides')
  fieldStopped(): void {
    this.letGoPage();
    this.acts.fieldStopped();
  }

  @Monitor('shown.hides')
  themeHidden(): void {
    Typing.themes.done(false);
  }

  @Monitor('shown.shows')
  showsAgain(): void {
    this.acts.shownAgain();
    this.awaitThemeFrame();
  }

  @Monitor('shown.preedit', 'shown.inking')
  preeditChanged(): void {
    this.acts.preeditChanged();
  }

  // Android's ScrollColumn on the nine side: the syllables offered while typing, the marks else
  private nineSideItems(): ScrollCell[] {
    const syllables = this.shown.preedit.length > 0 && this.shown.syllables.length > 0;
    // the rule reads the input method by name; only English types differently here
    const ime = this.acts.english() || this.acts.shownBoard() === 'EnglishNine' ? 'english' : '';
    const cells = syllables ? undefined : scrollShown(Typing.keySettings(), 'nine-side', undefined, this.shown.field, ime,
      false, this.acts.punctuation, Typing.inPassword());
    return cells ?? this.shown.syllables.map((t: string): ScrollCell => ({ label: t, text: t, how: 'syllable', list: '', index: 0, template: '' }));
  }

  private nineSidePicked(i: number, cell: ScrollCell): void {
    KeyFeedback.press();
    // as tapped: its turn may come after another list's
    if (this.shown.preedit.length > 0 && this.shown.syllables.length > 0) {
      const k = syllableKey(i, this.shown.syllablesId);
      if (k !== null) {
        this.acts.inTurn('engine', () => Typing.key(k));
      }
      return;
    }
    const text = nowTyped(cell.text, cell.template);
    this.acts.inTurn(cell.how === 'key' ? 'engine' : 'other', () => this.acts.typeItem(text, cellCommit(cell)));
  }

  // Android's ScrollRefresh.toStart: another list, or other syllables, from the first item; a list edited keeps its
  // place
  @Monitor('shown.syllables', 'shown.preedit', 'shown.field', 'shown.im')
  nineSideChanged(): void {
    // asked again as its slot comes (built)
    if (this.nineSlot === undefined) {
      return;
    }
    const cells = this.nineSideItems();
    const syllables = this.shown.preedit.length > 0 && this.shown.syllables.length > 0;
    const shows = syllables ? `s:${cells.map((c: ScrollCell) => c.label).join('\n')}` : `l:${cells[0]?.list ?? ''}`;
    if (shows !== this.nineShows) {
      this.nineShows = shows;
      this.columnScroller(NINE_COLUMN).scrollTo({ xOffset: 0, yOffset: 0 });
    }
    this.tellColumn(NINE_COLUMN);
  }

  // the first and last item of each column in view, as its list last said
  private readonly inView: Map<number, number[]> = new Map();

  private columnSeen(side: number, first: number, last: number): void {
    this.inView.set(side, [first, last]);
    this.tellColumn(side);
  }

  // what a column has in view is kept current, unless a panel is over it
  private tellColumn(side: number): void {
    const cells = side === NINE_COLUMN ? (this.nineSlot === undefined ? [] : this.nineSideItems()) : this.columnOf(side)?.cells ?? [];
    const at = this.inView.get(side) ?? [0, side === NINE_COLUMN ? NINE_SIDE_SHOW : this.columnOf(side)?.show ?? 0];
    const seen = side >= WIDE_COLUMN || this.acts.view.bare();
    NOW.labels(`column:${side}`, seen ? cells.slice(at[0], at[1] + 1).map((c: ScrollCell) => c.template) : []);
  }

  private tellColumns(): void {
    this.tellColumn(NINE_COLUMN);
    this.columnsTold = Math.max(this.columnsTold, this.scrollColumns.length);
    for (let side = 0; side < this.columnsTold; side++) {
      this.tellColumn(side);
    }
  }

  // a board before had this many
  private columnsTold: number = 0;

  @Monitor('shown.clipboard', 'expanded', 'barState.more', 'editing.open', 'shown.quickList')
  keysCovered(): void {
    this.acts.tellCorners();
    this.tellColumns();
  }

  @Builder
  nineSide(at: Box, face: Box) {
    List({ scroller: this.columnScroller(NINE_COLUMN) }) {
      ForEach(this.nineSideItems(), (cell: ScrollCell, i: number) => {
        ListItem() {
          Text(this.now.label(cell.template, cell.label))
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width('100%')
            .height((face.bottom - face.top) / NINE_SIDE_SHOW)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .accessibilityText(cellSaid(cell.how, this.now.label(cell.template, cell.label), this.shown.syllablesSaid, i))
            .onClick(() => this.nineSidePicked(i, cell))
            .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.columnHeld(NINE_COLUMN, i, cell)))
            .id(`nine-side-${i}`)
        }
      }, (cell: ScrollCell, i: number) => `${this.shown.syllablesId}:${i}:${cell.template || cell.label}:${cell.how}`)
    }
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .padding(faceInside(at, face))
    .clipContent(ContentClipMode.CONTENT_ONLY)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onTouchIntercept((e: TouchEvent) => this.gapTouched(NINE_COLUMN, e))
    .onClick((e: ClickEvent) => {
      const items = this.nineSideItems();
      const i = this.gapItem(NINE_COLUMN, items.length, NINE_SIDE_SHOW, e.y);
      if (i >= 0) {
        this.nineSidePicked(i, items[i]);
      }
    })
    .onScrollIndex((first: number, last: number) => this.columnSeen(NINE_COLUMN, first, last))
    .onScrollStop(() => this.columnRested(NINE_COLUMN, this.nineSideItems().length, NINE_SIDE_SHOW))
    .id('nine-side')
  }

  // 选择输入法's rows, the enabled input methods; empty while it is not shown
  @Local picker: string[] = [];
  // under them, the other apps' keyboards turned on
  @Local otherKeyboards: OtherKeyboard[] = [];
  // no input method to go to: how to add one, not the list
  @Local pickerAdds: boolean = false;
  @Local keyboardPicker: KeyboardPickerState = KEYBOARD_PICKER;
  // the held candidate's menu and its text
  @Local menu: MenuLine[] = [];
  @Local menuOf: string = '';

  // its head, above the lines; a private field's menu is the head alone
  @Local card: CardHead | undefined = undefined;
  private commitHeld: () => void = () => {};

  private closeMenu(): void {
    this.menu = [];
    this.card = undefined;
  }

  @Monitor('menu', 'card')
  menuChanged(): void {
    Typing.menuOpen = this.menu.length > 0 || this.card !== undefined;
  }

  // Android's InputMethodPickerDialog, and AddMoreInputMethodsPrompt where there is one to switch to: none
  @Builder
  methodPicker() {
    Column({ space: 4 }) {
      Text(this.pickerAdds ? '没有输入法可供切换' : '选择输入法')
        .fontSize(16)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.color('keyText'))
        .padding(8)
      if (!this.pickerAdds) {
        List() {
          ForEach(this.picker, (im: string) => {
            ListItem() {
              Text(nameOf(im))
                .fontSize(18)
                .fontColor(this.color(im === this.shown.im ? 'pageAction' : 'keyText'))
                .width('100%')
                .padding(10)
            }
            .accessibilityGroup(true)
            .accessibilityText(im === this.shown.im ? `${nameOf(im)}，已选` : nameOf(im))
            .onClick(() => {
              this.picker = [];
              this.acts.inTurn('other', () => Typing.chooseMethod(im));
            })
            .id(`pick-${im}`)
          }, (im: string) => im)
          if (this.otherKeyboards.length > 0) {
            ListItem() {
              Divider().color(this.color('keyText')).opacity(0.2)
            }
            ForEach(this.otherKeyboards, (other: OtherKeyboard) => {
              ListItem() {
                Text(other.label).fontSize(18).fontColor(this.color('keyText')).width('100%').padding(10)
              }
              .accessibilityGroup(true)
              .onClick(() => {
                this.picker = [];
                switchKeyboard(other);
              })
              .id(`pick-app-${other.property.name}`)
            }, (other: OtherKeyboard) => other.property.name)
          }
        }
        .layoutWeight(1)
        .scrollBar(BarState.Auto)
      } else {
        Text('您想添加更多输入法吗？').fontSize(15).fontColor(this.color('keyText')).padding(8).layoutWeight(1)
      }
      // on more rows in the system's largest letters
      Flex({ wrap: FlexWrap.Wrap, justifyContent: FlexAlign.SpaceBetween }) {
        Text('取消').fontSize(16).fontColor(this.color('keyText')).padding(10).onClick(() => this.picker = []).id('pick-cancel')
        Text(this.pickerAdds ? '添加' : '输入法')
          .fontSize(16)
          .fontColor(this.color('pageAction'))
          .padding(10)
          .onClick(() => {
            this.picker = [];
            Typing.openMethods();
          })
          .id('pick-settings')
        if (!this.pickerAdds) {
          Text('系统输入法设置')
            .fontSize(16)
            .fontColor(this.color('pageAction'))
            .padding(10)
            .onClick(() => {
              this.picker = [];
              openSystemKeyboards(this.getUIContext().getHostContext(), () => Typing.tell('这台手机打不开系统输入法设置'));
            })
            .id('pick-system')
        }
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(12)
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('background'))
  }

  private held(index: number, text: string, paged: boolean): void {
    if (Typing.marking()) {
      return;
    }
    this.menu = Typing.menu(index, text, paged);
    this.menuOf = text;
    this.card = Typing.card((e: Engine) => e.card(index, text, paged));
    this.commitHeld = () => Typing.pick(index, text);
    if (this.menu.length > 0 || this.card !== undefined) {
      KeyFeedback.buzz(true);
    }
  }

  // Android's CandidateLearningMenu
  @Builder
  candidateMenu() {
    Column() {
      List() {
        ListItem() {
          if (this.card !== undefined) {
            CandidateCard({
              head: this.card,
              textSize: CANDIDATE_TEXT,
              accent: this.color('accentKey'),
              plain: this.color('keyText'),
              faint: this.color('candidateComment'),
              open: () => {
                this.card = Typing.card((e: Engine) => e.cardOpen());
              },
              pick: (row: number) => {
                this.card = Typing.card((e: Engine) => e.cardPick(row));
              },
              back: () => {
                this.card = Typing.card((e: Engine) => e.cardBack());
              },
              commit: () => {
                this.closeMenu();
                this.commitHeld();
              },
              copy: (text: string) => {
                this.closeMenu();
                Typing.copy(text);
              }
            })
          } else {
            Text(this.menuOf)
              .fontSize(16)
              .fontWeight(FontWeight.Medium)
              .fontColor(this.color('keyText'))
              .maxLines(1)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .padding(10)
          }
        }
        ForEach(this.menu, (line: MenuLine) => {
          ListItem() {
            Text(line.label)
              .fontSize(16)
              .fontColor(this.color(line.enabled ? 'keyText' : 'candidateComment'))
              .width('100%')
              .padding(10)
              .id(`menu-${line.id}`)
          }
          .accessibilityGroup(true)
          .enabled(line.enabled)
          .onClick(() => {
            if (line.enabled) {
              this.menu = line.then;
              if (line.then.length === 0) {
                this.card = undefined;
              }
              Typing.menuAct(line.id);
            }
          })
        }, (line: MenuLine) => `${line.id}`)
      }
      .layoutWeight(1)
      .scrollBar(BarState.Auto)
    }
    .alignItems(HorizontalAlign.Start)
    .padding({ left: 12, right: 12 })
    .width(this.card?.character || this.card?.word ? '90%' : '75%')
    .height('100%')
    .backgroundColor(this.color('background'))
    // a tap on the card beside its lines is not one outside it
    .onClick(() => {})
    // nothing to say or do of its own for a reader
    .accessibilityLevel('no')
  }

  // KeyboardWindow.updateAutoCaps, for the letters
  @Monitor('shown.capsTold')
  capsTold(): void {
    this.acts.capsTold();
  }

  @Monitor('shown.im')
  methodChanged(): void {
    this.expanded = false;
    this.acts.methodChanged();
  }

  @Builder
  bar() {
    Stack() {
      if (this.rowPx() > 0) {
        Canvas(this.rowCtx)
          .width('100%')
          .height(`${this.rowPx()}px`)
          .position({ x: 0, y: `${-this.rowPx()}px` })
          .opacity(this.filled() ? 1 : 0)
          .hitTestBehavior(HitTestMode.None)
          .onReady(() => this.drawBar())
      }
      Canvas(this.barCtx)
        .width('100%')
        .height('100%')
        .onAreaChange((_old: Area, now: Area) => {
          this.barPxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
          // the keys' part of the picture and their nodes move with the bar's height
          this.draw();
          this.drawBar();
          this.speak();
        })
      ClipboardBar({ colors: this.colors })
      if (this.editing.open) {
        EditTitle({ colors: this.colors, clipboard: this.barIcons.get('clipboard') })
      } else if (this.barState.moreTitled && this.moreShown()) {
        TitleRow({ title: '', colors: this.colors, back: () => togglePanel() })
      } else if (this.idle()) {
        Toolbar({ colors: this.colors, icons: this.barIcons, openPanel: (board: string) => this.acts.openPanel(board) })
          .width('100%')
          .height(`${this.room.bar + (this.filled() ? this.rowPx() : 0)}px`)
          .position({ x: 0, y: `${this.filled() ? -this.rowPx() : 0}px` })
      } else if (this.categoriesSlot !== undefined && !this.shown.clipboard) {
        TitleRow({ title: '符号', colors: this.colors, back: () => this.acts.closeSymbols() })
      } else if (CANDIDATES.face === 'candidate' && !this.shown.clipboard) {
        CandidateBar({
          accent: this.color('accentKey'), accentText: this.color('accentKeyText'), alt: [this.color('altKey'), this.color('altKeyText')],
          icons: this.barIcons, family: this.family, toggle: () => this.toggleGrid(),
          held: (index: number, text: string) => this.held(index, text, false)
        })
      }
      EmojiTabs({ look: CANDIDATES.tabs })
    }
    .height(`${this.room.bar}px`)
    .width('100%')
  }

  private color(name: string): string {
    return css(this.colors[name] ?? 0xFF808080);
  }

  private sideCategories(_recentEmpty: boolean): SideCategory[] {
    return this.categories.map((c: SymbolCategory, i: number): SideCategory => ({ at: i, category: c }))
      .filter((c: SideCategory) => this.symbolPanel?.shows(c.at, this.recentEmpty) ?? c.at !== RECENT);
  }

  private symbolCell(width: number, height: number): Scene | undefined {
    const theme = this.acts.theme;
    const env = new Env(width, height, this.getUIContext().vp2px(1), this.shown.dark, 'none', '', false, undefined);
    if (theme === undefined) {
      return undefined;
    }
    const built = buildScene(theme, this.symbolKey, JSON.stringify(env), this.acts.measurer, (t: Lacking) => this.measure(t));
    built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'symbol key refused: %{public}s', p.message));
    return built.scene;
  }

  // PickerWindow.onAttached: the panel opens where SymbolPanel says
  // the store opens here, not with the page: before the first unlock its files are not there, and it is memory's
  // until they are (opened again at each panel)
  private openSymbols(): void {
    this.heldSymbols = [];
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
  scrollColumn(side: ScrollSide, at: number) {
    List({ scroller: this.columnScroller(at) }) {
      ForEach(side.cells, (cell: ScrollCell, i: number) => {
        ListItem() {
          Text(this.now.label(cell.template, cell.label))
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width(side.across ? (side.face.right - side.face.left) / side.show : '100%')
            .height(side.across ? '100%' : (side.face.bottom - side.face.top) / side.show)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => this.columnPicked(cell))
            .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.columnHeld(at, i, cell)))
            .id(`side-${cell.label}`)
        }
      }, (cell: ScrollCell, i: number) => `${i}:${cell.template || cell.label}:${cell.how}`)
    }
    .listDirection(side.across ? Axis.Horizontal : Axis.Vertical)
    .position({ x: side.at.left, y: side.at.top })
    .width(side.at.right - side.at.left)
    .height(side.at.bottom - side.at.top)
    .padding(faceInside(side.at, side.face))
    .clipContent(ContentClipMode.CONTENT_ONLY)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onTouchIntercept((e: TouchEvent) => this.gapTouched(at, e))
    .onClick((e: ClickEvent) => {
      const i = this.gapItem(at, side.cells.length, Math.max(1, side.show), side.across ? e.x : e.y);
      if (i >= 0) {
        this.columnPicked(side.cells[i]);
      }
    })
    .onScrollIndex((first: number, last: number) => this.columnSeen(at, first, last))
    .onScrollStop(() => this.columnRested(at, side.cells.length, Math.max(1, side.show)))
  }

  // stopped between two items, an end showed half of one: on to the nearest whole one
  private columnRested(side: number, count: number, show: number): void {
    const at = this.columnFace(side);
    if (at === undefined) {
      return;
    }
    const h = this.columnLength(side, at) / show;
    const scroller = this.columnScroller(side);
    const now = this.columnScrolled(side);
    const to = scrollRestItem(now, h, count, show) * h;
    if (Math.abs(to - now) > 0.5) {
      const across = this.columnAcross(side);
      scroller.scrollTo({ xOffset: across ? to : 0, yOffset: across ? 0 : to, animation: { duration: Typing.settingsNow().fx.lasts(COLUMN_REST_MS) } });
    }
  }

  // a column is one line of items, down or across: its box's start and length that way, and how far it is scrolled
  private columnAcross(side: number): boolean {
    return side !== NINE_COLUMN && (this.columnOf(side)?.across ?? false);
  }

  private columnStart(side: number, b: Box): number {
    return this.columnAcross(side) ? b.left : b.top;
  }

  private columnLength(side: number, b: Box): number {
    return this.columnAcross(side) ? b.right - b.left : b.bottom - b.top;
  }

  private columnScrolled(side: number): number {
    const by = this.columnScroller(side).currentOffset();
    return this.columnAcross(side) ? by.xOffset : by.yOffset;
  }

  // a scroll column's item tapped: typed as it is
  private columnPicked(cell: ScrollCell): void {
    KeyFeedback.press();
    if (cell.how === 'keypad') {
      Typing.keypad(cell.text);
    } else {
      this.acts.typeItem(nowTyped(cell.text, cell.template), cellCommit(cell));
    }
  }

  // clipContent cuts an item's drawing, not its touches: in the gap the list alone takes them
  private gapTouched(side: number, e: TouchEvent): HitTestMode {
    const face = this.columnFace(side);
    const at = this.columnAt(side);
    // the finger that came down, not another held on a key
    const t: TouchObject | undefined = e.changedTouches[0] ?? e.touches[0];
    return face !== undefined && at !== undefined && t !== undefined &&
      inGap(this.columnAcross(side) ? t.x : t.y, this.columnStart(side, at), this.columnStart(side, face), this.columnLength(side, face)) ?
      HitTestMode.Block : HitTestMode.Default;
  }

  // the item a tap at [y] (from the list's start) in a column's gap picks: ColumnGap's gapItem; -1 for none
  private gapItem(side: number, count: number, show: number, y: number): number {
    const face = this.columnFace(side);
    const at = this.columnAt(side);
    if (face === undefined || at === undefined) {
      return -1;
    }
    return columnGapItem(y, this.columnStart(side, at), this.columnStart(side, face), this.columnLength(side, face),
      this.columnScrolled(side), show, count);
  }

  // the nine keys' side column is NINE_COLUMN, the scene's scroll columns from 0, the wide area's from WIDE_COLUMN
  private columnScroller(side: number): Scroller {
    const wide = side >= WIDE_COLUMN;
    const scrollers = wide ? this.wideScrollers : this.columnScrollers;
    const at = wide ? side - WIDE_COLUMN : side + 1;
    while (scrollers.length <= at) {
      scrollers.push(new Scroller());
    }
    return scrollers[at];
  }

  private columnOf(side: number): ScrollSide | undefined {
    return side >= WIDE_COLUMN ? this.wideColumns[side - WIDE_COLUMN] : this.scrollColumns[side];
  }

  private columnAt(side: number): Box | undefined {
    return side === NINE_COLUMN ? this.nineSlot : this.columnOf(side)?.at;
  }

  private columnFace(side: number): Box | undefined {
    return side === NINE_COLUMN ? this.nineFace ?? this.nineSlot : this.columnOf(side)?.face;
  }

  // the list a column shows now: a menu's pick on another's does nothing
  private columnShows(side: number): string | undefined {
    return side === NINE_COLUMN ? this.nineSideItems()[0]?.list : this.columnOf(side)?.cells[0]?.list;
  }

  // ScrollColumn's long press: the menu beside the item, where it is in view
  private columnHeld(side: number, i: number, cell: ScrollCell): void {
    const at = this.columnFace(side);
    if (at === undefined) {
      return;
    }
    const h = this.columnLength(side, at) / (side === NINE_COLUMN ? NINE_SIDE_SHOW : Math.max(1, this.columnOf(side)?.show ?? 1));
    const start = this.columnStart(side, at);
    const from = Math.min(Math.max(start + i * h - this.columnScrolled(side), start), start + this.columnLength(side, at) - h);
    const across = this.columnAcross(side);
    if (this.columnMenu.open(cell, side, across ? at.top : from, across ? new Box(from, at.top, from + h, at.bottom) : undefined)) {
      KeyFeedback.buzz(true);
    }
  }

  private pickSymbol(symbol: string): void {
    if (Typing.keepsRecent()) {
      this.symbolStore?.use(symbol, Typing.habits());
      // locked, the panel stays: the recently used are there to go to now
      this.recentEmpty = this.recentShown().length === 0;
    }
    Typing.text(symbol);
    if (!this.acts.locked) {
      this.acts.fingers?.cancel();
      this.acts.closeSymbols();
    }
  }

  // a card or the gate is over the keyboard: a reader finds nothing under it
  private covered(): boolean {
    return this.picker.length > 0 || this.keyboardPicker.rows.length > 0 || this.menu.length > 0 || this.card !== undefined || this.shown.gate !== undefined;
  }

  // px from the page's left to where the keyboard begins
  private keysLeft(): number {
    return this.room.left + this.room.side + this.style.handLeft() + this.style.splitLeft();
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        Blank().height(`${this.room.above}px`).hitTestBehavior(HitTestMode.None)
        Column() {
          if (this.style.stripAt(true)) {
            FloatingStrip({ colors: this.colors, icons: this.barIcons })
          }
          Stack() {
            // one-handed, all of it at a side (STYLE's hand room), the side buttons beside it
            Stack() {
              MovingGround()
              this.keyboard()
            }
            .width('100%')
            .height('100%')
            .padding({ left: `${this.style.handLeft()}px`, right: `${this.style.handRight()}px` })
            .translate({ x: `${this.style.handShift}px` })
            .scale({ x: this.style.handScale, centerX: `${this.style.handPivot}px` })
            .visibility(this.voiceBoard.shown ? Visibility.None : Visibility.Visible)
            if (this.voiceBoard.shown) {
              VoiceBoardView({
                acts: this.acts, colors: this.colors, icons: this.barIcons, assets: this.themeAssets ?? new NoAssets(),
                themes: `${this.shown.theme}:${this.shown.dark}`
              })
            }
            OneHandedSide({ colors: this.colors, icons: this.barIcons })
          }
          .width('100%')
          .layoutWeight(1)
          .padding({ left: `${this.room.left + this.room.side}px`, right: `${this.room.right + this.room.side}px` })
          .backgroundColor(this.color('background'))
          if (this.style.stripAt(false)) {
            FloatingStrip({ colors: this.colors, icons: this.barIcons })
          }
          Column() {
            Column().width('100%').layoutWeight(1)
            Column().width('100%').height(`${this.room.below}px`).backgroundColor(css(this.room.row?.ground ?? this.colors['background'] ?? 0))
          }
          .width('100%')
          .height(`${this.room.bottom + this.room.below}px`)
          .backgroundColor(css(this.room.row?.underKeys ?? this.colors['background'] ?? 0))
        }
        .width('100%')
        .layoutWeight(1)
        .backgroundColor(this.color('background'))
        .borderRadius(`${this.style.floating ? this.style.cornerVp() : 0}vp`)
        .clip(this.style.floating)
        .border(this.style.frameBorder())
        .shadow(this.style.frameShadow())
      }
      .width('100%')
      .height('100%')
      .onTouch((e: TouchEvent) => PET.keysTouched(e))
      // showing is no traced field: the counts its changes come with are
      PetLayer({
        visible: this.shown.shows + this.shown.hides > 0 && this.shown.showing && !this.voiceBoard.shown && !this.shown.clipboard && !isPanel(this.acts.board) &&
          this.categoriesSlot === undefined,
        lift: this.filled() ? Math.round(this.rowPx() / 2) : 0
      })
      // the band's height only: centred, it would lie over the keys
      Stack({ alignContent: Alignment.TopStart }) {
        OverApp({
          colors: this.colors, ground: stripGround(this.colors['background'] ?? 0, this.barBase?.color ?? 0),
          filled: this.filled(), inset: this.keysLeft(), picked: (key: string) => this.acts.inTurn('engine', () => Typing.key(key))
        })
        Canvas(this.popCtx)
          .width('100%')
          .height('100%')
          .hitTestBehavior(HitTestMode.None)
          // the system refuses a tap on its paste button under any other component
          .visibility(this.shown.clipboard ? Visibility.None : Visibility.Visible)
      }
      .width('100%')
      .height('100%')
      .padding({
        left: `${this.keysLeft()}px`,
        right: `${this.room.right + this.room.side + this.style.handRight() + this.style.splitRight()}px`
      })
      .hitTestBehavior(HitTestMode.Transparent)
      .opacity(this.style.moving ? 0 : 1)
      if (this.style.inZone) {
        DockMark({ accent: this.colors['accentKey'] ?? 0, above: this.room.above })
      }
    }
    // floating, the panel is the screen's width and the page its frame in it; opening, it shrinks from the docked one
    .width(this.style.frameWidth > 0 ? `${this.style.frameWidth}px` : '100%')
    .height(this.style.frameWidth > 0 ? `${this.style.frameHeight + this.room.above}px` : '100%')
    .offset({ x: `${this.style.left}px`, y: `${this.style.frameTop}px` })
    .scale({ x: this.style.scaled[0], y: this.style.scaled[1], centerX: `${this.style.pivot[0]}px`,
      centerY: `${this.style.pivot[1] + this.room.above}px` })
  }

  @Builder
  keyboard() {
    Column() {
      this.bar()
      Stack() {
      Stack() {
        this.keys()
        KeyEffectsLayer()
        if (this.shown.writing && this.lettersBare()) {
          Canvas(this.inkCtx)
            .width('100%')
            .height('100%')
            .hitTestBehavior(HitTestMode.None)
            .onReady(() => this.drawInk())
        }
        if (this.expanded) {
          this.expandedGrid()
        }
        if (this.categoriesSlot !== undefined && this.gridSlot !== undefined) {
          SymbolBoard({
            side: this.categoriesSlot, grid: this.gridSlot, look: this.pickerLook, text: this.colors['keyText'],
            scroll: ((this.colors['keyText'] & 0xFFFFFF) | 0x40000000) >>> 0, categories: this.sideCategories(this.recentEmpty),
            category: this.category, symbols: this.shownSymbols, icons: this.barIcons, assets: this.themeAssets ?? new NoAssets(),
            cell: (w: number, h: number) => this.symbolCell(w, h), themes: `${this.shown.theme}:${this.shown.dark}`,
            scroller: this.symbols, show: (i: number) => this.showCategory(i), pick: (s: string) => this.pickSymbol(s),
            // the recently used are as they were picked
            held: (s: string) => {
              this.heldSymbols = this.category === RECENT ? [] : symbolPopup(s);
              if (this.heldSymbols.length > 0) {
                KeyFeedback.buzz(true);
              }
            }
          })
          if (this.heldSymbols.length > 0) {
            Choices({ colors: this.colors, items: this.heldSymbols, done: (text?: string) => {
              this.heldSymbols = [];
              if (text !== undefined) {
                this.pickSymbol(text);
              }
            } })
          }
        }
        if (this.categoriesSlot === undefined && this.gridSlot !== undefined) {
          EmojiPanel({ colors: this.colors, wide: this.gridSlot.right - this.gridSlot.left, high: this.gridSlot.bottom - this.gridSlot.top })
            .position({ x: this.gridSlot.left, y: this.gridSlot.top })
        }
        if (this.moreShown()) {
          MorePanel({ colors: this.colors, icons: this.barIcons, openPanel: (board: string) => this.acts.openPanel(board) })
        }
        if (this.columnsBare()) {
          ForEach(this.scrollColumns, (side: ScrollSide, i: number) => {
            this.scrollColumn(side, i)
          }, (side: ScrollSide, i: number) => `${i}:${JSON.stringify(side)}`)
          if (this.columnMenu.cell !== undefined && this.columnMenu.side < WIDE_COLUMN &&
            this.columnAt(this.columnMenu.side) !== undefined) {
            ColumnMenuView({
              menu: this.columnMenu, at: this.columnMenu.item ?? this.columnAt(this.columnMenu.side), colors: this.colors,
              pick: (op: string) => runColumnMenu(this.columnMenu, op, this.columnShows(this.columnMenu.side), () => this.acts.rebuild())
            })
          }
          // a builder keeps the values it was first given: made anew where the slot moves (a fold, a turn)
          ForEach(this.nineSlot === undefined ? [] : [this.nineSlot], (at: Box) => {
            this.nineSide(at, this.nineFace ?? at)
          }, (at: Box) => `${at.left}:${at.top}:${at.right}:${at.bottom}:${JSON.stringify(this.nineFace)}`)
        }
        if (this.shown.clipboard) {
          ClipboardPanel({ colors: this.colors })
        }
        if (this.shown.quickList && !this.shown.clipboard) {
          QuickListPanel({ colors: this.colors, held: (index: number, text: string) => this.held(index, text, false) })
        }
        if (this.editing.open) {
          TextEditPanel({ colors: this.colors, icon: this.themeAssets?.outline('backspace') })
        }
        if (this.voiceShown.on) {
          VoiceLayer({ colors: this.colors })
        }
      }
      .width('100%')
      .height('100%')
      .padding({ left: `${this.style.splitLeft()}px`, right: `${this.style.splitRight()}px` })
      // split: the keys docked at a side (Android's board narrowed), the side area and the swap button
      // beside, over the keys' stack, which spans the room it pads
      if (this.style.split !== undefined) {
        this.splitSide()
      }
      }
      .width('100%')
      .layoutWeight(1)
    }
    .width('100%')
    .height('100%')
    .accessibilityLevel(this.covered() ? 'no-hide-descendants' : 'auto')
    // nor over the clipboard, whose paste button the system refuses under any other component
    if (this.spokenKeys.length > 0 && !this.covered() && !this.shown.clipboard && !this.moreShown() &&
      this.heldSymbols.length === 0) {
      SpokenKeys({ keys: this.spokenKeys })
    }
    if (this.picker.length > 0) {
      this.methodPicker()
    }
    if (this.keyboardPicker.rows.length > 0) {
      KeyboardPickerView({ colors: this.colors })
    }
    if (this.menu.length > 0 || this.card !== undefined) {
      Row() {
        this.candidateMenu()
      }
      .justifyContent(FlexAlign.Center)
      .width('100%')
      .height('100%')
      .backgroundColor('#66000000')
      .accessibilityText('取消')
      .onClick(() => this.closeMenu())
      .id('menu-out')
    }
    if (this.shown.gate !== undefined) {
      this.gatePage()
    }
  }

  // [shown] read here: a gate given as a value would not be drawn again as it changes
  @Builder
  gatePage() {
    Column({ space: 12 }) {
      Text(this.shown.gate?.title ?? '').fontSize(18).fontWeight(FontWeight.Bold).fontColor(this.color('keyText')).textAlign(TextAlign.Center)
        .id('gate-title')
      Text(this.shown.gate?.hint ?? '').fontSize(14).fontColor(this.color('keyText')).opacity(0.7).textAlign(TextAlign.Center).id('gate-hint')
      Button('切换输入法').margin({ top: 8 }).onClick(() => Typing.switchAway()).id('gate-switch')
    }
    .justifyContent(FlexAlign.Center)
    .padding(24)
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('background'))
    .onClick(() => Typing.passGate())
    .id('gate')
  }

  @Builder
  keys() {
    Canvas(this.ctx)
      .id('keyboard')
      .width('100%')
      .height('100%')
      .onReady(() => {
        this.acts.ready = true;
        this.acts.rebuild();
      })
      .onAreaChange((_old: Area, now: Area) => {
        this.areaVp = [now.width as number, now.height as number];
        this.sized();
      })
      .onTouch((event: TouchEvent) => this.touched(event, this.acts.fingers))
  }

  // read in the builder: a builder's argument stays as it was when built
  private place(): SplitPlace {
    return this.style.split ?? NO_SPLIT;
  }

  // the columns' inner edges in their area, vp; a pad has none
  private wideSides(): number[] {
    const p = this.place();
    return p.areaKind === 'Columns' ? [p.boardX - p.areaX, p.boardX - p.areaX + p.boardWidth] : [];
  }

  private wideTouched(): Rectangle[] {
    const sides = this.wideSides();
    const whole: Rectangle = { x: 0, y: 0, width: '100%', height: '100%' };
    return sides.length === 0 ? [whole] : [{ x: 0, y: 0, width: sides[0], height: '100%' },
      { x: sides[1], y: 0, width: this.place().areaWidth - sides[1], height: '100%' }];
  }

  // Android's WideSidePlacing: the pad beside the keys or the columns at both sides of them, its scroll column, the swap button
  @Builder
  splitSide() {
    if (this.place().areaWidth > 0) {
      Stack() {
        Canvas(this.wideCtx)
          .id('wide-side')
          .width('100%')
          .height('100%')
          .responseRegion(this.wideTouched())
          .onAreaChange((_old: Area, now: Area) => {
            this.wideVp = [now.width as number, now.height as number];
            this.widePx = this.pxOf(this.wideVp);
            this.buildWide();
          })
          .onTouch((event: TouchEvent) => this.touched(event, this.wideFingers))
        ForEach(this.wideColumns, (side: ScrollSide, i: number) => {
          this.wideColumn(side, i)
        }, (side: ScrollSide, i: number) => `${i}:${JSON.stringify(side)}`)
        // the area's own coordinates: the menu beside its column there
        if (this.columnMenu.cell !== undefined && this.columnMenu.side >= WIDE_COLUMN &&
          this.columnAt(this.columnMenu.side) !== undefined) {
          ColumnMenuView({
            menu: this.columnMenu, at: this.columnMenu.item ?? this.columnAt(this.columnMenu.side), colors: this.colors,
            pick: (op: string) => runColumnMenu(this.columnMenu, op, this.columnShows(this.columnMenu.side), () => {
              this.acts.rebuild();
              this.buildWide();
            })
          })
        }
      }
      .width(this.place().areaWidth)
      .height('100%')
      .hitTestBehavior(HitTestMode.None)
      .position({ x: this.place().areaX, y: 0 })
    }
    if (this.place().swapWidth > 0) {
      Stack() {
        Text(this.place().boardX === 0 ? '→' : '←')
          .fontSize(24)
          .fontColor(this.color('altKeyText'))
          .textAlign(TextAlign.Center)
          .width(SWAP_DP)
          .height(SWAP_DP)
          .accessibilityText(this.place().boardX === 0 ? '移到右边' : '移到左边')
          .id('split-dock-move')
          .onClick(() => {
            STYLE.moveDock();
            this.placeSplit();
          })
      }
      .width(this.place().swapWidth)
      .height('100%')
      .position({ x: this.place().swapX, y: 0 })
    }
  }

  // the pad's side column (number pad's): a tap types an item as it is, as the scene's scroll columns
  @Builder
  wideColumn(side: ScrollSide, at: number) {
    List({ scroller: this.columnScroller(WIDE_COLUMN + at) }) {
      ForEach(side.cells, (cell: ScrollCell, i: number) => {
        ListItem() {
          Text(this.now.label(cell.template, cell.label))
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width(side.across ? (side.face.right - side.face.left) / side.show : '100%')
            .height(side.across ? '100%' : (side.face.bottom - side.face.top) / side.show)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => this.columnPicked(cell))
            .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.columnHeld(WIDE_COLUMN + at, i, cell)))
            .id(`wide-${cell.label}`)
        }
      }, (cell: ScrollCell, i: number) => `${at}:${i}:${cell.template || cell.label}:${cell.how}`)
    }
    .listDirection(side.across ? Axis.Horizontal : Axis.Vertical)
    .position({ x: side.at.left, y: side.at.top })
    .width(side.at.right - side.at.left)
    .height(side.at.bottom - side.at.top)
    .padding(faceInside(side.at, side.face))
    .clipContent(ContentClipMode.CONTENT_ONLY)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onTouchIntercept((e: TouchEvent) => this.gapTouched(WIDE_COLUMN + at, e))
    .onClick((e: ClickEvent) => {
      const i = this.gapItem(WIDE_COLUMN + at, side.cells.length, Math.max(1, side.show), side.across ? e.x : e.y);
      if (i >= 0) {
        this.columnPicked(side.cells[i]);
      }
    })
    .onScrollIndex((first: number, last: number) => this.columnSeen(WIDE_COLUMN + at, first, last))
    .onScrollStop(() => this.columnRested(WIDE_COLUMN + at, side.cells.length, Math.max(1, side.show)))
  }
}
interface BarIconsFile {
  toolbarFallback: Record<string, IconData>;
}

class ScrollSide {
  readonly at: Box;
  // its slot's face, where its items are
  readonly face: Box;
  readonly cells: ScrollCell[];
  readonly show: number;
  // side by side, scrolled left and right
  readonly across: boolean;

  constructor(at: Box, face: Box, cells: ScrollCell[], show: number, across: boolean) {
    this.at = at;
    this.face = face;
    this.cells = cells;
    this.show = show;
    this.across = across;
  }
}

// a list's items within its slot's face, not in the keys' gap around it
function faceInside(at: Box, face: Box): Padding {
  return {
    left: face.left - at.left, top: face.top - at.top, right: at.right - face.right, bottom: at.bottom - face.bottom
  };
}

class AfterFrame extends FrameCallback {
  private readonly then: () => void;

  constructor(then: () => void) {
    super();
    this.then = then;
  }

  onFrame(_time: number): void {
    this.then();
  }
}
