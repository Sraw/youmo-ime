// 按键字符和快捷键 (Android's PopupOverridesFragment): each keyboard's keys, what their long press offers and what
// swiping them up and down does, and the scroll lists; board's SwipePage through SwipePageDoor, written back key by key.
import { accessibility } from '@kit.AccessibilityKit';
import { common } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { display, KeyboardAvoidMode, LengthMetricsUnit, promptAction } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  readLayout, SceneLayout, SceneTheme, SwipeEditorState, SwipeItem, SwipeKey, SwipeKeyOpen, SwipePageDoor, SwipeScrollRow, SwipeCommandGroup, SwipeSlotData, SwipeStored,
  SizeSettings, keyboardRoom, keyStyle, boardShown, codeStripDp, SwipeLayoutTab, SwipeTab, swipeVariablesNow, TextVariableRow, textVariableRows, PetActionsRead,
  petActionsOffered, petActionsRead, petOf, petActionsSet, petSpotsCleared, petSpotsSet, pressOffered
} from 'libyoumo_ohos.so';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { KeyNode } from '../ime/scene/SceneBytes';
import { css, IconData } from '../ime/scene/ScenePainter';
import { CapBoard, capBoard, KeyCap } from './SwipeCaps';
import { MenuStage } from './MenuStage';
import { menuLine } from '../common/MenuStageRules';
import { slotOf } from '../common/KeyboardChoices';
import { ChosenLayouts } from '../common/Layouts';
import { CANDIDATE_READING, nameOf, optionIn, TABLE_SETTINGS, TableSettings } from '../common/InputMethods';
import { shownBoard } from '../ime/KeyRules';
import { schemeRead } from '../common/Schemes';
import { keepLayoutGestures } from '../common/LayoutGestures';
import { DRAWS_GLIDE, DRAWS_STROKES, Settings, SettingsStore, Writer } from '../common/Settings';
import { PET_ACTIONS, PET_SPOTS } from '../common/FxSettings';
import { PanelAsk } from '../common/QuickPhrases';
import { SYSTEM_ROW } from '../common/SizeStyle';
import {
  addedSaid, capRowHeight, commandMark, commandName, functionLabel, PET_FORM, SCROLL_FORM, SCROLL_NAMES, slotShort, slotSummary, storedIn,
  storedOf, FatesOf, fateNote, layoutTabsOf, swipeWrites, titleOf, variablesSaid, waysSaid
} from '../common/KeySwipes';
import { clockOf } from '../ime/KeyRules';
import { CommandRow, CommandTabs } from '../common/CommandTabs';
import { SearchAim } from '../common/SearchAim';
import { BLUE, CARD_FILL, FAINT, GREY, INSETS, LINE, MAX_WIDTH, PICKED, PageBar, RED, scrollAt, SOFT, TEXT } from '../common/Look';

// the canvas' ring takes a CSS colour, not a resource: the system's emphasis blue
const RING = '#0A59F7';
const DOMAIN = 0x5970;
const TAG = 'youmo';
// the boards a key's long press is read from, by the names board's page gives them
const BOARDS: string[] = ['qwerty', 'nine', 'k14', 'k18', 'zhuyin-nine', 'zhuyin', 'number'];
const FRAGMENTS: string[] = ['grouped-bottom'];
const SNACK_MS = 4000;
// a key's 确定 refused (SwipePageDoor.tooLong), as Android and iOS say it
const TOO_LONG = '所有键设的滑动或长按字符加起来太长，备份后恢复不了，这次没有保存。删短一些再试。';
const ROW_ITEMS = 6;
const FUNCTION_FORM = 'fn';
const KEY_HEIGHT = 52;
const SHARED_TAG = '共用';
const SHARED_TAG_SIZE = '9fp';
// the page's board each keyboard an input method shows is drawn on (boardShown's names, as KeyRules.shownBoard reads them)
const SHOWN_BOARDS: Record<string, string> = {
  'Text': 'qwerty', 'Nine': 'nine', 'PinyinNine': 'nine', 'ShuangpinNine': 'nine', 'EnglishNine': 'nine',
  'Luan17': 'layout:luan17', 'Shuangpin17': 'layout:luan17', 'Stroke': 'layout:stroke', 'Pinyin14': 'k14',
  'Shuangpin14': 'k14', 'Pinyin18': 'k18', 'Shuangpin18': 'k18', 'ZhuyinNine': 'zhuyin-nine', 'ZhuyinFull': 'zhuyin'
};
// SwipeFates.boardName, by the page's board
const BOARD_LABELS: Record<string, string> = {
  'qwerty': '全键盘', 'nine': '九键', 'k14': '14 键', 'k18': '18 键', 'zhuyin-nine': '注音九键', 'zhuyin': '注音全键盘'
};
// PopupOverridesFragment.NOTE_DELAY_MS: the dialog tells how a way is drawn once typing stops this long
const NOTE_DELAY_MS = 300;

// a keyboard an input method shows (SwipeFates.Shown): the page's board it is drawn on, its name, its letters' kind
class ImeBoard {
  label: string;
  board: string;
  letters: string;
  // a table's 全部字根 on the full keyboard's letters
  roots: boolean;

  constructor(label: string, board: string, letters: string, roots: boolean = false) {
    this.label = label;
    this.board = board;
    this.letters = letters;
    this.roots = roots;
  }
}

// the boards' room, held upright and turned
class CapRoom {
  width: number = 0;
  height: number = 0;
  compact: boolean = false;
  turnedWidth: number = 0;
  turnedHeight: number = 0;
  turnedCompact: boolean = false;
}
const PET_GESTURES: string[] = ['轻点', '双击', '划一下'];
// Android's text_variable_descriptions, in TextVariables.NAMES' order
const VARIABLE_WORDS: string[] = ['年', '两位年', '月', '两位月', '日', '两位日', '星期（数字，周日是 0）', '24 小时制的时', '12 小时制的时',
  '上午还是下午（AM/PM）', '上午还是下午', '分', '秒', '中文年', '中文两位年', '中文月', '中文日', '中文星期', '中文时（24 小时制）',
  '中文时（12 小时制）', '中文分', '中文秒', '农历年（干支）', '生肖', '农历月', '农历日'];

// what 按键 may be on a letters' keyboard
const PRESS_KEYS: string[] = pressOffered('full/', false);

const WAY_NAMES: Record<string, string> = { 'up': '上滑', 'down': '下滑', 'left': '左滑', 'right': '右滑' };

/** One way's choices as the dialog holds them: a command's label and a text's kept apart, as Android's fields are. */
@ObservedV2
class WayEdit {
  @Trace kind: string = 'first';
  @Trace text: string = '';
  @Trace variables: boolean = false;
  @Trace textLabel: string = '';
  @Trace command: string = 'select_all';
  @Trace asText: boolean = false;
  @Trace commandLabel: string = '';
  @Trace key: string = 'a';
  @Trace error: boolean = false;

  static of(s: SwipeSlotData): WayEdit {
    const w = new WayEdit();
    w.kind = s.kind;
    if (s.kind === 'text') {
      w.text = s.text;
      w.variables = s.variables;
      w.textLabel = s.label;
    } else if (s.kind === 'command') {
      w.command = s.command;
      w.asText = s.asText;
      w.commandLabel = s.label;
    } else if (s.kind === 'press') {
      w.key = s.key;
    }
    return w;
  }

  data(): SwipeSlotData {
    const text = this.kind === 'text';
    return {
      kind: this.kind, text: text ? this.text : '', variables: text && this.variables,
      label: text ? this.textLabel : this.kind === 'command' ? this.commandLabel : '', command: this.command,
      asText: this.kind === 'command' && this.asText, key: this.key
    };
  }
}

@Entry
@ComponentV2
struct KeySwipesPage {
  private store: SettingsStore | undefined = undefined;
  private door: SwipePageDoor | undefined = undefined;
  // what was last written (as the door reads it): only what an action changes since goes back
  private written: SwipeStored | undefined = undefined;
  private snackTimer: number = -1;
  private readonly pageScroller: Scroller = new Scroller();
  private formScroller: Scroller = new Scroller();
  // how a key is given the command settings search found, until told
  @Local hint: string = '';
  // where the form was as a list opened over it, in the one Scroll they share
  private formAt: number = 0;
  @Local s: Settings = new Settings();
  @Local tabs: SwipeTab[] = [];
  // each refresh's: a row's keys drawn anew, as its index alone would keep the old ones
  @Local made: number = 0;
  @Local form: string = 'full';
  private askDone: boolean = false;
  @Local selecting: boolean = false;
  @Local selected: string[] = [];
  @Local snack: boolean = false;
  @Local canUndo: boolean = false;
  @Local canResetAll: boolean = false;
  @Local listsNewer: boolean = false;
  @Local swipesNewer: boolean = false;
  @Local scrollNewer: boolean = false;
  @Local scrollRows: SwipeScrollRow[] = [];
  // the pet card's: each gesture's command ('' for none), and whether the theme has a pet and a place was dragged to
  @Local pet: PetActionsRead = { commands: ['', '', ''], newer: false };
  @Local petOn: boolean = false;
  @Local petMoved: boolean = false;
  // 'page', 'key', 'scroll', or a command chooser: 'command-' and a way (up, down, left, right) or scroll
  @Local mode: string = 'page';
  @Local picked: SwipeKey | undefined = undefined;
  @Local opened: SwipeKeyOpen | undefined = undefined;
  @Local up: WayEdit = new WayEdit();
  @Local down: WayEdit = new WayEdit();
  // a character key's, shown while switched on
  @Local left: WayEdit = new WayEdit();
  @Local right: WayEdit = new WayEdit();
  @Local ed: SwipeEditorState | undefined = undefined;
  @Local field: string = '';
  // a drag of the long press sprang back: said till the next change
  @Local refused: boolean = false;
  // a screen reader is on
  @Local reads: boolean = false;
  @Local addMark: string = '';
  @Local fieldError: string = '';
  @Local scrollId: string = '';
  // the dialog's one open card (Accordion): 'press', a way ('up', 'down', 'left', 'right') or '' for none
  @Local openCard: string = '';
  // the item a drag started on, -1 for none
  private dragFrom: number = -1;
  // what the caps are drawn of: the app's boards' files, the layouts given a tab, the keyboard's theme
  private boardTexts: Record<string, string> = {};
  private fragments: Record<string, string> = {};
  private layoutTabs: SwipeLayoutTab[] = [];
  private theme: SceneTheme | undefined = undefined;
  private dark: boolean = false;
  private icons: Map<string, IconData> = new Map();
  private readonly measureCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private measureReady: boolean = false;
  // the current tab's boards by a key's board name, each key cut out of them
  @Local boards: Map<string, CapBoard> = new Map();
  // every keyboard the input methods show, its keys' fates as stored (SwipeFates.Page)
  @Local fates: FatesOf[] = [];
  private imeBoards: ImeBoard[] = [];
  // the key dialog's 上滑, 下滑 drawn as it holds them (PopupOverridesFragment.notes)
  @Local upNote: string = '';
  @Local downNote: string = '';
  @Local leftNote: string = '';
  @Local rightNote: string = '';
  private noteTimer: number = -1;
  @Local capsWidth: number = 0;

  aboutToAppear(): void {
    const ask = SearchAim.asked(this.getUIContext());
    this.hint = ask?.hint ?? '';
    if (ask?.aim.includes(`swipes-tab-${SCROLL_FORM}`)) {
      this.form = SCROLL_FORM;
    } else if (ask?.aim.includes(`swipes-tab-${PET_FORM}`) || ask?.aim.includes('swipes-pet-spots-reset')) {
      this.form = PET_FORM;
    }
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
  }

  aboutToDisappear(): void {
    clearTimeout(this.noteTimer);
    clearTimeout(this.snackTimer);
  }

  onPageHide(): void {
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.OFFSET);
  }

  // opened anew each time the page shows: another page may have changed what it edits (the undo step is dropped then)
  onPageShow(): void {
    // as Android's aboveTheKeyboard: the forms shrink over the keyboard, their OK kept on the screen, not pushed up. Set
    // here, not as the page is made: the page it opened over sets its own back as it hides, which is after that
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.RESIZE);
    if (this.store === undefined || this.mode !== 'page') {
      return;
    }
    keepLayoutGestures(this.store);
    this.s = this.store.read();
    if (!this.s.appOk || this.s.keySwipesUnread) {
      return;
    }
    try {
      const res = (this.getUIContext().getHostContext() as common.UIAbilityContext).resourceManager;
      const text = (path: string): string => util.TextDecoder.create('utf-8').decodeToString(res.getRawFileContentSync(path));
      const layouts: Record<string, string> = {};
      BOARDS.forEach((b: string) => layouts[b] = text(`scene/${b}.xml`));
      const fragments: Record<string, string> = {};
      FRAGMENTS.forEach((f: string) => fragments[f] = text(`scene/${f}.xml`));
      // the layouts drawn now, as the keyboard chooses them
      schemeRead(this.store, this.s.scheme);
      const chosen = new ChosenLayouts(readLayout);
      chosen.choose(this.s, this.s.layoutsGen, this.store.dataFiles);
      const tabs = layoutTabsOf(this.s.scheme, this.s.methods, [chosen.pinyin, chosen.shuangpin, chosen.english, chosen.table], text);
      this.door = new SwipePageDoor(storedOf(this.s), layouts, fragments, tabs);
      this.boardTexts = layouts;
      this.fragments = fragments;
      this.layoutTabs = tabs;
      this.imeBoards = this.imeBoardsOf(chosen);
      this.loadTheme(text);
      this.written = this.door.stored();
      this.refresh();
      this.openAsked();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'key swipes: %{public}s', (e as Error).message);
    }
  }

  // the keyboard's column menu's 编辑这一列…: that list's editor, once
  private openAsked(): void {
    const ask = this.getUIContext().getRouter().getParams() as PanelAsk | undefined;
    if (ask?.scroll !== undefined && !this.askDone) {
      this.askDone = true;
      this.form = SCROLL_FORM;
      this.openScroll(ask.scroll);
    }
    if (ask?.list !== undefined && !this.askDone) {
      this.askDone = true;
      // the pencil over a key's long press; a key no tab has opens the page alone
      const at = this.door?.placeOf(ask.list, ask.layout) ?? undefined;
      const tab = at === undefined ? undefined : this.tabs[at[0]];
      if (at !== undefined && tab !== undefined) {
        this.form = tab.form;
        this.tapKey(tab.rows[at[1]][at[2]]);
      }
    }
  }

  onBackPress(): boolean {
    if (this.mode.startsWith('command-')) {
      this.mode = this.mode === 'command-scroll' ? 'scroll' : 'key';
      return true;
    }
    if (this.mode.startsWith('pet-')) {
      this.mode = 'page';
      return true;
    }
    if (this.mode.startsWith('vars-')) {
      this.mode = 'key';
      return true;
    }
    if (this.mode !== 'page') {
      this.leaveEditor();
      return true;
    }
    if (this.selecting) {
      this.selecting = false;
      this.selected = [];
      return true;
    }
    return false;
  }

  private loadTheme(text: (path: string) => string): void {
    if (this.theme !== undefined || this.store === undefined) {
      return;
    }
    const store = this.store;
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    const drawn = new ThemeShelf(new SystemThemes(() => store), false).of(this.s, context.config.colorMode === 0);
    try {
      const raw = JSON.parse(text('scene/youmo-engine-icons.json')) as Record<string, IconData>;
      Object.keys(raw).forEach((k: string) => this.icons.set(k, raw[k]));
      const own = drawn.dir.length > 0;
      this.dark = drawn.dark;
      this.theme = new SceneTheme(own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) : text(`scene/${drawn.name}.xml`),
        drawn.dark, {}, {}, own ? drawn.dir : undefined);
      // PetHost.hasPet: only whether the theme has one; its size and timings do not matter here
      this.petOn = petOf(this.theme, true, 48, this.getUIContext().vp2px(1), false, 1, 500, 300) !== null;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'key swipes theme: %{public}s', (e as Error).message);
    }
  }

  // the board a tab's keys are drawn on (a layout's own; the function keys' each on its own board)
  private drawnBoards(t: SwipeTab): string[] {
    if (t.form.startsWith('layout:')) {
      return [t.form];
    }
    const boards: string[] = [];
    t.rows.forEach((r: SwipeKey[]) => (t.form === FUNCTION_FORM ? r.slice(0, 1) : r).forEach((k: SwipeKey) => {
      if (k.board.length > 0 && !boards.includes(k.board)) {
        boards.push(k.board);
      }
    }));
    return t.form === FUNCTION_FORM ? boards : boards.slice(0, 1);
  }

  private sceneLayout(board: string): SceneLayout | undefined {
    const tab = this.layoutTabs.find((l: SwipeLayoutTab) => `layout:${l.id}` === board);
    if (tab !== undefined) {
      return tab.user ? SceneLayout.user(tab.text) : new SceneLayout(tab.text, this.fragments);
    }
    const text = this.boardTexts[board];
    return text === undefined ? undefined : new SceneLayout(text, this.fragments);
  }

  // as the panel sizes the keyboard (PanelRoom): 大小与样式 and the theme's bar, the system's row as tall as measured, the
  // code row in the keyboard as tall as [letters]' kind has it
  private capRoom(theme: SceneTheme, letters: string): CapRoom {
    const screen = display.getDefaultDisplaySync();
    const short = Math.min(screen.width, screen.height);
    const long = Math.max(screen.width, screen.height);
    const z = this.s.size;
    const sizes: SizeSettings = {
      heightFollow: z.heightFollow, height: z.height, sideFollow: z.sideFollow, side: z.side, bottomFollow: z.bottomFollow,
      bottom: z.bottom.slice(0, 2), bottomFlush: z.bottom[2] === 1, bottomOver: z.bottomOver,
      text: { textSp: z.candidateTextSp, reading: optionIn(this.s.options, CANDIDATE_READING) },
      codeDp: z.codeRow === 'Embedded' ? codeStripDp(letters) : undefined
    };
    const look = theme.barLook([], z.candidateFirstBlock) ?? undefined;
    const below = Math.round(SYSTEM_ROW * screen.densityPixels);
    const upright = keyboardRoom(short, long, below, screen.densityPixels, look, sizes);
    const turned = keyboardRoom(long, short, below, screen.densityPixels, look, sizes);
    const room = new CapRoom();
    room.width = short - 2 * upright.side;
    room.height = upright.keys;
    room.compact = upright.compact;
    room.turnedWidth = long - 2 * turned.side;
    room.turnedHeight = turned.keys;
    room.turnedCompact = turned.compact;
    return room;
  }

  // the key_*_choice settings as the keyboard's env reads them
  private keyStyled(): string | null {
    const z = this.s.size;
    return keyStyle(z.keyBorder, z.keyHSpacing, z.keyVSpacing, z.keyRadius);
  }

  // the current tab's boards, built as the keyboard draws them upright; and the input methods' keyboards' fates
  private buildCaps(): void {
    const t = this.tab();
    const door = this.door;
    const theme = this.theme;
    if (!this.measureReady || t === undefined || door === undefined || theme === undefined) {
      return;
    }
    const density = this.getUIContext().vp2px(1);
    const boards: Map<string, CapBoard> = new Map();
    this.drawnBoards(t).forEach((b: string) => {
      const layout = this.sceneLayout(b);
      if (layout !== undefined) {
        const room = this.capRoom(theme, this.imeBoards.find((i: ImeBoard) => i.board === b)?.letters ??
          Object.keys(SHOWN_BOARDS).find((l: string) => SHOWN_BOARDS[l] === b) ?? 'Text');
        boards.set(b, capBoard(this.measureCtx, theme, layout, door.marks(b, clockOf(new Date())), b === 'number',
          room.width, room.height, density, this.dark, room.compact, this.keyStyled()));
      }
    });
    this.boards = boards;
    this.fates = this.imeFates((b: string) => door.marks(b, clockOf(new Date())));
  }

  // every keyboard the input methods show, built upright and turned with [marksOf]'s corners (SwipeFates.Page.jobs)
  private imeFates(marksOf: (board: string) => string | null): FatesOf[] {
    const theme = this.theme;
    if (theme === undefined) {
      return [];
    }
    const density = this.getUIContext().vp2px(1);
    const fatesOf = (b: CapBoard): Map<string, Map<boolean, string>> => {
      const m: Map<string, Map<boolean, string>> = new Map();
      b.keys.forEach((k: KeyNode, name: string) => m.set(name, k.fates));
      return m;
    };
    const out: FatesOf[] = [];
    this.imeBoards.forEach((i: ImeBoard) => {
      const layout = this.sceneLayout(i.board);
      const room = this.capRoom(theme, i.letters);
      // as SwipeFates: 紧凑 shows no roots
      const rootsShown = i.roots && !room.compact;
      let marks = marksOf(i.board);
      if (rootsShown && marks !== null) {
        // as the keyboard's resolver with roots on the keys: no character key's ways drawn
        const m = JSON.parse(marks) as Record<string, Object>;
        m['charShortcuts'] = false;
        marks = JSON.stringify(m);
      }
      const style = this.keyStyled();
      const upright = layout === undefined ? new CapBoard(0, 0) : capBoard(this.measureCtx, theme, layout, marks, false,
        room.width, room.height, density, this.dark, room.compact, style);
      const turned = layout === undefined ? new CapBoard(0, 0) : capBoard(this.measureCtx, theme, layout, marks, false,
        room.turnedWidth, room.turnedHeight, density, this.dark, room.turnedCompact, style);
      const seen: FatesOf = { label: i.label, upright: fatesOf(upright), turned: fatesOf(turned) };
      if (rootsShown) {
        // roots shown: character keys' ways drawn nowhere; the function keys keep theirs
        const roots = new Set<string>();
        upright.keys.forEach((_k: KeyNode, name: string) => {
          if (!name.startsWith('fn/')) {
            roots.add(name);
          }
        });
        const dropped = (): Map<boolean, string> => new Map<boolean, string>([[true, 'dropped'], [false, 'dropped']]);
        roots.forEach((name: string) => {
          seen.upright.set(name, dropped());
          seen.turned.set(name, dropped());
        });
        seen.roots = roots;
      }
      out.push(seen);
    });
    return out;
  }

  // SwipeFates.Page.shown: each input method on, the keyboard it shows, named by it where two show the same kind
  private imeBoardsOf(chosen: ChosenLayouts): ImeBoard[] {
    const made: ImeBoard[] = [];
    this.s.methods.forEach((im: string) => {
      const letters = boardShown(im, chosen.pinyinKeyboard, chosen.shuangpinKeyboard, chosen.englishKeyboard, this.s.scheme,
        false);
      const own = chosen.drawn(shownBoard('Text', letters), slotOf(im) ?? '', im);
      const board = own !== undefined ? `layout:${own.id}` : SHOWN_BOARDS[letters] ?? 'qwerty';
      const tab = this.layoutTabs.find((l: SwipeLayoutTab) => `layout:${l.id}` === board);
      // roots fill only the full keyboard's letters
      const labels = TABLE_SETTINGS.find((t: TableSettings) => t.im === im)?.labels;
      const roots = letters === 'Text' && labels !== undefined && optionIn(this.s.options, labels) === 'Roots';
      made.push(new ImeBoard(tab?.name ?? BOARD_LABELS[board] ?? board, board, letters, roots));
    });
    return made.map((m: ImeBoard) => made.filter((o: ImeBoard) => o.label === m.label).length > 1 ?
      new ImeBoard(`${m.label}（${nameOf(this.s.methods[made.indexOf(m)])}）`, m.board, m.letters, m.roots) : m);
  }

  private nodeOf(t: SwipeTab, k: SwipeKey, boards: Map<string, CapBoard> = this.boards): KeyNode | undefined {
    const fn = t.form === FUNCTION_FORM;
    const board = boards.get(fn ? k.board : (this.drawnBoards(t)[0] ?? ''));
    return board?.keys.get(fn ? `fn/${k.label}` : k.name);
  }

  // e.g. 「j 下滑：画不下，键上显示为图标」, for a way that is on and placed somewhere (SwipeFates.note), over every
  // keyboard the input methods show
  private fateNotes(t: SwipeTab): string[] {
    const notes: string[] = [];
    t.rows.forEach((r: SwipeKey[]) => (t.form === FUNCTION_FORM ? r.slice(0, 1) : r).forEach((k: SwipeKey) => {
      if (k.elsewhere) {
        return;
      }
      // the user's alone: a table's roots are over every key
      const told = (up: boolean): boolean => this.wayShown(up) && this.door?.isSet(k.slotKey, up) === true;
      [true, false].filter(told).forEach((up: boolean) => {
        const note = fateNote(this.fates, this.shortcutOf(t, k), up);
        if (note !== undefined) {
          const label = t.form === FUNCTION_FORM ? functionLabel(k.label) : k.label;
          notes.push(`${label} ${up ? '上滑' : '下滑'}：${note}`);
        }
      });
    }));
    return notes;
  }

  // a way switched off or placed 无 is drawn nowhere, as the user chose
  private wayShown(up: boolean): boolean {
    const stored = storedOf(this.s);
    return up ? this.s.swipeUp && stored.upAt !== 'None' : this.s.swipeDown && stored.downAt !== 'None';
  }

  // the key's name in a scene (KeyNode.shortcut)
  private shortcutOf(t: SwipeTab, k: SwipeKey): string {
    return t.form === FUNCTION_FORM ? `fn/${k.label}` : k.name;
  }

  private boardOf(t: SwipeTab, k: SwipeKey): CapBoard | undefined {
    return this.boards.get(t.form === FUNCTION_FORM ? k.board : (this.drawnBoards(t)[0] ?? ''));
  }

  // the tab's keys' span on the board, left and right in its px; undefined where a key is not drawn there
  private span(t: SwipeTab): number[] | undefined {
    let left = Number.MAX_VALUE;
    let right = -Number.MAX_VALUE;
    for (const r of t.rows) {
      for (const k of r) {
        const n = this.nodeOf(t, k);
        if (n === undefined) {
          return undefined;
        }
        left = Math.min(left, n.bounds.left);
        right = Math.max(right, n.bounds.right);
      }
    }
    return right > left ? [left, right] : undefined;
  }

  private refresh(): void {
    const door = this.door;
    if (door === undefined) {
      return;
    }
    this.tabs = door.tabs();
    // a layout's tab gone since (its layout no longer drawn)
    if (!this.forms().includes(this.form)) {
      this.form = 'full';
    }
    this.made++;
    this.canUndo = door.canUndo();
    this.canResetAll = door.canResetAll();
    this.listsNewer = door.listsNewer();
    this.swipesNewer = door.swipesNewer();
    this.scrollNewer = door.scrollNewer();
    this.scrollRows = door.scrollRows();
    this.pet = petActionsRead(this.s.petActions);
    this.petMoved = petSpotsSet(this.s.fx.petSpots);
    this.buildCaps();
  }

  private write(): void {
    const door = this.door;
    const store = this.store;
    if (door === undefined || store === undefined || this.written === undefined) {
      return;
    }
    const now = door.stored();
    const w = swipeWrites(this.written, now);
    this.written = now;
    storedIn(this.s, now);
    if (w.puts.length === 0 && w.removes.length === 0) {
      return;
    }
    store.change(w.puts, w.removes).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'key swipes: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  // an action's end: written, redrawn, and where it changed something 已修改 · 撤销, as Android's snackbar
  private acted(changed: boolean, step: boolean = true): void {
    this.write();
    this.refresh();
    if (changed && step) {
      this.snack = true;
      clearTimeout(this.snackTimer);
      this.snackTimer = setTimeout(() => this.snack = false, SNACK_MS);
    }
  }

  private undo(): void {
    const door = this.door;
    if (door !== undefined) {
      door.undo();
      this.snack = false;
      this.acted(false);
    }
  }

  private tab(): SwipeTab | undefined {
    return this.tabs.find((t: SwipeTab) => t.form === this.form);
  }

  // the scroll lists' card just before the function keys'
  private forms(): string[] {
    const forms = this.tabs.map((t: SwipeTab) => t.form);
    forms.splice(Math.max(0, forms.length - 1), 0, SCROLL_FORM, PET_FORM);
    return forms;
  }

  private slotKeys(t: SwipeTab): string[] {
    const keys: string[] = [];
    t.rows.forEach((r: SwipeKey[]) => r.forEach((k: SwipeKey) => {
      if (!k.elsewhere) {
        keys.push(k.slotKey);
      }
    }));
    return keys;
  }

  private async menu(title: string, items: string[]): Promise<number> {
    try {
      const picked = await this.getUIContext().getPromptAction().showActionMenu({
        title: title,
        buttons: items.map((t: string) => { const b: promptAction.Button = { text: t, color: BLUE }; return b; }) as [promptAction.Button]
      });
      return picked.index;
    } catch (e) {
      // the menu closed throws too
      return -1;
    }
  }

  private async choosePreset(): Promise<void> {
    const names = ['上滑长按首选，下滑快捷键', '上滑快捷键，下滑长按首选'];
    const i = await this.menu('预设', names);
    if (i < 0) {
      return;
    }
    this.getUIContext().showAlertDialog({
      title: names[i],
      message: '所有键盘的所有键都回到这个预设。之后可以撤销。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '确定', action: () => this.acted(this.door?.applyPreset(i === 0) ?? false) }
    });
  }

  // 1 上滑, 0 下滑, -1 all four; undefined where closed
  private async askWay(both: boolean): Promise<number | undefined> {
    const i = await this.menu('设哪个？', both ? ['上滑', '下滑', '全部'] : ['上滑', '下滑']);
    return i < 0 ? undefined : [1, 0, -1][i];
  }

  private confirmResetAll(): void {
    const door = this.door;
    if (door === undefined) {
      return;
    }
    const says = door.resetAllSays();
    this.getUIContext().showAlertDialog({
      title: '全部恢复默认',
      message: says === 'scroll' ? '将所有滑动列恢复为内置默认值？长按字符是新版本的设置，保持不变。' :
        says === 'press' ? '将所有按键的长按字符恢复为内置默认值？滑动列是新版本的设置，保持不变。' :
          '将所有按键的长按字符和滑动列恢复为内置默认值？',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '确定', action: () => this.acted(this.door?.resetAll() ?? false) }
    });
  }

  private tapKey(k: SwipeKey): void {
    if (k.elsewhere) {
      this.getUIContext().getPromptAction().showToast({ message: `在功能键页改 ${k.label}` });
      return;
    }
    if (this.selecting) {
      this.selected = this.selected.includes(k.slotKey) ? this.selected.filter((s: string) => s !== k.slotKey) :
        this.selected.concat([k.slotKey]);
      return;
    }
    const door = this.door;
    if (door === undefined) {
      return;
    }
    const o = door.openKey(k.slotKey, k.longPress, k.board);
    this.picked = k;
    this.opened = o;
    this.up = WayEdit.of(o.up);
    this.down = WayEdit.of(o.down);
    this.left = WayEdit.of(o.left);
    this.right = WayEdit.of(o.right);
    this.upNote = '';
    this.downNote = '';
    this.leftNote = '';
    this.rightNote = '';
    this.openEditor();
    this.openCard = o.list.length > 0 ? 'press' : 'up';
    this.mode = 'key';
  }

  private openEditor(): void {
    // a key without a long press (the function keys) has no editor: the door says null, which `!== undefined` lets by
    this.ed = this.door?.editorState() ?? undefined;
    this.field = '';
    this.addMark = '';
    this.fieldError = '';
    this.refused = false;
    this.reads = accessibility.isScreenReaderOpenSync();
  }

  private leaveEditor(): void {
    this.door?.closeEditor();
    this.ed = undefined;
    this.mode = 'page';
    this.takeScroll();
    this.refresh();
  }

  // the keyboard's column menu moves items while an editor is open here: what it stored is what a save changes
  private takeScroll(): void {
    const now = this.store?.read();
    if (this.door === undefined || this.written === undefined || now === undefined || !now.appOk || !now.imeOk) {
      return;
    }
    this.door.takeScroll(now.scrollLists);
    this.written.scroll = now.scrollLists;
    this.s.scrollLists = now.scrollLists;
  }

  private stepped(toward: string): void {
    this.door?.editorStep(this.edNow().selected, toward);
    this.edited();
  }

  private canStep(toward: string): boolean {
    const at = this.edNow().selected;
    return at >= 0 && (this.door?.editorCanStep(at, toward) ?? false);
  }

  private edited(): void {
    this.refused = false;
    this.ed = this.door?.editorState() ?? undefined;
  }

  // a word left typed counts as added; false where it was refused or did not all fit
  private addTyped(): boolean {
    const door = this.door;
    if (door === undefined || this.field.trim().length === 0) {
      return true;
    }
    const added = door.editorAdd(this.field, this.addMark);
    this.fieldError = addedSaid(added, this.mode === 'scroll', this.ed?.max ?? 0);
    if (added.code.length === 0 && added.long.length === 0) {
      this.field = '';
    }
    this.edited();
    return this.fieldError.length === 0;
  }

  @Monitor('up.kind', 'up.text', 'up.variables', 'up.textLabel', 'up.command', 'up.asText', 'up.commandLabel',
    'down.kind', 'down.text', 'down.variables', 'down.textLabel', 'down.command', 'down.asText', 'down.commandLabel',
    'left.kind', 'right.kind')
  wayChanged(): void {
    clearTimeout(this.noteTimer);
    this.noteTimer = setTimeout(() => this.tryNotes(), NOTE_DELAY_MS);
  }

  // PopupOverridesFragment.notes: how the dialog's ways are drawn as it holds them, on every keyboard the input methods show
  private tryNotes(): void {
    const door = this.door;
    const k = this.picked;
    const t = this.tab();
    if (door === undefined || k === undefined || t === undefined || this.mode !== 'key') {
      return;
    }
    const up = this.up.data();
    const down = this.down.data();
    const seen = this.imeFates((b: string) => door.marksTrying(b, clockOf(new Date()), k.slotKey, up, down));
    const name = this.shortcutOf(t, k);
    const set = door.wouldSet(k.slotKey, up, down);
    this.upNote = this.wayShown(true) && set[0] ? fateNote(seen, name, true) ?? '' : '';
    this.downNote = this.wayShown(false) && set[1] ? fateNote(seen, name, false) ?? '' : '';
    // 只从没有下滑命令的键起笔
    if (this.s.drawing === DRAWS_STROKES && this.s.strokePlainKeys && this.s.swipeDown &&
      ['text', 'command', 'press'].includes(down.kind)) {
      this.downNote = this.downNote.length > 0 ? `${this.downNote}\n这个键以后不能起笔` : '这个键以后不能起笔';
    }
    // left and right on count too: a sideways stroke is theirs
    const plain = this.s.drawing === DRAWS_STROKES && this.s.strokePlainKeys;
    const commands = (w: WayEdit): boolean => plain && ['text', 'command', 'press'].includes(w.kind);
    this.leftNote = this.sides().includes('left') && commands(this.left) ? '这个键以后不能起笔' : '';
    this.rightNote = this.sides().includes('right') && commands(this.right) ? '这个键以后不能起笔' : '';
  }

  private saveKey(): void {
    const door = this.door;
    const k = this.picked;
    if (door === undefined || k === undefined) {
      return;
    }
    this.up.error = this.up.kind === 'text' && this.up.text.length === 0;
    this.down.error = this.down.kind === 'text' && this.down.text.length === 0;
    const sides = this.sides();
    sides.forEach((w: string) => this.wayEdit(w).error = this.wayEdit(w).kind === 'text' && this.wayEdit(w).text.length === 0);
    const wrong = ['up', 'down'].concat(sides).find((w: string) => this.wayEdit(w).error);
    if (wrong !== undefined) {
      this.openCard = wrong;
      return;
    }
    if (!this.addTyped()) {
      this.openCard = 'press';
      return;
    }
    const changed = door.saveKey(k.slotKey, this.up.data(), this.down.data(),
      sides.includes('left') ? this.left.data() : undefined, sides.includes('right') ? this.right.data() : undefined);
    // the dialog stays open on what was typed
    if (door.tooLong()) {
      this.getUIContext().showAlertDialog({ title: '没有保存', message: TOO_LONG, confirm: { value: '好', action: () => {} } });
      return;
    }
    this.ed = undefined;
    this.mode = 'page';
    this.acted(changed);
  }

  private resetKey(): void {
    const k = this.picked;
    if (k !== undefined) {
      const changed = this.door?.resetKey(k.slotKey, k.longPress) ?? false;
      this.ed = undefined;
      this.mode = 'page';
      this.acted(changed);
    }
  }

  private openScroll(id: string): void {
    const door = this.door;
    if (door === undefined) {
      return;
    }
    this.takeScroll();
    if (!door.openScroll(id)) {
      this.getUIContext().showAlertDialog({
        title: SCROLL_NAMES.get(id) ?? id, message: '这是新版本的设置', confirm: { value: '确定', action: () => {} }
      });
      return;
    }
    this.scrollId = id;
    this.openEditor();
    this.mode = 'scroll';
  }

  // no undo step, as Android's: only 全部恢复默认 takes the scroll lists back
  private saveScroll(): void {
    const door = this.door;
    if (door === undefined || !this.addTyped() || (this.ed?.items.length ?? 0) === 0) {
      return;
    }
    this.takeScroll();
    const changed = door.saveScroll();
    this.ed = undefined;
    this.mode = 'page';
    this.acted(changed, false);
  }

  private resetScroll(): void {
    this.takeScroll();
    const changed = this.door?.resetScroll(this.scrollId) ?? false;
    this.ed = undefined;
    this.mode = 'page';
    this.acted(changed, false);
  }

  @Builder
  small(text: string, color: ResourceColor = GREY) {
    Text(text).fontSize(13).fontColor(color).margin({ top: 4 })
  }

  @Builder
  button(text: string, id: string, enabled: () => boolean, action: () => void) {
    Button(text, { type: ButtonType.Normal })
      .fontSize(14)
      .fontColor(enabled() ? BLUE : FAINT)
      .backgroundColor(Color.Transparent)
      .borderWidth(1)
      .borderColor(LINE)
      .borderRadius(18)
      .height(36)
      .padding({ left: 12, right: 12 })
      .margin({ right: 8, bottom: 8 })
      .enabled(enabled())
      .onClick(action)
      .id(id)
  }

  @Builder
  tabCard(form: string) {
    Column({ space: 2 }) {
      Text(titleOf(this.tabs.find((t: SwipeTab) => t.form === form), form)).fontSize(14).fontColor(form === this.form ? BLUE : TEXT)
      if (this.selecting && form !== SCROLL_FORM && form !== PET_FORM) {
        Text(this.stripSaid(form)).fontSize(12).fontColor(GREY)
      } else if (this.editedOf(form) > 0) {
        Text(`改过 ${this.editedOf(form)}`).fontSize(12).fontColor(BLUE)
      }
    }
    .padding({ left: 12, right: 12, top: 8, bottom: 8 })
    .margin({ right: 8, bottom: 8 })
    .borderRadius(8)
    .borderWidth(form === this.form ? 2 : 1)
    .borderColor(form === this.form ? BLUE : LINE)
    .onClick(() => {
      // 多选 picks keys: a tab's card picks or drops all of its keys
      const t = this.tabs.find((x: SwipeTab) => x.form === form);
      if (this.selecting && t !== undefined && form === this.form) {
        const keys = this.slotKeys(t);
        const all = keys.every((k: string) => this.selected.includes(k));
        this.selected = all ? this.selected.filter((k: string) => !keys.includes(k)) :
          this.selected.concat(keys.filter((k: string) => !this.selected.includes(k)));
        return;
      }
      this.form = form;
      this.buildCaps();
    })
    .id(`swipes-tab-${form}`)
  }

  private editedOf(form: string): number {
    if (form === SCROLL_FORM) {
      return this.scrollRows.filter((r: SwipeScrollRow) => r.set).length;
    }
    if (form === PET_FORM) {
      return this.pet.commands.filter((c: string) => c.length > 0).length;
    }
    return this.tabs.find((t: SwipeTab) => t.form === form)?.edited ?? 0;
  }

  private stripSaid(form: string): string {
    const t = this.tabs.find((x: SwipeTab) => x.form === form);
    const keys = t === undefined ? [] : this.slotKeys(t);
    return `${keys.filter((k: string) => this.selected.includes(k)).length}/${keys.length}`;
  }

  @Builder
  cap(k: SwipeKey, height: number) {
    Column() {
      if (this.nodeOf(this.tabNow(), k) !== undefined && this.boardOf(this.tabNow(), k) !== undefined) {
        this.drawnCap(k, this.nodeOf(this.tabNow(), k) as KeyNode, this.boardOf(this.tabNow(), k) as CapBoard, height)
      } else {
        this.textCap(k, height)
      }
      // under the cap, never on it: its corners are drawn to its edge
      if (k.shared.length > 0) {
        Text(SHARED_TAG).fontColor(GREY).maxLines(1).maxFontSize(SHARED_TAG_SIZE).minFontSize('5vp')
          .width('100%').height(this.sharedTagHeight()).textAlign(TextAlign.Center)
          .onClick(() => this.tapKey(k))
          .accessibilityLevel('no')
      }
    }
    .width('100%')
  }

  private sharedTagHeight(): number {
    const ui = this.getUIContext();
    return ui.px2vp(Number(ui.getMeasureUtils().measureTextSize({ textContent: SHARED_TAG, fontSize: SHARED_TAG_SIZE }).height));
  }

  // the key as the keyboard draws it: outlined where changed (the theme's accent) or picked, its words faded with its
  // long press off
  @Builder
  drawnCap(k: SwipeKey, node: KeyNode, board: CapBoard, height: number) {
    Stack({ alignContent: Alignment.TopStart }) {
      KeyCap({
        node: node, board: board, icons: this.icons, ground: this.theme?.colors()['background'] ?? 0, dimmed: k.off,
        ring: this.selected.includes(k.slotKey) ? RING : k.marked ? css(this.theme?.colors()['accentKey'] ?? 0) : ''
      })
    }
    .width('100%')
    .height(height)
    .accessibilityText(this.capSaid(k))
    .onClick(() => this.tapKey(k))
    .id(`swipes-key-${k.slotKey}`)
  }

  private capSaid(k: SwipeKey): string {
    return [k.label, k.marked ? `改过 ${k.label}` : '', k.off ? '长按不弹出' : '', k.hint,
      waysSaid(k.up, k.down, k.sideways && this.wayOn('left') ? k.left : undefined, k.sideways && this.wayOn('right') ? k.right : undefined)]
      .filter((t: string) => t.length > 0).join('，');
  }

  @Builder
  textCap(k: SwipeKey, height: number) {
    Stack() {
      Text(k.label).fontSize(18).maxLines(1)
      if (k.hint.length > 0) {
        Text(k.hint).fontSize(10).fontColor(GREY).position({ right: 3, bottom: 2 })
      }
      if (this.s.swipeUp && slotShort(k.up) !== undefined && k.up.kind !== 'first') {
        Text(this.markOf(k.up)).fontSize(9).fontColor(GREY).maxLines(1).position({ right: 3, top: 1 })
      }
      if (this.s.swipeDown && slotShort(k.down) !== undefined && k.down.kind !== 'first') {
        Text(this.markOf(k.down)).fontSize(9).fontColor(GREY).maxLines(1).position({ left: 3, top: 1 })
      }
      if (k.sideways && this.wayOn('left') && slotShort(k.left) !== undefined) {
        Text(this.markOf(k.left)).fontSize(9).fontColor(GREY).maxLines(1).position({ left: 1, top: '40%' })
      }
      if (k.sideways && this.wayOn('right') && slotShort(k.right) !== undefined) {
        Text(this.markOf(k.right)).fontSize(9).fontColor(GREY).maxLines(1).position({ right: 1, top: '40%' })
      }
    }
    .width('100%')
    .height(height)
    .borderRadius(6)
    .borderWidth(k.marked ? 2 : 1)
    .borderColor(k.marked ? BLUE : LINE)
    .backgroundColor(this.selected.includes(k.slotKey) ? PICKED : CARD_FILL)
    .opacity(k.off ? 0.4 : 1)
    .accessibilityText(this.capSaid(k))
    .onClick(() => this.tapKey(k))
    .id(`swipes-key-${k.slotKey}`)
  }

  // a mark as small as a corner holds: a command's short name, a text's first characters
  private markOf(s: SwipeSlotData): string {
    if (s.kind === 'command') {
      return s.asText && s.label.trim().length > 0 ? s.label : commandMark(s.command);
    }
    if (s.kind === 'press') {
      return s.key;
    }
    const t = s.label.trim().length > 0 ? s.label : s.text;
    return t.length > 3 ? t.substring(0, 3) : t;
  }

  @Builder
  keyCard() {
    Column() {
      Text(titleOf(this.tab(), this.form)).fontSize(14).fontColor(BLUE)
      // no small(): its text is by value, and another tab's says another
      Text(this.tabNow().form === 'full' ? `点一个键，改它长按弹出的字符，和${this.waysNamed()}做什么。` :
        this.tabNow().form === FUNCTION_FORM ? '点一个键，改它上滑、下滑做什么。' : `点一个键，改它${this.waysNamed()}做什么，和长按弹出的字符。`)
        .fontSize(13).fontColor(GREY).margin({ top: 4 })
      if (this.listsNewer) {
        this.small('长按字符是新版本的应用设置的：原样保留，这里不能改。', RED)
      }
      if (this.swipesNewer) {
        this.small('上下左右滑是新版本的应用设置的：原样保留，这里不能改。', RED)
      }
      if (this.tabNow().form === FUNCTION_FORM) {
        Flex({ wrap: FlexWrap.Wrap }) {
          ForEach(this.tabNow().rows, (r: SwipeKey[]) => {
            Column({ space: 2 }) {
              this.cap(r[0], KEY_HEIGHT)
              Text(functionLabel(r[0].label)).fontSize(12).fontColor(GREY).maxLines(1)
            }
            .width('25%')
            .padding(3)
          }, (r: SwipeKey[]) => `${r[0].slotKey}|${r[0].marked}|${JSON.stringify(r[0].up)}|${JSON.stringify(r[0].down)}|${this.boards.size}:${this.made}|${this.selected.includes(r[0].slotKey)}`)
        }
        .margin({ top: 8 })
      } else if (this.span(this.tabNow()) !== undefined && this.capsWidth > 0) {
        // each key where the board has it, as wide: a column a row lacks (笔画's fifth) is a gap
        ForEach(this.tabNow().rows, (r: SwipeKey[]) => {
          Stack() {
            ForEach(r, (k: SwipeKey) => {
              Column() {
                this.cap(k, this.capHeight(k))
              }
              .position({ x: this.capLeft(k) })
              .width(this.capW(k))
              .padding({ left: 2, right: 2 })
            }, (k: SwipeKey) => `${k.slotKey}|${k.marked}|${k.off}|${k.hint}|${JSON.stringify(k.up)}|${JSON.stringify(k.down)}|${JSON.stringify(k.left)}|${JSON.stringify(k.right)}|${this.selected.includes(k.slotKey)}`)
          }
          .width('100%')
          .height(capRowHeight(r.map((k: SwipeKey) => this.capHeight(k)), r.map((k: SwipeKey) => k.shared.length > 0), this.sharedTagHeight()))
          .margin({ top: 6 })
        }, (r: SwipeKey[], i: number) => `${this.form}:${this.made}:${this.boards.size}:${this.capsWidth}:${i}`)
      } else {
        ForEach(this.tabNow().rows, (r: SwipeKey[]) => {
          Row() {
            ForEach(r, (k: SwipeKey) => {
              Column() {
                this.cap(k, KEY_HEIGHT)
              }
              .width(`${100 / this.columns(this.tabNow())}%`)
              .padding(2)
            }, (k: SwipeKey) => `${k.slotKey}|${k.marked}|${k.off}|${k.hint}|${JSON.stringify(k.up)}|${JSON.stringify(k.down)}|${JSON.stringify(k.left)}|${JSON.stringify(k.right)}|${this.selected.includes(k.slotKey)}`)
          }
          .width('100%')
          .justifyContent(this.tabNow().leftAligned ? FlexAlign.Start : FlexAlign.Center)
          .margin({ top: 4 })
        }, (r: SwipeKey[], i: number) => `${this.form}:${this.made}:${i}`)
      }
      Blank().height(0).width('100%').onAreaChange((_old: Area, now: Area) => this.capsWidth = now.width as number)
      ForEach(this.fateNotes(this.tabNow()), (line: string) => {
        this.small(line)
      }, (line: string, i: number) => `${this.made}:${this.boards.size}:${i}:${line}`)
      this.small('带框的键是改过的；变淡的键长按不弹出字符，滑向长按首选等于点这个键。')
      ForEach(this.elsewhereLabels(this.tabNow()), (label: string) => {
        this.small(`这一页的 ${label} 是功能键：长按照常可用，在功能键页改。`)
      }, (label: string) => label)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding(12)
    .borderRadius(12)
    .backgroundColor(SOFT)
  }

  // vp per board px: the tab's span across the card
  private capScale(): number {
    const span = this.span(this.tabNow()) ?? [0, 1];
    return this.capsWidth / (span[1] - span[0]);
  }

  private capLeft(k: SwipeKey): number {
    const n = this.nodeOf(this.tabNow(), k);
    return n === undefined ? 0 : (n.bounds.left - (this.span(this.tabNow()) ?? [0, 1])[0]) * this.capScale();
  }

  private capW(k: SwipeKey): number {
    const n = this.nodeOf(this.tabNow(), k);
    return n === undefined ? 0 : (n.bounds.right - n.bounds.left) * this.capScale();
  }

  // as tall as the key for its width (less the gap each side)
  private capHeight(k: SwipeKey): number {
    const n = this.nodeOf(this.tabNow(), k);
    const w = n === undefined ? 0 : n.bounds.right - n.bounds.left;
    return n === undefined || w <= 0 ? KEY_HEIGHT : (n.bounds.bottom - n.bounds.top) * (this.capW(k) - 4) / w;
  }

  private tabNow(): SwipeTab {
    return this.tab() ?? { form: this.form, title: '', rows: [], leftAligned: false, edited: 0, letters: false };
  }

  private columns(t: SwipeTab): number {
    return Math.max(1, ...t.rows.map((r: SwipeKey[]) => r.length));
  }

  private elsewhereLabels(t: SwipeTab): string[] {
    const labels: string[] = [];
    t.rows.forEach((r: SwipeKey[]) => r.forEach((k: SwipeKey) => {
      if (k.elsewhere && !labels.includes(k.label)) {
        labels.push(k.label);
      }
    }));
    return labels;
  }

  // PetActionsCard: an app setting, not the theme's; greyed where the theme in use has no pet
  @Builder
  petCard() {
    Column({ space: 6 }) {
      Text('宠物').fontSize(14).fontColor(BLUE)
      this.small('轻点、双击、划一下宠物做什么，宠物在哪儿都管用；站在键盘上面的宠物长按可以拖着换位置')
      if (!this.petOn) {
        this.small('当前主题没有宠物：换成带宠物的主题后才用得上')
      }
      ForEach(PET_GESTURES, (g: string, i: number) => {
        Row({ space: 8 }) {
          Text(g).fontSize(14).width(72)
          Text(this.pet.commands[i].length > 0 ? commandName(this.pet.commands[i]) : '不做什么').fontSize(14).fontColor(GREY)
            .layoutWeight(1)
        }
        .width('100%')
        .constraintSize({ minHeight: 48 })
        .padding({ left: 8, right: 8 })
        .borderRadius(8)
        .borderWidth(this.pet.commands[i].length > 0 ? 1 : 0)
        .borderColor(BLUE)
        .enabled(this.petOn)
        .opacity(this.petOn ? 1 : 0.4)
        .accessibilityText(`${g}，${this.pet.commands[i].length > 0 ? commandName(this.pet.commands[i]) : '不做什么'}`)
        .onClick(() => this.pickPet(i))
        .id(`swipes-pet-${i}`)
      }, (g: string, i: number) => `${g}|${this.pet.commands[i]}|${this.petOn}`)
      Text('宠物位置恢复默认').fontSize(14).fontColor(this.petMoved ? BLUE : GREY)
        .constraintSize({ minHeight: 48 })
        .padding({ left: 8, right: 8 })
        .enabled(this.petMoved)
        .opacity(this.petMoved ? 1 : 0.4)
        .accessibilityText('宠物位置恢复默认，忘掉拖过的位置（竖屏、横屏、贴底、悬浮各记一个）')
        .onClick(() => {
          this.putPet(PET_SPOTS, petSpotsCleared(this.s.fx.petSpots));
          this.getUIContext().getPromptAction().showToast({ message: '宠物回到主题定的位置了' });
        })
        .id('swipes-pet-spots-reset')
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding(12)
    .borderRadius(12)
    .backgroundColor(SOFT)
  }

  private pickPet(i: number): void {
    if (this.pet.newer) {
      this.getUIContext().getPromptAction().showToast({ message: '这些手势是新版本设的，这一版改不了' });
      return;
    }
    this.mode = `pet-${i}`;
  }

  // the door holds pet_actions too (全部恢复默认 resets it): opened again on what was written, its undo step kept as
  // Android's page rebuilt after the card's change
  private putPet(key: string, value: string): void {
    if (key === PET_ACTIONS) {
      this.s.petActions = value;
    } else {
      this.s.fx.petSpots = value;
    }
    this.store?.put(key, value).catch((e: Error) => {
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    if (key === PET_ACTIONS && this.door !== undefined) {
      this.door = new SwipePageDoor(storedOf(this.s), this.boardTexts, this.fragments, this.layoutTabs);
      this.written = this.door.stored();
    }
    this.refresh();
  }

  @Builder
  scrollCard() {
    Column() {
      Text('滑动列').fontSize(14).fontColor(BLUE)
      this.small('九键和数字键盘左边那一列能滑的符号（自定义布局里放的滑动列也用这几类），按键盘和输入框分成几类，每类一行。点一行改它的内容。')
      if (this.scrollNewer) {
        this.small('这是新版本的设置', RED)
      }
      ForEach(this.scrollRows, (r: SwipeScrollRow) => {
        Row({ space: 4 }) {
          Text(SCROLL_NAMES.get(r.id) ?? r.id).fontSize(14).width(88)
          ForEach(r.items.slice(0, ROW_ITEMS), (item: SwipeItem) => {
            Text(item.command.length > 0 ? commandMark(item.command) : item.text).fontSize(14).maxLines(1)
              .constraintSize({ minWidth: 28 }).textAlign(TextAlign.Center)
          }, (item: SwipeItem, i: number) => `${i}:${item.text}:${item.command}`)
        }
        .width('100%')
        .height(48)
        .padding({ left: 8, right: 8 })
        .borderRadius(8)
        .borderWidth(r.set ? 1 : 0)
        .borderColor(BLUE)
        .margin({ top: 6 })
        .accessibilityText(r.set ? `已编辑 ${SCROLL_NAMES.get(r.id) ?? r.id}` : (SCROLL_NAMES.get(r.id) ?? r.id))
        .onClick(() => this.openScroll(r.id))
        .id(`swipes-scroll-${r.id}`)
      }, (r: SwipeScrollRow) => `${r.id}|${r.set}|${JSON.stringify(r.items)}`)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding(12)
    .borderRadius(12)
    .backgroundColor(SOFT)
  }

  @Builder
  actions() {
    if (this.selecting) {
      Column() {
        Text(this.selected.length > 0 ? `已选 ${this.selected.length} 个` : '点键来选中。').fontSize(14).margin({ bottom: 6 })
          .id('swipes-selected')
        Flex({ wrap: FlexWrap.Wrap }) {
          this.button('全选', 'swipes-select-all', () => true, () => {
            const t = this.tab();
            if (t !== undefined) {
              this.selected = this.selected.concat(this.slotKeys(t).filter((k: string) => !this.selected.includes(k)));
            }
          })
          // copies: the library cannot read ArkUI's observed array (its length throws)
          this.button('翻转', 'swipes-flip', () => this.selected.length > 0, () => this.acted(this.door?.flip(this.selected.slice()) ?? false))
          this.button('设为长按首选', 'swipes-set-first', () => this.selected.length > 0, () => {
            this.askWay(false).then((way: number | undefined) => {
              if (way !== undefined) {
                this.acted(this.door?.setAll(this.selected.slice(), way, true) ?? false);
              }
            });
          })
          this.button('设为空', 'swipes-set-empty', () => this.selected.length > 0, () => {
            this.askWay(true).then((way: number | undefined) => {
              if (way !== undefined) {
                this.acted(this.door?.setAll(this.selected.slice(), way, false) ?? false);
              }
            });
          })
          this.button('恢复默认', 'swipes-reset', () => this.selected.length > 0,
            () => this.acted(this.door?.resetKeys(this.selected.slice()) ?? false))
          this.button('完成', 'swipes-done', () => true, () => {
            this.selecting = false;
            this.selected = [];
          })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .margin({ top: 8 })
    } else {
      Flex({ wrap: FlexWrap.Wrap }) {
        this.button('预设', 'swipes-presets', () => true, () => {
          this.choosePreset();
        })
        this.button('翻转上下滑', 'swipes-flip-all', () => true, () => this.acted(this.door?.flipAll() ?? false))
        this.button('多选', 'swipes-multi', () => true, () => this.selecting = true)
      }
      .margin({ top: 8 })
    }
  }

  @Builder
  page() {
    Stack({ alignContent: Alignment.Bottom }) {
      Column() {
        Scroll(this.pageScroller) {
          Column() {
            Row() {
              Blank()
              Text('撤销').fontSize(15).fontColor(this.canUndo ? BLUE : FAINT).enabled(this.canUndo)
                .padding(8).onClick(() => this.undo()).id('swipes-undo')
              Text('全部恢复默认').fontSize(15).fontColor(this.canResetAll ? BLUE : FAINT).enabled(this.canResetAll)
                .padding(8).onClick(() => this.confirmResetAll()).id('swipes-reset-all')
            }
            .width('100%')
            // the caps' texts are measured on it, as the keyboard's canvas measures them
            Canvas(this.measureCtx).width(1).height(1).onReady(() => {
              this.measureReady = true;
              this.buildCaps();
            })
            if (!this.s.appOk || this.s.keySwipesUnread) {
              this.small(this.s.appOk ? '上下滑的设置太大，没能读出，这里先不能改，免得盖掉原来的。' :
                '没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。', RED)
            } else {
              Flex({ wrap: FlexWrap.Wrap }) {
                ForEach(this.forms(), (form: string) => {
                  this.tabCard(form)
                }, (form: string) => `${form}|${form === this.form}|${this.editedOf(form)}|${this.selecting}|${this.stripSaid(form)}`)
              }
              .margin({ top: 12, bottom: 4 })
              if (this.form === SCROLL_FORM) {
                this.scrollCard()
              } else if (this.form === PET_FORM) {
                this.petCard()
              } else if (this.tab() !== undefined) {
                this.keyCard()
              }
            }
          }
          .alignItems(HorizontalAlign.Start)
          .padding({ left: 16, right: 16, top: 24, bottom: 96 })
        }
        .width('100%')
        .layoutWeight(1)
        .align(Alignment.Top)
        .id('swipes-scroll')
        if (this.snack) {
          Row() {
            Text('已修改').fontSize(15).fontColor(Color.White).layoutWeight(1)
            Text('撤销').fontSize(15).fontColor('#80CCFF').padding(8).onClick(() => this.undo()).id('swipes-snack-undo')
          }
          .width('92%')
          .padding({ left: 16, right: 8, top: 6, bottom: 6 })
          .margin({ bottom: 8 })
          .borderRadius(8)
          .backgroundColor('#24292F')
          .id('swipes-snack')
        }
        if (this.hint.length > 0) {
          Row({ space: 8 }) {
            Text(this.hint).fontSize(15).layoutWeight(1).id('swipes-search-hint')
            Text('知道了').fontSize(15).fontColor(BLUE).padding(8).onClick(() => this.hint = '').id('swipes-search-got-it')
          }
          .width('100%')
          .padding({ left: 16, right: 8, top: 8, bottom: 8 })
          .backgroundColor(SOFT)
        }
        // under the keys, always in reach: a long tab would push them off the screen
        if (this.s.appOk && !this.s.keySwipesUnread && this.form !== SCROLL_FORM && this.form !== PET_FORM && this.tab() !== undefined) {
          Column() {
            this.actions()
          }
          .width('100%')
          .padding({ left: 16, right: 16, bottom: 8 })
          .backgroundColor($r('sys.color.background_primary'))
          .id('swipes-actions')
        }
      }
      .width('100%')
      .height('100%')
    }
    .width('100%')
    .height('100%')
  }

  @Builder
  radio(w: WayEdit, kind: string, text: () => string, id: string) {
    Row({ space: 8 }) {
      Radio({ value: kind, group: id }).checked(w.kind === kind).onChange((on: boolean) => {
        if (on) {
          w.kind = kind;
        }
      }).id(`${id}-${kind}`)
      Text(text()).fontSize(15).layoutWeight(1).onClick(() => w.kind = kind)
    }
    .width('100%')
  }

  @Builder
  labelRow(caption: string, value: string, hint: string, enabled: () => boolean, change: (s: string) => void, id: string) {
    Row({ space: 8 }) {
      Text(caption).fontSize(14).fontColor(enabled() ? TEXT : FAINT)
      TextInput({ text: value, placeholder: hint }).maxLength(200).enabled(enabled()).layoutWeight(1).onChange(change).id(id)
    }
    .width('100%')
    .padding({ left: 32 })
  }

  // SwipeSlotSection: the text field under the last choice so the others never move
  @Builder
  waySection(w: WayEdit, way: string) {
    Column({ space: 4 }) {
      if (!this.wayOn(way)) {
        this.small(this.s.drawing === DRAWS_GLIDE && (way === 'left' || way === 'right') ? '在键上划选了滑行输入时不能左右滑' :
          '这个方向现在关着，先到 按键 → 滑动方向 里打开。')
      }
      this.radio(w, 'first', () => this.firstNow() === undefined ? '长按首选' : `长按首选 ${this.firstNow()}`, `swipes-${way}`)
      Row() {
        // the radio's row is as wide as it is let: beside it 换 went over the card's edge
        Column() {
          this.radio(w, 'command', () => `命令：${commandName(w.command)}`, `swipes-${way}`)
        }.layoutWeight(1)
        Text('换').fontSize(15).fontColor(BLUE).padding(8).onClick(() => this.mode = `command-${way}`)
          .id(`swipes-${way}-change`)
      }
      .width('100%')
      Row({ space: 8 }) {
        Checkbox({ name: `${way}-as-text` }).select(w.asText).enabled(w.kind === 'command' &&
          commandMark(w.command).length > 0).onChange((on: boolean) => w.asText = on)
        Text('显示成文字').fontSize(14).fontColor(w.kind === 'command' ? TEXT : FAINT)
      }
      .padding({ left: 32 })
      this.labelRow('显示为', w.commandLabel, commandMark(w.command), () => w.kind === 'command' && w.asText,
        (s: string) => w.commandLabel = s, `swipes-${way}-command-label`)
      if (w.kind === 'press' || this.presses()) {
        Row() {
          Column() {
            this.radio(w, 'press', () => '按键', `swipes-${way}`)
          }.layoutWeight(1)
          Select(PRESS_KEYS.map((k: string): SelectOption => { return { value: k }; }))
            .selected(PRESS_KEYS.indexOf(w.key)).value(w.key)
            .onSelect((i: number) => {
              w.key = PRESS_KEYS[i];
              w.kind = 'press';
            })
            .id(`swipes-${way}-press-key`)
        }
        .width('100%')
      }
      this.radio(w, 'empty', () => '空', `swipes-${way}`)
      this.radio(w, 'text', () => '文字', `swipes-${way}`)
      if (w.kind === 'text') {
        TextInput({ text: w.text }).maxLength(200).margin({ left: 32 }).onChange((s: string) => {
          w.text = s;
          w.error = false;
        }).id(`swipes-${way}-text-field`)
        if (w.error) {
          Text('无效的值').fontSize(13).fontColor(RED).margin({ left: 32 })
        }
        this.labelRow('显示为', w.textLabel, '', () => true, (s: string) => w.textLabel = s,
          `swipes-${way}-text-label`)
        Row({ space: 8 }) {
          Checkbox({ name: `${way}-variables` }).select(w.variables)
            .onChange((on: boolean) => w.variables = on)
            .id(`swipes-${way}-variables`)
          Text('使用变量').fontSize(14)
        }
        .padding({ left: 32 })
        if (w.variables) {
          this.variablesHelp(() => w.text, false, `swipes-${way}-variables-now`)
        }
      }
      if (this.noteOf(way).length > 0) {
        Text(this.noteOf(way)).fontSize(13).fontColor(GREY).id(`swipes-${way}-fate`)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
  }

  // TextVariableHelp: what the text types now, and what is not filled in; a closure, as foldHead's
  @Builder
  variablesHelp(text: () => string, item: boolean, id: string) {
    Column({ space: 2 }) {
      Text('插入变量').fontSize(14).fontColor(BLUE).padding({ top: 6, bottom: 6 })
        .onClick(() => this.mode = `vars-${id}`)
        .id(`${id}-insert`)
      ForEach(variablesSaid(swipeVariablesNow(text(), clockOf(new Date()), item)), (line: string, i: number) => {
        Text(line).fontSize(13).fontColor(i === 0 ? GREY : RED).id(i === 0 ? id : `${id}-${i}`)
      }, (line: string, i: number) => `${i}:${line}`)
    }
    .alignItems(HorizontalAlign.Start)
    .padding({ left: 32 })
  }

  // FoldCard's head: its title, what it holds folded, and the arrow; a tap opens it and folds the others. Read through
  // closures: a @Builder's plain arguments are not redrawn as the dialog changes
  @Builder
  foldHead(card: string, title: () => string, summary: () => string) {
    Row({ space: 12 }) {
      Text(title()).fontSize(15).fontWeight(FontWeight.Medium)
      Text(summary()).fontSize(13).fontColor(GREY).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        .layoutWeight(1)
      Text(this.openCard === card ? '︿' : '﹀').fontSize(14).fontColor(GREY)
    }
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .accessibilityText(`${title()}，${summary()}`)
    .accessibilityDescription(this.openCard === card ? '已展开' : '已收起')
    .onClick(() => this.openCard = this.openCard === card ? '' : card)
    .id(`swipes-card-${card}`)
  }

  @Builder
  wayCard(w: WayEdit, way: string) {
    Column() {
      this.foldHead(`${way}`, () => this.wayTitle(way), () => slotSummary(w.data(), this.firstNow()))
      if (this.openCard === (`${way}`)) {
        this.waySection(w, way)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ left: 12, right: 12, bottom: this.openCard === (`${way}`) ? 12 : 0 })
    .borderRadius(12)
    .borderWidth(w.error ? 2 : 1)
    .borderColor(w.error ? RED : LINE)
  }

  private wayTitle(way: string): string {
    const name = WAY_NAMES[way] ?? way;
    return this.wayOn(way) ? name : `${name}（已关闭）`;
  }

  // 'up', 'down', 'left', 'right': the dialog's edit of it
  private wayEdit(way: string): WayEdit {
    return way === 'down' ? this.down : way === 'left' ? this.left : way === 'right' ? this.right : this.up;
  }

  private noteOf(way: string): string {
    return way === 'down' ? this.downNote : way === 'left' ? this.leftNote : way === 'right' ? this.rightNote : this.upNote;
  }

  // as it takes effect: 滑行输入 takes left and right (youmo-board's Ways.effective)
  private wayOn(way: string): boolean {
    const glide = this.s.drawing === DRAWS_GLIDE;
    return way === 'down' ? this.s.swipeDown : way === 'left' ? this.s.swipeLeft && !glide :
      way === 'right' ? this.s.swipeRight && !glide : this.s.swipeUp;
  }

  // the open key's left and right cards: a character key's, while switched on
  private sides(): string[] {
    return this.opened?.sideways !== true ? [] : this.sidesOn();
  }

  // left and right, those switched on
  private sidesOn(): string[] {
    return ['left', 'right'].filter((w: string) => w === 'left' ? this.s.swipeLeft : this.s.swipeRight);
  }

  // e.g. 上滑、下滑、右滑: a character key's ways, left and right while switched on
  private waysNamed(): string {
    return ['up', 'down'].concat(this.sidesOn()).map((w: string) => WAY_NAMES[w]).join('、');
  }

  private firstNow(): string | undefined {
    const ed = this.ed;
    if (ed !== undefined && this.mode !== 'scroll') {
      return ed.first < 0 ? undefined : ed.items[ed.first].text;
    }
    const k = this.picked;
    return k === undefined || k.hint.length === 0 ? undefined : k.hint;
  }

  // the long press's key is on its board: a layout's own `when=` may hide it
  private overKey(): boolean {
    return this.door !== undefined && this.theme !== undefined && this.pressBoard() !== undefined && this.pressKey() !== undefined;
  }

  // the long press as it pops up over the key
  @Builder
  menuItems() {
    if (this.door !== undefined && this.theme !== undefined && this.pressBoard() !== undefined && this.pressKey() !== undefined) {
      MenuStage({
        door: this.door, theme: this.theme, board: this.pressBoard()!, cap: this.pressKey()!, icons: this.icons, editor: this.edNow(),
        dark: this.dark, ground: this.theme.colors()['background'] ?? 0,
        onChanged: () => {
          this.refused = false;
          this.edited();
        },
        onRefused: () => this.refused = true
      })
    }
  }

  private pressBoard(): CapBoard | undefined {
    return this.picked === undefined ? undefined : this.boardOf(this.tabNow(), this.picked);
  }

  private pressKey(): KeyNode | undefined {
    return this.picked === undefined ? undefined : this.nodeOf(this.tabNow(), this.picked);
  }

  @Builder
  scrollItems() {
    Flex({ wrap: FlexWrap.Wrap }) {
      ForEach(this.edNow().items, (item: SwipeItem, i: number) => {
        Stack() {
          Text(item.command.length > 0 ? commandName(item.command) : item.text).fontSize(item.command.length > 0 ? 12 : 18)
            .maxLines(1)
          if (item.mark.length > 0) {
            Text(item.mark === 'v' ? '变量' : item.mark === 'k' ? '按键' : '原样').fontSize(9).fontColor(BLUE).position({ right: 2, top: 1 })
          }
        }
        .constraintSize({ minWidth: 44 })
        .height(KEY_HEIGHT)
        .padding({ left: 4, right: 4 })
        .margin({ right: 6, bottom: 6 })
        .borderRadius(6)
        .borderWidth(1)
        .borderColor(LINE)
        .backgroundColor(i === this.edNow().selected ? PICKED : CARD_FILL)
        .onClick(() => {
          this.door?.editorTap(i);
          this.edited();
        })
        // held, it is carried to the item it is let go on (左移 and 右移 stay for a screen reader)
        .onDragStart(() => {
          this.dragFrom = i;
          const info: DragItemInfo = { extraInfo: `${i}` };
          return info;
        })
        .onDrop(() => {
          if (this.dragFrom >= 0 && this.dragFrom !== i) {
            this.door?.editorDrop(this.dragFrom, i);
            this.edited();
          }
          this.dragFrom = -1;
        })
        .onDragEnd(() => this.dragFrom = -1)
        .id(`swipes-item-${i}`)
      }, (item: SwipeItem, i: number) => `${i}|${item.text}|${item.command}|${item.mark}|${i === this.edNow().selected}`)
    }
  }

  // the long press's items, or a scroll list's: a tap selects, the buttons act on it
  @Builder
  items(scroll: boolean) {
    if (scroll || !this.overKey()) {
      this.scrollItems()
    } else {
      this.menuItems()
    }
    if (this.edNow().items.length === 0) {
      this.small(scroll ? '至少留一项' : '长按这个键不弹出字符。')
    }
    if (scroll || !this.overKey()) {
      Text(this.edNow().selected < 0 ? '点一个字符选中它，再调整' : ' ').fontSize(12).fontColor(GREY)
    } else {
      // the longest words hold its height, so nothing under it moves
      Stack({ alignContent: Alignment.TopStart }) {
        Text('选中了「国国国国国国…」。按住它拖到别的字上，两个字换位置').fontSize(12).visibility(Visibility.Hidden).accessibilityLevel('no')
        Text(menuLine(this.edNow(), this.refused)).fontSize(12).fontColor(GREY).id('swipes-menu-line')
      }
    }
    Flex({ wrap: FlexWrap.Wrap }) {
      if (!scroll) {
        this.button('设为首选', 'swipes-make-first', () => this.edNow().canMakeFirst, () => {
          this.door?.editorMakeFirst();
          this.edited();
        })
      }
      this.button('左移', 'swipes-left', () => this.edNow().canLeft, () => {
        this.stepped('left');
      })
      this.button('右移', 'swipes-right', () => this.edNow().canRight, () => {
        this.stepped('right');
      })
      // a screen reader has no drag: the symbols' rows are changed by these
      if (!scroll && this.reads) {
        this.button('上移', 'swipes-up', () => this.canStep('up'), () => {
          this.stepped('up');
        })
        this.button('下移', 'swipes-down', () => this.canStep('down'), () => {
          this.stepped('down');
        })
      }
      this.button('删除', 'swipes-delete', () => this.edNow().canDelete, () => {
        this.door?.editorDelete();
        this.edited();
      })
      if (!scroll) {
        this.button('使用变量', 'swipes-mark-v', () => this.edNow().canVariables, () => {
          this.door?.editorToggle('v');
          this.edited();
        })
      }
      if (!scroll && (this.presses() || this.edNow().items.some((i: SwipeItem) => i.mark === 'k'))) {
        this.button('按键', 'swipes-mark-k', () => this.edNow().canPress, () => {
          this.door?.editorToggle('k');
          this.edited();
        })
      }
      if (!scroll || this.edNow().canAsIs || this.keepsAsIs()) {
        this.button('不转中文标点', 'swipes-mark-r', () => this.edNow().canAsIs, () => {
          this.door?.editorToggle('r');
          this.edited();
        })
      }
      if (scroll) {
        this.button('加命令…', 'swipes-add-command', () => true, () => this.mode = 'command-scroll')
      }
    }
    Divider().color(LINE).margin({ top: 4, bottom: 4 })
    Row({ space: 8 }) {
      TextInput({ text: this.field, placeholder: this.addMark === 'v' ? '整段算一项，比如 $month月$day日' : this.largeText() ? '添加字符' : '添加字符，空格分隔' })
        .layoutWeight(1)
        .onChange((s: string) => {
          this.field = s;
          this.fieldError = '';
        })
        .onSubmit(() => {
          this.addTyped();
        })
        .id('swipes-add-field')
      Text('添加').fontSize(15).fontColor(BLUE).padding(8).onClick(() => {
        this.addTyped();
      }).id('swipes-add')
    }
    .width('100%')
    if (this.fieldError.length > 0) {
      Text(this.fieldError).fontSize(13).fontColor(RED).margin({ top: 4 })
    }
    if (!scroll && this.addMark === 'v' && this.field.trim().length > 0) {
      this.variablesHelp(() => this.field, true, 'swipes-add-variables-now')
    }
    Row({ space: 16 }) {
      if (!scroll) {
        Row({ space: 4 }) {
          Checkbox({ name: 'add-variables' }).select(this.addMark === 'v')
            .onChange((on: boolean) => this.addMark = on ? 'v' : (this.addMark === 'v' ? '' : this.addMark))
          Text('使用变量').fontSize(14)
        }
      }
      if (!scroll || this.keepsAsIs()) {
        Row({ space: 4 }) {
          Checkbox({ name: 'add-as-is' }).select(this.addMark === 'r')
            .onChange((on: boolean) => this.addMark = on ? 'r' : (this.addMark === 'r' ? '' : this.addMark))
          Text('不转中文标点').fontSize(14)
        }
      }
      if (!scroll && this.presses()) {
        Row({ space: 4 }) {
          Checkbox({ name: 'add-press' }).select(this.addMark === 'k')
            .onChange((on: boolean) => this.addMark = on ? 'k' : (this.addMark === 'k' ? '' : this.addMark))
          Text('按键').fontSize(14)
        }
      }
    }
    if (this.addMark === 'r') {
      this.small('只对有中文写法的英文标点有效')
    }
    if (this.addMark === 'k') {
      this.small("只对一个小写字母或 ; ' * / 有效：等于点这个键，接着打字")
    }
  }

  // 按键 is offered on the key open
  private presses(): boolean {
    return pressOffered(this.picked?.slotKey ?? '', this.tab()?.letters === true).length > 0;
  }

  private edNow(): SwipeEditorState {
    return this.ed ?? {
      items: [], first: -1, under: -1, selected: -1, canMakeFirst: false, canLeft: false, canRight: false, canDelete: false,
      canVariables: false, canAsIs: false, canPress: false, max: 0
    };
  }

  // only the nine keys' two lists convert marks (scroll_list_store::keeps_as_is)
  private keepsAsIs(): boolean {
    return this.scrollId === 'nine' || this.scrollId === 'nine-english';
  }

  @Builder
  keyForm() {
    Column({ space: 12 }) {
      Text(this.tabNow().form === FUNCTION_FORM ? functionLabel(this.picked?.label ?? '') : this.picked?.label ?? '')
        .fontSize(22).fontWeight(FontWeight.Medium).id('swipes-key-title')
      if ((this.picked?.shared ?? '').length > 0) {
        this.small(`和「${this.sharedTitle(this.picked?.shared ?? '')}」共用：这里改了，那边的同名键也跟着变${this.ed === undefined ? '' : `\n按「${this.sharedTitle(this.tabNow().form)}」上的位置画，别的布局里可能不同。`}`)
      }
      if (this.opened !== undefined && this.opened.list.length > 0) {
        Column({ space: 4 }) {
          this.foldHead('press', () => '长按菜单', () => this.pressSummary())
          if (this.openCard === 'press' && (this.opened.list === 'newer' || this.ed === undefined)) {
            this.small('长按字符是新版本的应用设置的：原样保留，这里不能改。')
          } else if (this.openCard === 'press') {
            this.small('和键盘上弹出的一样排。手指下的那个是长按后直接松手得到的字符，也是滑动这个键输入的字符，也就是键上的小字。键自己的字母、数字也和别的字符一样能挪、删、设为首选。18 键 L 上的 : 只在微软双拼的 18 键上出现。点一个字符选中它，再用下面的按钮调整；也可以按住它拖到别的字上，两个字换位置。字母和数字在最下面一行，符号在上面。')
            if (this.opened.off) {
              this.small('这个键的长按已关。添加字符就重新打开。')
            }
            this.items(false)
          }
        }
        .alignItems(HorizontalAlign.Start)
        .width('100%')
        .padding({ left: 12, right: 12, bottom: this.openCard === 'press' ? 12 : 0 })
        .borderRadius(12)
        .borderWidth(this.fieldError.length > 0 ? 2 : 1)
        .borderColor(this.fieldError.length > 0 ? RED : LINE)
      }
      this.wayCard(this.up, 'up')
      this.wayCard(this.down, 'down')
      if (this.sides().includes('left')) {
        this.wayCard(this.left, 'left')
      }
      if (this.sides().includes('right')) {
        this.wayCard(this.right, 'right')
      }
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  private sharedTitle(form: string): string {
    return titleOf(this.tabs.find((t: SwipeTab) => t.form === form), form);
  }

  // where a card's summary and a field's words have no room for all they say
  private largeText(): boolean {
    return this.getUIContext().fp2px(1) / this.getUIContext().vp2px(1) > 1.2;
  }

  // e.g. 首选 @ · 共 12 个
  private pressSummary(): string {
    const ed = this.ed;
    if (this.listsNewer || ed === undefined) {
      return '只读';
    }
    if (ed.items.length === 0) {
      return '长按不弹出字符';
    }
    if (ed.first >= 0 && this.largeText()) {
      return `首选 ${ed.items[ed.first].text}`;
    }
    if (ed.first < 0) {
      const opens = `松手打出 ${ed.items[ed.under]?.text ?? ''}，未设首选`;
      return this.largeText() ? opens : `${opens} · 共 ${ed.items.length} 个`;
    }
    return `首选 ${ed.items[ed.first].text} · 共 ${ed.items.length} 个`;
  }

  @Builder
  scrollForm() {
    Column({ space: 12 }) {
      Text(SCROLL_NAMES.get(this.scrollId) ?? this.scrollId).fontSize(22).fontWeight(FontWeight.Medium)
      Text(`共 ${this.ed?.items.length ?? 0} 项`).fontSize(13).fontColor(GREY).id('swipes-scroll-summary')
      this.small('点一项选中；长按一项拖到别处。')
      if (this.ed !== undefined) {
        this.items(true)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  // what the keyboard does here, by its groups; one stored that it cannot (another platform's) stays shown, and says so
  private commandGroups(): SwipeCommandGroup[] {
    const groups = this.door?.commandGroups(this.mode === 'command-scroll', this.storedCommand()) ?? [];
    if (this.petGesture() < 0) {
      return groups;
    }
    const pets = petActionsOffered(this.storedCommand());
    return groups.map((g: SwipeCommandGroup): SwipeCommandGroup => {
      return { group: g.group, commands: g.commands.filter((c: string) => pets.includes(c)) };
    }).filter((g: SwipeCommandGroup) => g.commands.length > 0);
  }

  // '' while a scroll list's is added: nothing chosen before
  private chosenCommand(): string {
    return this.mode === 'command-scroll' ? '' : this.petGesture() >= 0 ? this.pet.commands[this.petGesture()] : this.wayEdit(this.mode.substring('command-'.length)).command;
  }

  private commanding(): boolean {
    return this.mode.startsWith('command-') || this.petGesture() >= 0;
  }

  @Builder
  commandTabs() {
    Column() {
      Text(this.mode === 'command-scroll' ? '加命令…' : this.petGesture() >= 0 ? PET_GESTURES[this.petGesture()] : '命令')
        .fontSize(22).fontWeight(FontWeight.Medium).padding({ left: 24, right: 24, top: 16, bottom: 4 })
      if (this.petGesture() >= 0) {
        CommandRow({ name: '不做什么', chosen: this.chosenCommand() === '', pick: () => this.pickCommand('') })
          .id('swipes-command-none')
      }
      Column() {
        CommandTabs({
          groups: this.commandGroups(), chosen: this.chosenCommand(), choice: this.mode !== 'command-scroll', ids: 'swipes',
          note: (c: string) => c !== this.storedCommand() || this.doneHere(c) ? '' :
            this.petGesture() >= 0 ? '鸿蒙上用不了，不做什么' : '鸿蒙上用不了，滑了当点按',
          pick: (c: string) => this.pickCommand(c)
        })
      }
      .width('100%')
      .layoutWeight(1)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .layoutWeight(1)
  }

  // a list opened over a form begins at its top, and the form is left where it was: they share one Scroll
  @Monitor('mode')
  private onMode(m: IMonitor): void {
    // the commands' tabs cover the form, which stays as it is under them
    const form = (mode: string): boolean => mode === 'key' || mode === 'scroll' || mode.startsWith('command-');
    const was = m.value<string>()?.before ?? 'page';
    if (was === 'page' || this.mode === 'page') {
      return;
    }
    if (form(was) && form(this.mode)) {
      if (this.commanding()) {
        // a field of the form's under the tabs would keep the keyboard up
        this.getUIContext().getFocusController().clearFocus();
      }
      return;
    }
    if (form(was)) {
      this.formAt = this.formScroller.currentOffset()?.yOffset ?? 0;
      scrollAt(this.formScroller, 0);
    } else if (form(this.mode)) {
      // once the form is laid out again
      setTimeout(() => scrollAt(this.formScroller, this.formAt), 0);
    }
  }

  // the command the way or gesture being picked for had as its dialog opened
  private storedCommand(): string | undefined {
    if (this.mode === 'command-scroll') {
      return undefined;
    }
    const g = this.petGesture();
    if (g >= 0) {
      return this.pet.commands[g].length > 0 ? this.pet.commands[g] : undefined;
    }
    const way = this.mode.substring('command-'.length);
    const o = this.opened;
    const slot = o === undefined ? undefined : way === 'up' ? o.up : way === 'down' ? o.down : way === 'left' ? o.left : o.right;
    return slot?.kind === 'command' ? slot.command : undefined;
  }

  private doneHere(command: string): boolean {
    return (this.petGesture() >= 0 ? petActionsOffered() : this.door?.swipeCommands() ?? []).includes(command);
  }

  // TextVariableHelp.choose: a variable put at the end of the field it was asked from
  @Builder
  variablesForm() {
    Column() {
      Text('插入变量').fontSize(22).fontWeight(FontWeight.Medium).margin({ bottom: 8 })
      ForEach(textVariableRows(clockOf(new Date())), (r: TextVariableRow, i: number) => {
        Row({ space: 12 }) {
          Text(`\${${r.name}}`).fontSize(15)
          Text(VARIABLE_WORDS[i] ?? '').fontSize(14).fontColor(GREY).layoutWeight(1)
          Text(r.now).fontSize(14).fontColor(GREY)
        }
        .width('100%')
        .padding({ top: 12, bottom: 12 })
        .onClick(() => this.insertVariable(r.name))
        .id(`swipes-variable-${r.name}`)
      }, (r: TextVariableRow) => r.name)
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  private insertVariable(name: string): void {
    const written = `\${${name}}`;
    const id = this.mode.substring(5);
    if (id === 'swipes-add-variables-now') {
      this.field = this.field + written;
    } else {
      const w = this.wayEdit(id.split('-')[1]);
      w.text = w.text + written;
      w.error = false;
    }
    this.mode = 'key';
  }

  // the pet card's gesture being chosen for, -1 for none
  private petGesture(): number {
    return this.mode.startsWith('pet-') ? Number(this.mode.substring(4)) : -1;
  }

  private pickCommand(command: string): void {
    const g = this.petGesture();
    if (g >= 0) {
      this.putPet(PET_ACTIONS, petActionsSet(this.s.petActions, g, command));
      this.mode = 'page';
      return;
    }
    if (this.mode === 'command-scroll') {
      if (this.door !== undefined && !this.door.editorAddCommand(command)) {
        this.fieldError = `一列最多 ${this.ed?.max ?? 0} 项，多出的没有加上。`;
      }
      this.edited();
      this.mode = 'scroll';
      return;
    }
    const w = this.wayEdit(this.mode.substring('command-'.length));
    w.command = command;
    w.kind = 'command';
    this.mode = 'key';
  }

  @Builder
  keyButtons() {
    Row({ space: 12 }) {
        if (this.opened?.canReset === true) {
          Button('恢复此键默认').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.resetKey()).id('swipes-key-reset')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.leaveEditor()).id('swipes-key-cancel')
        Button('确定').onClick(() => this.saveKey()).id('swipes-key-ok')
      }
    .width('100%')
    .padding({ left: 24, right: 24, top: 16, bottom: 4 })
  }

  @Builder
  scrollButtons() {
    Row({ space: 12 }) {
        if (this.scrollRows.find((r: SwipeScrollRow) => r.id === this.scrollId)?.set === true) {
          Button('恢复默认').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.resetScroll()).id('swipes-scroll-reset')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.leaveEditor()).id('swipes-scroll-cancel')
        // what is typed is added at OK, so it alone makes a list to keep
        Button('确定').enabled((this.ed?.items.length ?? 0) > 0 || this.field.trim().length > 0)
          .onClick(() => this.saveScroll()).id('swipes-scroll-ok')
      }
    .width('100%')
    .padding({ left: 24, right: 24, top: 16, bottom: 4 })
  }

  build() {
    Column() {
      PageBar({ title: '按键字符和快捷键', onBack: () => this.onBackPress(), scroller: this.pageScroller })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.mode === 'page') {
          this.page()
        } else {
          // OK and Cancel over what scrolls: in reach whatever the form's length and with the keyboard up
          Column() {
            // the page's measuring canvas is not in the tree while a form shows: the dialog's notes measure on this one
            Canvas(this.measureCtx).width(1).height(1)
            if (this.mode === 'key') {
              this.keyButtons()
            } else if (this.mode === 'scroll') {
              this.scrollButtons()
            }
            if (this.commanding()) {
              this.commandTabs()
            }
            Scroll(this.formScroller) {
              if (this.mode === 'scroll' || this.mode === 'command-scroll') {
                this.scrollForm()
              } else if (this.mode.startsWith('vars-')) {
                this.variablesForm()
              } else if (this.petGesture() < 0) {
                this.keyForm()
              }
            }
            .visibility(this.commanding() ? Visibility.None : Visibility.Visible)
            .width('100%')
            .layoutWeight(1)
            .align(Alignment.Top)
            .id('swipes-scroll')
          }
          .width('100%')
          .height('100%')
        }
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
