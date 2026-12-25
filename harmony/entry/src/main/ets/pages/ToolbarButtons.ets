// 工具栏按钮: Android's ToolbarButtonsFragment, the bar arranged on itself. Shut and open at this width, ⋯'s panel and the
// hidden buttons under it: a button is dragged to where it should be, or tapped for a menu that does all a drag does.
// Buttons this keyboard has not stay in the setting as they were.
import { common } from '@kit.AbilityKit';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { util } from '@kit.ArkTS';
import { fileIo } from '@kit.CoreFileKit';
import {
  barHeld, BarHeld, barMenu, BarMenu, barMenuShown, BarButton, barMoved, BarMoved, barPage, BarPage, BarPlace, barStepped, menuIcon, SceneTheme
} from 'libyoumo_ohos.so';
import {
  BAR_BUTTON, BAR_NOTES, BAR_PLACES, BAR_WORKS, barDropRefused, barMovedSaid, barName, barNames, barNoRoom, barRefusedRow, barSteppedSaid, barWantsTwo, barWordsFit
} from '../common/BarButtons';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { Settings, SettingsStore, TOOLBAR_BUTTONS, TOOLBAR_EVEN, TOOLBAR_EXPAND, Writer } from '../common/Settings';
import { BLUE, CARD_FILL, GREY, INSETS, LINE, PageBar, RED, SOFT, SwitchLine, TEXT } from '../common/Look';
import { BAR_ICON, BarIcon } from '../ime/CandidateBar';
import { css, IconData } from '../ime/scene/ScenePainter';
import { TouchGuide } from '../ime/Speech';

const MORE = 'more';
const EMPTY = '拖一个进来';
const HINT = '按住拖到想放的地方，或点一下选位置';
const EVEN = '按钮均匀排开';
const EVEN_NEEDS = '关掉「显示展开按钮」后才能用';
const BAR_WORDS = 13;
const TILE = 46;
// the held button stands this far over the finger, which would hide it
const TILE_OVER = 44;
const MENU_WIDE = 232;
const MENU_LINE = 46;
// a move this far off the bar lifts its button; in the panel it scrolls
const SLOP = 8;
const HOLD_MS = 450;
const EDGE = 48;
const SCROLL_BY = 6;
const SCROLL_MS = 16;
// turned: no headings beside the bars, and the switch scrolls with the panel
const COMPACT = 480;
const SHORT = 620;
// Android's ToolbarCells: past WIDE as many of the panel's cells to a line as fit
const CELL = 78;
const WIDE = 560;
const MOST = 12;

// 显示展开按钮 and 按钮均匀排开
class Switches {
  readonly expand: boolean;
  readonly even: boolean;

  constructor(expand: boolean, even: boolean) {
    this.expand = expand;
    this.even = even;
  }
}

// switches: as they were, undefined where they were not touched
class Before {
  readonly stored: string;
  readonly switches: Switches | undefined;

  constructor(stored: string, switches: Switches | undefined) {
    this.stored = stored;
    this.switches = switches;
  }
}

// where the finger holding a button is: 'shut' and 'open' x of the way along, 'panel', 'hidden', '' nowhere
class Over {
  readonly on: string;
  readonly x: number;

  constructor(on: string, x: number = 0) {
    this.on = on;
    this.x = x;
  }
}

// what letting go now does: place '' nowhere, moved null refused
class Drop {
  readonly place: string;
  readonly moved: BarMoved | null;

  constructor(place: string, moved: BarMoved | null) {
    this.place = place;
    this.moved = moved;
  }
}

// a slot of a bar: a button, the arrow ('fixed'), where the held one would go ('gap')
class Slot {
  readonly kind: string;
  readonly key: string;
  // the button's own row: on the open bar those at the sides are only shown
  readonly mine: boolean;

  constructor(kind: string, key: string, mine: boolean = true) {
    this.kind = kind;
    this.key = key;
    this.mine = mine;
  }
}

// a button off the bar; 'from': where the held one came from, 'to': where it would go, 'made': it made way for the held one
class Cell {
  readonly key: string;
  readonly kind: string;

  constructor(key: string, kind: string) {
    this.key = key;
    this.kind = kind;
  }
}

const NONE: BarPage = { cell: BAR_BUTTON, left: [], toolbar: [], pinned: [], overflow: [], panel: [], hidden: [] };

function keysOf(buttons: BarButton[]): string[] {
  return buttons.map((b: BarButton) => b.key);
}

@Entry
@ComponentV2
struct ToolbarButtons {
  private store: SettingsStore | undefined = undefined;
  private icons: Map<string, IconData> = new Map();
  private readonly scroller: Scroller = new Scroller();
  @Local s: Settings = new Settings();
  // as it is, or with the held button let go where it is; the last with nothing held beside it
  @Local page: BarPage = NONE;
  @Local barGround: string = 'transparent';
  @Local barInk: string = 'gray';
  private before: BarPage = NONE;
  // this screen turned: what gets a slot only there
  @Local turned: string[] = [];
  @Local menuKey: boolean = true;
  @Local wide: number = 0;
  @Local high: number = 0;
  @Local hiddenOpen: boolean = false;
  @Local said: string = HINT;
  @Local strong: boolean = false;
  @Local wrong: boolean = false;
  // why it is wrong: the opened bar needs two free slots
  @Local twoFree: boolean = false;
  @Local undos: Before[] = [];
  @Local held: string = '';
  @Local tileX: number = 0;
  @Local tileY: number = 0;
  @Local drop: Drop = new Drop('', null);
  // the tap menu's button, '' none
  @Local menuOf: string = '';
  @Local menu: BarMenu | null = null;
  @Local menuX: number = 0;
  @Local menuY: number = 0;
  private mine: string = '';
  private under: string = '';
  private underOnBar: boolean = false;
  private overNow: string = '';
  private finger: number = 0;
  private downX: number = 0;
  private downY: number = 0;
  private x: number = 0;
  private y: number = 0;
  private scrolls: number = -1;
  // the page's corner in its window
  private pageAt: number[] = [0, 0];

  aboutToAppear(): void {
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    const store = SettingsStore.of(context, Writer.APP);
    this.store = store;
    this.s = store.read();
    this.mine = this.s.toolbar;
    const text = (path: string): string =>
      util.TextDecoder.create('utf-8').decodeToString(context.resourceManager.getRawFileContentSync(`scene/${path}`));
    try {
      const raw = JSON.parse(text('youmo-engine-icons.json')) as Record<string, IconData>;
      Object.keys(raw).forEach((k: string) => this.icons.set(k, raw[k]));
      const drawn = new ThemeShelf(new SystemThemes(() => store), false).of(this.s, context.config.colorMode === 0);
      const own = drawn.dir.length > 0;
      const theme = new SceneTheme(own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) : text(`${drawn.name}.xml`), drawn.dark, {}, {},
        own ? drawn.dir : undefined);
      const look = theme.barLook();
      const colors = theme.colors();
      this.barGround = css(theme.barBase()?.color ?? colors['background'] ?? 0);
      this.barInk = css(look?.icon ?? colors['altKeyText'] ?? 0xFF808080);
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'toolbar page: %{public}s', (e as Error).message);
    }
  }

  // the keyboard may have moved a button meanwhile
  onPageShow(): void {
    TouchGuide.look();
    this.fresh();
    this.lay();
  }

  onPageHide(): void {
    this.letGo();
  }

  aboutToDisappear(): void {
    this.letGo();
  }

  onBackPress(): boolean {
    return this.closeMenu();
  }

  private closeMenu(): boolean {
    const open = this.menuOf.length > 0;
    this.menuOf = '';
    return open;
  }

  // the setting as it is now; another value is the keyboard's (a split screen), and an undo here would put that back too
  private fresh(): void {
    this.s = this.store?.read() ?? this.s;
    if (this.s.toolbar !== this.mine) {
      this.mine = this.s.toolbar;
      this.undos = [];
      this.closeMenu();
      this.idle();
    }
  }

  private row(): number {
    return Math.round(this.wide);
  }

  private pageOf(stored: string, row: number = this.row()): BarPage {
    return barPage(stored, BAR_WORKS, row, BAR_BUTTON, this.menuKey);
  }

  private lay(): void {
    if (this.wide <= 0) {
      return;
    }
    this.menuKey = barMenuShown(this.s.toolbarExpand, TouchGuide.on());
    this.before = this.pageOf(this.mine);
    this.page = this.held.length > 0 && this.drop.moved !== null ? this.pageOf(this.drop.moved.stored) : this.before;
    try {
      const d = display.getDefaultDisplaySync();
      this.turned = keysOf(this.pageOf(this.mine, Math.round(this.getUIContext().px2vp(Math.max(d.width, d.height)))).toolbar);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'toolbar page: %{public}s', (e as Error).message);
    }
  }

  private idle(): void {
    this.said = HINT;
    this.strong = false;
    this.wrong = false;
  }

  private say(words: string, wrong: boolean = false): void {
    this.said = words;
    this.strong = !wrong;
    this.wrong = wrong;
    TouchGuide.announce(words);
  }

  private switches(): Switches {
    return new Switches(this.s.toolbarExpand, this.s.toolbarEven);
  }

  // counts only with no arrow on the bar
  private evenly(): boolean {
    return this.s.toolbarEven && !this.menuKey;
  }

  private write(key: string, value: string | boolean): void {
    this.store?.put(key, value).catch((e: Error) => {
      hilog.error(0x5970, 'youmo', 'toolbar: %{public}s', e.message);
      this.say(`没能保存：${e.message}`, true);
    });
  }

  private written(): void {
    this.s = this.store?.read() ?? this.s;
    this.lay();
  }

  private put(stored: string, switches: Switches | undefined): void {
    this.mine = stored;
    this.write(TOOLBAR_BUTTONS, stored);
    if (switches !== undefined) {
      this.write(TOOLBAR_EXPAND, switches.expand);
      this.write(TOOLBAR_EVEN, switches.even);
    }
    this.written();
  }

  private turn(key: string, on: boolean): void {
    this.fresh();
    if (this.s.appOk) {
      this.write(key, on);
      this.written();
    }
  }

  private save(stored: string, switches?: Switches): void {
    const was = this.switches();
    // settings not read are not written over
    if (!this.s.appOk || stored === this.mine && (switches === undefined || switches.expand === was.expand && switches.even === was.even)) {
      return;
    }
    this.undos = this.undos.concat([new Before(this.mine, switches === undefined ? undefined : was)]);
    this.put(stored, switches);
  }

  private undo(): void {
    this.fresh();
    const last = this.undos[this.undos.length - 1];
    if (last === undefined || !this.s.appOk) {
      return;
    }
    this.undos = this.undos.slice(0, -1);
    this.put(last.stored, last.switches);
    this.say('已撤销');
  }

  private reset(): void {
    this.fresh();
    if (!this.s.appOk) {
      return;
    }
    this.save('', new Switches(true, false));
    this.say('已恢复默认');
  }

  // the tap menu

  private tapped(key: string): void {
    this.fresh();
    this.menu = barMenu(this.mine, BAR_WORKS, key, this.row(), BAR_BUTTON, this.menuKey, 0);
    if (this.menu === null || !this.s.appOk) {
      return;
    }
    this.menuOf = key;
    this.placeMenu();
  }

  // under the button where there is room, else over it, else where all of it is on the screen
  private placeMenu(): void {
    const at = this.boxOf(`toolbar-${this.menuOf}`);
    const m = this.menu;
    if (at === undefined || m === null) {
      return;
    }
    const font = this.getUIContext().fp2px(1) / this.getUIContext().vp2px(1);
    const lines = (m.places.length + 1 + (this.onBar(m) ? 1 : 0)) * MENU_LINE * Math.max(1, font) + 24;
    const under = at[1] + at[3] + 8;
    const over = at[1] - 8 - lines;
    this.menuX = Math.max(12, Math.min(this.wide - MENU_WIDE - 12, at[0] + at[2] / 2 - MENU_WIDE / 2));
    this.menuY = under + lines + 12 <= this.high ? under : over >= 12 ? over : Math.max(0, this.high - lines - 12);
  }

  private onBar(m: BarMenu): boolean {
    return m.here === 'left' || m.here === 'right' || m.here === 'toolbar';
  }

  private chosen(place: string): void {
    const key = this.menuOf;
    this.closeMenu();
    const moved = barMoved(this.mine, BAR_WORKS, key, place, undefined, this.row(), BAR_BUTTON, this.menuKey, 0);
    if (moved === null) {
      this.say(barDropRefused(false), true);
      return;
    }
    this.save(moved.stored);
    this.say(barMovedSaid(key, place, moved.displaced, true));
  }

  // the menu stays: a button goes several steps
  private stepped(right: boolean): void {
    const key = this.menuOf;
    const moved = barStepped(this.mine, BAR_WORKS, key, right, this.row(), BAR_BUTTON, this.menuKey);
    if (moved === null) {
      return;
    }
    this.save(moved.stored);
    this.say(barSteppedSaid(key, right, moved.displaced));
    this.menu = barMenu(this.mine, BAR_WORKS, key, this.row(), BAR_BUTTON, this.menuKey, 0);
  }

  // the finger: followed on the page itself, for the button under it is laid anew as it moves

  // x, y, width, height in vp of the page's own
  private boxOf(id: string): number[] | undefined {
    try {
      const ui = this.getUIContext();
      const at = ui.getComponentUtils().getRectangleById(id);
      const mine = ui.getComponentUtils().getRectangleById('toolbar-page');
      return [ui.px2vp(at.windowOffset.x - mine.windowOffset.x), ui.px2vp(at.windowOffset.y - mine.windowOffset.y),
        ui.px2vp(at.size.width), ui.px2vp(at.size.height)];
    } catch (e) {
      // not laid out: getRectangleById throws for what is gone
      return undefined;
    }
  }

  // the finger that came first is followed; others come and go beside it
  private touched(e: TouchEvent): void {
    if (e.type === TouchType.Down && e.touches.length === 1) {
      this.finger = e.touches[0].id;
    }
    const changed = e.changedTouches.some((c: TouchObject) => c.id === this.finger);
    const t = e.touches.find((c: TouchObject) => c.id === this.finger) ?? e.changedTouches.find((c: TouchObject) => c.id === this.finger);
    if (e.type === TouchType.Cancel) {
      this.end(false);
      return;
    }
    if (t === undefined || !changed) {
      return;
    }
    this.x = t.windowX - this.pageAt[0];
    this.y = t.windowY - this.pageAt[1];
    if (e.type === TouchType.Down) {
      this.downX = this.x;
      this.downY = this.y;
    } else if (e.type === TouchType.Move) {
      if (this.held.length > 0) {
        this.follow();
      } else if (this.under.length > 0 && Math.max(Math.abs(this.x - this.downX), Math.abs(this.y - this.downY)) > SLOP) {
        if (this.underOnBar) {
          this.lift();
        } else {
          this.under = '';
        }
      }
    } else if (e.type === TouchType.Up) {
      this.end(true);
    }
  }

  private lift(): void {
    if (this.under.length === 0 || this.held.length > 0 || !this.s.appOk) {
      return;
    }
    this.fresh();
    this.held = this.under;
    this.overNow = 'none yet';
    this.follow();
    this.scrolls = setInterval(() => this.scrollAtEdge(), SCROLL_MS);
  }

  private follow(): void {
    this.tileX = Math.max(0, Math.min(this.wide - TILE, this.x - TILE / 2));
    this.tileY = Math.max(0, this.y - TILE_OVER - TILE / 2);
    this.would(this.over());
  }

  // a bar takes its heading and the line under it too: the finger hides less of it from there
  private over(): Over {
    const list = this.boxOf('toolbar-scroll');
    const open = this.boxOf('toolbar-open');
    const line = this.boxOf('toolbar-line');
    const hidden = this.boxOf('toolbar-hidden');
    if (list === undefined || open === undefined || line === undefined || hidden === undefined) {
      return new Over('');
    }
    const along = this.wide > 0 ? this.x / this.wide : 0;
    const top = this.boxOf('toolbar-shut')?.[1] ?? 0;
    const headingHigh = this.compact() ? 0 : top - (this.boxOf('toolbar-heading-shut')?.[1] ?? top);
    if (this.y < top - headingHigh || this.y >= list[1] + list[3]) {
      return new Over('');
    }
    if (this.y < open[1] - headingHigh) {
      return new Over('shut', along);
    }
    if (this.y < line[1] + line[3]) {
      return new Over('open', along);
    }
    return new Over(this.y < Math.max(hidden[1], list[1]) ? 'panel' : 'hidden');
  }

  private would(over: Over): void {
    const key = this.held;
    const row = this.row();
    let to: BarHeld | null = null;
    if (over.on === 'shut' || over.on === 'open') {
      to = barHeld(this.mine, BAR_WORKS, key, over.on === 'open', this.evenly(), over.x, row, BAR_BUTTON, this.menuKey);
    } else if (over.on === 'panel' && key !== MORE && !keysOf(this.before.panel).includes(key) ||
      over.on === 'hidden' && !keysOf(this.before.hidden).includes(key)) {
      to = { place: over.on, at: -1 };
    }
    // the same place again, the finger a little further: the page is laid out as it would be already
    const id = to === null ? 'none' : `${to.place}:${to.at}`;
    if (id === this.overNow) {
      return;
    }
    this.overNow = id;
    // let go in the panel it came out of, or ⋯ in its own, it was not moved
    if (to === null) {
      this.drop = new Drop('', null);
      this.said = '松手放回原处';
    } else {
      const moved = barMoved(this.mine, BAR_WORKS, key, to.place, to.at < 0 ? undefined : to.at, row, BAR_BUTTON, this.menuKey, 0);
      this.drop = new Drop(to.place, moved);
      this.twoFree = moved === null && this.wantsTwo(key, to.place, row);
      this.said = moved === null ? barDropRefused(this.twoFree) : to.place === 'panel' ? '松手放回面板' :
        to.place === 'hidden' ? '松手就藏起来，只在这一页看得到' :
          moved.displaced.length === 0 ? '放在这里' : `放在这里，${barNames(moved.displaced)}会挪到面板`;
    }
    this.wrong = to !== null && this.drop.moved === null;
    this.strong = !this.wrong;
    this.page = this.drop.moved === null ? this.before : this.pageOf(this.drop.moved.stored);
  }

  private wantsTwo(key: string, place: string, row: number): boolean {
    const menu = barMenu(this.mine, BAR_WORKS, key, row, BAR_BUTTON, this.menuKey, 0);
    return menu !== null && barWantsTwo(menu.places, place);
  }

  private scrollAtEdge(): void {
    const list = this.boxOf('toolbar-scroll');
    if (this.held.length === 0 || list === undefined) {
      return;
    }
    const bottom = list[1] + list[3];
    const by = this.y > bottom - EDGE && this.y < bottom ? SCROLL_BY : this.y > list[1] && this.y < list[1] + EDGE ? -SCROLL_BY : 0;
    if (by !== 0) {
      this.scroller.scrollBy(0, by);
      this.follow();
    }
  }

  private end(dropped: boolean): void {
    const key = this.held;
    const drop = this.drop;
    this.letGo();
    if (key.length === 0) {
      return;
    }
    if (!dropped || drop.moved === null || drop.moved.stored === this.mine) {
      this.idle();
      return;
    }
    this.save(drop.moved.stored);
    this.say(barMovedSaid(key, drop.place, drop.moved.displaced, true));
  }

  // the button stays where it was
  private letGo(): void {
    this.under = '';
    if (this.scrolls >= 0) {
      clearInterval(this.scrolls);
      this.scrolls = -1;
    }
    if (this.held.length > 0) {
      this.held = '';
      this.drop = new Drop('', null);
      this.page = this.before;
      this.idle();
    }
  }

  // what is drawn

  private compact(): boolean {
    return this.high > 0 && this.high < COMPACT && this.wide > this.high;
  }

  private large(): number {
    return Math.max(1, this.getUIContext().fp2px(1) / this.getUIContext().vp2px(1));
  }

  private cellWide(): string {
    const large = this.large();
    if (this.wide >= WIDE) {
      const fit = Math.max(2, Math.min(MOST, Math.floor(this.wide / (CELL * large))));
      // never over the whole line, which would wrap its last
      return `${Math.floor(1000 / fit) / 10}%`;
    }
    return large >= 1.75 ? '50%' : large >= 1.3 ? '33.3%' : '25%';
  }

  // little height left for the panel: the switch scrolls with it
  private short(): boolean {
    return this.high > 0 && this.high / this.large() < SHORT;
  }

  private icon(key: string): IconData | undefined {
    const all = [this.before.left, this.before.toolbar, this.before.pinned, this.before.panel, this.before.hidden];
    for (const some of all) {
      const b = some.find((b: BarButton) => b.key === key);
      if (b !== undefined) {
        return this.icons.get(b.icon);
      }
    }
    return undefined;
  }

  private slots(buttons: BarButton[], mine: boolean): Slot[] {
    return buttons.map((b: BarButton) => b.key === this.held && mine ? new Slot('gap', b.key) :
      new Slot('button', b.key, mine)).filter((s: Slot) => !(s.kind === 'button' && s.key === this.held));
  }

  private start(open: boolean): Slot[] {
    const toolbar = this.page.toolbar;
    // ⋯ alone there is in the arrow's place; nothing there, nothing to open
    const alone = this.menuKey && toolbar.length === 1 && toolbar[0].key === MORE;
    const arrow = alone ? this.slots(toolbar, !open) : this.menuKey && toolbar.length > 0 ? [new Slot('fixed', 'menu')] : [];
    const middle = open && !alone ? this.slots(toolbar, true) : [];
    return arrow.concat(this.slots(this.page.left, !open), middle);
  }

  // words over 1 / parts of what is free on a bar
  private wordsFit(words: string, open: boolean, parts: number = 1): boolean {
    const free = this.wide - (this.start(open).length + this.page.pinned.length) * this.page.cell;
    const ui = this.getUIContext();
    return barWordsFit(ui.px2vp(ui.getMeasureUtils().measureText({ textContent: words, fontSize: BAR_WORDS })), free / parts);
  }

  private cells(now: BarButton[], was: BarButton[], place: string): Cell[] {
    const out = now.map((b: BarButton) => new Cell(b.key,
      b.key === this.held ? (this.drop.place === place ? 'to' : 'from') : this.drop.moved?.displaced.includes(b.key) && this.held.length > 0 ? 'made' : ''));
    if (this.held.length > 0 && !keysOf(now).includes(this.held) && keysOf(was).includes(this.held)) {
      const came = keysOf(now).filter((k: string) => !keysOf(was).includes(k)).length;
      out.splice(Math.min(out.length, keysOf(was).indexOf(this.held) + came), 0, new Cell(this.held, 'from'));
    }
    return out;
  }

  // 「剪贴板，展开后显示，第 4 个，共 4 个」
  private placeSaid(key: string): string {
    const p = this.page;
    const places: Map<string, BarButton[]> = new Map([
      ['左边', p.left], ['右边', p.pinned], ['展开后显示', p.toolbar],
      ['在面板里', p.panel], ['已隐藏', p.hidden]
    ]);
    let said = barName(key);
    places.forEach((all: BarButton[], place: string) => {
      const at = keysOf(all).indexOf(key);
      if (at >= 0) {
        said = `${barName(key)}，${place}，第 ${at + 1} 个，共 ${all.length} 个`;
      }
    });
    return said;
  }

  private opensBy(): string {
    const toolbar = this.page.toolbar;
    if (toolbar.length === 0 || this.menuKey && toolbar.length === 1 && toolbar[0].key === MORE) {
      return '现在没有能展开的';
    }
    return this.menuKey ? '点最左边的箭头才出来' : '在栏上横滑才出来';
  }

  // no note: the opened row's, asked here, since what a builder is given is not drawn again as it changes
  @Builder
  heading(title: string, note: string, id: string) {
    Text() {
      Span(title).fontWeight(FontWeight.Bold).fontColor(TEXT)
      Span(`  ${note || this.opensBy()}`).fontSize(13).fontColor(GREY)
    }
    .fontSize(15)
    .width('100%')
    .padding({ left: 16, right: 16, top: 10, bottom: 8 })
    .id(id)
  }

  @Builder
  slot(s: Slot, open: boolean) {
    if (s.kind === 'gap') {
      Row().width(this.page.cell).height('90%').borderRadius(10)
        .border({ width: 2, color: BLUE, style: BorderStyle.Dashed, radius: 10 }).backgroundColor(SOFT)
    } else {
      Stack() {
        BarIcon({ icon: this.icons.get(s.key === 'menu' ? menuIcon(false) : '') ?? this.icon(s.key), color: this.barInk, side: BAR_ICON })
      }
      .width(this.page.cell)
      .height('100%')
      .opacity(s.kind === 'fixed' || !s.mine ? 0.45 : 1)
      .accessibilityGroup(true)
      .accessibilityLevel(s.mine ? 'yes' : 'no')
      .accessibilityText(s.kind === 'fixed' ? '展开工具栏，固定在这里' : this.placeSaid(s.key))
      .accessibilityDescription(s.kind === 'fixed' ? '' : '选位置')
      .onTouch((e: TouchEvent) => {
        if (e.type === TouchType.Down && e.touches.length === 1 && s.kind === 'button' && s.mine) {
          this.under = s.key;
          this.underOnBar = true;
        }
      })
      .onClick(() => {
        if (s.kind === 'fixed') {
          this.say('固定在这里');
        } else if (s.mine) {
          this.tapped(s.key);
        }
      })
      .id(s.kind === 'fixed' || !s.mine ? `toolbar-${open ? 'open' : 'shut'}-${s.key}` : `toolbar-${s.key}`)
    }
  }

  // the closed bar's buttons evenly over it, in one order
  private spreads(): boolean {
    return this.evenly() && this.page.left.length + this.page.pinned.length > 0;
  }

  @Builder
  zone(words: string, parts: number, wrong: boolean = false) {
    Text(this.wordsFit(words, false, parts) ? words : '').fontSize(BAR_WORDS).maxLines(1).textAlign(TextAlign.Center).fontColor(wrong ? RED : BLUE).layoutWeight(1).height('90%')
      .border({ width: 1, color: wrong ? RED : BLUE, style: BorderStyle.Dashed, radius: 10 })
  }

  @Builder
  bar(open: boolean) {
    Row() {
      ForEach(this.start(open), (s: Slot) => this.slot(s, open), (s: Slot) => `${s.kind}:${s.key}:${s.mine}:${this.page.cell}`)
      if (!open && this.spreads()) {
        // the row's own spacing
      } else if (this.held.length > 0 && this.wrong && barRefusedRow(this.drop.place, open)) {
        this.zone(barNoRoom(this.twoFree), 1, true)
      } else if (!open && this.held.length > 0) {
        this.zone('放左边', 2)
        this.zone('放右边', 2)
      } else if (open && this.start(true).filter((s: Slot) => s.key !== 'menu' && s.key !== MORE && s.mine).length === 0) {
        if (this.wordsFit(EMPTY, true)) {
          Text(EMPTY).fontSize(BAR_WORDS).maxLines(1).fontColor(this.barInk).textAlign(TextAlign.Center).layoutWeight(1).id('toolbar-empty')
          // the arrow needs a slot of its own
        } else if (this.start(true).length + this.page.pinned.length + (this.menuKey ? 1 : 0) < Math.round(this.wide / this.page.cell)) {
          Text('+').fontSize('20vp').fontColor(this.barInk).textAlign(TextAlign.Center).width(this.page.cell).height('90%')
            .border({ width: 1, color: this.barInk, style: BorderStyle.Dashed, radius: 10 })
            .accessibilityText(EMPTY).id('toolbar-empty')
          Blank()
        } else {
          Blank()
        }
      } else if (this.compact()) {
        Text(open ? '展开后' : '平时').fontSize(BAR_WORDS).fontColor(this.barInk).textAlign(TextAlign.Center).maxLines(1).layoutWeight(1)
      } else {
        Blank()
      }
      ForEach(this.slots(this.page.pinned, !open), (s: Slot) => this.slot(s, open), (s: Slot) => `${s.kind}:${s.key}:${s.mine}:${this.page.cell}`)
    }
    .justifyContent(open || !this.spreads() ? FlexAlign.Start : this.page.left.length + this.page.pinned.length > 1 ? FlexAlign.SpaceBetween :
      this.page.left.length > 0 ? FlexAlign.Start : FlexAlign.End)
    .width('100%')
    .height(BAR_BUTTON + 4)
    .backgroundColor(this.barGround)
    // evenly spaced it has no free part to say it in
    .outline({ width: !open && this.spreads() && this.held.length > 0 && this.wrong && barRefusedRow(this.drop.place, open) ? 2 : 0, color: RED, style: OutlineStyle.DASHED, radius: 10 })
    .id(open ? 'toolbar-open' : 'toolbar-shut')
  }

  // [page] and [menu] are read in the builders: one is not drawn again for what it was given by value
  @Builder
  grid(panel: boolean) {
    Flex({ wrap: FlexWrap.Wrap }) {
      ForEach(panel ? this.cells(this.page.panel, this.before.panel, 'panel') : this.cells(this.page.hidden, this.before.hidden, 'hidden'), (c: Cell) => {
        Column({ space: 6 }) {
          Stack() {
            BarIcon({ icon: this.icon(c.key), color: this.s.appOk ? this.ink() : '', side: BAR_ICON })
          }
          .width(BAR_BUTTON)
          .height(BAR_BUTTON)
          .borderRadius(BAR_BUTTON / 2)
          .backgroundColor(c.kind === 'from' ? Color.Transparent : SOFT)
          .border({
            width: c.kind.length > 0 ? 2 : 0, color: c.kind === 'from' ? GREY : BLUE, radius: BAR_BUTTON / 2,
            style: c.kind === 'made' ? BorderStyle.Solid : BorderStyle.Dashed
          })
          .opacity(c.kind === 'from' || c.kind === 'to' ? 0.4 : 1)
          Text(barName(c.key)).fontSize(12).fontColor(TEXT).textAlign(TextAlign.Center).maxLines(2).textOverflow({ overflow: TextOverflow.Ellipsis })
          if (this.held.length === 0 && this.turned.includes(c.key) && (c.key === MORE || panel && keysOf(this.page.overflow).includes(c.key))) {
            Text('横屏在栏上').fontSize(10).fontColor(BLUE)
          }
        }
        .width(this.cellWide())
        .padding({ top: 10, bottom: 10, left: 4, right: 4 })
        .accessibilityGroup(true)
        .accessibilityText(this.placeSaid(c.key))
        .accessibilityDescription('选位置')
        .onTouch((e: TouchEvent) => {
          if (e.type === TouchType.Down && e.touches.length === 1) {
            this.under = c.key;
            this.underOnBar = false;
          }
        })
        .onClick(() => this.tapped(c.key))
        .id(`toolbar-${c.key}`)
      }, (c: Cell) => `${c.key}:${c.kind}:${this.page.overflow.length}`)
    }
    .width('100%')
    .padding({ left: 8, right: 8 })
  }

  private ink(): string {
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    return context.config.colorMode === 0 ? '#E6FFFFFF' : '#E6000000';
  }

  @Builder
  expandRow() {
    Column() {
      SwitchLine({
        title: '显示展开按钮', summary: '关掉后，在栏上横滑来展开', on: this.s.toolbarExpand,
        offered: this.s.appOk, name: 'toolbar-expand-button', put: (on: boolean) => this.turn(TOOLBAR_EXPAND, on)
      })
      SwitchLine({
        title: EVEN, summary: this.s.toolbarExpand ? EVEN_NEEDS : '平时栏上的按钮排满一行，间隔一样宽', on: this.s.toolbarEven,
        offered: this.s.appOk && !this.s.toolbarExpand, name: 'toolbar-even-spacing',
        put: (on: boolean) => this.turn(TOOLBAR_EVEN, on)
      })
    }
    .width('100%')
    .padding({ left: 16, right: 16, top: 2, bottom: 2 })
    .id('toolbar-footer')
  }

  @Builder
  placeMenuCard() {
    Scroll() {
      Column() {
        Row({ space: 16 }) {
          BarIcon({ icon: this.icon(this.menuOf), color: this.ink(), side: BAR_ICON })
          Column() {
            Text(barName(this.menuOf)).fontSize(15).fontWeight(FontWeight.Bold).fontColor(TEXT).id('toolbar-menu-title')
            if (BAR_NOTES.has(this.menuOf)) {
              Text(BAR_NOTES.get(this.menuOf)).fontSize(12).fontColor(GREY)
            }
          }.alignItems(HorizontalAlign.Start).layoutWeight(1)
        }.width('100%').constraintSize({ minHeight: MENU_LINE }).padding({ left: 16, right: 16, top: 8, bottom: 8 })
        if (this.menu !== null && this.onBar(this.menu)) {
          Row({ space: 8 }) {
            Button('← 往左挪').layoutWeight(1).height(40).fontSize(14).buttonStyle(ButtonStyleMode.NORMAL).enabled(this.menu?.toLeft === true)
              .accessibilityText('往左挪').onClick(() => this.stepped(false)).id('toolbar-step-left')
            Button('往右挪 →').layoutWeight(1).height(40).fontSize(14).buttonStyle(ButtonStyleMode.NORMAL).enabled(this.menu?.toRight === true)
              .accessibilityText('往右挪').onClick(() => this.stepped(true)).id('toolbar-step-right')
          }.width('100%').padding({ left: 12, right: 12, bottom: 8 })
        }
        Divider().color(LINE)
        ForEach(this.menu?.places ?? [], (p: BarPlace) => {
          Row({ space: 16 }) {
            Text('✓').fontSize(16).fontColor(BLUE).width(22).textAlign(TextAlign.Center).opacity(p.place === this.menu?.here ? 1 : 0).accessibilityLevel('no')
            Text(BAR_PLACES.get(p.place) ?? p.place).fontSize(15).fontColor(p.place === this.menu?.here ? BLUE : TEXT).layoutWeight(1)
            Text(!p.fits ? barNoRoom(p.twoFree) : p.place === 'left' || p.place === 'right' ? '一直显示' : '').fontSize(12).fontColor(GREY)
          }
          .width('100%')
          .constraintSize({ minHeight: MENU_LINE })
          .padding({ left: 16, right: 16 })
          .opacity(p.fits ? 1 : 0.4)
          .enabled(p.fits)
          .accessibilityGroup(true)
          .accessibilitySelected(p.place === this.menu?.here)
          .onClick(() => {
            if (p.place === this.menu?.here) {
              this.closeMenu();
            } else {
              this.chosen(p.place);
            }
          })
          .id(`toolbar-to-${p.place}`)
        }, (p: BarPlace) => `${p.place}:${p.fits}:${p.place === this.menu?.here}`)
      }
    }
    .width(MENU_WIDE)
    .constraintSize({ maxHeight: '100%' })
    .borderRadius(12)
    .backgroundColor(CARD_FILL)
    .shadow(ShadowStyle.OUTER_DEFAULT_LG)
    .position({ x: this.menuX, y: this.menuY })
    .id('toolbar-menu')
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        PageBar({
          title: '工具栏按钮', onBack: () => this.closeMenu(), scroller: this.scroller, end: () => {
            this.resetButton()
          }
        })
        if (!this.s.appOk) {
          Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED).padding({ left: 16, right: 16 })
        }
        if (!this.compact()) {
          this.heading('平时', '一直在栏上', 'toolbar-heading-shut')
        }
        this.bar(false)
        if (this.compact()) {
          Blank().height(4)
        } else {
          this.heading('展开后', '', 'toolbar-heading-open')
        }
        this.bar(true)
        Row() {
          Text(this.said).fontSize(14).fontWeight(this.strong || this.wrong ? FontWeight.Bold : FontWeight.Normal)
            .fontColor(this.wrong ? RED : this.strong ? BLUE : GREY).layoutWeight(1).id('toolbar-said')
          if (this.undos.length > 0 && this.held.length === 0) {
            Button('撤销').height(32).fontSize(14).buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => this.undo()).id('toolbar-undo')
          }
        }
        .width('100%')
        .constraintSize({ minHeight: this.compact() ? 36 : 48 })
        .padding({ left: 16, right: 8 })
        .id('toolbar-line')
        Divider().color(LINE)
        Scroll(this.scroller) {
          Column() {
            this.heading('⋯ 面板', '不在栏上的都在这里', 'toolbar-heading-panel')
            this.grid(true)
            Divider().color(LINE)
            Row() {
              Text() {
                Span(`已隐藏（${this.page.hidden.length}）`).fontColor(TEXT)
                Span('  键盘上都不出现').fontSize(13).fontColor(GREY)
              }.fontSize(15).layoutWeight(1)
              Text(this.hiddenOpen ? '⌃' : '⌄').fontSize(18).fontColor(GREY)
            }
            .width('100%')
            .constraintSize({ minHeight: 52 })
            .padding({ left: 16, right: 16 })
            .border({ width: this.held.length > 0 && this.drop.place === 'hidden' ? 2 : 0, color: BLUE, style: BorderStyle.Dashed, radius: 14 })
            .accessibilityGroup(true)
            .accessibilityText(`已隐藏（${this.page.hidden.length}），键盘上都不出现，${this.hiddenOpen ? '已展开' : '已收起'}`)
            .onClick(() => {
              this.hiddenOpen = !this.hiddenOpen;
            })
            .id('toolbar-hidden')
            if (this.hiddenOpen) {
              this.grid(false)
            }
            if (this.short()) {
              Divider().color(LINE)
              this.expandRow()
            }
          }
          .width('100%')
        }
        .width('100%')
        .layoutWeight(1)
        .align(Alignment.Top)
        .id('toolbar-scroll')
        if (!this.short()) {
          Divider().color(LINE)
          this.expandRow()
        }
      }
      .width('100%')
      .height('100%')
      .accessibilityLevel(this.menuOf.length > 0 ? 'no-hide-descendants' : 'auto')

      if (this.held.length > 0) {
        Stack() {
          BarIcon({ icon: this.icon(this.held), color: '#FFFFFFFF', side: BAR_ICON })
        }
        .width(TILE)
        .height(TILE)
        .borderRadius(14)
        .backgroundColor(BLUE)
        .shadow(ShadowStyle.OUTER_DEFAULT_MD)
        .position({ x: this.tileX, y: this.tileY })
        .hitTestBehavior(HitTestMode.None)
      }
      if (this.menuOf.length > 0 && this.menu !== null) {
        Column().width('100%').height('100%').backgroundColor('#33000000').accessibilityLevel('no').onClick(() => this.closeMenu()).id('toolbar-menu-away')
        this.placeMenuCard()
      }
    }
    .width('100%')
    .height('100%')
    .onTouch((e: TouchEvent) => this.touched(e))
    // a hold wins over the list's scroll and the tap; a move first is the list's
    .priorityGesture(LongPressGesture({ fingers: 1, repeat: false, duration: HOLD_MS }).onAction(() => this.lift()))
    .onAreaChange((_old: Area, now: Area) => {
      const wide = now.width as number;
      const high = now.height as number;
      // turned with a button held: it stays where it was
      if (this.wide > 0 && wide !== this.wide) {
        this.letGo();
        this.closeMenu();
      }
      this.wide = wide;
      this.high = high;
      this.pageAt = [now.globalPosition.x as number, now.globalPosition.y as number];
      this.lay();
    })
    .padding({ bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
    .id('toolbar-page')
  }

  @Builder
  resetButton() {
    Button('恢复默认').height(36).fontSize(14).buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => this.reset()).id('toolbar-default')
  }
}
