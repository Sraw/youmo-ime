// The keyboard: the bar (candidates, the toolbar, a panel's title) over the Rust engine's scene of the
// 26-key, symbol or number layout in the built-in theme, drawn on a canvas. A tap goes to the key whose box it lands in, and on to Typing.
import { FrameCallback, LengthMetricsUnit, display } from '@kit.ArkUI';
import { util } from '@kit.ArkTS';
import { systemDateTime } from '@kit.BasicServicesKit';
import { fileIo } from '@kit.CoreFileKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { CardHead, Engine, gridWidth, KeyList, KeyTap, KeyTouches, MenuLine, methodMenu, sceneTyped, PopupFrame, PopupKeys, PopupOpen, SceneBarBase, SceneLayout, ScrollCell,
  SceneMeasurer, ScenePickerLook, SceneSize, SceneTheme, SceneWritten, ShiftRules, TouchAct, TouchKey, TouchLive, TouchPoint, scenePopup,
  scenePopupKeys, symbolPopup, scenePreview, strokeKey, syllableKey, BoardSent, functionLongPress, keyStyle,
  scrollRestItem, filterBarHeight } from 'libyoumo_ohos.so';
import { CandidateCard } from './CandidateCard';
import { ClipboardBar, ClipboardPanel } from './ClipboardPanel';
import { Ink } from './Ink';
import { KeyFeedback } from './KeyFeedback';
import { chooseTones, tonesChosen } from './FilterBar';
import { cellCommit, filledIn, KeyResolvings, keysState, scrollShown } from './KeyResolvings';
import { ColumnMenu, ColumnMenuView, runColumnMenu } from './ScrollMenu';
import { ThemeSounds } from './ThemeSounds';
import { KEY_EFFECTS, KeyEffectsLayer } from './KeyEffects';
import { KEY_MOTION, Moved } from './KeyPressMotion';
import { bubbles, keyMenu } from './KeyPopups';
import { Box, Built, KeyNode, Lacking, PictureOp, PopupAnswer, Scene, askPopup, buildScene } from './scene/SceneBytes';
import { FAMILY, IconData, NoAssets, ScenePainter, css, font, measured } from './scene/ScenePainter';
import { ThemeFiles } from './scene/ThemeFiles';
import { ENGLISH, isTable, nameOf, PINYIN, SHUANGPIN } from '../common/InputMethods';
import {
  clockOf, extraKey, keypadBy, Marks, listShown, returnFace, semicolonKey,
  separating, shownBoard, strokeBy, swipedBy, tapOn, typedBy, typedOf, TypingKey, letterSends, writtenOn
} from './KeyRules';
import { RECENT, RECENT_CATEGORY, SYMBOLS, SymbolCategory, SymbolPanel, SymbolStore, prefsOf } from './Symbols';
import { SpokenKey, SpokenKeys, TouchGuide, spoken } from './Speech';
import { KeyFingers, SystemTimers, TouchDoors } from './Touches';
import { DrawnTheme } from '../common/DrawnTheme';
import { LayoutEntry } from '../common/Layouts';
import { KEYBOARD_PICKER, KeyboardPickerState, KeyboardPickerView } from './KeyboardPicker';
import { MorePanel, Toolbar, TOOLBAR, ToolbarState } from './Toolbar';
import { isPanel, panelBoard, withPanel } from './EmojiData';
import { Choices, EMOJI_PANEL, EmojiPanel, EmojiTabs } from './EmojiPanel';
import { PackGate } from '../common/Packs';
import { LetterKeys } from './LetterKeys';
import { QuickListPanel } from './QuickListPanel';
import { Shown, Typing } from './Typing';
import { CANDIDATE_TEXT, CANDIDATES, CandidateBar } from './CandidateBar';
import { ExpandedGrid, GRID } from './ExpandedGrid';
import { OverApp, TitleRow, stripGround } from './OverApp';
import { EDITING, EditingState, TextEditPanel } from './TextEditPanel';
import { CANCEL_SHARE, VOICE, VOICE_SHOWN, VoiceLayer, VoiceShown } from './Voice';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { PET, PetHost, PetLayer } from './Pet';
import { KeyboardStyle, STYLE } from './KeyboardStyle';
import { DockMark, FloatingStrip, OneHandedSide } from './StyleViews';
import { TextWidths } from './TextWidths';
import { SYMBOL_KEY, SideCategory, SymbolBoard } from './SymbolBoard';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// in the HAP's rawfile, put there by tools/build-hap.sh from keyboard-scene and the theme maker's icons
// the boards `layout:` names, as Android's KeyboardWindow
const LAYOUTS: Map<string, string> = new Map([
  ['Text', 'scene/qwerty.xml'], ['Symbol', 'scene/symbols.xml'], ['Number', 'scene/number.xml'], ['Nine', 'scene/nine.xml'],
  ['Luan17', 'scene/luan17.xml'], ['Stroke', 'scene/stroke.xml'], ['Emoji', 'scene/emoji.xml'], ['Emoticon', 'scene/emoticon.xml'],
  ['EmojiSearch', 'scene/emoji-search.xml'], ['Pinyin14', 'scene/k14.xml'], ['Pinyin18', 'scene/k18.xml'],
  ['Shuangpin14', 'scene/k14.xml'], ['Shuangpin18', 'scene/k18.xml'], ['ShuangpinNine', 'scene/nine.xml'],
  ['EnglishNine', 'scene/nine.xml'], ['ZhuyinNine', 'scene/zhuyin-nine.xml'], ['ZhuyinFull', 'scene/zhuyin.xml']
]);
const FRAGMENTS: string[] = ['grouped-bottom'];
const NINE_SIDE_SHOW = 4;
// a column's last bit of travel onto a whole item
const COLUMN_REST_MS = 120;
// the column menu's side for the nine keys' column
const NINE_COLUMN = -1;
const THEME_FRAME_MS = 100;
// past a key's bounds: its shadow's blur, as far as a moving key's frame is drawn again
const MOTION_REACH = 24;
// TextKeyboard's ADDRESS_NAMES
const ADDRESS_ROLES = ['slash', 'at', 'dot', 'domain', 'semicolon', 'star'];
const ICONS = 'scene/youmo-engine-icons.json';
const BAR_ICONS = 'scene/youmo-bar-icons.json';
// the expanded candidates' side keys (page up and down, Backspace, Return), as Android's ExpandedCandidateLayout
const SIDE = 'scene/expanded-side.xml';
// and the bar of filters under them both
const FILTER_BAR = 'scene/expanded-bottom.xml';
const TONE = 'action:tone-';
const STROKE = 'action:stroke-';
// KeyState::ALL's index of Disabled: a faded key takes no touch
const DISABLED = 4;
// Android's ScrollColumn.ITEM_TEXT_DP
const SCROLL_TEXT = 16;
// KeyShortcutLooks' names of the commands a swipe runs here
const COMMANDS: Map<string, string> = new Map([
  ['select_all', '全选'], ['cut', '剪切'], ['copy', '复制'], ['paste', '粘贴'], ['edit_menu', '编辑菜单'],
  ['swipe_select', '滑选'], ['switch_input_method', '切输入法'], ['choose_input_method', '选输入法'],
  ['clear', '清除'], ['restore', '恢复刚删除的'], ['field_start', '光标到开头'], ['field_end', '光标到结尾'],
  ['select_to_start', '选中至文首'], ['select_to_end', '选中至文尾'],
  ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['emoji', '表情'], ['hide_keyboard', '收起键盘'],
  ['trad_simp', '切简繁'], ['choose_keyboard', '切键盘'],
  ['stroke_h', '笔画：横'], ['stroke_s', '笔画：竖'], ['stroke_p', '笔画：撇'],
  ['stroke_n', '笔画：点'], ['stroke_z', '笔画：折']
]);
// what a function key's long press runs here (123's and 符's)
const HELD_RUNS: string[] = ['unicode', 'quickphrase'];
const TRAIL_DP = 6;
const INK_DOT = 0.1;
const TRAIL_ALPHA = 0xB0 / 0xFF;
// pinyin's and 双拼's nine keys; the 14 and 18 keys; where 笔画筛选 draws (Android: not English's nine keys nor zhuyin's)
const NINES: string[] = ['Nine', 'ShuangpinNine'];
const GROUPED: string[] = ['Pinyin14', 'Pinyin18', 'Shuangpin14', 'Shuangpin18'];
const STROKED: string[] = ['Text', 'Luan17', ...NINES, ...GROUPED];
const NINE_LETTERS: Map<string, string> = new Map([['2', 'abc'], ['3', 'def'], ['4', 'ghi'], ['5', 'jkl'], ['6', 'mno'],
  ['7', 'pqrs'], ['8', 'tuv'], ['9', 'wxyz']]);
// Popups.menuKeys' cell of words
const METHOD_CELL_DP = 84;
const MORE_METHODS = '更多…';
// FingerMenu's 编辑菜单 without 撤销, which IME Kit has not; 粘贴 over the key
const EDIT_MENU: string[] = ['select_all', 'cut', 'copy', 'paste'];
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
  @Local voiceShown: VoiceShown = VOICE_SHOWN;
  @Local editing: EditingState = EDITING;
  // each canvas's own: a finger on one neither stops nor is stopped by the other's
  private fingers: KeyFingers<KeyNode> | undefined = undefined;
  private sideFingers: KeyFingers<KeyNode> | undefined = undefined;

  private typing: boolean = false;

  // the grid goes with what was typed (GridExpandedCandidateWindow.onPreeditEmptyStateUpdate), and with the last candidate
  @Monitor('shown.candidates', 'shown.hints', 'shown.preedit', 'shown.predicting', 'shown.lead', 'shown.handwriting', 'shown.handwritingHere',
    'shown.singlesOnly')
  candidatesChanged(): void {
    const typed = this.typing;
    this.typing = this.shown.preedit.length > 0;
    // the bar as the engine answers: its 单, no key while nothing is typed
    this.buildFilters();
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
    CANDIDATES.layOut(this.shown, this.english() && !this.shown.quick, this.pxWidth, this.textWidth,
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
  private gridPages: boolean[] = [false, false];

  private toggleGrid(): void {
    this.expanded = !this.expanded;
    if (this.expanded) {
      this.openGrid();
    }
  }

  // the grid goes on from the bar's candidates, as Android's from those its bar shows
  private openGrid(): void {
    GRID.open(CANDIDATES.row?.cells.length ?? 0, gridWidth(this.pxWidth), this.landscape(), this.textWidth);
    this.gridPages = GRID.pages();
    this.filters = Typing.filterBar();
    this.buildSide();
    this.buildFilters();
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

  private tonesShown(): boolean {
    const context = Typing.contextOf();
    return this.filters === 2 && (context === undefined || tonesChosen(context));
  }

  private buildFilters(): void {
    const theme = this.theme;
    const layout = this.filterLayout;
    if (!this.expanded || this.filters === 0 || theme === undefined || layout === undefined || this.filterPxWidth <= 0 ||
      this.filterPxHeight <= 0) {
      return;
    }
    const env = new Env(this.filterPxWidth, this.filterPxHeight, this.getUIContext().vp2px(1), this.shown.dark, 'none',
      '', false, undefined);
    env.input.composing = this.typing && !this.shown.predicting;
    env.input.filterKinds = this.filters === 2;
    env.input.filterStrokes = this.filters !== 3;
    env.input.filterTones = this.tonesShown();
    env.input.filterSingles = this.shown.singlesOnly;
    try {
      const built = buildScene(theme, layout, JSON.stringify(env), this.measurer, (t: Lacking) => this.measure(t));
      built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'filter bar refused: %{public}d %{public}s', p.line, p.message));
      this.filterScene = built.scene;
      const keys = built.scene?.keys ?? [];
      this.filterFingers?.keys(keys, keys.map((k: KeyNode) => this.touchKey(k, '', undefined)));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'filter bar: %{public}s', (e as Error).message);
    }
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
        KeyFeedback.press(key.sound, key.kind);
        break;
      case 'click': {
        // by the key's action, as Android and iOS go: a theme's bar may name its keys otherwise
        const send = key.actions.get('send') ?? '';
        if (send === 'action:filter-kind') {
          const context = Typing.contextOf();
          if (context !== undefined) {
            chooseTones(context, !this.tonesShown());
          }
          this.buildFilters();
          break;
        }
        // 单 drawn as the engine answers: a tap it does not take changes nothing
        const filter = send === 'action:filter-singles' ? `singles:${this.shown.singlesOnly ? 'off' : 'on'}` :
          send === 'action:filter-clear' ? 'clear' :
            send.startsWith(TONE) ? `tone:${send.substring(TONE.length)}` :
              send.startsWith(STROKE) ? `stroke:${send.substring(STROKE.length)}` : '';
        if (filter !== '') {
          this.inTurn('engine', () => Typing.key(`filter:${filter}`, ''));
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
    const theme = this.theme;
    const layout = this.sideLayout;
    if (!this.expanded || theme === undefined || layout === undefined || this.sidePxWidth <= 0 || this.sidePxHeight <= 0) {
      return;
    }
    const env = new Env(this.sidePxWidth, this.sidePxHeight, this.getUIContext().vp2px(1), this.shown.dark, 'none',
      '', false, undefined);
    if (!this.gridPages[0]) {
      env.states['page-up'] = ['disabled'];
    }
    if (!this.gridPages[1]) {
      env.states['page-down'] = ['disabled'];
    }
    try {
      const built = buildScene(theme, layout, JSON.stringify(env), this.measurer, (t: Lacking) => this.measure(t));
      built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'side refused: %{public}d %{public}s', p.line, p.message));
      this.sideScene = built.scene;
      const keys = built.scene?.keys ?? [];
      this.sideFingers?.keys(keys, keys.map((k: KeyNode) => this.touchKey(k, k.role === 'backspace' ? 'backspace' : '', undefined)));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'side: %{public}s', (e as Error).message);
    }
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
        break;
      case 'feel':
        KeyFeedback.press(key.sound, key.kind);
        break;
      case 'click':
        if (key.id === 'page-up' || key.id === 'page-down') {
          GRID.page(key.id === 'page-down');
        } else {
          const back = key.role === 'backspace';
          this.inTurn(back ? 'backspace' : 'engine', () => Typing.key(back ? 'backspace' : 'enter'));
        }
        break;
      default:
        this.selectAct(act);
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
      this.expandedTop()
      if (this.filters !== 0) {
        Canvas(this.filterCtx)
          .width('100%')
          .height(`${filterBarHeight(CANDIDATES.row?.height ?? 0)}px`)
          .onReady(() => this.buildFilters())
          .onAreaChange((_old: Area, now: Area) => {
            this.filterPxWidth = Math.round(this.getUIContext().vp2px(now.width as number));
            this.filterPxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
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
          measure: this.textWidth, family: this.family, moved: () => this.gridScrolled(),
          held: (index: number, text: string) => this.held(index, text, false)
        })
        // filtered all away, the page stays for the bar or ⌫ to take the filter back: said so, not a blank page
        if (this.filters !== 0 && this.shown.preedit.length > 0 && this.shown.candidates.length === 0) {
          Text('没有符合的候选')
            .fontColor(this.color('altKeyText'))
            .id('nothing-left')
        }
      }
      .width(`${gridWidth(this.pxWidth)}px`)
      .height('100%')
      Canvas(this.sideCtx)
        .layoutWeight(1)
        .height('100%')
        .onReady(() => this.buildSide())
        .onAreaChange((_old: Area, now: Area) => {
          this.sidePxWidth = Math.round(this.getUIContext().vp2px(now.width as number));
          this.sidePxHeight = Math.round(this.getUIContext().vp2px(now.height as number));
          this.buildSide();
        })
        .onTouch((event: TouchEvent) => this.touched(event, this.sideFingers))
    }
    .width('100%')
    .layoutWeight(1)
  }

  // over the keys, so none of them shows through
  private panelGround(): string {
    const panel = CANDIDATES.look?.panel;
    return panel !== undefined && (panel >>> 24) === 0xFF ? css(panel) : this.color('background');
  }

  aboutToDisappear(): void {
    KEY_MOTION.clear();
    this.fingers?.cancel();
    this.sideFingers?.cancel();
    this.filterFingers?.cancel();
  }

  // what a finger held is let go of, unacted: the field under it ended or changed
  private touches: KeyTouches | undefined = undefined;
  // those told to touches
  private swipes: string = '';

  private letGoAll(): void {
    this.fingers?.cancel();
    this.sideFingers?.cancel();
    this.filterFingers?.cancel();
    this.closePopup();
    this.expanded = false;
    this.picker = [];
    KEYBOARD_PICKER.close();
    this.closeMenu();
    this.columnMenu.close();
    Typing.touched(false);
    this.draw();
  }

  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private ready: boolean = false;
  // under the bar: the keyboard's ground and the bar's own, as Android's board and SceneBar.background
  private readonly barCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private barPxHeight: number = 0;
  @Local barBase: SceneBarBase | null = null;
  @Local pickerLook: ScenePickerLook | undefined = undefined;
  @Local tabsLook: ScenePickerLook | undefined = undefined;
  @Local room: PanelRoom = PANEL_ROOM;
  // the keys' canvas as last laid out, in vp
  private areaVp: number[] = [0, 0];
  @Local pet: PetHost = PET;
  @Local style: KeyboardStyle = STYLE;
  private pxWidth: number = 0;
  private pxHeight: number = 0;
  private themeText: string = '';
  // the theme themeText is (DrawnTheme.key)
  private themeKey: string = '';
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
  private readonly autoCaps: ShiftRules = new ShiftRules();
  // the sizes told stay known to it: a later build measures only new texts
  private measurer: SceneMeasurer = new SceneMeasurer();
  private painter: ScenePainter | undefined = undefined;
  private themeAssets: ThemeFiles | undefined = undefined;
  private scene: Scene | undefined = undefined;
  private loggedKeys: string = '';
  // by TouchAct.key: a split keyboard's two G's have one id
  private readonly pressed: Map<number, KeyNode> = new Map();
  // the keys' looks changed since they were drawn
  private stale: boolean = false;
  // the field the last finger came down in
  // whether the touch may glide, asked as it comes down
  private glides: boolean = false;
  // over the keys while they are written on
  private readonly inkCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private written: SceneWritten | null = null;
  // ms from the last finger's coming down to its being heard
  private downAgo: number = 0;
  private inkStale: boolean = false;
  // the board and width written on
  private inkOn: string = '';
  // Typing.strokeLift as it came down
  private strokeLift: string | undefined = undefined;
  // by TouchAct.key, as popups
  private readonly bubbles: Map<number, DrawnPop> = new Map();
  // over the bar and the keys: the pressed key's bubble or its long press's keys, drawn by their own painter
  private readonly popCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private popPainter: ScenePainter | undefined = undefined;
  private envJson: string = '';
  // the board's named keys' lists, by name, as Shift has the letters
  private lists: Map<string, KeyList> = new Map();
  private readonly resolvings: KeyResolvings = new KeyResolvings();
  private downX: number = 0;
  private downY: number = 0;
  // where the last finger went down, and the key whose long press holds a talk (-1: none)
  // where the held space's own finger was when its first move came: another finger's down is not its
  private holdY: number | undefined = undefined;
  private holdAt: number = -1;
  private readonly popups: Map<number, OpenPopup> = new Map();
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
  // the minute the keys' variables were filled in at, 0 where none are
  private builtMinute: number = 0;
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
  // SymbolPanel.returnsAfterPick: one symbol is what is wanted most often, unless locked
  private locked: boolean = false;
  private readonly symbols: ListScroller = new ListScroller();

  // what the screen reader finds on the keys drawn, none while there is none
  @Local spokenKeys: SpokenKey[] = [];

  @Monitor('expanded')
  speak(): void {
    const scene = this.expanded ? this.sideScene : this.scene;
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
      KeyFeedback.press(key.sound, key.kind);
      if (side) {
        this.sideAct(key, act);
      } else {
        this.keyAct(key, act);
      }
    };
    const filters = side ? this.filterScene : undefined;
    try {
      const keys = spoken(this.spokenKeys, scene.keys, this.shownBoard() === 'Number',
        side ? this.pxWidth - this.sidePxWidth : 0, this.barPxHeight, click);
      this.spokenKeys = filters === undefined || this.filters === 0 ? keys : keys.concat(spoken(this.spokenKeys, filters.keys,
        false, 0, this.barPxHeight + this.sidePxHeight, (key: KeyNode): void => {
          const b = key.bounds;
          KeyFeedback.press(key.sound, key.kind);
          this.filterAct(key, { key: 0, kind: 'click', x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2, n: 0, text: '' });
        }));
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
      this.filterPainter = new ScenePainter(this.filterCtx, icons, this.getUIContext().vp2px(1));
      this.icons = icons;
      const bar = JSON.parse(textOf(res, BAR_ICONS)) as BarIconsFile;
      Object.keys(bar.toolbarFallback).forEach((k: string) => this.barOnly.set(k, bar.toolbarFallback[k]));
      const fragments: Record<string, string> = {};
      FRAGMENTS.forEach((id: string) => fragments[id] = textOf(res, `scene/${id}.xml`));
      LAYOUTS.forEach((path: string, name: string) => this.layouts.set(name,
        new SceneLayout(isPanel(name) ? withPanel(name, textOf(res, path)) : textOf(res, path), fragments)));
      this.sideLayout = new SceneLayout(textOf(res, SIDE), fragments);
      this.filterLayout = new SceneLayout(textOf(res, FILTER_BAR), fragments);
      this.board = this.shown.numberField ? 'Number' : 'Text';
      const density = this.getUIContext().vp2px(1);
      const live = (): TouchLive => this.live();
      const field = (): string => this.fieldNow();
      // what failed can quote what was typed
      const failed = (e: Object): void => {
        hilog.error(DOMAIN, TAG, 'touch: %{private}s', (e as Error).message);
      };
      const keys: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.keyAct(key, act),
        board: (act: TouchAct) => this.boardAct(act),
        field: field,
        failed: failed,
        done: () => this.acted()
      };
      const side: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.sideAct(key, act),
        board: () => {},
        field: field,
        failed: failed,
        done: () => this.drawSide()
      };
      this.touches = new KeyTouches(density);
      this.fingers = new KeyFingers<KeyNode>(this.touches, new SystemTimers(), keys);
      this.sideFingers = new KeyFingers<KeyNode>(new KeyTouches(density), new SystemTimers(), side);
      const filters: TouchDoors<KeyNode> = {
        live: live,
        act: (key: KeyNode, act: TouchAct) => this.filterAct(key, act),
        board: () => {},
        field: field,
        failed: failed,
        done: () => this.drawFilters()
      };
      this.filterFingers = new KeyFingers<KeyNode>(new KeyTouches(density), new SystemTimers(), filters);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scene: %{public}s %{public}s', (e as Error).message, (e as Error).stack);
    }
    this.loadTheme();
  }

  // the theme's colours are picked for light or dark when it is read
  // the bar's words leave a pet its room
  @Monitor('pet.reachStart', 'pet.reachEnd')
  petRoomChanged(): void {
    this.layOutBar();
  }

  @Monitor('shown.theme', 'shown.dark')
  themeChanged(): void {
    if (this.theme !== undefined && this.loadTheme()) {
      this.rebuild();
      this.buildSide();
      this.buildFilters();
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
    if (this.theme === undefined && drawn.dir.length > 0) {
      try {
        this.useTheme(new DrawnTheme('pixel', drawn.dark, '', 'pixel'));
        return true;
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'theme: %{public}s', (e as Error).message);
      }
    }
    return false;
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
      this.measurer = new SceneMeasurer();
      const fonts = this.getUIContext().getFont();
      const before = this.themeAssets;
      this.themeAssets = own ? new ThemeFiles(theme.fonts(), theme.icons(), (family: string, file: string) => {
        fonts.registerFont({ familyName: family, familySrc: `file://${file}` });
      }) : undefined;
      [this.painter, this.popPainter, this.sidePainter].forEach((p: ScenePainter | undefined) => {
        if (p !== undefined) {
          p.assets = this.themeAssets ?? new NoAssets();
        }
      });
      before?.release();
      this.themeKey = drawn.key;
      ThemeSounds.use(drawn.key, () => theme.sounds());
      KEY_EFFECTS.stop();
    }
    this.themeAssets?.show(theme.picture());
    const named = new Map<string, IconData>();
    this.icons.forEach((icon: IconData, name: string) =>
      named.set(name, this.themeAssets?.outline(name) ?? this.barOnly.get(name) ?? icon));
    this.barIcons = named;
    this.theme = theme;
    PET.run = (command: string) => this.command(command);
    PET.use(theme, drawn.key, this.landscape());
    this.colors = colors;
    this.barBase = theme.barBase(WINDOW_SCENES);
    this.written = theme.written(WINDOW_SCENES);
    this.pickerLook = theme.pickerLook(true, WINDOW_SCENES) ?? undefined;
    this.tabsLook = theme.pickerLook(false, WINDOW_SCENES) ?? undefined;
    CANDIDATES.themed((block: boolean) => theme.barLook(WINDOW_SCENES, block) ?? undefined);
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

  private english(): boolean {
    return this.shown.im === ENGLISH;
  }

  private measure(t: Lacking): SceneSize {
    return measured(this.ctx, t, this.painter?.assets.family(t.font) ?? FAMILY);
  }

  // the user's layout drawn for the board shown
  private userLayout(): LayoutEntry | undefined {
    const board = this.shownBoard();
    const slot = this.english() || this.shown.plain ? 'english' : this.shown.im === SHUANGPIN ? 'shuangpin' :
      this.shown.im === PINYIN ? 'pinyin' : '';
    const own = Typing.layouts.drawn(board, slot);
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

  // a fold can change the screen's density and leave the keys' size in vp as it was, which no area change tells
  @Monitor('room.density')
  densityChanged(): void {
    if (this.areaVp[0] > 0) {
      this.sized();
    }
  }

  private sized(): void {
    this.pxWidth = Math.round(this.getUIContext().vp2px(this.areaVp[0]));
    this.pxHeight = Math.round(this.getUIContext().vp2px(this.areaVp[1]));
    this.layOutBar();
    this.rebuild();
  }

  @Monitor('style.floating', 'style.textScale', 'style.resize')
  styleChanged(): void {
    this.rebuild();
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
    const settings = Typing.keySettings();
    const semicolon = semicolonKey(this.shown.im, this.shown.scheme);
    const punctuation = Typing.punctuation();
    this.punctuation = punctuation;
    const swipes = settings.keySwipes;
    if (swipes !== this.swipes) {
      this.swipes = swipes;
      this.touches?.setSwipes(swipes);
    }
    const table = this.shown.plain || this.shownBoard() !== 'Text' ? undefined : this.shown.table;
    const labelled = table !== undefined && Object.keys(table.labels).length > 0;
    const roots = labelled && Object.keys(table?.roots ?? {}).length > 0 ? table?.roots : undefined;
    const keys = this.resolvings.of(layout, settings, semicolon);
    keys?.setState(keysState(settings, caps, punctuation, labelled, roots));
    this.builtMinute = keys?.fillsIn() ? minuteNow() : 0;
    this.lists = new Map();
    keys?.lists().forEach((l: KeyList) => this.lists.set(l.name, l));
    const corners = keys === null ? undefined : JSON.parse(keys.marks()) as Marks;
    const envOf = new Env(this.pxWidth, this.pxHeight, this.getUIContext().vp2px(1), this.shown.dark, this.shift,
      nameOf(this.shown.im), this.locked, corners);
    envOf.texts.shows(punctuation);
    if (this.style.floating) {
      envOf.floating = this.style.textScale;
      envOf.density *= this.style.resize;
    }
    envOf.texts.alts = keys?.readings() ?? {};
    envOf.input.ime = this.english() ? 'english' : semicolon ? 'shuangpin' : 'pinyin';
    envOf.input.schemeTypes = semicolon ? ['semicolon'] : [];
    const typing = this.shown.preedit.length > 0;
    envOf.input.composing = separating(this.shown.im, this.shown.preedit, this.shown.writing);
    if (this.shownBoard() === 'Stroke') {
      envOf.input.ime = 'stroke';
      envOf.input.composing = typing;
    }
    if (isTable(this.shown.im) && !this.shown.plain) {
      envOf.input.ime = 'table';
      envOf.input.table = 'table';
      envOf.input.composing = typing;
      envOf.input.roots = labelled;
      envOf.input.tableLookUp = table?.lookUpKey ?? false;
      envOf.input.lookingUp = table?.lookingUp ?? false;
      envOf.input.tableExtra = extraKey(table?.keys ?? '', this.letterFirsts(), labelled);
      if (table !== undefined) {
        Object.keys(table.labels).forEach((c: string) => envOf.texts.other[`root:${c}`] = table.labels[c]);
      }
    }
    if (this.shownBoard() === 'EnglishNine') {
      envOf.input.ime = 'english';
      envOf.input.composing = typing;
    }
    envOf.input.field = this.shown.field;
    // the theme's @im= by the input method itself, as on Android: a table's name, every 双拼 scheme
    envOf.typed = sceneTyped(this.shown.im, this.shown.field);
    envOf.input.pad = this.shownBoard() === 'Number' ? 'full' : undefined;
    const face = returnFace(this.shown.action, typing);
    envOf.compact = this.room.compact;
    const style = Typing.keySettings().size;
    const keyStyled = keyStyle(style.keyBorder, style.keyHSpacing, style.keyVSpacing, style.keyRadius);
    envOf.keyStyle = keyStyled === null ? undefined : JSON.parse(keyStyled) as Object;
    // TextKeyboard.letterCase: English keys always follow shift (LetterCaseRule.forIme)
    envOf.texts.letterCase = envOf.input.ime === 'english' ? 'shift' : Typing.keySettings().letterCase.toLowerCase();
    envOf.texts.nineLetters = Typing.nineLetterFaces();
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
    const on = `${this.shownBoard()}:${this.pxWidth}`;
    if (on !== this.inkOn) {
      this.inkOn = on;
      Typing.ink?.wipe();
    }
    this.letterKeys.drawn = own?.text;
    this.typingChars = this.board === 'Text' ? this.letterKeys.chars(this.shown.letters, built.scene.keys) : undefined;
    this.fingers?.keys(built.scene.keys, built.scene.keys.map((k: KeyNode) => this.touchKeyOf(k)));
    // a debug build's alone: a release says nothing in the system log of when a layout (a password's, numbers) shows
    if (BuildProfile.DEBUG) {
      this.logKeys(built.scene);
    }
    // only once built: a scene that failed leaves the old one, and the next preedit change must try again
    this.builtComposing = typing;
    const vp = (b: Box): Box => {
      const ui = this.getUIContext();
      return new Box(ui.px2vp(b.left), ui.px2vp(b.top), ui.px2vp(b.right), ui.px2vp(b.bottom));
    };
    const slot = (kind: string): Box | undefined => {
      const s = built.scene?.slots.find((s) => s.kind === kind);
      return s === undefined ? undefined : vp(s.bounds);
    };
    if (!isPanel(this.board)) {
      EMOJI_PANEL.close();
    }
    this.categoriesSlot = slot('symbol-categories');
    this.nineSlot = slot('nine-side');
    this.gridSlot = slot('symbol-grid');
    CANDIDATES.panel(this.gridSlot !== undefined);
    this.scrollColumns = built.scene.slots.filter((s) => s.kind === 'scroll')
      .map((s) => new ScrollSide(vp(s.bounds), scrollShown(settings, 'scroll', s.list, this.shown.field, envOf.input.ime,
        false, punctuation, Typing.inPassword()) ?? [], Math.max(1, s.show ?? 1)));
    this.speak();
    const builtAt = nowMs();
    this.draw();
    this.drawBar();
    hilog.info(DOMAIN, TAG, 'scene: %{public}d keys built in %{public}s ms, drawn in %{public}s ms',
      built.scene.keys.length, (builtAt - started).toFixed(2), (nowMs() - builtAt).toFixed(2));
  }

  /** The keys, or those reaching into [around] (px) with the rest left as drawn: a press's motion each frame. */
  private draw(around?: Box): void {
    const scene = this.scene;
    const painter = this.painter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    if (this.stale) {
      around = undefined;
    }
    this.stale = false;
    const started = nowMs();
    if (around === undefined) {
      this.awaitThemeFrame();
    }
    painter.width = this.pxWidth;
    painter.height = this.pxHeight;
    painter.pictureTop = this.barPxHeight;
    painter.pictureHeight = this.barPxHeight + this.pxHeight;
    const c = this.ctx;
    const into = (b: Box): boolean => around === undefined ||
      (b.right + MOTION_REACH > around.left && b.left - MOTION_REACH < around.right &&
        b.bottom + MOTION_REACH > around.top && b.top - MOTION_REACH < around.bottom);
    if (around !== undefined) {
      c.save();
      c.beginPath();
      c.rect(around.left, around.top, around.width, around.height);
      c.clip();
      c.clearRect(around.left, around.top, around.width, around.height);
    } else {
      c.clearRect(0, 0, this.pxWidth, this.pxHeight);
    }
    painter.drawAll(scene.base);
    const pressed = Array.from(this.pressed.values());
    const allowed = KEY_EFFECTS.on(Typing.settingsNow().fx);
    const now = Date.now();
    for (const k of scene.keys) {
      if (!into(k.bounds)) {
        continue;
      }
      const fade = this.shown.writing && this.writesOn(k) ? this.written?.faded ?? 1 : 1;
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
      if (into(s.bounds)) {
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
    painter.drawAll(k.ops(true));
    c.restore();
    painter.faded = fade;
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

  private px(dp: number): number {
    return Math.floor(dp * this.getUIContext().vp2px(1));
  }

  private live(): TouchLive {
    const keys = Typing.keySettings();
    return {
      now: nowMs(), clock: clockOf(new Date()), longPressMs: keys.longPressMs, up: keys.swipeUp, down: keys.swipeDown, spaceMoves: keys.spaceMoves,
      glide: this.glides, strokeLift: this.strokeLift, plainKeys: keys.strokePlainKeys, guard: keys.swipeGuardTyping,
      nine: NINES.includes(this.shownBoard()),
      writes: this.shown.writing, written: Typing.ink?.written() ?? false,
      composing: Typing.composing(), inField: Typing.wordInField(),
      multiLine: Typing.multiLine(), password: Typing.inPassword()
    };
  }

  private touched(event: TouchEvent, fingers: KeyFingers<KeyNode> | undefined): void {
    const ui = this.getUIContext();
    const time = event.timestamp / 1e6;
    const changed = event.changedTouches.length > 0 ? event.changedTouches : event.touches.slice(0, 1);
    const each = (touches: TouchObject[], f: (id: number, x: number, y: number) => void): void =>
      touches.forEach((t: TouchObject) => f(t.id, ui.vp2px(t.x), ui.vp2px(t.y)));
    if (event.type === TouchType.Down) {
      // a key just typed may have turned Shift into 分词: the finger presses what is drawn now, not what was
      this.preeditChanged();
      this.strokeLift = STROKED.includes(this.shownBoard()) ? Typing.strokeLift() : undefined;
      this.glides = ['Text', 'Nine'].includes(this.shownBoard()) && Typing.glides();
      // the event's clock may not count the time asleep as nowMs's does: an age past any queue's is that, and none
      this.downAgo = downAgeOf(nowMs() - time);
      const all = event.touches.map((t: TouchObject) => t.id);
      // VoiceHoldSession.pressedAgain: a press once the held space is let go cuts the tail short
      if (this.holdAt < 0 && VOICE.holding()) {
        VOICE.pressedAgain();
      }
      each(changed, (id, x, y) => {
        if (fingers === this.fingers) {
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
      const past = this.glides || this.strokeLift !== undefined || this.shown.writing ?
        event.getHistoricalPoints().map((h: HistoricalPoint) => h.touchObject) : [];
      fingers?.moved(points(event.touches), points(past), time);
    } else if (event.type === TouchType.Up) {
      each(changed, (id, x, y) => fingers?.up({ id: id, x: x, y: y }, time));
    } else if (event.type === TouchType.Cancel) {
      fingers?.cancel();
    }
    if (this.inkStale) {
      this.drawInk();
    }
  }

  private touchKey(key: KeyNode, kind: string, shortcut: string | undefined): TouchKey {
    const sides = (b: Box): number[] => [b.left, b.top, b.right, b.bottom];
    const actions: string[] = [];
    key.actions.forEach((does: string, gesture: string) => actions.push(`${gesture}=${does}`));
    return {
      def: `${key.id} ${actions.join(' ')}`,
      // a path's box stands for the path: no layout of the first board has one
      hit: sides(key.hit.bounds),
      cell: sides(key.bounds),
      kind: kind,
      shortcut: shortcut,
      first: false,
      long: false,
      picks: false,
      doubleTap: key.actions.has('double-tap'),
      bubble: false,
      letters: '',
      writes: false,
      disabled: key.states.includes(DISABLED)
    };
  }

  private touchKeyOf(key: KeyNode): TouchKey {
    const send = key.actions.get('send') ?? '';
    const kind = send === 'sym:BackSpace' ? 'backspace' : send === 'sym:space' ? 'space' : '';
    const k = this.touchKey(key, kind, key.shortcut);
    k.first = this.firstOf(key) !== undefined;
    k.picks = this.listOf(key) !== undefined;
    k.long = send === 'lang' || HELD_RUNS.includes(functionLongPress(key.id)) || this.rootsOf(key) !== undefined ||
      k.picks || send === 'sym:space' && VOICE.spaceTalks() || keyMenu(key.menu).items.length > 0;
    k.bubble = this.bubbleText(key) !== undefined;
    k.letters = this.lettersOf(key);
    k.writes = this.writesOn(key);
    k.stroked = NINES.includes(this.shownBoard()) && send === '1';
    return k;
  }

  // what a glide, a stroke or handwriting is drawn over, by each keyboard's glideInput on Android
  private lettersOf(key: KeyNode): string {
    const send = key.actions.get('send') ?? '';
    const board = this.shownBoard();
    if (NINES.includes(board)) {
      return NINE_LETTERS.get(send) ?? '';
    }
    if (board === 'EnglishNine') {
      return '';
    }
    if (board.startsWith('Zhuyin')) {
      return key.kind === 'letter' ? key.letters.length > 0 ? key.letters : send : '';
    }
    return GROUPED.includes(board) ? key.letters : /^[a-z]$/.test(send) ? send : '';
  }

  // LetterArea: the letters, and Shift or the nine keys' 1
  private writesOn(key: KeyNode): boolean {
    const board = this.shownBoard();
    return writtenOn(board) && ((NINES.includes(board) ? key.id === '1' : key.role === 'shift') || this.lettersOf(key).length > 0);
  }

  // what a key does, after what was written before it
  private inTurn(action: string, f: () => void): void {
    Typing.inTurn(action, f);
  }

  private inkAction(send: string): string {
    return send === 'sym:BackSpace' ? 'backspace' : typedBy(send)?.key !== undefined || strokeBy(send) !== undefined ? 'engine' : 'other';
  }

  private itemInTurn(text: string, commit: string): void {
    this.inTurn(commit === 'key' ? 'engine' : 'other', () => this.typeItem(text, commit));
  }

  @Monitor('shown.writing')
  writingChanged(): void {
    this.closePopup();
    // Shift and 分词 change places too
    this.rebuild();
  }

  // the scene's columns are part of its keys, as Android's ScrollColumn is of the keyboard view: a panel over the keys
  // (⋯'s, the expanded candidates, the clipboard, text editing) hides them too
  private columnsBare(): boolean {
    return !this.shown.clipboard && !this.expanded && !(this.barState.more && this.idle()) && !this.editing.open;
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
    return !this.shown.clipboard && !this.expanded && this.gridSlot === undefined && !(this.barState.more && this.idle());
  }

  private inkAct(ink: Ink, act: TouchAct): void {
    this.inkStale = true;
    if (act.kind === 'ink-down') {
      ink.down(act.x, act.y, this.downAgo);
    } else if (act.kind === 'ink-move') {
      ink.moved([act.x, act.y]);
    } else if (act.kind === 'ink-up') {
      ink.up();
    } else {
      ink.cancel();
    }
  }

  private drawInk(): void {
    this.inkStale = false;
    const w = this.written;
    if (w === null) {
      return;
    }
    const c = this.inkCtx;
    c.clearRect(0, 0, this.pxWidth, this.pxHeight);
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

  // GlideInput's trail, over the bar and the keys
  private boardAct(act: TouchAct): void {
    if (act.kind.startsWith('ink-')) {
      if (Typing.ink !== undefined) {
        this.inkAct(Typing.ink, act);
      }
      return;
    }
    if (act.kind === 'stroke') {
      this.inTurn('engine', () => Typing.key(`stroke:${act.text}`, ''));
      return;
    }
    const line = act.path ?? [];
    if (act.kind === 'glided') {
      this.inTurn('engine', () => {
        Typing.glide(line, act.centres ?? [], this.shownBoard() === 'Nine' ? 'none' : this.shift);
        if (this.shift === 'once') {
          this.setShift('none');
        }
      });
      return;
    }
    this.clearPop();
    if (line.length === 0) {
      return;
    }
    const c = this.popCtx;
    c.save();
    c.globalAlpha = TRAIL_ALPHA;
    c.strokeStyle = css(this.colors['accentKey'] ?? 0);
    c.lineWidth = this.px(TRAIL_DP);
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

  private keyAct(key: KeyNode, act: TouchAct): void {
    const first = this.firstOf(key);
    switch (act.kind) {
      case 'pressed':
        KEY_MOTION.pressed(key, act.n === 1, KEY_EFFECTS.on(Typing.settingsNow().fx), Date.now());
        if (act.n === 1) {
          this.pressed.set(act.key, key);
          this.downAt.set(key.id, nowMs());
          if (key.effect !== undefined && KEY_EFFECTS.on(Typing.settingsNow().fx)) {
            KEY_EFFECTS.press(key, (file: string) => this.themeAssets?.image(file));
          }
        } else {
          this.pressed.delete(act.key);
        }
        this.stale = true;
        Typing.touched(this.pressed.size > 0);
        break;
      case 'feel':
        if (act.n === 1) {
          KeyFeedback.buzz(true);
        } else {
          KeyFeedback.press(key.sound, key.kind);
        }
        break;
      case 'reached':
        KeyFeedback.buzz(false);
        break;
      case 'click':
        PET.key(key.actions.get('send') ?? '');
        this.inTurn(this.inkAction(key.actions.get('send') ?? ''), () => {
          this.downX = act.x;
          this.downY = act.y;
          this.act(key, key.actions.get('send') ?? '');
        });
        break;
      case 'double-tap':
        this.inTurn('other', () => this.act(key, key.actions.get('double-tap') ?? ''));
        break;
      case 'bubble':
        this.bubble(act.key, key, (this.board === 'Text' ? this.letterKeys.peek(this.shown.letters, key, this.downAt.get(key.id) ?? nowMs()) : null) ??
          this.bubbleText(key));
        break;
      case 'bubble-first':
        this.bubble(act.key, key, first === undefined ? undefined : this.firstShown(key, first));
        break;
      case 'bubble-command':
        this.bubble(act.key, key, COMMANDS.get(act.text));
        break;
      case 'bubble-text':
        this.bubble(act.key, key, act.text);
        break;
      case 'bubble-gone':
        this.bubbleGone(act.key);
        break;
      case 'long':
        this.heldLong(act.key, key);
        break;
      case 'menu':
        this.fingerMenu(key, act);
        break;
      case 'popup-move':
        this.popupMoved(act.key, act.x, act.y);
        break;
      case 'popup-up':
        this.popupLifted(act.key, act.n === 1);
        break;
      case 'first':
        if (first !== undefined) {
          this.itemInTurn(first.text, first.commit);
        }
        break;
      case 'command':
        this.inTurn('other', () => this.command(act.text));
        break;
      case 'swallowed':
        Typing.swipeGuarded();
        break;
      case 'text':
        this.itemInTurn(act.text, 'as-is');
        break;
      case 'cursor':
      case 'lines':
        this.inTurn('other', () => Typing.moveCursor(act.kind === 'lines', act.n));
        break;
      default:
        this.selectAct(act);
    }
  }

  private fingerMenu(key: KeyNode, act: TouchAct): void {
    let items = EDIT_MENU.map((c: string) => COMMANDS.get(c) ?? '');
    let commits = EDIT_MENU.map((c: string) => `command:${c}`);
    let start = EDIT_MENU.length - 1;
    let disabled = act.disabled ?? [];
    if (act.text === 'choose_input_method') {
      const menu = methodMenu(Typing.enabledMethods(), this.shown.im, Math.floor(this.pxWidth / this.px(METHOD_CELL_DP)),
        Typing.quickTarget());
      items = menu.methods.map((im: string) => nameOf(im)).concat([MORE_METHODS]);
      commits = menu.methods.map((im: string) => `method:${im}`).concat(['command:choose_input_method']);
      start = menu.start;
      disabled = menu.current === undefined ? [] : [menu.current];
    }
    const list: KeyList = { name: key.id, items: items, commits: commits, row: 0, first: -1, focus: 0 };
    this.openPopup(act.key, key, list, start, disabled, act.n === 1);
  }

  private command(name: string): void {
    // in the emoji search 清空 and 恢复 are the query's, as Android's PickerWindow
    if (EMOJI_PANEL.command(name)) {
      return;
    }
    if (name === 'switch_input_method') {
      Typing.nextMethod();
    } else if (name === 'choose_input_method') {
      this.picker = this.pickerRows();
    } else if (name === 'clipboard') {
      Typing.openClipboard();
    } else if (name === 'quick_input') {
      Typing.quickPhrase();
    } else if (name === 'emoji') {
      this.openPanel('Emoji');
    } else if (name === 'newline') {
      Typing.newline();
    } else if (name === 'hide_keyboard') {
      Typing.hideKeyboard();
    } else if (name === 'voice') {
      VOICE.tap();
    } else if (name === 'trad_simp') {
      Typing.flipToggle('trad_simp');
    } else if (name === 'choose_keyboard') {
      KEYBOARD_PICKER.open();
    } else if (name.startsWith('stroke_')) {
      // an English word typed would be forgotten by the engine's stroke
      if (Typing.filtersByStrokes()) {
        Typing.key(`stroke:${name.substring('stroke_'.length)}`, '');
      }
    } else {
      Typing.command(name);
    }
  }

  private fieldNow(): string {
    return `${this.shown.fieldStarts}:${this.shown.fieldStops}`;
  }

  private selectAct(act: TouchAct): void {
    if (act.kind === 'repeat') {
      if (!EMOJI_PANEL.key('sym:BackSpace', true)) {
        this.inTurn('backspace', () => Typing.key('backspace'));
      }
    } else if (act.kind === 'delete-begin') {
      this.inTurn('other', () => Typing.beginSelect());
    } else if (act.kind === 'delete-move') {
      this.inTurn('other', () => Typing.select(act.n));
    } else if (act.kind === 'delete-end') {
      this.inTurn('other', () => Typing.deleteSelected());
    } else if (act.kind === 'reset') {
      this.inTurn('engine', () => Typing.drop());
    } else if (act.kind === 'select-begin') {
      this.inTurn('other', () => Typing.beginSwipeSelect());
    } else if (act.kind === 'select') {
      this.inTurn('other', () => Typing.swipeSelect(act.n));
    } else if (act.kind === 'select-lines') {
      this.inTurn('other', () => Typing.swipeSelectLines(act.n));
    } else if (act.kind === 'select-end') {
      this.inTurn('other', () => Typing.endSwipeSelect());
    }
  }

  private acted(): void {
    // the engine answers in turn: what a touch typed is reported before the next touch
    this.touches?.typed(Typing.composing(), nowMs());
    if (this.stale) {
      this.draw();
    }
  }

  private bubble(at: number, key: KeyNode, text: string | undefined): void {
    // the menu its swipe opened is there instead, as Android's PopupComponent keeps it
    if (this.popups.has(at)) {
      return;
    }
    this.bubbles.delete(at);
    // 按键时显示气泡 off: the swipe's bubble too, as Android's
    if (!Typing.keySettings().popupOnKeyPress) {
      return;
    }
    const shown = this.bubbleOf(key, text);
    if (shown !== undefined) {
      this.bubbles.set(at, shown);
    }
    this.drawPops();
  }

  private bubbleGone(at: number): void {
    if (this.bubbles.delete(at)) {
      this.drawPops();
    }
  }

  private heldLong(at: number, key: KeyNode): void {
    if (key.actions.get('send') === 'sym:space') {
      if (VOICE.spaceTalks() && VOICE.hold(this.pxHeight * CANCEL_SHARE)) {
        this.holdAt = at;
        this.holdY = undefined;
        KeyFeedback.buzz(true);
      }
      return;
    }
    if (key.actions.get('send') === 'lang') {
      this.picker = this.pickerRows();
      return;
    }
    const held = functionLongPress(key.id);
    if (held === 'unicode') {
      Typing.unicode();
      return;
    }
    if (held === 'quickphrase') {
      Typing.quickPhrase();
      return;
    }
    const roots = this.rootsOf(key);
    if (roots !== undefined) {
      // shown large till the key is let go, with nothing to pick and nothing typed
      this.bubble(at, key, roots);
      TouchGuide.announce(roots);
      return;
    }
    const list = this.listOf(key);
    if (list !== undefined) {
      this.openPopup(at, key, list);
      return;
    }
    const menu = keyMenu(key.menu);
    if (menu.items.length > 0) {
      const l: KeyList = { name: key.id, items: menu.items, commits: menu.commits, row: 0, first: -1, focus: 0 };
      this.openPopup(at, key, l, 0, []);
    }
  }

  private popupMoved(at: number, x: number, y: number): void {
    if (at === this.holdAt) {
      this.holdY = this.holdY ?? y;
      VOICE.holdMoved(y - this.holdY);
      return;
    }
    const popup = this.popups.get(at);
    if (popup !== undefined && popup.open.moved(x, y + this.barPxHeight)) {
      if (popup.open.selected() >= 0) {
        KeyFeedback.buzz(false);
      }
      this.remake(popup);
      this.drawPops();
    }
  }

  private popupLifted(at: number, cancelled: boolean): void {
    if (at === this.holdAt) {
      this.holdAt = -1;
      VOICE.lift(cancelled);
      return;
    }
    const popup = this.popups.get(at);
    if (popup === undefined) {
      this.bubbleGone(at);
      return;
    }
    this.popups.delete(at);
    this.drawPops();
    const i = popup.open.picked();
    if (!cancelled && i >= 0) {
      this.itemInTurn(popup.items[i], popup.commits[i]);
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
      return l !== undefined && l.items.length > 0 ? filledIn(l) : undefined;
    }
    if (key.popupFrom === 'list' && key.popupItems.length > 0) {
      const items = listShown(key.popupItems);
      const l: KeyList = { name: key.id, items: items, commits: items.map(() => 'key'), row: 0, first: -1, focus: 0 };
      return l;
    }
    return undefined;
  }

  // what a swipe up types: a named key's first, else its layout's swipe-up=
  private firstOf(key: KeyNode): Item | undefined {
    if (key.shortcut !== undefined) {
      const got = this.lists.get(key.shortcut);
      const l = got === undefined ? undefined : filledIn(got);
      return l === undefined || l.first < 0 ? undefined : new Item(l.items[l.first], l.commits[l.first]);
    }
    const up = swipedBy(key.actions.get('swipe-up') ?? '');
    return up === undefined ? undefined : new Item(up.plain, up.key === undefined ? 'as-is' : up.key === up.plain ? 'key' : up.key);
  }

  // SceneBehavior.content: a letter's face, another typing key's character
  private bubbleText(key: KeyNode): string | undefined {
    if (this.scene?.preview === false || !bubbles(key)) {
      return undefined;
    }
    if (key.kind === 'letter') {
      return key.label;
    }
    const typed = typedBy(key.actions.get('send') ?? '');
    return typed === undefined ? key.label : typed.key === undefined ? typed.plain : this.previewOf(key, typed.plain);
  }

  private firstShown(key: KeyNode, first: Item): string {
    return first.commit === 'key' ? this.previewOf(key, first.text) : first.text;
  }

  // TextKeyboard.previewOf: a mark as the engine types it, but an address's keys show what they commit (. not 。)
  private previewOf(key: KeyNode, text: string): string {
    return text.length !== 1 || ADDRESS_ROLES.includes(key.role ?? '') ? text : this.punctuation[text] ?? text;
  }

  private typeItem(text: string, commit: string): void {
    const board = this.board === 'Text';
    if (board && commit === 'key' && this.typeSent(this.letterKeys.picked(this.shown.letters, text))) {
      return;
    }
    if (commit.startsWith('action:')) {
      const key = new KeyNode();
      if (board && this.typeSent(this.letterKeys.press(this.shown.letters, key, commit.replace(/^(action:)+/, 'action:'), 0, 0, nowMs(), false, {}))) {
        return;
      }
      hilog.info(DOMAIN, TAG, 'scene: the action %{public}s does nothing yet', commit);
      return;
    }
    if (commit.startsWith('command:')) {
      this.command(commit.substring('command:'.length));
      return;
    }
    if (commit.startsWith('method:')) {
      Typing.chooseMethod(commit.substring('method:'.length));
      return;
    }
    const typed = typedOf(text, commit, this.shownBoard() === 'Stroke');
    if (typed.key !== undefined) {
      Typing.key(typed.key, typed.plain);
    } else {
      Typing.text(typed.plain);
    }
    // English's nine keys' Shift waits for a letter
    if (this.shift === 'once' && this.shownBoard() !== 'EnglishNine') {
      this.setShift('none');
    }
  }

  private popupMeasure(): (t: Lacking) => SceneSize {
    return (t: Lacking) => this.measure(t);
  }

  // PopupComponent.place: centred over the key, kept inside the keyboard, its foot on the key's
  private bubbleOf(key: KeyNode, text: string | undefined): DrawnPop | undefined {
    const theme = this.theme;
    if (text === undefined || text.length === 0 || theme === undefined) {
      return undefined;
    }
    const b = key.bounds;
    const a = this.ask(() => scenePreview(theme, this.envJson, this.measurer, text, b.right - b.left, null));
    const scene = a?.scene;
    if (scene === undefined) {
      return undefined;
    }
    const left = Math.min(Math.max((b.left + b.right - scene.width) / 2, 0), Math.max(0, this.pxWidth - scene.width));
    return new DrawnPop(scene, left, b.bottom + this.barPxHeight - scene.height);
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
  private openPopup(at: number, key: KeyNode, list: KeyList, menuStart?: number, disabled?: number[], down: boolean = false): void {
    const theme = this.theme;
    if (theme === undefined) {
      return;
    }
    const outer: PopupFrame = { left: 0, top: -this.room.above, right: this.pxWidth, bottom: this.barPxHeight + this.pxHeight };
    const b = key.bounds;
    const trigger: PopupFrame = { left: b.left, top: b.top + this.barPxHeight, right: b.right, bottom: b.bottom + this.barPxHeight };
    const count = list.items.length;
    const keyHeight = this.px(POPUP_KEY_HEIGHT_DP);
    const lift = this.px(POPUP_LIFT_DP);
    const keys = new PopupKeys(count, list.row, list.first, list.focus, keyHeight, lift, outer, trigger);
    const sizes = this.ask(() => scenePopupKeys(theme, this.envJson, this.measurer, list.items,
      menuStart === undefined ? keys.columns() : count, this.pxWidth, this.px(POPUP_KEY_MIN_WIDTH_DP), keyHeight))?.numbers ?? [];
    if (sizes.length < 3) {
      return;
    }
    const open = menuStart === undefined ? keys.open(sizes[0]) :
      PopupOpen.menu(count, sizes[0], sizes[1], lift + sizes[1], menuStart, down, outer, trigger, disabled ?? []);
    // PopupComponent.explicitLabels: a key's mark as the engine types it (letters and digits are in no map)
    const labels = list.items.map((t: string, i: number) => list.commits[i] === 'key' ? this.punctuation[t] ?? t : t);
    const popup = new OpenPopup(list.items, labels, list.commits, open, sizes);
    this.bubbles.delete(at);
    if (this.remake(popup)) {
      this.popups.set(at, popup);
    }
    this.drawPops();
  }

  private remake(p: OpenPopup): boolean {
    const theme = this.theme;
    if (theme === undefined) {
      return false;
    }
    const scene = this.ask(() => scenePopup(theme, this.envJson, this.measurer, p.labels, p.open.rows(), p.sizes[0],
      p.sizes[1], p.sizes[2], p.open.picked()))?.scene;
    if (scene !== undefined) {
      p.drawn = new DrawnPop(scene, p.open.left(), p.open.top());
    }
    if (scene !== undefined && TouchGuide.on()) {
      TouchGuide.announce(p.open.said(p.labels));
    }
    return scene !== undefined;
  }

  private closePopup(): void {
    this.popups.clear();
    this.bubbles.clear();
    this.clearPop();
  }

  // each finger's, as Android's; a popup over another finger's bubble
  private drawPops(): void {
    this.clearPop();
    this.bubbles.forEach((b: DrawnPop) => this.drawPop(b));
    this.popups.forEach((p: OpenPopup) => {
      if (p.drawn !== undefined) {
        this.drawPop(p.drawn);
      }
    });
  }

  private clearPop(): void {
    this.popCtx.clearRect(0, 0, this.pxWidth, this.room.above + this.barPxHeight + this.pxHeight);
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
    this.popCtx.translate(pop.left, pop.top + this.room.above);
    painter.drawAll(scene.base);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(false));
    }
    this.popCtx.restore();
  }

  private idle(): boolean {
    return CANDIDATES.face === 'idle' && !this.expanded && !this.shown.quick && !this.shown.clipboard;
  }

  private openPanel(board: string): void {
    this.board = board;
    this.shift = 'none';
    EMOJI_PANEL.open(board);
    this.rebuild();
  }

  // what Android's TextKeyboard and KeyboardWindow do with a key's send, for what this board has
  private act(key: KeyNode, send: string): void {
    if (this.board === 'Text' && this.typeSent(this.letterKeys.press(this.shown.letters, key, send, this.downX, this.downY, this.downAt.get(key.id) ?? nowMs(),
      this.shift !== 'none', this.punctuation), key)) {
      return;
    }
    if (send === 'caps' || send === 'caps:lock') {
      this.caps(send === 'caps:lock');
      return;
    }
    const panel = panelBoard(send);
    if (panel !== undefined) {
      this.openPanel(panel);
      return;
    }
    if (EMOJI_PANEL.key(send, false)) {
      return;
    }
    if (send === 'panel-lock') {
      this.locked = !this.locked;
      this.rebuild();
      return;
    }
    if (send.startsWith('layout:') || send === 'panel-back') {
      const board = send === 'panel-back' ? 'Text' : send.substring('layout:'.length);
      if (this.layouts.has(board)) {
        // another finger's key would be typed on the new board
        this.fingers?.cancel();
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
      // a long press taken back as a tap (its lift waited behind a stalled main thread) had opened it
      this.picker = [];
      if (!Typing.nextMethod()) {
        this.picker = this.pickerRows();
      }
      return;
    }
    if (send === 'sym:Clear' || send === 'sym:Escape') {
      Typing.retype();
      return;
    }
    const stroke = strokeKey(strokeBy(send) ?? '');
    if (stroke !== null) {
      Typing.key(stroke, '');
      return;
    }
    const keypad = keypadBy(send);
    if (keypad !== undefined) {
      Typing.keypad(keypad);
      return;
    }
    const typed = typedBy(send);
    if (typed !== undefined && typed.key === undefined) {
      this.typeItem(typed.plain, 'as-is');
      return;
    }
    const name = typed?.key;
    if (typed === undefined || name === undefined) {
      hilog.info(DOMAIN, TAG, 'scene: the key %{public}s does nothing yet', key.id);
      return;
    }
    // 分词 idle (drawn before the typing ended) would type the engine's ‘
    if (key.role === 'apostrophe' && name === "'" && !Typing.composing()) {
      return;
    }
    if (name.length === 1 && name >= 'a' && name <= 'z' && this.shift !== 'none') {
      Typing.key(name.toUpperCase(), name.toUpperCase(), this.tapOf(key));
      if (this.shift === 'once') {
        this.setShift('none');
      }
      return;
    }
    Typing.key(name, typed.plain, this.tapOf(key));
  }

  // where the finger came down on a typing key, for the slips the engine corrects by place
  private tapOf(key: KeyNode): KeyTap | undefined {
    const keys = this.scene?.keys ?? [];
    const chars = this.typingChars;
    const boxes = keys.map((k: KeyNode, i: number): TypingKey => {
      const b = k.bounds;
      return { send: chars === undefined ? k.actions.get('send') ?? '' : chars[i], left: b.left, top: b.top, right: b.right, bottom: b.bottom };
    });
    return tapOn(boxes, keys.indexOf(key), this.downX, this.downY, this.getUIContext().vp2px(1),
      chars === undefined ? letterSends(semicolonKey(this.shown.im, this.shown.scheme)) : /^.$/);
  }

  private readonly letterKeys: LetterKeys = new LetterKeys();
  // a run goes by when the fingers came down, as its bubble does
  private readonly downAt: Map<string, number> = new Map();
  // LetterKeys.chars of the scene drawn
  private typingChars: string[] | undefined = undefined;

  // a letter keyboard's press; false for none
  private typeSent(sent: BoardSent | null, key?: KeyNode): boolean {
    if (sent === null) {
      return false;
    }
    if (sent.key.length > 0) {
      Typing.key(sent.key, sent.plain, key === undefined ? undefined : this.tapOf(key));
    } else {
      Typing.text(sent.text, sent.replacing);
    }
    this.letterKeys.typed();
    if (sent.started && this.shift === 'once') {
      this.setShift('none');
    }
    return true;
  }

  // the settings' pinyin keyboard, read as a field starts
  // an email's or a URL's field types its marks as they are, and so shows them
  // and where keys type themselves the letters are the 26 (shownBoard)
  @Monitor('shown.plain')
  plainChanged(): void {
    this.closePopup();
    this.rebuild();
  }

  @Monitor('shown.tables')
  tableChanged(): void {
    this.closePopup();
    this.rebuild();
  }

  // what the letters' swipes type
  private letterFirsts(): string[] {
    const firsts: string[] = [];
    this.lists.forEach((l: KeyList, name: string) => {
      if (/^full\/[a-z]$/.test(name) && l.first >= 0) {
        firsts.push(l.items[l.first]);
      }
    });
    return firsts;
  }

  // the roots of a table's key, where the keys show them all
  private rootsOf(key: KeyNode): string | undefined {
    const letter = /^full\/([a-z])$/.exec(key.shortcut ?? '');
    return letter === null || this.shown.plain ? undefined : this.shown.table?.roots[letter[1]];
  }

  // the engine's marks on the keys once it opens (it may open after the field's first build) and as 中英文标点 flips
  @Monitor('shown.opens', 'shown.flips')
  engineOpened(): void {
    this.rebuild();
  }

  @Monitor('shown.letters', 'shown.scheme')
  nineChanged(): void {
    if (this.board === 'Text') {
      // a finger held on the old keys would type its key on the new ones
      this.fingers?.cancel();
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
    this.holdAt = -1;
    // whether the space's long press talks is the field's and the pack's
    if (this.scene !== undefined) {
      const keys = this.scene.keys;
      this.fingers?.keys(keys, keys.map((k: KeyNode) => this.touchKeyOf(k)));
    }
    // another field: nothing typed there, no grace from this one
    this.touches?.resetTyping();
    // here, not in Toolbar: it is not there while the bar shows words
    this.barState.fold.fieldStarted();
    this.barState.fold.dropSum();
    this.barState.more = false;
    this.barState.turns++;
    this.widths.clear();
    const board = this.shown.numberField ? 'Number' : 'Text';
    if (board !== this.board) {
      this.board = board;
      this.shift = 'none';
    }
    if (this.shift === 'once') {
      this.shift = 'none';
    }
    // told again: the driver clears the log, and this process may be from before
    this.loggedKeys = '';
    this.rebuild();
  }

  @Monitor('shown.fieldStops', 'shown.hides')
  fieldStopped(): void {
    this.letGoAll();
  }

  @Monitor('shown.hides')
  themeHidden(): void {
    Typing.themes.done(false);
  }

  @Monitor('shown.shows')
  showsAgain(): void {
    this.awaitThemeFrame();
    // BaseKeyboard.catchUpMinute
    if (this.builtMinute !== 0 && this.builtMinute !== minuteNow()) {
      this.rebuild();
    }
  }

  private shownBoard(): string {
    return shownBoard(this.board, this.shown.letters);
  }

  // what the scene drew is as typing was then: 分词 in Shift's place (the nine keys' 1) and Return's face follow it
  @Monitor('shown.preedit')
  preeditChanged(): void {
    this.touches?.typed(Typing.composing(), nowMs());
    if ((this.shown.preedit.length > 0) !== this.builtComposing) {
      if (this.builtComposing) {
        this.letterKeys.ended();
      }
      this.rebuild();
    }
  }

  private builtComposing: boolean = false;

  // Android's ScrollColumn on the nine side: the syllables offered while typing, the marks else
  private nineSideItems(): ScrollCell[] {
    const syllables = this.shown.preedit.length > 0 && this.shown.syllables.length > 0;
    // the rule reads the input method by name; only English types differently here
    const ime = this.english() || this.shownBoard() === 'EnglishNine' ? 'english' : '';
    const cells = syllables ? undefined : scrollShown(Typing.keySettings(), 'nine-side', undefined, this.shown.field, ime,
      false, this.punctuation, Typing.inPassword());
    return cells ?? this.shown.syllables.map((t: string): ScrollCell => ({ label: t, text: t, how: 'syllable', list: '', index: 0 }));
  }

  private nineSidePicked(i: number, cell: ScrollCell): void {
    // as tapped: its turn may come after another list's
    if (this.shown.preedit.length > 0 && this.shown.syllables.length > 0) {
      const k = syllableKey(i, this.shown.syllablesId);
      if (k !== null) {
        this.inTurn('engine', () => Typing.key(k));
      }
      return;
    }
    this.inTurn(cell.how === 'key' ? 'engine' : 'other', () => this.typeItem(cell.text, cellCommit(cell)));
  }

  @Builder
  nineSide(at: Box) {
    List({ scroller: this.columnScroller(NINE_COLUMN) }) {
      ForEach(this.nineSideItems(), (cell: ScrollCell, i: number) => {
        ListItem() {
          Text(cell.label)
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width('100%')
            .height((at.bottom - at.top) / NINE_SIDE_SHOW)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => this.nineSidePicked(i, cell))
            .gesture(LongPressGesture().onAction(() => this.columnHeld(NINE_COLUMN, i, cell)))
        }
      }, (cell: ScrollCell, i: number) => `${this.shown.syllablesId}:${i}:${cell.label}:${cell.how}`)
    }
    .position({ x: at.left, y: at.top })
    .width(at.right - at.left)
    .height(at.bottom - at.top)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onScrollStop(() => this.columnRested(NINE_COLUMN, this.nineSideItems().length, NINE_SIDE_SHOW))
    .id('nine-side')
  }

  // 选择输入法's rows, the enabled input methods; empty while it is not shown
  @Local picker: string[] = [];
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

  private pickerRows(): string[] {
    return Typing.enabledMethods();
  }

  // Android's InputMethodPickerDialog, and AddMoreInputMethodsPrompt where there is one to switch to: none
  @Builder
  methodPicker() {
    Column({ space: 4 }) {
      Text(this.picker.length > 1 ? '选择输入法' : '没有输入法可供切换')
        .fontSize(16)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.color('keyText'))
        .padding(8)
      if (this.picker.length > 1) {
        List() {
          ForEach(this.picker, (im: string) => {
            ListItem() {
              Text(nameOf(im))
                .fontSize(18)
                .fontColor(this.color(im === this.shown.im ? 'accentKey' : 'keyText'))
                .width('100%')
                .padding(10)
            }
            .accessibilityGroup(true)
            .onClick(() => {
              this.picker = [];
              this.inTurn('other', () => Typing.chooseMethod(im));
            })
            .id(`pick-${im}`)
          }, (im: string) => im)
        }
        .layoutWeight(1)
        .scrollBar(BarState.Auto)
      } else {
        Text('您想添加更多输入法吗？').fontSize(15).fontColor(this.color('keyText')).padding(8).layoutWeight(1)
      }
      Row({ space: 24 }) {
        Text('取消').fontSize(16).fontColor(this.color('keyText')).padding(10).onClick(() => this.picker = []).id('pick-cancel')
        Blank()
        Text(this.picker.length > 1 ? '输入法' : '添加')
          .fontSize(16)
          .fontColor(this.color('accentKey'))
          .padding(10)
          .onClick(() => {
            this.picker = [];
            Typing.openMethods();
          })
          .id('pick-settings')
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

  // TextKeyboard.switchCapsState
  private caps(lock: boolean): void {
    this.letterKeys.ended();
    this.setShift(lock ? (this.shift === 'lock' ? 'none' : 'lock') : this.shift === 'none' ? 'once' : 'none');
  }

  private setShift(shift: string): void {
    this.autoCaps.changed();
    this.shift = shift;
    this.rebuild();
  }

  // KeyboardWindow.updateAutoCaps, for the letters
  @Monitor('shown.capsTold')
  capsTold(): void {
    if (!['Text', 'EnglishNine'].includes(this.shownBoard())) {
      return;
    }
    const next = this.autoCaps.next(this.shift, this.shown.wantsCaps);
    if (next !== this.shift) {
      this.shift = next;
      this.rebuild();
    }
  }

  @Monitor('shown.im')
  methodChanged(): void {
    // a key held would type into the next input method; Android lets go of every touch as the keyboard changes
    this.fingers?.cancel();
    this.closePopup();
    this.expanded = false;
    this.setShift('none');
    this.capsTold();
  }

  @Builder
  bar() {
    Stack() {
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
        TitleRow({ title: '文本编辑', colors: this.colors, back: () => EDITING.close() })
      } else if (this.idle()) {
        Toolbar({ colors: this.colors, icons: this.barIcons, openPanel: (board: string) => this.openPanel(board) })
      } else if (this.categoriesSlot !== undefined && !this.shown.clipboard) {
        TitleRow({ title: '符号', colors: this.colors, back: () => this.closeSymbols() })
      } else if (CANDIDATES.face === 'candidate' && !this.shown.clipboard) {
        CandidateBar({
          accent: this.color('accentKey'), icons: this.barIcons, family: this.family, toggle: () => this.toggleGrid(),
          held: (index: number, text: string) => this.held(index, text, false)
        })
      }
      EmojiTabs({ look: this.tabsLook })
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
    const theme = this.theme;
    const env = new Env(width, height, this.getUIContext().vp2px(1), this.shown.dark, 'none', '', false, undefined);
    if (theme === undefined) {
      return undefined;
    }
    const built = buildScene(theme, this.symbolKey, JSON.stringify(env), this.measurer, (t: Lacking) => this.measure(t));
    built.problems.forEach((p) => hilog.error(DOMAIN, TAG, 'symbol key refused: %{public}s', p.message));
    return built.scene;
  }

  private closeSymbols(): void {
    this.board = 'Text';
    this.rebuild();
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
          Text(cell.label)
            .fontSize(SCROLL_TEXT)
            .fontColor(this.color('altKeyText'))
            .textAlign(TextAlign.Center)
            .maxLines(1)
            .width('100%')
            .height((side.at.bottom - side.at.top) / side.show)
            .stateStyles({
              pressed: { .backgroundColor(this.color('keyPressHighlight')) },
              normal: { .backgroundColor(Color.Transparent) }
            })
            .onClick(() => cell.how === 'keypad' ? Typing.keypad(cell.text) : this.typeItem(cell.text, cellCommit(cell)))
            .gesture(LongPressGesture().onAction(() => this.columnHeld(at, i, cell)))
            .id(`side-${cell.label}`)
        }
      }, (cell: ScrollCell, i: number) => `${i}:${cell.label}:${cell.how}`)
    }
    .position({ x: side.at.left, y: side.at.top })
    .width(side.at.right - side.at.left)
    .height(side.at.bottom - side.at.top)
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onScrollStop(() => this.columnRested(at, side.cells.length, Math.max(1, side.show)))
  }

  // stopped between two items, an end showed half of one: on to the nearest whole one
  private columnRested(side: number, count: number, show: number): void {
    const at = this.columnAt(side);
    if (at === undefined) {
      return;
    }
    const h = (at.bottom - at.top) / show;
    const scroller = this.columnScroller(side);
    const now = scroller.currentOffset().yOffset;
    const to = scrollRestItem(now, h, count, show) * h;
    if (Math.abs(to - now) > 0.5) {
      scroller.scrollTo({ xOffset: 0, yOffset: to, animation: { duration: COLUMN_REST_MS } });
    }
  }

  // the nine keys' side column is NINE_COLUMN, the scene's scroll columns from 0
  private columnScroller(side: number): Scroller {
    while (this.columnScrollers.length <= side + 1) {
      this.columnScrollers.push(new Scroller());
    }
    return this.columnScrollers[side + 1];
  }

  private columnAt(side: number): Box | undefined {
    return side === NINE_COLUMN ? this.nineSlot : this.scrollColumns[side]?.at;
  }

  // the list a column shows now: a menu's pick on another's does nothing
  private columnShows(side: number): string | undefined {
    return side === NINE_COLUMN ? this.nineSideItems()[0]?.list : this.scrollColumns[side]?.cells[0]?.list;
  }

  // ScrollColumn's long press: the menu beside the item, where it is in view
  private columnHeld(side: number, i: number, cell: ScrollCell): void {
    const at = this.columnAt(side);
    if (at === undefined) {
      return;
    }
    const h = (at.bottom - at.top) / (side === NINE_COLUMN ? NINE_SIDE_SHOW : Math.max(1, this.scrollColumns[side]?.show ?? 1));
    const top = at.top + i * h - this.columnScroller(side).currentOffset().yOffset;
    if (this.columnMenu.open(cell, side, Math.min(Math.max(top, at.top), at.bottom - h))) {
      KeyFeedback.buzz(true);
    }
  }

  private pickSymbol(symbol: string): void {
    if (!Typing.inPassword()) {
      this.symbolStore?.use(symbol, Typing.habits());
      // locked, the panel stays: the recently used are there to go to now
      this.recentEmpty = this.recentShown().length === 0;
    }
    Typing.text(symbol);
    if (!this.locked) {
      this.fingers?.cancel();
      this.closeSymbols();
    }
  }

  // a card or the gate is over the keyboard: a reader finds nothing under it
  private covered(): boolean {
    return this.picker.length > 0 || this.keyboardPicker.rows.length > 0 || this.menu.length > 0 || this.card !== undefined || this.shown.gate !== undefined;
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
              this.keyboard()
            }
            .width('100%')
            .height('100%')
            .padding({ left: `${this.style.handLeft()}px`, right: `${this.style.handRight()}px` })
            .translate({ x: `${this.style.handShift}px` })
            .scale({ x: this.style.handScale, centerX: `${this.style.handPivot}px` })
            OneHandedSide({ colors: this.colors, icons: this.barIcons })
          }
          .width('100%')
          .layoutWeight(1)
          .padding({ left: `${this.room.left + this.room.side}px`, right: `${this.room.right + this.room.side}px` })
          .backgroundColor(this.color('background'))
          if (this.style.stripAt(false)) {
            FloatingStrip({ colors: this.colors, icons: this.barIcons })
          }
          Column().width('100%').height(`${this.room.bottom + this.room.below}px`).backgroundColor(this.color('background'))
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
        visible: this.shown.shows + this.shown.hides > 0 && this.shown.showing && !this.shown.clipboard && !isPanel(this.board) &&
          this.categoriesSlot === undefined
      })
      Stack() {
        OverApp({ colors: this.colors, ground: stripGround(this.colors['background'] ?? 0, this.barBase?.color ?? 0) })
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
        left: `${this.room.left + this.room.side + this.style.handLeft()}px`,
        right: `${this.room.right + this.room.side + this.style.handRight()}px`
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
            held: (s: string) => this.heldSymbols = this.category === RECENT ? [] : symbolPopup(s)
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
        if (this.barState.more && this.idle()) {
          MorePanel({ colors: this.colors, icons: this.barIcons, openPanel: (board: string) => this.openPanel(board) })
        }
        if (this.columnsBare()) {
          ForEach(this.scrollColumns, (side: ScrollSide, i: number) => {
            this.scrollColumn(side, i)
          }, (side: ScrollSide, i: number) => `${i}:${JSON.stringify(side)}`)
          if (this.columnMenu.cell !== undefined && this.columnAt(this.columnMenu.side) !== undefined) {
            ColumnMenuView({
              menu: this.columnMenu, at: this.columnAt(this.columnMenu.side), colors: this.colors,
              pick: (op: string) => runColumnMenu(this.columnMenu, op, this.columnShows(this.columnMenu.side), () => this.rebuild())
            })
          }
          // a builder keeps the values it was first given: made anew where the slot moves (a fold, a turn)
          ForEach(this.nineSlot === undefined ? [] : [this.nineSlot], (at: Box) => {
            this.nineSide(at)
          }, (at: Box) => `${at.left}:${at.top}:${at.right}:${at.bottom}`)
        }
        if (this.shown.clipboard) {
          ClipboardPanel({ colors: this.colors })
        }
        if (this.shown.quickList && !this.shown.clipboard) {
          QuickListPanel({ colors: this.colors })
        }
        if (this.editing.open) {
          TextEditPanel({ colors: this.colors })
        }
        if (this.voiceShown.on) {
          VoiceLayer({ colors: this.colors })
        }
      }
      .width('100%')
      .layoutWeight(1)
    }
    .width('100%')
    .height('100%')
    .accessibilityLevel(this.covered() ? 'no-hide-descendants' : 'auto')
    // nor over the clipboard, whose paste button the system refuses under any other component
    if (this.spokenKeys.length > 0 && !this.covered() && !this.shown.clipboard && !(this.barState.more && this.idle()) &&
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
      this.gatePage(this.shown.gate)
    }
  }

  @Builder
  gatePage(gate: PackGate) {
    Column({ space: 12 }) {
      Text(gate.title).fontSize(18).fontWeight(FontWeight.Bold).fontColor(this.color('keyText')).textAlign(TextAlign.Center)
        .id('gate-title')
      Text(gate.hint).fontSize(14).fontColor(this.color('keyText')).opacity(0.7).textAlign(TextAlign.Center).id('gate-hint')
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
        this.ready = true;
        this.rebuild();
      })
      .onAreaChange((_old: Area, now: Area) => {
        this.areaVp = [now.width as number, now.height as number];
        this.sized();
      })
      .onTouch((event: TouchEvent) => this.touched(event, this.fingers))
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
  // 键盘高度 紧凑, and 大小与样式's key style over the theme's
  compact: boolean = false;
  keyStyle: Object | undefined = undefined;
  // KeyboardStyle's: floating at a text scale
  floating: number | undefined = undefined;
  // the theme's @im= and @field= scenes, in place of input's
  typed: string[] | undefined = undefined;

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
  schemeTypes: string[] = [];
  table: string | undefined = undefined;
  tableExtra: string | undefined = undefined;
  roots: boolean = false;
  tableLookUp: boolean = false;
  lookingUp: boolean = false;
  composing: boolean = false;
  field: string = 'text';
  pad: string | undefined = undefined;
  filterKinds: boolean = false;
  filterTones: boolean = false;
  filterSingles: boolean = false;
  filterStrokes: boolean = false;
}

class EnvTexts {
  imeName: string;
  back: string = '返回';
  comma: string = ',';
  a11yGrouped: string = '%1$s，%2$s';
  a11ySpace: string = '空格，%1$s';
  period: string = '.';
  returnIcon: string = 'enter';
  returnLabel: string = '回车';
  confirm: string = '确定';
  letterCase: string = 'shift';
  punctuation: Record<string, string> = {};
  alts: Record<string, string> = {};
  nineLetters: Record<string, string> = {};
  other: Record<string, string> = {};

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

interface BarIconsFile {
  toolbarFallback: Record<string, IconData>;
}

class ScrollSide {
  readonly at: Box;
  readonly cells: ScrollCell[];
  readonly show: number;

  constructor(at: Box, cells: ScrollCell[], show: number) {
    this.at = at;
    this.cells = cells;
    this.show = show;
  }
}

class Item {
  text: string;
  commit: string;

  constructor(text: string, commit: string) {
    this.text = text;
    this.commit = commit;
  }
}

// a long press's keys as shown: its items, where they are and the one under the finger, and the keys' width, height, text size
class DrawnPop {
  scene: Scene;
  left: number;
  top: number;

  constructor(scene: Scene, left: number, top: number) {
    this.scene = scene;
    this.left = left;
    this.top = top;
  }
}

class OpenPopup {
  items: string[];
  labels: string[];
  commits: string[];
  open: PopupOpen;
  sizes: number[];
  drawn: DrawnPop | undefined = undefined;

  constructor(items: string[], labels: string[], commits: string[], open: PopupOpen, sizes: number[]) {
    this.items = items;
    this.labels = labels;
    this.commits = commits;
    this.open = open;
    this.sizes = sizes;
  }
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

// a touch waits in the queue some frames at most
const DOWN_AGE_MOST_MS = 1000;

function downAgeOf(ago: number): number {
  return ago >= 0 && ago <= DOWN_AGE_MOST_MS ? ago : 0;
}

function nowMs(): number {
  return systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, true) / 1e6;
}

function textOf(res: resourceManager.ResourceManager, path: string): string {
  return util.TextDecoder.create('utf-8').decodeToString(res.getRawFileContentSync(path));
}

function minuteNow(): number {
  return Math.floor(Date.now() / 60000);
}
