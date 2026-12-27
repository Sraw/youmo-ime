// The keyboard's keys without their drawing: the scene built for the board shown, the fingers on it and what each key
// does. KeyboardPage draws what it builds and hands it the touches; the test harness drives it with no page at all.
import BuildProfile from 'BuildProfile';
import { util } from '@kit.ArkTS';
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BoardSent, commandPicks, KeyList, KeyTap, KeyTouches, PopupFrame, PopupKeys, PopupOpen, SceneLayout, SceneMeasurer, SceneSize,
  SceneTheme, ShiftRules, ThemeBoards, TouchAct, TouchKey, TouchLive, bubbleStays, editsList, functionLongPress, keyBubbles, keyListsNewer,
  keyMenu, keyStyle, layoutTap, methodMenu, popupMoves, popupPencil,
  sceneMenu, sceneMenuKeys, sceneTyped, scenePopup, scenePopupKeys, scenePreview, scenePreviewWords, pressOf, pressTaps, spaceHeld, strokeKey,
  boardId, drawnInput, tableExtra } from 'libyoumo_ohos.so';
import { CANDIDATES } from './CandidateBar';
import { CLIPBOARD, openFavorites } from './ClipboardPanel';
import { chooseTones, tonesChosen } from './FilterBar';
import { KeyFeedback } from './KeyFeedback';
import { MOVING } from './MovingPicture';
import { CornerTurns, filledIn, KeyResolvings, keysState, nowTyped } from './KeyResolvings';
import { LIVE, LiveVariables } from './LiveVariables';
import { KEY_EFFECTS } from './KeyEffects';
import { KEY_MOTION } from './KeyPressMotion';
import { PopFrames, PopMotion } from './PopupMotion';
import { Picture } from './scene/ScenePainter';
import { Box, Built, KeyNode, Lacking, PopupAnswer, Scene, askPopup, buildScene } from './scene/SceneBytes';
import { inOrder, SCENES } from './scene/KeptScenes';
import { ENGLISH, isTable, KEY_SWIPES_PAGE, nameOf, SHUANGPIN } from '../common/InputMethods';
import {
  clockOf, keypadBy, Marks, listShown, returnFace, semicolonKey,
  shownBoard, strokeBy, strokeLetters, tapOn, typedBy, typedOf, TypingKey, letterSends,
  writtenOn
} from './KeyRules';
import { TouchGuide } from './Speech';
import { Clock, KeyFingers, TouchDoors } from './Touches';
import { commandName } from '../common/CommandNames';
import { slotOf } from '../common/KeyboardChoices';
import { LayoutEntry } from '../common/Layouts';
import { KEYBOARD_PICKER } from './KeyboardPicker';
import { isPanel, panelBoard } from './EmojiData';
import { EMOJI_PANEL } from './EmojiPanel';
import { LetterKeys } from './LetterKeys';
import { Ink } from './Ink';
import { Shown, Typing } from './Typing';
import { DRAWS_GLIDE, HOLD_TALKS, Settings } from '../common/Settings';
import { CANCEL_SHARE, VOICE } from './Voice';
import { VOICE_BOARD } from './VoiceBoard';
import { PANEL_ROOM } from './PanelRoom';
import { PET } from './Pet';
import { EDITING } from './TextEditPanel';
import { TOOLBAR, togglePanel, toggleToolbar } from './Toolbar';
import { FLOATING, ONE_HANDED, STYLE } from './KeyboardStyle';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// the side areas beside the docked keys (Android's WideSideKeyboard)
export const WIDE_PAD = 'wide-pad';
export const WIDE_COLUMNS = 'wide-columns';
// in the HAP's rawfile, put there by tools/build-hap.sh from keyboard-scene and the theme maker's icons
// the boards `layout:` names, as Android's KeyboardWindow
const LAYOUTS: Map<string, string> = new Map([
  ['Text', 'scene/qwerty.xml'], ['Symbol', 'scene/symbols.xml'], ['Number', 'scene/number.xml'], ['Nine', 'scene/nine.xml'],
  ['Luan17', 'scene/luan17.xml'], ['Stroke', 'scene/stroke.xml'], ['Emoji', 'scene/emoji.xml'], ['Emoticon', 'scene/emoticon.xml'],
  ['EmojiSearch', 'scene/emoji-search.xml'], ['Pinyin14', 'scene/k14.xml'], ['Pinyin18', 'scene/k18.xml'],
  ['Shuangpin14', 'scene/k14.xml'], ['Shuangpin18', 'scene/k18.xml'], ['ShuangpinNine', 'scene/nine.xml'],
  ['Table14', 'scene/k14.xml'], ['Table18', 'scene/k18.xml'], ['TableNine', 'scene/nine.xml'],
  ['EnglishNine', 'scene/nine.xml'], ['ZhuyinNine', 'scene/zhuyin-nine.xml'], ['ZhuyinFull', 'scene/zhuyin.xml'],
  [WIDE_PAD, 'scene/wide-pad.xml'], [WIDE_COLUMNS, 'scene/wide-columns.xml']
]);
const FRAGMENTS: string[] = ['grouped-bottom'];
// TextKeyboard's ADDRESS_NAMES
const ADDRESS_ROLES = ['slash', 'at', 'dot', 'domain', 'semicolon', 'star'];
// KeyState::ALL's index of Disabled: a faded key takes no touch
const DISABLED = 4;
// the cursor's commands, as the toolbar's 左移 and 右移
const CURSOR_WAYS: Map<string, number> = new Map([
  ['cursor_left', inputMethodEngine.CURSOR_LEFT], ['cursor_right', inputMethodEngine.CURSOR_RIGHT],
  ['cursor_up', inputMethodEngine.CURSOR_UP], ['cursor_down', inputMethodEngine.CURSOR_DOWN]
]);
// what a function key's long press runs here (123's, 符's and ⇧'s)
const HELD_RUNS: string[] = ['unicode', 'quickphrase', 'caps:lock'];
// pinyin's and 双拼's nine keys; the 14 and 18 keys; where 笔画筛选 draws (Android: not English's nine keys nor zhuyin's)
const NINES: string[] = ['Nine', 'ShuangpinNine', 'TableNine'];
const GROUPED: string[] = ['Pinyin14', 'Pinyin18', 'Shuangpin14', 'Shuangpin18', 'Table14', 'Table18'];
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
const MENU_LIFT_DP = 52;
// a touch waits in the queue some frames at most
const DOWN_AGE_MOST_MS = 1000;

/** What the keys' page does with what is built and acted: KeyboardPage's canvases, or the harness's record. */
export interface ActsView {
  /** A scene was built: its slots, the screen reader's keys, the keys and the bar drawn. */
  built: (scene: Scene, settings: Settings, ime: string, punctuation: Record<string, string>) => void;
  /** The keys, or those in [around] alone. */
  draw: (around?: Box) => void;
  /** The popups there now, over one another in this order. */
  drawPops: (pops: DrawnPop[]) => void;
  clearPop: () => void;
  /** Whether no panel is over the keys. */
  bare: () => boolean;
  /** A glide's trail, cleared where [line] is empty. */
  trail: (line: number[]) => void;
  /** 选择输入法, the input methods and the other apps' keyboards; [adds]: with no other to go to, that is said instead. */
  pick: (rows: string[], adds: boolean) => void;
  openSymbols: () => void;
  /** The bar's height in px, over the keys. */
  barHeight: () => number;
  measure: (t: Lacking) => SceneSize;
  image: (file: string) => Picture | undefined;
  /** Each act the fingers tell a key, before it is done: the harness's record of which key a touch landed on. */
  heard: (key: KeyNode, act: TouchAct) => void;
}

// what these change is shown at once, whatever waits for the engine
const VIEW_COMMANDS: string[] = ['hide_keyboard', 'symbols', 'number_pad', 'emoji', 'clipboard', 'toolbar', 'panel', 'edit_menu',
  'choose_input_method', 'choose_keyboard', 'kaomoji', 'clipboard_favorites', 'voice_board', 'floating', 'one_handed'];

interface PressedOn {
  board: string;
  shift: string;
}

export class KeyboardActs {
  readonly view: ActsView;
  // what a finger held is let go of, unacted: the field under it ended or changed
  touches: KeyTouches | undefined = undefined;
  fingers: KeyFingers<KeyNode> | undefined = undefined;
  // those told to touches
  private swipes: string = '';
  // the keys' canvas is there to draw on
  ready: boolean = false;
  pxWidth: number = 0;
  pxHeight: number = 0;
  // vp2px(1)
  density: number = 1;
  theme: SceneTheme | undefined = undefined;
  readonly layouts: Map<string, SceneLayout> = new Map();
  /** The boards the theme in use brings, and those of them this keyboard could not make a scene of. */
  private themeBoards: ThemeBoards | undefined = undefined;
  private readonly themed: Map<string, SceneLayout | undefined> = new Map();
  fragments: Record<string, string> = {};
  // the user's, by the file read
  private readonly userLayouts: Map<LayoutEntry, SceneLayout> = new Map();
  // those the engine would not build: the app's is drawn
  private readonly refused: Set<LayoutEntry> = new Set();
  board: string = 'Text';
  // TextKeyboard's CapsState, as the env's shift
  shift: string = 'none';
  // the keys' marks as typed now (BaseKeyboard.keysPunctuation): what labels, bubbles and long presses show
  punctuation: Record<string, string> = {};
  // the nine keys' 1 as last drawn
  private nineOne: string[] = [];
  private readonly autoCaps: ShiftRules = new ShiftRules();
  // the sizes told stay known to it: a later build measures only new texts
  measurer: SceneMeasurer = new SceneMeasurer();
  scene: Scene | undefined = undefined;
  // by TouchAct.key: a split keyboard's two G's have one id
  readonly pressed: Map<number, KeyNode> = new Map();
  // the wide side area's keys under a finger (KeyboardPage's own fingers), by TouchAct.key: the keyboard is still touched
  // while one stays
  readonly wideDown: Set<number> = new Set();
  // the expanded page's side keys'
  readonly sideDown: Set<number> = new Set();
  // the keys' looks changed since they were drawn
  stale: boolean = false;
  // or no more than these places (px)
  staleAt: Box[] = [];
  // whether the touch may glide, asked as it comes down
  glides: boolean = false;
  // ms from the last finger's coming down to its being heard
  private downAgo: number = 0;
  // handwriting moved since it was drawn
  inkStale: boolean = false;
  // the board and width written on
  private inkOn: string = '';
  // the 注音 keys the hint was asked for as they came up: 简体 turned on under them asks no more
  private zhuyinAsked: string = '';
  // Typing.strokeLift as it came down
  strokeLift: string | undefined = undefined;
  // by TouchAct.key, as popups
  readonly bubbles: Map<number, DrawnPop> = new Map();
  private envJson: string = '';
  // the board's named keys' lists, by name, as Shift has the letters
  private lists: Map<string, KeyList> = new Map();
  private readonly resolvings: KeyResolvings = new KeyResolvings();
  // where the last finger went down
  private downX: number = 0;
  private downY: number = 0;
  // the key whose long press holds a talk (-1: none), and where its own finger was when its first move came: another
  // finger's down is not its
  holdAt: number = -1;
  private holdY: number | undefined = undefined;
  readonly popups: Map<number, OpenPopup> = new Map();
  // the scene's corners of variables; undefined while no layout's settings are read
  private turns: CornerTurns | undefined = undefined;
  // the board the symbols were opened over, which their back key gives back
  private under: string = 'Text';

  // SymbolPanel.returnsAfterPick: one symbol is what is wanted most often, unless locked
  get locked(): boolean {
    return Typing.settingsNow().symbolsLocked;
  }

  constructor(view: ActsView) {
    this.view = view;
    // 🌐 pinned on the bar, held: the list of input methods, as the command's
    TOOLBAR.command = (name: string) => this.command(name);
    CLIPBOARD.keys = this;
  }

  /** The fingers on the keys, at the screen's [density] (vp2px(1)). */
  start(density: number): void {
    this.density = density;
    // what failed can quote what was typed
    const keys: TouchDoors<KeyNode> = {
      live: () => this.live(),
      act: (key: KeyNode, act: TouchAct) => this.keyAct(key, act),
      board: (act: TouchAct) => this.boardAct(act),
      field: () => this.fieldNow(),
      failed: (e: Object) => hilog.error(DOMAIN, TAG, 'touch: %{private}s', (e as Error).message),
      done: () => this.acted()
    };
    this.touches = new KeyTouches(density);
    this.fingers = new KeyFingers<KeyNode>(this.touches, Clock.current, keys);
  }

  get shown(): Shown {
    return Typing.shown;
  }

  /** The built-in layouts, from the HAP's rawfile. */
  load(res: resourceManager.ResourceManager): void {
    const fragments: Record<string, string> = {};
    FRAGMENTS.forEach((id: string) => fragments[id] = textOf(res, `scene/${id}.xml`));
    this.fragments = fragments;
    LAYOUTS.forEach((path: string, name: string) => this.layouts.set(name,
      SceneLayout.panel(name) ?? new SceneLayout(textOf(res, path), fragments)));
    this.board = this.fieldBoard();
  }

  measure(t: Lacking): SceneSize {
    return this.view.measure(t);
  }

  /** A finger comes down: the keys pressed are those drawn now, not as they were. */
  beforeDown(ago: number): void {
    // a key just typed may have turned Shift into 分词: the finger presses what is drawn now, not what was
    this.preeditChanged();
    this.strokeLift = STROKED.includes(this.shownBoard()) ? Typing.strokeLift() : undefined;
    CANDIDATES.tones = this.tonesDrawn();
    this.glides = ['Text', 'Nine'].includes(this.shownBoard()) && Typing.glides();
    // the event's clock may not count the time asleep as nowMs's does: an age past any queue's is that, and none
    this.downAgo = ago >= 0 && ago <= DOWN_AGE_MOST_MS ? ago : 0;
    // VoiceHoldSession.pressedAgain: a press once the held space is let go cuts the tail short
    if (this.holdAt < 0 && VOICE.holding()) {
      VOICE.pressedAgain();
    }
  }

  /** What a finger held let go of, as a field starts or stops or the keyboard hides. */
  letGo(): void {
    this.fingers?.cancel();
    this.closePopup();
    Typing.touched(false);
  }

  /**
   * A number's field opens on the pad, any other on the letters unless the pad is kept (StickyNumbers). A new field's
   * kind and Return are its own, and a Shift tapped once in the last one is not carried over (a lock is). The keys are
   * built after it (rebuild): whether the space's long press talks is the field's and the pack's.
   */
  fieldStarted(): void {
    this.letGo();
    this.holdAt = -1;
    // another field: nothing typed there
    this.touches?.resetTyping();
    const board = this.fieldBoard();
    if (board !== this.board) {
      this.board = board;
      this.shift = 'none';
    }
    if (this.shift === 'once') {
      this.shift = 'none';
    }
  }

  // NumberPad.of, or the number keyboard kept from another field
  private fieldBoard(): string {
    return this.shown.numberField || this.shown.numbersKept ? 'Number' : 'Text';
  }

  fieldStopped(): void {
    this.letGo();
  }

  /** Shown again: the lock goes on where no field started meanwhile. */
  shownAgain(): void {
    Typing.numbersHidden();
    Typing.numbers.shownAgain(this.board === 'Number');
  }

  // the engine's marks on the keys once it opens (it may open after the field's first build) and as 中英文标点 flips
  engineOpened(): void {
    this.rebuild();
  }

  // Shift and 分词 change places with writing; an email's or a URL's field types its marks as they are; a table
  // changes the letters
  shapeChanged(): void {
    this.closePopup();
    this.rebuild();
  }

  /** The screen's density (vp2px(1)), which a fold changes without changing the keys' size in vp: the touches' too. */
  densityIs(density: number): void {
    if (density === this.density) {
      return;
    }
    this.fingers?.cancel();
    this.start(density);
    this.swipes = '';
  }

  /** Folded, unfolded or turned: the fingers let go as the system's cancel, long presses closed; the code stays. */
  resized(): void {
    this.fingers?.resized();
    this.closePopup();
    Typing.touched(false);
  }

  /**
   * What shows, as split_keyboard names it (Android's InputView.placement): [over] a page of the keyboard's over the keys
   * (⋯, text editing, quick input), which take the whole width.
   */
  splitWindow(expanded: boolean, clipboard: boolean, over: boolean): string {
    const board = this.shownBoard();
    return over ? 'Other' : clipboard ? 'Clipboard' : expanded ? 'ExpandedCandidates' :
      board === 'Symbol' || isPanel(board) ? 'Picker' : this.lettersShown() ? 'Letters' : 'OtherLayout';
  }

  /** KeyboardWindow.lettersShown: one a split leaves where it is, in halves or whole, where the others dock. */
  lettersShown(): boolean {
    const board = this.shownBoard();
    // a user's number pad or symbols dock as the app's do, whatever they say of a split
    const own = board === 'Number' || board === 'Symbol' ? undefined : this.userLayout()?.layout;
    return own === undefined ? board === 'Text' : own.onSplit !== 'side';
  }

  /** KeyboardWindow.styleBoard: the letter keyboard shown or under a panel, by whose own style all of them go. */
  styleBoard(): string {
    return this.userLayout(shownBoard('Text', this.shown.letters))?.id ?? boardId(this.shown.letters);
  }

  /** KeyboardWindow.narrowShown: a narrow keyboard of keys at [window], not the number pad. */
  narrowShown(window: string): boolean {
    return window === 'OtherLayout' && this.shownBoard() !== 'Number';
  }

  // what the scene drew is as typing was then: 分词 in Shift's place (the nine keys' 1) and Return's face follow it
  preeditChanged(): void {
    this.touches?.typed(Typing.composing());
    if ((this.shown.preedit.length > 0) !== this.builtComposing) {
      if (this.builtComposing) {
        this.letterKeys.ended();
      }
      this.rebuild();
    } else if (this.shown.inking !== this.builtInking && this.shownBoard() === 'Stroke') {
      this.rebuild();
    }
  }

  // KeyboardWindow.updateAutoCaps, for the letters
  capsTold(): void {
    const next = this.capsNow();
    if (next !== this.shift) {
      this.shift = next;
      this.rebuild();
    }
  }

  private capsNow(): string {
    return ['Text', 'EnglishNine'].includes(this.shownBoard()) ? this.autoCaps.next(this.shift, this.shown.wantsCaps) : this.shift;
  }

  // a key held would type into the next input method; Android lets go of every touch as the keyboard changes
  methodChanged(): void {
    this.fingers?.cancel();
    this.closePopup();
    this.autoCaps.changed();
    this.shift = 'none';
    this.shift = this.capsNow();
    this.rebuild();
  }

  // a finger held on the old keys would type its key on the new ones
  lettersChanged(): void {
    this.fingers?.cancel();
    this.closePopup();
    this.rebuild();
  }

  /**
   * KeyboardWindow.lettersForSwitch: 切键盘, 切输入法 or 选输入法 (a key's, 🌐 on the toolbar) run over the number pad opened
   * by hand show the letters they are for, which could not be seen under the numbers. A number field keeps its own, a
   * locked pad its lock.
   */
  private lettersForSwitch(): void {
    if (this.board === 'Number' && !this.shown.numberField && !Typing.numbers.locked()) {
      this.showLayout('Text');
    }
  }

  /**
   * KeyboardWindow.lettersForQuickInput: 快速输入's keywords are letters, so opened over the number pad, the symbols or a
   * panel it shows the letters, as their back key would; only on the way in, so 123 within it still types digits.
   */
  quickChanged(): void {
    if (!this.shown.quick || this.board === 'Text') {
      return;
    }
    this.fingers?.cancel();
    this.closePopup();
    // the pad may lie under the symbols, locked
    Typing.numbers.switched(false);
    this.board = 'Text';
    this.shift = 'none';
    this.rebuild();
  }

  /** The keys drawn in [theme] from the next build on. */
  useTheme(theme: SceneTheme): void {
    SCENES.clear();
    this.theme = theme;
  }

  layoutsChanged(): void {
    SCENES.clear();
    this.userLayouts.clear();
    this.refused.clear();
    this.closePopup();
    this.rebuild();
  }

  english(): boolean {
    return this.shown.im === ENGLISH;
  }

  /** Another theme; dir: a pack's, undefined for the app's own. */
  brings(dir: string | undefined): void {
    this.themeBoards = dir === undefined ? undefined : new ThemeBoards(dir);
    this.themed.clear();
  }

  /** The theme's layout of the board or of that id; undefined where the app's is drawn. */
  ofTheme(name: string): SceneLayout | undefined {
    if (!this.themed.has(name)) {
      this.themed.set(name, this.themeBoards?.layout(name) ?? undefined);
    }
    return this.themed.get(name);
  }

  // the user's layout drawn for a board, the one shown
  userLayout(board: string = this.shownBoard()): LayoutEntry | undefined {
    const slot = this.shown.plain ? 'english' : slotOf(this.shown.im) ?? '';
    const own = Typing.layouts.drawn(board, slot);
    if (own === undefined || this.refused.has(own)) {
      return undefined;
    }
    if (!this.userLayouts.has(own)) {
      this.userLayouts.set(own, SceneLayout.user(own.text));
    }
    return own;
  }

  /** The expanded candidates' side keys' env, over the keyboard shown; [pages]: whether the grid goes on up and down. */
  sideEnv(width: number, height: number, density: number, pages: boolean[]): Env {
    const env = new Env(width, height, density, this.shown.dark, 'none', '', false, undefined);
    env.input.underBackspaceOnTop = this.scene?.backspaceOnTop ?? false;
    if (!pages[0]) {
      env.states['page-up'] = ['disabled'];
    }
    if (!pages[1]) {
      env.states['page-down'] = ['disabled'];
    }
    return env;
  }

  // a layout no scene could be made of: the app's in its place, until it or the theme is another
  refuse(own: LayoutEntry | undefined): void {
    if (own !== undefined) {
      this.refused.add(own);
      this.rebuild();
    } else if (this.refusesThemes(this.shownBoard())) {
      this.rebuild();
    }
  }

  private refusesThemes(name: string): boolean {
    const was = this.ofTheme(name) !== undefined;
    this.themed.set(name, undefined);
    return was;
  }

  /** The scene of the keys beside the board: the theme's layout of the id `name`, the app's where it brings none or no
   * scene can be made of it. */
  areaScene(name: string, apps: SceneLayout | undefined, envOf: (layout: SceneLayout) => Env): Scene | undefined {
    const theme = this.theme;
    const layout = this.ofTheme(name) ?? apps;
    if (theme === undefined || layout === undefined) {
      return undefined;
    }
    let scene: Scene | undefined = undefined;
    try {
      const built = buildScene(theme, layout, JSON.stringify(envOf(layout)), this.measurer, (t: Lacking) => this.measure(t));
      built.problems.forEach((p) => hilog.error(DOMAIN, TAG, '%{public}s refused: %{public}d %{public}s', name, p.line, p.message));
      scene = built.scene;
    } catch (e) {
      hilog.error(DOMAIN, TAG, '%{public}s: %{public}s', name, (e as Error).message);
    }
    return scene === undefined && this.refusesThemes(name) ? this.areaScene(name, apps, envOf) : scene;
  }

  // the canvas in px, as Android's: the scene's sizes and the theme's dp are the engine's to work out from density
  rebuild(): void {
    Typing.boardShown(writtenOn(this.shownBoard()));
    const theme = this.theme;
    const own = this.userLayout();
    const layout = own !== undefined ? this.userLayouts.get(own) :
      this.ofTheme(this.shownBoard()) ?? this.layouts.get(this.shownBoard());
    if (!this.ready || this.pxWidth <= 0 || this.pxHeight <= 0 || theme === undefined || layout === undefined) {
      return;
    }
    const caps = this.shift !== 'none';
    const settings = Typing.keySettings();
    const semicolon = semicolonKey(this.shown.im, this.shown.semicolon);
    const punctuation = Typing.punctuation();
    this.punctuation = punctuation;
    const swipes = settings.keySwipes;
    if (swipes !== this.swipes) {
      this.swipes = swipes;
      this.touches?.setSwipes(swipes);
    }
    Typing.tableAtHeight();
    const table = this.shown.plain ? undefined : this.shown.table;
    const labelled = table !== undefined && Object.keys(table.labels).length > 0;
    // the corners' are the full keyboard's: a key of several letters has its names under them
    const cornered = labelled && this.shownBoard() === 'Text';
    const roots = cornered && Object.keys(table?.roots ?? {}).length > 0 ? table?.roots : undefined;
    // TextKeyboard alone is built split, as Android's; the others are docked by the page
    const split = this.lettersShown() && STYLE.splitsFor(this.styleBoard());
    const keys = this.resolvings.of(layout, settings, semicolon, split);
    const state = keysState(settings, caps, punctuation, cornered, roots,
      this.english() || this.shownBoard() === 'EnglishNine', this.shown.field);
    keys?.setState(state);
    this.lists = new Map();
    keys?.lists().forEach((l: KeyList) => this.lists.set(l.name, l));
    const corners = keys === null ? undefined : JSON.parse(keys.marks()) as Marks;
    this.nineOne = corners?.nineOne ?? [];
    const envOf = new Env(this.pxWidth, this.pxHeight, this.density, this.shown.dark, this.shift,
      nameOf(this.shown.im), this.board === 'Number' ? Typing.numbers.locked() : this.locked, corners);
    envOf.texts.shows(inOrder(punctuation));
    if (STYLE.floating) {
      envOf.floating = STYLE.textScale;
      envOf.density *= STYLE.resize;
    }
    envOf.split = split;
    envOf.texts.alts = inOrder(keys?.readings() ?? {});
    const typing = this.shown.preedit.length > 0;
    const onTable = isTable(this.shown.im) && !this.shown.plain;
    // a plain field has no table's keys
    const drawn = drawnInput(onTable || !isTable(this.shown.im) ? this.shown.im : '', this.shownBoard(), semicolon, typing,
      this.shownBoard() === 'Stroke' ? this.shown.inking : this.shown.writing);
    envOf.input.ime = drawn.ime;
    envOf.input.composing = drawn.composing;
    // a key set to press `;` or `*` stands for the key of it
    const pressed = this.shownBoard() === 'Text' && (semicolon || table !== undefined) ? keys?.pressed() ?? '' : '';
    envOf.input.schemeTypes = semicolon && !pressed.includes(';') ? ['semicolon'] : [];
    if (this.shown.im === SHUANGPIN && !this.shown.plain) {
      Object.keys(this.shown.schemeHints).sort().forEach((k: string) => envOf.texts.other[k] = this.shown.schemeHints[k]);
    }
    if (onTable) {
      envOf.input.table = this.shown.im.replace('engine-', '');
      envOf.input.roots = labelled;
      envOf.input.tableLookUp = table?.lookUpKey ?? false;
      envOf.input.lookingUp = table?.lookingUp ?? false;
      envOf.input.tableExtra = tableExtra(table?.keys ?? '', pressed, this.shown.writing && this.shownBoard() === 'Text') ?? undefined;
      if (table !== undefined) {
        Object.keys(table.labels).sort().forEach((c: string) => envOf.texts.other[`root:${c}`] = table.labels[c]);
      }
    }
    envOf.input.field = this.shown.field;
    envOf.input.langKey = settings.langKey;
    // a microphone on every space, or no one would know
    envOf.input.holdVoice = this.spaceHeld() === HOLD_TALKS;
    // the theme's @im= by the input method itself, as on Android: a table's name, every 双拼 scheme
    envOf.typed = sceneTyped(this.shown.im, this.shown.field);
    envOf.input.pad = this.shownBoard() === 'Number' ? 'full' : undefined;
    const face = returnFace(this.shown.action, typing);
    envOf.compact = PANEL_ROOM.compact;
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
      built = SCENES.built(theme, layout, this.measurer, env,
        () => buildScene(theme, layout, env, this.measurer, (t: Lacking) => this.measure(t)));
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
    this.turns = keys === null ? undefined : new CornerTurns(keys, state, envOf,
      (json: string) => buildScene(theme, layout, json, this.measurer, (t: Lacking) => this.measure(t)).scene);
    const on = `${this.shownBoard()}:${this.pxWidth}`;
    if (on !== this.inkOn) {
      this.inkOn = on;
      Typing.ink?.wipe();
    }
    this.letterKeys.drawn = own?.text;
    this.typingChars = this.board === 'Text' ? this.letterKeys.chars(this.shown.letters, built.scene.keys) : undefined;
    this.fingers?.keys(built.scene.keys, built.scene.keys.map((k: KeyNode) => this.touchKeyOf(k)));
    // only once built: a scene that failed leaves the old one, and the next preedit change must try again
    this.builtComposing = typing;
    this.builtInking = this.shown.inking;
    if (!isPanel(this.board)) {
      EMOJI_PANEL.close();
    }
    const builtAt = nowMs();
    // first: the view's canvases are see-through over a picture that moves alone
    MOVING.built(built.scene);
    this.view.built(built.scene, settings, envOf.input.ime, punctuation);
    this.drawnAll();
    this.tellCorners();
    const shown = this.shownBoard();
    if (shown !== this.zhuyinAsked) {
      this.zhuyinAsked = shown.startsWith('Zhuyin') && Typing.tellZhuyin() ? shown : '';
    }
    // a release's log does not say which board came up, a password's or a number's
    if (BuildProfile.DEBUG) {
      hilog.info(DOMAIN, TAG, 'scene: %{public}d keys built in %{public}s ms, drawn in %{public}s ms',
        built.scene.keys.length, (builtAt - started).toFixed(2), (nowMs() - builtAt).toFixed(2));
    }
  }

  /** The corners' variables are kept current while the keys are in sight. */
  tellCorners(): void {
    const turns = this.turns;
    LIVE.show('keys', this.view.bare() ? turns?.templates() ?? [] : [], turns?.clock ?? 0, () => this.turnCorners());
  }

  // only the keys whose corners changed are drawn again
  private turnCorners(): void {
    const scene = this.scene;
    if (scene === undefined) {
      return;
    }
    // its keys are changed in place: no longer those of the env it is kept by
    SCENES.clear();
    try {
      this.turns?.turned(scene, (env: string) => this.envJson = env).forEach((k: KeyNode) => this.view.draw(k.bounds));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'corners: %{public}s', (e as Error).message);
    }
  }

  px(dp: number): number {
    return Math.floor(dp * this.density);
  }

  /** 展开候选's 全/单, drawn as the engine answers: a tap it does not take changes nothing. */
  flipSingles(): void {
    Typing.key(`filter:singles:${Typing.shown.singlesOnly ? 'off' : 'on'}`, '');
  }

  /** 筛选方式 is tones where strokes are drawn: a line on the keys is a tone, its trail in the keys' text colour. */
  tonesDrawn(): boolean {
    const context = Typing.contextOf();
    return this.strokeLift !== undefined && context !== undefined && tonesChosen(context);
  }

  live(): TouchLive {
    const keys = Typing.keySettings();
    return {
      now: nowMs(), clock: clockOf(new Date()), longPressMs: keys.longPressMs, up: keys.swipeUp, down: keys.swipeDown, spaceMoves: keys.spaceMoves,
      glide: this.glides, strokeLift: this.strokeLift, tones: this.tonesDrawn(), plainKeys: keys.strokePlainKeys,
      guard: keys.swipeGuardTyping,
      left: keys.swipeLeft, right: keys.swipeRight, glideSetting: keys.drawing === DRAWS_GLIDE,
      nine: NINES.includes(this.shownBoard()),
      writes: this.shown.writing, written: Typing.ink?.written() ?? false,
      composing: Typing.composing(), inField: Typing.wordInField(),
      multiLine: Typing.multiLine(), password: Typing.inPassword(),
      gestures: TouchGuide.on() ? undefined : keys.twoFingerGestures
    };
  }

  touchKey(key: KeyNode, kind: string, shortcut: string | undefined): TouchKey {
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

  touchKeyOf(key: KeyNode): TouchKey {
    const send = key.actions.get('send') ?? '';
    const kind = send === 'sym:BackSpace' ? 'backspace' : send === 'sym:space' ? 'space' : '';
    const k = this.touchKey(key, kind, key.shortcut);
    k.first = this.firstOf(key) !== undefined;
    k.picks = this.listOf(key) !== undefined;
    k.long = send === 'lang' || HELD_RUNS.includes(functionLongPress(key.id)) || this.rootsOf(key) !== undefined ||
      k.picks || this.locksHeld(key) || send === 'sym:space' && this.spaceHeld() !== null ||
      key.menu.length > 0 && keyMenu(key.menu).items.length > 0;
    k.bubble = this.bubbleText(key) !== undefined;
    k.letters = this.lettersOf(key);
    k.writes = this.writesOn(key);
    k.stroked = NINES.includes(this.shownBoard()) && send === '1';
    return k;
  }

  // 长按空格 as it does something now
  private spaceHeld(): string | null {
    return spaceHeld(Typing.keySettings().spaceHold, VOICE.talks());
  }

  // the number keyboard's alone: a letter layout's panel-lock locks nothing
  private locksHeld(key: KeyNode): boolean {
    return this.board === 'Number' && key.actions.get('long-press') === 'panel-lock';
  }

  private lockNumbers(): void {
    Typing.numbers.toggleLock();
    this.rebuild();
  }

  // what a glide, a stroke or handwriting is drawn over, by each keyboard's glideInput on Android
  lettersOf(key: KeyNode): string {
    const send = key.actions.get('send') ?? '';
    const board = this.shownBoard();
    if (NINES.includes(board)) {
      return NINE_LETTERS.get(send) ?? '';
    }
    if (board === 'EnglishNine') {
      return '';
    }
    if (board === 'Stroke') {
      return strokeLetters(key.shortcut, this.shown.writing);
    }
    if (board.startsWith('Zhuyin')) {
      return key.kind === 'letter' ? key.letters.length > 0 ? key.letters : send : '';
    }
    return GROUPED.includes(board) ? key.letters : /^[a-z]$/.test(send) ? send : '';
  }

  // LetterArea: the letters, and Shift or the nine keys' 1
  writesOn(key: KeyNode): boolean {
    const board = this.shownBoard();
    return writtenOn(board) && ((NINES.includes(board) ? key.id === '1' : key.role === 'shift') || this.lettersOf(key).length > 0);
  }

  // what a key does, after what was written before it
  inTurn(action: string, f: () => void, kind?: string): void {
    const holding = Typing.holding();
    if (holding) {
      Typing.inTurn(action, f, kind);
    } else {
      const on = this.boardNow();
      let live = on;
      Typing.inTurn(action, f, kind, {
        before: () => {
          live = this.boardNow();
          this.putBack(on);
        },
        after: () => {
          if (live.board !== on.board) {
            this.putBack(live);
          }
        }
      });
    }
    // the keys held were pressed on the board before, those after them on this one
    if (holding && kind === 'view') {
      const now = this.boardNow();
      Typing.hold(() => this.putBack(now), false);
    }
  }

  private boardNow(): PressedOn {
    return { board: this.board, shift: this.shift };
  }

  private putBack(on: PressedOn): void {
    if (on.board !== this.board || on.shift !== this.shift) {
      this.board = on.board;
      this.shift = on.shift;
      this.rebuild();
    }
  }

  // whether what a key sends types, only changes what is shown, or neither: Typing.inTurn's kind
  private sendKind(send: string): string {
    if (send.startsWith('shortcut:')) {
      const name = send.substring('shortcut:'.length);
      return pressOf(name) !== null ? 'types' : this.commandKind(name);
    }
    if (send.startsWith('layout:') || send === 'panel-back' || send === 'panel-lock' ||
      panelBoard(send, Typing.settingsNow().lastPicker) !== undefined) {
      return 'view';
    }
    const tap = layoutTap(send);
    if (tap !== null) {
      return tap.command === '' ? 'types' : this.commandKind(tap.command);
    }
    return this.inkAction(send) === 'engine' || typedBy(send) !== undefined || keypadBy(send) !== undefined ? 'types' : '';
  }

  private commandKind(name: string): string {
    return VIEW_COMMANDS.includes(name) ? 'view' : '';
  }

  clickInTurn(send: string, f: () => void): void {
    this.inTurn(this.inkAction(send), f, this.sendKind(send));
  }

  commandInTurn(name: string): void {
    this.inTurn('other', () => this.command(name), this.commandKind(name));
  }

  inkAction(send: string): string {
    return send === 'sym:BackSpace' ? 'backspace' : typedBy(send)?.key !== undefined || strokeBy(send) !== undefined || send === 'lookup' ? 'engine' : 'other';
  }

  itemInTurn(text: string, commit: string): void {
    const engine = commit === 'key' || commit.startsWith('action:shortcut:press_');
    const kind = commit.startsWith('command:') ? this.commandKind(commit.substring('command:'.length)) :
      commit.startsWith('method:') ? '' : commit.startsWith('action:') ? this.sendKind(commit.substring('action:'.length)) : 'types';
    this.inTurn(engine ? 'engine' : 'other', () => this.typeItem(text, commit, true), kind);
  }

  inkAct(ink: Ink, act: TouchAct): void {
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

  // GlideInput's trail, over the bar and the keys
  boardAct(act: TouchAct): void {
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
    if (act.kind === 'tone') {
      this.inTurn('engine', () => Typing.key(`filter:tone:${act.n}`, ''));
      return;
    }
    if (act.kind === 'two-finger') {
      this.commandInTurn(act.text);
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
    this.view.trail(line);
  }

  /** A finger down or up on any of the keys: the keyboard is touched while one stays. */
  tellTouched(): void {
    Typing.touched(this.pressed.size > 0 || this.wideDown.size > 0 || this.sideDown.size > 0);
  }

  /** A 'pressed' of a key of KeyboardPage's own: [down] is wideDown or sideDown. */
  pressedOn(down: Set<number>, act: TouchAct): void {
    if (act.n === 1) {
      down.add(act.key);
    } else {
      down.delete(act.key);
    }
    this.tellTouched();
  }

  keyAct(key: KeyNode, act: TouchAct): void {
    this.view.heard(key, act);
    const first = this.firstOf(key);
    switch (act.kind) {
      case 'pressed':
        if (KEY_MOTION.pressed(key, act.n === 1, KEY_EFFECTS.on(Typing.settingsNow().fx), Date.now())) {
          this.stale = true;
        }
        if (act.n === 1) {
          this.pressed.set(act.key, key);
          this.downAt.set(key.id, nowMs());
          if (key.effect !== undefined && KEY_EFFECTS.on(Typing.settingsNow().fx)) {
            KEY_EFFECTS.press(key, (file: string) => this.view.image(file));
          }
        } else {
          this.pressed.delete(act.key);
        }
        this.pressDrawn(key);
        this.tellTouched();
        break;
      case 'feel':
        if (act.n === 1) {
          KeyFeedback.buzz(true);
        } else {
          KeyFeedback.press(key.sound, key.kind, key.ownSound);
        }
        break;
      case 'reached':
        KeyFeedback.tick();
        break;
      case 'click':
        PET.key(key.actions.get('send') ?? '');
        this.clickInTurn(key.actions.get('send') ?? '', () => {
          this.downX = act.x;
          this.downY = act.y;
          this.act(key, key.actions.get('send') ?? '');
        });
        break;
      case 'double-tap':
        this.inTurn('other', () => this.act(key, key.actions.get('double-tap') ?? ''), this.sendKind(key.actions.get('double-tap') ?? ''));
        break;
      case 'bubble':
        this.bubble(act.key, key, (this.board === 'Text' ? this.letterKeys.peek(this.shown.letters, key, this.downAt.get(key.id) ?? nowMs()) : null) ??
          this.bubbleText(key));
        break;
      case 'bubble-first':
        this.bubble(act.key, key, first === undefined ? undefined : this.firstShown(key, first), true, first?.template);
        break;
      case 'bubble-command':
        this.bubble(act.key, key, commandName(act.text), true);
        break;
      case 'bubble-text':
        this.bubble(act.key, key, act.text, true, act.template);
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
        this.commandInTurn(act.text);
        break;
      case 'press':
        this.inTurn('engine', () => this.press(act.text));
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

  fingerMenu(key: KeyNode, act: TouchAct): void {
    let items = EDIT_MENU.map((c: string) => commandName(c));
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

  // 🌐, its command and the toolbar's: with no other input method, the picker says so and offers to add one
  private nextMethod(): void {
    if (!Typing.nextMethod()) {
      this.view.pick(Typing.enabledMethods(), true);
    }
  }

  private pickMethod(): void {
    this.view.pick(Typing.enabledMethods(), false);
  }

  command(name: string): void {
    // in a search what takes away or puts back does it to the query, as Android's PickerWindow
    if (EMOJI_PANEL.command(name) || CLIPBOARD.command(name)) {
      return;
    }
    if (name === 'switch_input_method') {
      this.nextMethod();
      this.lettersForSwitch();
    } else if (name === 'choose_input_method') {
      this.lettersForSwitch();
      this.pickMethod();
    } else if (name === 'clipboard') {
      Typing.openClipboard();
    } else if (name === 'quick_input') {
      Typing.quickPhrase();
    } else if (name === 'unicode') {
      Typing.unicode();
    } else if (name === 'emoji') {
      this.openPanel('Emoji');
    } else if (name === 'newline') {
      Typing.newline();
    } else if (name === 'hide_keyboard') {
      this.typedIn();
      Typing.hideKeyboard();
    } else if (name === 'voice') {
      VOICE.tap();
    } else if (name === 'symbols' || name === 'number_pad') {
      this.typedIn();
      this.showLayout(name === 'symbols' ? 'Symbol' : 'Number');
    } else if (name === 'edit_menu') {
      // a key's swipe opens its cells over the key (fingerMenu); what has no key to open them over, the page
      TOOLBAR.more = false;
      Typing.shown.quickList = false;
      EDITING.show();
    } else if (name === 'chaizi') {
      this.chaizi();
    } else if (name === 'toolbar') {
      toggleToolbar();
    } else if (name === 'panel') {
      togglePanel();
    } else if (name === 'trad_simp') {
      Typing.flipToggle(name);
    } else if (name === 'full_width' || name === 'punctuation') {
      this.typedIn();
      Typing.flipToggle(name);
    } else if (name === 'candidate_reading') {
      Typing.flipCandidateReading();
    } else if (name === 'handwriting') {
      this.typedIn();
      Typing.flipHandwriting();
    } else if (name === 'floating') {
      this.typedIn();
      STYLE.toggle(FLOATING);
    } else if (name === 'choose_keyboard') {
      this.typedIn();
      this.lettersForSwitch();
      KEYBOARD_PICKER.open();
    } else if (name === 'filter_kind') {
      const context = Typing.contextOf();
      if (context !== undefined) {
        chooseTones(context, !tonesChosen(context));
        Typing.tell(tonesChosen(context) ? '声调筛选' : '笔画筛选');
      }
      CANDIDATES.tones = this.tonesDrawn();
    } else if (name === 'singles') {
      if (Typing.composing() && Typing.filterBar() !== 0) {
        const was = Typing.shown.singlesOnly;
        this.flipSingles();
        if (Typing.shown.singlesOnly !== was) {
          TouchGuide.announce(was ? '列全部' : '只列单字');
        }
      }
    } else if (name.startsWith('tone_')) {
      // the engine filters where the input method has tones, else keeps what is shown
      if (Typing.composing()) {
        Typing.key(`filter:tone:${name.substring('tone_'.length)}`, '');
      }
    } else if (name.startsWith('stroke_')) {
      // an English word typed would be forgotten by the engine's stroke
      if (Typing.filtersByStrokes()) {
        Typing.key(`stroke:${name.substring('stroke_'.length)}`, '');
      }
    } else if (name === 'candidate_2' || name === 'candidate_3') {
      const at = commandPicks(name, Typing.composing(), Typing.wordInField());
      const text = at === null ? undefined : Typing.shown.candidates[at];
      if (at !== null && text !== undefined) {
        Typing.pick(at, text);
      }
    } else if (name === 'new_line') {
      Typing.newLine();
    } else if (name === 'delete_word') {
      Typing.deleteWord();
    } else if (name === 'kaomoji') {
      this.openPanel('Emoticon');
    } else if (name === 'clipboard_favorites') {
      openFavorites();
    } else if (name === 'switch_language') {
      Typing.switchLanguage();
      this.lettersForSwitch();
    } else if (name.startsWith('im_')) {
      Typing.switchNamed(name);
      this.lettersForSwitch();
    } else if (name === 'voice_board') {
      VOICE_BOARD.open();
    } else if (name === 'one_handed') {
      if (STYLE.floating) {
        Typing.tell('悬浮键盘没有单手模式');
        return;
      }
      this.typedIn();
      STYLE.toggle(ONE_HANDED);
    } else if (name === 'key_sound' || name === 'vibration') {
      Typing.flipFeedback(name === 'key_sound', () => TOOLBAR.turns++);
    } else if (name === 'repeat_commit') {
      Typing.repeatCommit();
    } else if (CURSOR_WAYS.has(name)) {
      this.typedIn();
      Typing.editArrow(CURSOR_WAYS.get(name) as number, false);
    } else {
      Typing.command(name);
    }
  }

  // as a long press's U, what is typed put in first; the letters back over a panel or the number pad
  chaizi(): void {
    const letter = Typing.chaiziPick();
    if (letter === null) {
      Typing.tell('这里不能拆字：只有拼音和双拼能拆，设置里的「拆字」也要开着');
      return;
    }
    this.typedIn();
    if (this.board !== 'Text') {
      this.showLayout('Text');
    }
    this.typeItem(letter, 'key');
  }

  fieldNow(): string {
    // a panel's search takes the keys as a field of its own
    return `${this.shown.fieldStarts}:${this.shown.fieldStops}:${EMOJI_PANEL.board === 'EmojiSearch'}:${CLIPBOARD.takesKeys()}`;
  }

  // a swipe that selects began in the App's field, not over a panel's search
  private swipesField: boolean = false;

  selectAct(act: TouchAct): void {
    if (act.kind === 'delete-begin' || act.kind === 'select-begin') {
      this.swipesField = EMOJI_PANEL.board !== 'EmojiSearch' && !CLIPBOARD.takesKeys();
    }
    if (!this.swipesField && (act.kind.startsWith('delete-') || act.kind.startsWith('select'))) {
      return;
    }
    if (act.kind === 'repeat') {
      if (!EMOJI_PANEL.key('sym:BackSpace', true) && !CLIPBOARD.key('sym:BackSpace', true)) {
        this.inTurn('backspace', () => Typing.key('backspace'));
      }
    } else if (act.kind === 'delete-begin') {
      this.inTurn('other', () => Typing.beginSelect());
    } else if (act.kind === 'delete-move') {
      this.inTurn('other', () => Typing.select(act.n));
    } else if (act.kind === 'delete-lines') {
      this.inTurn('other', () => Typing.swipeSelectLines(act.n));
    } else if (act.kind === 'delete-end') {
      this.inTurn('other', () => Typing.deleteSelected());
    } else if (act.kind === 'reset') {
      this.inTurn('engine', () => Typing.drop(), '');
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

  acted(): void {
    // the engine answers in turn: what a touch typed is reported before the next touch
    this.touches?.typed(Typing.composing());
    const all = this.stale;
    const at = this.staleAt;
    this.drawnAll();
    if (all) {
      this.view.draw();
    } else {
      at.forEach((b: Box) => this.view.draw(b));
    }
  }

  private drawnAll(): void {
    this.stale = false;
    this.staleAt = [];
  }

  // the key alone is drawn again; all of them where the theme moves it, or it is a scene's since gone
  private pressDrawn(key: KeyNode): void {
    if (key.press !== undefined || !(this.scene?.keys.includes(key) ?? false)) {
      this.stale = true;
    } else if (!this.staleAt.includes(key.drawnIn())) {
      this.staleAt.push(key.drawnIn());
    }
  }

  // let go and still there: at the least time a bubble shows, or fading
  private readonly leaving: Set<DrawnPop> = new Set();
  private readonly popFrames: PopFrames = new PopFrames();
  private lastBubbleAt: number = -Infinity;

  // [p]'s motion from now, about the middle of [key]
  private comes(p: DrawnPop, widget: string, key: KeyNode, since: number): void {
    const theme = this.theme;
    const fx = Typing.settingsNow().fx;
    const themes = KEY_EFFECTS.on(fx);
    // a bubble has no motion but the theme's
    if (theme === undefined || widget === 'preview' && !themes) {
      return;
    }
    const moves = popupMoves(theme, this.envJson, widget, since, themes, fx.noAnimation || KeyFeedback.systemStill);
    if (moves.coming !== undefined || moves.going !== undefined) {
      const b = key.bounds;
      p.motion = new PopMotion(moves, (b.left + b.right) / 2, (b.top + b.bottom) / 2 + this.view.barHeight(), Clock.now());
    }
  }

  // [p] gone: at once with no motion, or with a screen reader, whose touch a fading one would still take
  private leaves(p: DrawnPop): void {
    if (p.motion?.leaves(Clock.now()) === true && !TouchGuide.on()) {
      this.leaving.add(p);
    } else {
      this.leaving.delete(p);
    }
  }

  // a new bubble's: none waits for the last one's leaving
  private endFades(): void {
    this.leaving.forEach((p: DrawnPop) => {
      if (p.stays === -1) {
        this.leaving.delete(p);
      }
    });
  }

  // those there now: what has faded is gone
  private popsDrawn(): DrawnPop[] {
    const now = Clock.now();
    this.leaving.forEach((p: DrawnPop) => {
      if (p.stays === -1 && p.motion?.runs(now) !== true) {
        this.leaving.delete(p);
      }
    });
    const pops: DrawnPop[] = Array.from(this.leaving).concat(Array.from(this.bubbles.values()));
    this.popups.forEach((p: OpenPopup) => {
      if (p.drawn !== undefined) {
        pops.push(p.drawn);
      }
    });
    return pops;
  }

  // one frame of what moves: whether any still does
  private popFrame(): boolean {
    const pops = this.popsDrawn();
    this.view.drawPops(pops);
    return moving(pops);
  }

  bubble(at: number, key: KeyNode, text: string | undefined, words: boolean = false, template: string = ''): void {
    // the menu its swipe opened is there instead, as Android's PopupComponent keeps it
    if (this.popups.has(at)) {
      return;
    }
    const now = Clock.now();
    // the key's own bubble says something else now: in its place, with no motion of its own
    let was = this.bubbles.get(at);
    if (was !== undefined && was.key !== key.id) {
      this.bubbleLeaves(was);
      was = undefined;
    }
    this.bubbles.delete(at);
    this.leaving.forEach((p: DrawnPop) => {
      if (p.key === key.id) {
        Clock.stop(p.stays);
        this.leaving.delete(p);
      }
    });
    // 按键时显示气泡 off: the swipe's bubble too, as Android's
    if (!Typing.keySettings().popupOnKeyPress) {
      return;
    }
    const shown = this.bubbleOf(key, text, words);
    if (shown !== undefined) {
      shown.again = template === '' ? undefined : () => this.bubbleOf(key, nowTyped('', template), words)?.scene;
      shown.templates = template === '' ? [] : [template];
      shown.key = key.id;
      shown.shownAt = now;
      if (was === undefined) {
        this.endFades();
        this.comes(shown, 'preview', key, now - this.lastBubbleAt);
      } else {
        shown.motion = was.motion;
      }
      this.lastBubbleAt = now;
      this.bubbles.set(at, shown);
    }
    this.drawPops();
  }

  // each says what its variables do now
  private drawPops(): void {
    const shown = this.popsDrawn();
    this.view.drawPops(shown);
    if (moving(shown)) {
      this.popFrames.run(() => this.popFrame());
    }
    const live = shown.filter((p: DrawnPop) => p.templates.length > 0 && !this.leaving.has(p));
    LIVE.show('popups', live.reduce((all: string[], p: DrawnPop) => all.concat(p.templates), []), LiveVariables.clock(), () => {
      live.forEach((p: DrawnPop) => p.scene = p.again?.() ?? p.scene);
      this.view.drawPops(this.popsDrawn());
    });
  }

  bubbleGone(at: number): void {
    const b = this.bubbles.get(at);
    if (b !== undefined) {
      this.bubbles.delete(at);
      this.bubbleLeaves(b);
      this.drawPops();
    }
  }

  // there at least so long, so a quick tap's is seen
  private bubbleLeaves(b: DrawnPop): void {
    const stays = bubbleStays(Clock.now() - b.shownAt);
    if (stays <= 0) {
      this.leaves(b);
      return;
    }
    this.leaving.add(b);
    b.stays = Clock.later(() => {
      b.stays = -1;
      this.leaves(b);
      this.drawPops();
    }, stays);
  }

  heldLong(at: number, key: KeyNode): void {
    if (key.actions.get('send') === 'sym:space') {
      // the long press's own feel has buzzed already
      const held = this.spaceHeld();
      if (held === 'Enumerate') {
        this.inTurn('other', () => this.nextMethod());
      } else if (held === 'ToggleActivate') {
        this.inTurn('other', () => Typing.switchFirst());
      } else if (held === 'ShowPicker') {
        this.pickMethod();
      } else if (held === HOLD_TALKS && VOICE.hold(this.pxHeight * CANCEL_SHARE)) {
        this.holdAt = at;
        this.holdY = undefined;
      }
      return;
    }
    if (key.actions.get('send') === 'lang') {
      this.lettersForSwitch();
      this.pickMethod();
      return;
    }
    if (this.locksHeld(key)) {
      this.lockNumbers();
      return;
    }
    const held = functionLongPress(key.id);
    if (held === 'caps:lock') {
      this.inTurn('other', () => this.act(key, held));
      return;
    }
    if (held === 'unicode') {
      this.inTurn('other', () => Typing.unicode());
      return;
    }
    if (held === 'quickphrase') {
      this.inTurn('other', () => Typing.quickPhrase());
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

  popupMoved(at: number, x: number, y: number): void {
    if (at === this.holdAt) {
      this.holdY = this.holdY ?? y;
      VOICE.holdMoved(y - this.holdY);
      return;
    }
    const popup = this.popups.get(at);
    if (popup !== undefined && popup.open.moved(x, y + this.view.barHeight())) {
      if (popup.open.selected() !== -1) {
        KeyFeedback.tick();
      }
      this.remake(popup);
      this.drawPops();
    }
  }

  popupLifted(at: number, cancelled: boolean): void {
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
    if (popup.drawn !== undefined) {
      this.leaves(popup.drawn);
    }
    this.drawPops();
    const i = popup.open.picked();
    if (cancelled) {
      return;
    }
    if (i === popupPencil()) {
      this.editList(popup.name);
    } else if (i >= 0) {
      this.itemInTurn(nowTyped(popup.items[i], popup.templates[i]), popup.commits[i]);
    }
  }

  // the board has a tab of its own on 按键字符和快捷键: the user's layout it is, the app's that all its keys are
  private tabOf(): string | undefined {
    const own = this.userLayout();
    if (own !== undefined) {
      return own.layout?.family === 'number' ? undefined : own.id;
    }
    const board = this.shownBoard();
    return board === 'Luan17' ? 'luan17' : board === 'Stroke' ? 'stroke' : undefined;
  }

  /** The long press of [key] can be edited in the app: not before its settings were read, nor a later version's lists. */
  listEdited(key: KeyNode): boolean {
    const s = Typing.keySettings();
    return key.shortcut !== undefined && s.appOk && editsList(key.shortcut, this.tabOf() !== undefined) &&
      !keyListsNewer(s.keyLists ?? '');
  }

  editList(name: string): void {
    Typing.openApp(KEY_SWIPES_PAGE, { 'list': name, 'layout': this.tabOf() ?? '' });
  }

  // SceneBehavior's long press: a named key's is its list (KeyResolver's, the built-in one here), another's its
  // layout's `<popup from="list">`; Shift and the like act by name, not by a list
  listOf(key: KeyNode): KeyList | undefined {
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

  // what a swipe up types: a named key's first
  firstOf(key: KeyNode): Item | undefined {
    if (key.shortcut !== undefined) {
      const got = this.lists.get(key.shortcut);
      const l = got === undefined ? undefined : filledIn(got);
      return l === undefined || l.first < 0 ? undefined :
        new Item(l.items[l.first], l.commits[l.first], l.templates?.[l.first]);
    }
    return undefined;
  }

  // SceneBehavior.content: a letter's face, another typing key's character
  bubbleText(key: KeyNode): string | undefined {
    if (this.scene?.preview === false || !keyBubbles(key.role, key.kind, key.label, key.actions.get('preview'))) {
      return undefined;
    }
    if (key.kind === 'letter') {
      return key.label;
    }
    const send = key.actions.get('send') ?? '';
    const typed = typedBy(send);
    if (send.startsWith('code:')) {
      return layoutTap(send)?.plain || key.label;
    }
    return typed === undefined ? key.label : typed.key === undefined ? typed.plain : this.previewOf(key, typed.plain);
  }

  firstShown(key: KeyNode, first: Item): string {
    return first.commit === 'key' ? this.previewOf(key, first.text) : first.text;
  }

  // TextKeyboard.previewOf: a mark as the engine types it, but an address's keys show what they commit (. not 。)
  previewOf(key: KeyNode, text: string): string {
    return text.length !== 1 || ADDRESS_ROLES.includes(key.role ?? '') ? text : this.punctuation[text] ?? text;
  }

  /** [picked]: by a swipe or a long press, not a tap of a panel's cell. */
  typeItem(text: string, commit: string, picked: boolean = false): void {
    const board = this.board === 'Text';
    if (board && commit === 'key' && this.typeSent(this.letterKeys.picked(this.shown.letters, text))) {
      return;
    }
    if (commit.startsWith('action:shortcut:')) {
      this.shortcut(commit.substring('action:shortcut:'.length));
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
      this.lettersForSwitch();
      return;
    }
    const typed = typedOf(text, commit, this.shownBoard() === 'Stroke');
    if (typed.key !== undefined) {
      Typing.key(typed.key, typed.plain, undefined, picked);
    } else {
      Typing.text(typed.plain);
    }
    // English's nine keys' Shift waits for a letter
    if (this.shift === 'once' && this.shownBoard() !== 'EnglishNine') {
      this.setShift('none');
    }
  }

  popupMeasure(): (t: Lacking) => SceneSize {
    return (t: Lacking) => this.measure(t);
  }

  // PopupComponent.place: centred over the key, kept inside the keyboard, its foot on the key's
  // [words]: what a swipe gives, fitted where it is more than a character
  bubbleOf(key: KeyNode, text: string | undefined, words: boolean = false): DrawnPop | undefined {
    const theme = this.theme;
    if (text === undefined || text.length === 0 || theme === undefined) {
      return undefined;
    }
    const b = key.bounds;
    const a = this.ask(() => words ? scenePreviewWords(theme, this.envJson, this.measurer, text, b.right - b.left) :
      scenePreview(theme, this.envJson, this.measurer, text, b.right - b.left, null));
    const scene = a?.scene;
    if (scene === undefined) {
      return undefined;
    }
    const left = Math.min(Math.max((b.left + b.right - scene.width) / 2, 0), Math.max(0, this.pxWidth - scene.width));
    return new DrawnPop(scene, left, b.bottom + this.view.barHeight() - scene.height);
  }

  ask(call: () => ArrayBuffer): PopupAnswer | undefined {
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
  openPopup(at: number, key: KeyNode, list: KeyList, menuStart?: number, disabled?: number[], down: boolean = false): void {
    const theme = this.theme;
    if (theme === undefined) {
      return;
    }
    const outer: PopupFrame = { left: 0, top: -PANEL_ROOM.above, right: this.pxWidth, bottom: this.view.barHeight() + this.pxHeight };
    const b = key.bounds;
    const trigger: PopupFrame = { left: b.left, top: b.top + this.view.barHeight(), right: b.right, bottom: b.bottom + this.view.barHeight() };
    const count = list.items.length;
    const keyHeight = this.px(POPUP_KEY_HEIGHT_DP);
    const lift = this.px(POPUP_LIFT_DP);
    const keys = new PopupKeys(count, list.row, list.first, list.focus, keyHeight, lift, outer, trigger, menuStart === undefined && this.listEdited(key));
    const sizes = this.ask(() => menuStart === undefined ?
      scenePopupKeys(theme, this.envJson, this.measurer, list.items, keys.columns(), this.pxWidth, this.px(POPUP_KEY_MIN_WIDTH_DP), keyHeight) :
      sceneMenuKeys(theme, this.envJson, this.measurer, list.items, list.commits))?.numbers ?? [];
    if (sizes.length < 3) {
      return;
    }
    const open = menuStart === undefined ? keys.open(sizes[0]) :
      PopupOpen.menu(count, sizes[0], sizes[1], this.px(MENU_LIFT_DP), menuStart, down, outer, trigger, disabled ?? []);
    // PopupComponent.explicitLabels: a key's mark as the engine types it (letters and digits are in no map)
    const labels = list.items.map((t: string, i: number) => list.commits[i] === 'key' ? this.punctuation[t] ?? t : t);
    const popup = new OpenPopup(key.shortcut ?? '', list.items, labels, list.commits, open, sizes, list.templates ?? [],
      menuStart === undefined ? undefined : disabled ?? []);
    this.bubbles.delete(at);
    if (this.remake(popup) && popup.drawn !== undefined) {
      this.comes(popup.drawn, menuStart === undefined ? 'popup' : 'menu', key, 0);
      this.popups.set(at, popup);
    }
    this.drawPops();
  }

  remake(p: OpenPopup): boolean {
    const theme = this.theme;
    if (theme === undefined) {
      return false;
    }
    const off = p.off;
    const labels = (): string[] => p.labels.map((t: string, i: number) => nowTyped(t, p.templates[i]));
    const again = (): Scene | undefined => this.ask(() => off === undefined ?
      scenePopup(theme, this.envJson, this.measurer, labels(), p.open.rows(), p.sizes[0], p.sizes[1], p.sizes[2], p.open.picked()) :
      sceneMenu(theme, this.envJson, this.measurer, p.labels, p.commits, p.open.rows()[0], p.open.selected(), off))?.scene;
    const scene = again();
    if (scene !== undefined) {
      const motion = p.drawn?.motion;
      p.drawn = new DrawnPop(scene, p.open.left(), p.open.top());
      p.drawn.motion = motion;
      p.drawn.again = again;
      p.drawn.templates = p.templates.filter((t: string) => t !== '');
    }
    if (scene !== undefined && TouchGuide.on()) {
      TouchGuide.announce(p.open.said(labels()));
    }
    return scene !== undefined;
  }

  closePopup(): void {
    this.popups.clear();
    this.bubbles.clear();
    this.leaving.forEach((p: DrawnPop) => Clock.stop(p.stays));
    this.leaving.clear();
    this.popFrames.stop();
    LIVE.none('popups');
    this.view.clearPop();
  }

  // [under] as a panel opens: over another one, what that one was opened over
  private goesOver(): void {
    if (this.board === 'Text' || this.board === 'Number') {
      this.under = this.board;
    }
  }

  openPanel(board: string): void {
    this.goesOver();
    this.board = board;
    this.shift = 'none';
    EMOJI_PANEL.open(board);
    this.rebuild();
  }

  private typedIn(): void {
    const commit = (): void => {
      if (Typing.composing()) {
        Typing.commitFirst();
      }
    };
    if (!Typing.hold(commit, false)) {
      commit();
    }
  }

  showLayout(board: string): void {
    if (!this.layouts.has(board)) {
      return;
    }
    // another finger's key would be typed on the new board
    this.fingers?.cancel();
    if (board === 'Symbol') {
      this.goesOver();
    } else {
      Typing.numbers.switched(board === 'Number');
    }
    this.board = board;
    this.shift = this.shiftOn(board);
    if (board === 'Symbol') {
      this.view.openSymbols();
    }
    this.rebuild();
  }

  // back on the letters a sentence still starts with a capital; in a word what the field wants is as it began
  private shiftOn(board: string): string {
    return board === 'Text' && !Typing.composing() ? this.autoCaps.next('none', this.shown.wantsCaps) : 'none';
  }

  /** The symbols put away: the keys they were opened over. */
  closeSymbols(): void {
    this.board = this.under;
    this.shift = this.shiftOn(this.board);
    this.rebuild();
  }

  // what Android's TextKeyboard and KeyboardWindow do with a key's send, for what this board has
  act(key: KeyNode, send: string): void {
    if (send !== '1') {
      Typing.endMarks();
    }
    if (this.board === 'Text' && this.typeSent(this.letterKeys.press(this.shown.letters, key, send, this.downX, this.downY, this.downAt.get(key.id) ?? nowMs(),
      this.shift !== 'none', this.punctuation, this.nineOne), key, send === '1')) {
      return;
    }
    if (send === 'caps' || send === 'caps:lock') {
      // pressed as ⇧ and lifted once 分词 took its place: that, ⇧ as it was (TextKeyboard.pressed)
      if (this.separatorTook(key)) {
        Typing.key("'", "'");
        return;
      }
      this.caps(send === 'caps:lock');
      return;
    }
    if (send.startsWith('shortcut:')) {
      this.shortcut(send.substring('shortcut:'.length));
      return;
    }
    const panel = panelBoard(send, Typing.settingsNow().lastPicker);
    if (panel !== undefined) {
      if (send.startsWith('picker:')) {
        Typing.keepPicker(panel);
      }
      this.openPanel(panel);
      return;
    }
    if (EMOJI_PANEL.key(send, false) || CLIPBOARD.key(send, false)) {
      return;
    }
    const tap = layoutTap(send);
    if (tap !== null) {
      if (tap.command !== '') {
        this.command(tap.command);
      } else {
        // as written whatever Shift is
        Typing.key(tap.key, tap.plain);
      }
      return;
    }
    if (send === 'panel-lock') {
      if (this.board === 'Number') {
        this.lockNumbers();
        return;
      }
      Typing.lockSymbols(!this.locked);
      this.rebuild();
      return;
    }
    if (send === 'panel-back' && this.board === 'Symbol') {
      this.fingers?.cancel();
      this.closeSymbols();
      return;
    }
    if (send.startsWith('layout:') || send === 'panel-back') {
      this.showLayout(send === 'panel-back' ? 'Text' : send.substring('layout:'.length));
      return;
    }
    if (send === 'lang') {
      // a long press taken back as a tap (its lift waited behind a stalled main thread) had opened it
      this.view.pick([], false);
      this.nextMethod();
      this.lettersForSwitch();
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
    // 分词 in ⇧'s place, drawn before the typing ended, would type the engine's ‘; the 14 and 18 keys' own always does
    if (key.role === 'apostrophe' && name === "'" && !Typing.composing() && this.scene?.keys.some((k: KeyNode) => k.id === 'q')) {
      return;
    }
    this.tapped(name, typed.plain, this.tapOf(key));
  }

  private tapped(name: string, plain: string, tap: KeyTap | undefined): void {
    if (name.length === 1 && name >= 'a' && name <= 'z' && this.shift !== 'none') {
      Typing.key(name.toUpperCase(), name.toUpperCase(), tap);
      if (this.shift === 'once') {
        this.setShift('none');
      }
      return;
    }
    Typing.key(name, plain, tap);
  }

  /** 按键: the key of [c] tapped on a letters' keyboard, on another typed as a swipe's character is. */
  press(c: string): void {
    const board = this.shownBoard();
    if (pressTaps(board === 'Text' ? 'full' : board === 'Luan17' ? 'luan17' : '')) {
      this.tapped(c, c, undefined);
    } else {
      this.typeItem(c, 'key', true);
    }
  }

  // a layout's `shortcut:<name>`
  private shortcut(name: string): void {
    const c = pressOf(name);
    if (c === null) {
      this.command(name);
    } else {
      this.press(c);
    }
  }

  private separatorTook(shift: KeyNode): boolean {
    this.preeditChanged();
    const keys = this.scene?.keys ?? [];
    return this.shown.preedit.length > 0 && keys.some((k: KeyNode) => k.id === 'apostrophe') &&
      !keys.some((k: KeyNode) => k.id === shift.id);
  }

  // where the finger came down on a typing key, for the slips the engine corrects by place
  tapOf(key: KeyNode): KeyTap | undefined {
    const keys = this.scene?.keys ?? [];
    const chars = this.typingChars;
    const boxes = keys.map((k: KeyNode, i: number): TypingKey => {
      const b = k.bounds;
      return { send: chars === undefined ? k.actions.get('send') ?? '' : chars[i], left: b.left, top: b.top, right: b.right, bottom: b.bottom };
    });
    return tapOn(boxes, keys.indexOf(key), this.downX, this.downY, this.density,
      chars === undefined ? letterSends(semicolonKey(this.shown.im, this.shown.semicolon)) : /^.\|?$/);
  }

  readonly letterKeys: LetterKeys = new LetterKeys();
  // a run goes by when the fingers came down, as its bubble does
  readonly downAt: Map<string, number> = new Map();
  // LetterKeys.chars of the scene drawn
  typingChars: string[] | undefined = undefined;

  // a letter keyboard's press; false for none. [one]: the nine keys' 1
  typeSent(sent: BoardSent | null, key?: KeyNode, one: boolean = false): boolean {
    if (sent === null) {
      return false;
    }
    if (sent.key.length > 0) {
      Typing.key(sent.key, sent.plain, key === undefined ? undefined : this.tapOf(key));
    } else {
      const wrote = Typing.text(sent.text, sent.replacing);
      if (one && wrote !== 'none') {
        Typing.offerMarks(sent.text, this.punctuation);
      }
    }
    this.letterKeys.typed();
    if (sent.started && this.shift === 'once') {
      this.setShift('none');
    }
    return true;
  }

  // the roots of a table's key, where the keys show them all
  rootsOf(key: KeyNode): string | undefined {
    const letter = /^full\/([a-z])$/.exec(key.shortcut ?? '');
    return letter === null || this.shown.plain ? undefined : this.shown.table?.roots[letter[1]];
  }

  shownBoard(): string {
    return shownBoard(this.board, this.shown.letters);
  }

  builtComposing: boolean = false;
  builtInking: boolean = false;

  // TextKeyboard.switchCapsState
  caps(lock: boolean): void {
    this.letterKeys.ended();
    this.setShift(lock ? (this.shift === 'lock' ? 'none' : 'lock') : this.shift === 'none' ? 'once' : 'none');
  }

  setShift(shift: string): void {
    this.autoCaps.changed();
    this.shift = shift;
    this.rebuild();
  }
}

export function nowMs(): number {
  return Clock.now();
}

export function textOf(res: resourceManager.ResourceManager, path: string): string {
  return util.TextDecoder.create('utf-8').decodeToString(res.getRawFileContentSync(path));
}


// the env JSON's fields this board sets (SceneEnvJson's names); the rest are the engine's defaults
export class Env {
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
  // 分体: the letters in halves; the page docks the others, so the scene never does
  split: boolean = false;
  dock: string = 'full';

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

export class EnvInput {
  langKey: boolean = true;
  holdVoice: boolean = false;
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
  underBackspaceOnTop: boolean = false;
}

export class EnvTexts {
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

export class Item {
  text: string;
  commit: string;
  // of variables: what [text] is filled in from
  template: string | undefined;

  constructor(text: string, commit: string, template?: string) {
    this.text = text;
    this.commit = commit;
    this.template = template;
  }
}

function moving(pops: DrawnPop[]): boolean {
  return pops.some((p: DrawnPop) => p.motion?.runs(Clock.now()) === true);
}

// a long press's keys as shown: its items, where they are and the one under the finger, and the keys' width, height, text size
export class DrawnPop {
  scene: Scene;
  left: number;
  top: number;
  // of variables: those it shows, and it drawn with what they say now
  templates: string[] = [];
  again: (() => Scene | undefined) | undefined = undefined;
  // none: there and gone at once
  motion: PopMotion | undefined = undefined;
  // a bubble's: its key, when it showed, and the timer it stays by once let go (-1: none)
  key: string = '';
  shownAt: number = 0;
  stays: number = -1;

  constructor(scene: Scene, left: number, top: number) {
    this.scene = scene;
    this.left = left;
    this.top = top;
  }
}

export class OpenPopup {
  // the key's own, by which its list is edited
  name: string;
  items: string[];
  labels: string[];
  commits: string[];
  open: PopupOpen;
  sizes: number[];
  // by item, the text of variables it is filled in from
  templates: string[];
  // a menu's faded cells; undefined for a long press's keys
  off: number[] | undefined;
  drawn: DrawnPop | undefined = undefined;

  constructor(name: string, items: string[], labels: string[], commits: string[], open: PopupOpen, sizes: number[], templates: string[],
    off?: number[]) {
    this.name = name;
    this.templates = templates;
    this.items = items;
    this.labels = labels;
    this.commits = commits;
    this.open = open;
    this.sizes = sizes;
    this.off = off;
  }
}
