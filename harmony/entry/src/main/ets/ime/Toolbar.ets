// The bar with nothing typed: Android's IdleUi, the menu key first (unless the user took it off), those pinned at the left,
// the toolbar's buttons while it is open, those pinned at the right; and ⋯'s panel over the keys. Which, where and how wide is the board crate's.
import { inputMethodEngine } from '@kit.IMEKit';
import {
  AddressOffer, barIcon, BarButton, BarFold, barMenu, barMenuShown, barMoved, BarPlace, barPressMenu, BarSlots, BarSpot, barSpread, barSwipedAcross, BarToggle,
  menuIcon, SceneBarLook, toolbarSlots
} from 'libyoumo_ohos.so';
import {
  BAR_BUTTON, BAR_NAMES, BAR_TOGGLES, BAR_WORKS, barChoice, barDropRefused, barLit, barMovedSaid, barName, barStateSaid, barWithPins,
  MORE_GAP, MORE_ROW, moreLit, moreRow
} from '../common/BarButtons';
import { TouchGuide } from './Speech';
import { ENGLISH, KEYS_PAGE, SETTINGS_PAGE, THEMES_PAGE, TOOLBAR_PAGE } from '../common/InputMethods';
import { BAR_ICON, BarIcon, barIconVp, CANDIDATES, CandidateState, hidesKeyboard, holdMs, ToolGround, UNAVAILABLE } from './CandidateBar';
import { EDITING, REPEAT_AFTER_MS, REPEAT_MS } from './TextEditPanel';
import { KEYBOARD_PICKER, keyboardsOffered } from './KeyboardPicker';
import { IconData, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';
import { BAR_FOLD, SUMS, SumState } from './SumOffer';
import { ADDRESSES, AddressOffers } from './AddressOffers';
import { FLOATING, ONE_HANDED, STYLE } from './KeyboardStyle';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { PET, PetHost } from './Pet';
import { barNow, CLIP_HINT, splitClipHint, takeClipHint, timeClipHint } from './ClipWatch';
import { VOICE } from './Voice';
import { VOICE_BOARD } from './VoiceBoard';
import { Clock } from './Touches';
import { clipPreview } from 'libyoumo_ohos.so';
import { KeyFeedback, pressFeel } from './KeyFeedback';

const PET_START = 'pet-start';
const PET_END = 'pet-end';
const MORE = 'more';
// one character, held to repeat, as the editing panel's arrows
const ARROWS: Map<string, number> = new Map([
  ['cursor_left', inputMethodEngine.CURSOR_LEFT], ['cursor_right', inputMethodEngine.CURSOR_RIGHT]
]);
// the sum's result in the row, its text in the button's icon
const SUM = 'sum';
// the arrow back in the first slot, over what covers the bar
const BACK = 'back';
// more than any pet is wide
const MOST_PET_CELLS = 8;
// the address suggestions in the folded toolbar's room, as Android's emptyBar
const ADDRESS = 'address';
// what was just copied, in the toolbar's place as a sum's result, its text in the icon
const CLIP = 'clip';

function colorOf(colors: Record<string, number>, name: string): string {
  const c = colors[name] ?? 0;
  return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255})`;
}

@ObservedV2
export class ToolbarState {
  // ⋯'s panel is open over the keys
  @Trace more: boolean = false;
  @Trace turns: number = 0;
  // 清掉最近 asked: '' none, 'spans' its three, else the span to confirm
  @Trace clearing: string = '';
  // asked from the bar's own button: ⋯'s panel, opened to ask, closes as it is cancelled
  clearingFromBar: boolean = false;
  // a button held: the menu of where it goes, '' none
  @Trace pressing: string = '';
  // held in ⋯'s panel, which stays open after it
  pressingInPanel: boolean = false;
  readonly fold: BarFold = BAR_FOLD;
  // ⋯'s panel opened by its command: whatever the bar shows, with a way back in the bar's place
  @Trace moreTitled: boolean = false;
  moreOnly: boolean = false;
  // what a place is measured against, as the bar was last laid out; reserved: the slots a pet takes
  room: number = 0;
  reserved: number = 0;
  menu: boolean = true;
  works: string[] = [];
  // a key command run as the keys run it (KeyboardActs)
  command: (name: string) => void = () => {};
}

export const TOOLBAR: ToolbarState = new ToolbarState();

// 按钮均匀排开: only with no menu key
function spreadsEvenly(): boolean {
  return !barMenuShown(Typing.toolbarExpand(), TouchGuide.on()) && Typing.toolbarEven();
}

/** Nothing suggested in the toolbar's place: no sum, clipboard hint or addresses over it. */
export function toolbarBare(): boolean {
  // the fold is not traced: what it changes with is read here, so that whoever asks is drawn again
  const told = TOOLBAR.turns + SUMS.turns + ADDRESSES.offers.length;
  // the page asks before the bar is drawn, which decides it too
  TOOLBAR.fold.evenly(spreadsEvenly());
  TOOLBAR.fold.open(TOOLBAR.moreOnly);
  return told >= 0 && TOOLBAR.fold.sumShown() === null && !TOOLBAR.fold.clipShown() && !TOOLBAR.fold.addressesShown();
}

/** The menu key's tap, there or taken off: the 工具栏 command's. */
export function toggleToolbar(): void {
  if (TOOLBAR.moreOnly) {
    togglePanel();
    return;
  }
  TOOLBAR.fold.menuTapped(barNow());
  timeClipHint();
  TOOLBAR.turns++;
}

/** The 面板 command: ⋯'s panel over whatever the bar shows, what is typed left as it is; open, put away. */
export function togglePanel(): void {
  const open = !TOOLBAR.more;
  if (open) {
    // what would lie over it: a talk ends as at any press beside it
    VOICE.outside();
    Typing.shown.quickList = false;
    TOOLBAR.clearing = '';
    TOOLBAR.pressing = '';
    Typing.shown.clipboard = false;
    EDITING.close();
  }
  TOOLBAR.moreTitled = open;
  TOOLBAR.more = open;
}

// the bar as the setting has it now, in the room it was last laid out in
function slotsNow(): BarSlots {
  return toolbarSlots(Typing.toolbar(), TOOLBAR.works, TOOLBAR.room, BAR_BUTTON, TOOLBAR.reserved, !TOOLBAR.menu);
}

function hereNow(): string[] {
  const all = toolbarSlots(Typing.toolbar(), BAR_WORKS, TOOLBAR.room, BAR_BUTTON, 0, !TOOLBAR.menu);
  return barWithPins(TOOLBAR.works, all.left.concat(all.pinned).map((b: BarButton) => b.key));
}

export function openToolbarPage(): void {
  TOOLBAR.pressing = '';
  TOOLBAR.more = false;
  Typing.openApp(TOOLBAR_PAGE);
}

// where a held button can go from here
export function placesOf(key: string): BarPlace[] {
  const menu = barMenu(Typing.toolbar(), hereNow(), key, TOOLBAR.room, BAR_BUTTON, TOOLBAR.menu, TOOLBAR.reserved);
  return menu === null ? [] : menu.places.filter((p: BarPlace) => p.place !== menu.here);
}

// a long press's choice, saved at once and said with its undo
export function choose(key: string, place: string): void {
  TOOLBAR.pressing = '';
  TOOLBAR.more = TOOLBAR.pressingInPanel;
  const before = Typing.toolbar();
  const moved = barMoved(before, hereNow(), key, place, undefined, TOOLBAR.room, BAR_BUTTON, TOOLBAR.menu, TOOLBAR.reserved);
  if (moved === null) {
    Typing.tell(barDropRefused(false));
    return;
  }
  const after = moved.stored;
  const done = () => TOOLBAR.turns++;
  // the undo leaves a bar changed since (the app's page) as it is, and says nothing: Android's and iOS's don't
  Typing.putToolbar(after, barMovedSaid(key, place, moved.displaced), () => {
    if (Typing.toolbar() === after) {
      Typing.putToolbar(before, undefined, undefined, done);
    }
  }, done);
}

// a sideways move this far is a swipe across the bar, not a tap that wobbled
const SWIPE_START_VP = 16;

// Android's learning_not_saving
const NOT_SAVED = '学到的词现在没在保存：只记在内存里，输入法被系统停止或手机重启后就会丢失。清出一些存储空间后会照常保存；还不行就重启手机。';

// habits off is lit: the keyboard is not as the user left it
function isOn(key: string, shown: Shown): boolean {
  return toggleOf(key, shown)?.on === true || key === 'handwriting' && shown.handwriting && shown.handwritable ||
    key === 'habits' && !Typing.habits() || key === 'floating' && STYLE.floating || key === 'one_handed' && STYLE.dock !== 'full';
}

// a button's colour on the bar, or in ⋯ while it is off
function lit(key: string, shown: Shown, colors: Record<string, number>, look?: SceneBarLook): string {
  return barLit(key, isOn(key, shown)) ? (look === undefined || CANDIDATES.shell === undefined ? colorOf(colors, 'accentKey') : css(CANDIDATES.shell.toolOnIcon)) :
    look !== undefined ? css(look.icon) : colorOf(colors, 'altKeyText');
}

// where it does nothing
function faint(key: string, shown: Shown): number {
  return key === 'handwriting' && !shown.handwritable ? UNAVAILABLE : 1;
}

// on or off beside a name that does not change
const SWITCHES: string[] = ['handwriting', 'floating', 'one_handed'];
// 按键音 and 振动: the settings page's switches, drawn on or off
const FEEDBACK: string[] = ['key_sound', 'vibration'];
// 清掉最近's spans, as Android's LearningOp.Span
const SPANS: string[][] = [['TenMinutes', '最近 10 分钟'], ['Hour', '最近 1 小时'], ['Today', '今天']];
const CLEAR_MESSAGE = '这段时间里学到的一切都忘掉，就像没打过字。你自己做的不撤：快速输入、固定、往后排、屏蔽、不再联想、删除、导入、加的词、英文里不再自动改的词；你导出的文件也不动。';
// a toggle by what it turns on, as Android's ToolbarButtonLooks.toggle: lit while it is
const TOGGLE_NAMES: Map<string, string> = new Map([['trad_simp', '繁体'], ['full_width', '全角'], ['punctuation', '中文标点']]);

// the toggle of key offered here, and whether it is on
function toggleOf(key: string, shown: Shown): BarToggle | undefined {
  return shown.toggles.find((t: BarToggle) => t.key === key);
}

// a cell's name in ⋯
function named(key: string, shown: Shown): string {
  return TOGGLE_NAMES.get(key) ?? (key === 'habits' ? said(key, shown) : BAR_NAMES.get(key)) ?? '设置';
}

// what a screen reader says: a toggle with whether it is on
function said(key: string, shown: Shown): string | undefined {
  if (key === 'word_hint') {
    return Typing.wordHintOn() ? '单词提示：开' : '单词提示：关';
  }
  if (key === 'habits') {
    return Typing.habits() ? '不用我的输入习惯' : '恢复我的输入习惯';
  }
  if (FEEDBACK.includes(key)) {
    return `${BAR_NAMES.get(key)}：${Typing.feedbackOn(key === 'key_sound') ? '开' : '关'}`;
  }
  const name = TOGGLE_NAMES.get(key) ?? BAR_NAMES.get(key);
  if (name === undefined || !SWITCHES.includes(key) && toggleOf(key, shown) === undefined) {
    return name;
  }
  return key === 'handwriting' && !shown.handwritable ? `${name}，这里用不了` : barStateSaid(name, isOn(key, shown));
}

// a button's picture in its state
function iconOf(b: BarButton, shown: Shown): string {
  if (b.key === 'word_hint') {
    return barIcon(b.key, Typing.wordHintOn());
  }
  if (FEEDBACK.includes(b.key)) {
    return barIcon(b.key, Typing.feedbackOn(b.key === 'key_sound'));
  }
  const toggle = toggleOf(b.key, shown);
  return toggle !== undefined ? barIcon(b.key, toggle.on) : b.icon;
}

// the buttons that do something here now
function works(shown: Shown): string[] {
  return BAR_WORKS.filter((k: string) => !(k === 'quick_input' && shown.plain) && !(BAR_TOGGLES.includes(k) && toggleOf(k, shown) === undefined) &&
    !(k === 'one_handed' && STYLE.floating) && !(k === 'keyboard' && !keyboardsOffered(shown.im, shown.plain)) && !(k === 'word_hint' && (shown.im !== ENGLISH || shown.plain || shown.field !== 'text')));
}

/** A button's tap. */
export function act(key: string, openPanel: (send: string) => void): void {
  if (key === 'hide') {
    Typing.dropHeld();
  }
  Typing.behindHeld(() => pressed(key, openPanel));
}

function pressed(key: string, openPanel: (send: string) => void): void {
  if (key === 'voice') {
    TOOLBAR.more = false;
    VOICE.tap();
    return;
  }
  // as the 🌐 key: the user's next input method
  if (key === 'globe') {
    TOOLBAR.more = false;
    Typing.inTurn('other', () => TOOLBAR.command('switch_input_method'));
    return;
  }
  VOICE.outside();
  // ⋯ stays open over a toggle of the engine's, as Android's status area
  if (BAR_TOGGLES.includes(key)) {
    Typing.inTurn('other', () => Typing.flipToggle(key));
    return;
  }
  if (key === 'habits') {
    Typing.flipHabits(() => TOOLBAR.turns++);
    return;
  }
  if (key === 'clear_recent') {
    // the spans are asked on ⋯'s panel: a button on the bar opens it to ask
    TOOLBAR.clearingFromBar = !TOOLBAR.more;
    TOOLBAR.more = true;
    TOOLBAR.clearing = 'spans';
    return;
  }
  if (key === 'word_hint') {
    Typing.inTurn('other', () => Typing.flipWordHint(() => TOOLBAR.turns++));
    return;
  }
  if (FEEDBACK.includes(key)) {
    Typing.flipFeedback(key === 'key_sound', () => TOOLBAR.turns++);
    return;
  }
  TOOLBAR.more = false;
  const arrow = ARROWS.get(key);
  if (arrow !== undefined) {
    Typing.editArrow(arrow, false);
    return;
  }
  if (key === 'keyboard') {
    KEYBOARD_PICKER.open();
  } else if (key === 'emoji') {
    openPanel(Typing.settingsNow().lastPicker);
  } else if (key === 'clipboard') {
    Typing.inTurn('other', () => Typing.openClipboard());
  } else if (key === 'quick_input') {
    Typing.inTurn('other', () => Typing.quickPhrase());
  } else if (key === 'handwriting') {
    Typing.flipHandwriting();
  } else if (key === 'hide') {
    Typing.hideKeyboard();
  } else if (key === 'theme') {
    Typing.openApp(THEMES_PAGE);
  } else if (key === 'input_method_settings') {
    Typing.openMethods();
  } else if (key === 'key_settings') {
    Typing.openApp(KEYS_PAGE);
  } else if (key === 'settings') {
    Typing.openApp(SETTINGS_PAGE);
  } else if (key === 'cursor_move') {
    EDITING.show();
  } else if (key === 'floating') {
    STYLE.toggle(FLOATING);
  } else if (key === 'voice_board') {
    VOICE_BOARD.open();
  } else if (key === 'one_handed') {
    STYLE.toggle(ONE_HANDED);
  }
}

@ComponentV2
export struct Toolbar {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Param openPanel: (board: string) => void = () => {};
  @Local shown: Shown = Typing.shown;
  @Local state: ToolbarState = TOOLBAR;
  @Local bar: CandidateState = CANDIDATES;
  @Local sums: SumState = SUMS;
  @Local addresses: AddressOffers = ADDRESSES;
  @Local wide: number = 0;
  @Local sumRoom: number = 0;
  // the button under the finger
  @Local down: string = '';
  @Local pet: PetHost = PET;
  // cells a pet sunk into the bar's start and end takes
  private petRoom: number[] = [0, 0];
  // 按钮均匀排开 at rest: the buttons' spots by their keys, else empty
  private spots: Map<string, BarSpot> = new Map();
  private even: boolean = false;
  // a button's width, as row() last laid the bar out: slots() is two calls into the engine's library
  private cell: number = 0;
  // an arrow's timer while it is held, on the keyboard's clock so a harness steps it; its touch stepped already, so the
  // click after it does not
  private repeat: number = -1;
  private heldArrow: string = '';
  private arrowTouched: boolean = false;

  private held(key: string, e: TouchEvent): void {
    pressFeel(e);
    if (e.type !== TouchType.Move) {
      this.down = e.type === TouchType.Down ? key : '';
    }
    if (!ARROWS.has(key)) {
      return;
    }
    // on the toolbar a held arrow has the menu: asked once a touch, not at each move
    if (e.type === TouchType.Down && !barPressMenu(Typing.toolbar(), key)) {
      this.stopArrow();
      this.arrowTouched = true;
      this.heldArrow = key;
      act(key, this.openPanel);
      this.repeat = Clock.later(() => this.repeatArrow(key), REPEAT_AFTER_MS);
    } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
      this.stopArrow();
      // after the click this touch makes, if any: a finger slid off makes none, and a screen reader's next one has no touch
      Clock.later(() => {
        this.arrowTouched = false;
      }, 0);
    }
  }

  private repeatArrow(key: string): void {
    act(key, this.openPanel);
    this.repeat = Clock.later(() => this.repeatArrow(key), REPEAT_MS);
  }

  private stopArrow(): void {
    if (this.repeat >= 0) {
      Clock.stop(this.repeat);
    }
    this.repeat = -1;
    this.heldArrow = '';
  }

  // the held arrow's button made anew under the finger (the bar laid out again) may get no touch's end, nor a click to
  // swallow: a screen reader's next one would be
  private arrowGone(key: string): void {
    if (key === this.heldArrow) {
      this.stopArrow();
      this.arrowTouched = false;
    }
  }

  aboutToDisappear(): void {
    this.stopArrow();
  }

  // a keyboard hidden while an arrow is held may get no touch's end: the repeat would go on in the next field
  @Monitor('shown.showing')
  hiddenWhileHeld(): void {
    if (!this.shown.showing) {
      this.stopArrow();
    }
  }

  // a button's own long press, or the menu of where it goes
  private pressed(key: string): void {
    if (barPressMenu(Typing.toolbar(), key)) {
      // on ⋯'s place over the keys
      this.state.pressingInPanel = false;
      this.state.pressing = key;
      this.state.more = true;
    } else if (key === 'globe') {
      this.state.command('choose_input_method');
    }
  }

  // vp: a swipe on ⌄ is as long, as on the candidates' own
  private high(): number {
    return PANEL_ROOM.bar / PANEL_ROOM.density;
  }

  private swiped(x: number, y: number): void {
    // an arrow held is stepping, not swiping (still so as its finger lifts)
    if (this.arrowTouched) {
      return;
    }
    if (barSwipedAcross(x, y, Math.max(this.cell, BAR_BUTTON)) && this.state.fold.swiped(barNow())) {
      timeClipHint();
      this.state.turns++;
    }
  }

  private slots(_turns: number): BarSlots {
    const row = Math.round(this.wide);
    const hidden = !barMenuShown(Typing.toolbarExpand(), TouchGuide.on());
    let s = toolbarSlots(Typing.toolbar(), works(this.shown), row, BAR_BUTTON, 0, hidden);
    // inside the end slots, as Android's IdleUi.petRoom: ⋯ and ⌄ stay where they are
    const cells = (reach: number): number => {
      const cellPx = Math.round(s.cell * PANEL_ROOM.density);
      return cellPx <= 0 || reach <= cellPx ? 0 : Math.ceil((Math.round(reach) - cellPx) / cellPx);
    };
    const needed = (): number => cells(this.pet.reachStart) + cells(this.pet.reachEnd);
    let reserved = 0;
    // narrower slots for the pet's may make it as many more
    while (needed() > reserved && reserved < MOST_PET_CELLS) {
      reserved = needed();
      s = toolbarSlots(Typing.toolbar(), works(this.shown), row, BAR_BUTTON, reserved, hidden);
    }
    this.petRoom = [cells(this.pet.reachStart), cells(this.pet.reachEnd)];
    this.state.reserved = reserved;
    this.state.moreOnly = s.moreOnly;
    this.state.room = row;
    this.even = spreadsEvenly();
    this.state.fold.evenly(this.even);
    // s.menu is off too while there is nothing to open, which a button moved there brings back
    this.state.menu = !hidden;
    this.state.works = works(this.shown);
    return s;
  }

  // a pet's room: the width rides in icon, so a new width is a new item
  private room(key: string, cells: number, cell: number): BarButton[] {
    return cells > 0 ? [{ key: key, icon: `${cells * cell}` }] : [];
  }

  // the closed bar's buttons evenly over all of it, none under a pet
  private spread(left: BarButton[], right: BarButton[]): BarButton[] {
    const all = left.concat(right);
    const inside = (reach: number): number => reach / PANEL_ROOM.density;
    // no width yet: laid out once onAreaChange tells it
    if (this.wide > 0) {
      barSpread(this.wide, this.cell, left.length, right.length, inside(this.pet.reachStart), inside(this.pet.reachEnd))
        .forEach((s: BarSpot, i: number) => this.spots.set(all[i].key, s));
    }
    return left.length === 0 && right.length === 1 ? [{ key: '', icon: '' }, right[0]] : all;
  }

  private spotOf(key: string): BarSpot {
    return this.spots.get(key) ?? { at: 0, from: 0, to: this.cell };
  }

  // the buttons left to right, '' for the room between the open toolbar and those at the right
  private row(): BarButton[] {
    // read whatever is drawn: they come as the user types
    const offered = this.addresses.offers.length > 0;
    const s = this.slots(this.state.turns + this.sums.turns);
    this.cell = s.cell;
    const open = this.state.fold.open(s.moreOnly);
    this.spots.clear();
    const key: BarButton = { key: s.moreOnly ? MORE : 'menu', icon: s.moreOnly ? MORE : menuIcon(open) };
    const gap: BarButton = { key: '', icon: '' };
    const shown = (b: BarButton): BarButton => ({ key: b.key, icon: iconOf(b, this.shown) });
    const menu: BarButton[] = (s.menu ? [key] : []).concat(s.left.map(shown));
    const start = this.room(PET_START, this.petRoom[0], s.cell);
    // before the last pinned (⌄); none pinned, the middle ends short of the end slot and the pet
    const pinned = s.pinned.map(shown);
    const end = this.room(PET_END, this.petRoom[1] > 0 && pinned.length === 0 ? this.petRoom[1] + 1 : this.petRoom[1], s.cell);
    const right = pinned.slice(0, -1).concat(end, pinned.slice(-1));
    // over the bar, both sides' buttons too: the arrow back is first and the right's last stays, as Android's IdleUi
    const back: BarButton[] = [{ key: BACK, icon: menuIcon(false) }];
    const last = end.concat(pinned.slice(-1));
    // a sum's result till the cursor moves
    const sum = this.state.fold.sumShown();
    if (sum !== null) {
      const offer: BarButton = { key: SUM, icon: sum };
      return back.concat(start, [offer, gap], last);
    }
    if (this.state.fold.clipShown()) {
      const offer: BarButton = { key: CLIP, icon: clipPreview(CLIP_HINT.text, CLIP_HINT.masked) };
      return back.concat(start, [gap, offer, gap], last);
    }
    const addresses: BarButton = { key: ADDRESS, icon: '' };
    if (this.state.fold.addressesShown()) {
      return back.concat(start, [addresses], last);
    }
    if (this.even && !open) {
      return this.spread(s.left.map(shown), pinned);
    }
    if ((!open || s.moreOnly) && s.addresses && offered) {
      return menu.concat(start, [addresses], right);
    }
    // ⋯ alone is the menu key itself
    return menu.concat(start, open && !s.moreOnly ? s.toolbar.map(shown) : [], [gap], right);
  }

  // vp, of a slot [cell] vp wide
  private side(name: string, cell: number): number {
    return barIconVp(this.bar.look, name, cell * PANEL_ROOM.density);
  }

  private tap(b: BarButton): void {
    if (this.arrowTouched && ARROWS.has(b.key)) {
      this.arrowTouched = false;
    } else if (b.key === 'menu' || b.key === BACK) {
      this.state.fold.menuTapped(barNow());
      timeClipHint();
      this.state.turns++;
    } else if (b.key === MORE) {
      this.state.more = !this.state.more;
    } else {
      act(b.key, this.openPanel);
    }
  }

  // Android's ClipboardSuggestionUi: the clipboard's icon and the text shortened, no wider than the room between
  @Builder
  clipHint(shown: string) {
    Row({ space: 4 }) {
      BarIcon({ icon: this.icons.get('clipboard'), color: lit(CLIP, this.shown, this.colors, this.bar.look), side: this.side('clipboard', BAR_BUTTON) })
      Text(shown)
        .fontSize(16)
        .fontColor(lit(CLIP, this.shown, this.colors, this.bar.look))
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .constraintSize({ maxWidth: 120 })
    }
    .height('100%')
    .padding({ left: 4, right: 4 })
    .flexShrink(1)
    .accessibilityGroup(true)
    .accessibilityText(CLIP_HINT.masked ? '剪贴板：已隐藏' : `剪贴板：${shown}`)
    .onTouch(pressFeel)
    .onClick(() => Typing.inTurn('other', () => takeClipHint()))
    .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
      KeyFeedback.buzz(true);
      Typing.inTurn('other', () => splitClipHint());
    }))
    .id('bar-clip')
  }

  // 「6」 in the sum's place, 「3+3=6」 after it, as on Android: the sum shortened in its middle first, down to 48 vp; the
  // result only where it alone has no room
  @Builder
  sumRow(result: string) {
    Row() {
      Text(result)
        .fontSize(16)
        .fontColor(lit(SUM, this.shown, this.colors, this.bar.look))
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .ellipsisMode(EllipsisMode.CENTER)
        .flexShrink(0)
        .constraintSize({ minWidth: 48, maxWidth: this.sumRoom > 0 ? Math.max(48, this.sumRoom - 49) : '100%' })
        .textAlign(TextAlign.Center)
        .height('100%')
        .padding({ left: 8, right: 8 })
        .accessibilityText(`${result}，替换算式`)
        .onTouch(pressFeel)
        .onClick(() => Typing.inTurn('other', () => Typing.takeSum(true)))
        .id('bar-sum')
      Divider()
        .vertical(true)
        .height(20)
        .color(this.bar.look?.divider !== undefined ? css(this.bar.look.divider) : colorOf(this.colors, 'divider'))
      Text(this.state.fold.sumWritten() ?? '')
        .fontSize(16)
        .fontColor(lit(SUM, this.shown, this.colors, this.bar.look))
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .ellipsisMode(EllipsisMode.CENTER)
        .constraintSize({ minWidth: 48 })
        .layoutWeight(1)
        .height('100%')
        .padding({ left: 8, right: 8 })
        .accessibilityText(`${this.state.fold.sumWritten() ?? ''}，接在算式后面`)
        .onTouch(pressFeel)
        .onClick(() => Typing.inTurn('other', () => Typing.takeSum(false)))
        .id('bar-sum-written')
    }
    .layoutWeight(1)
    .height('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.sumRoom = now.width as number;
    })
  }

  @Builder
  addressRow() {
    Scroll() {
      Row() {
        ForEach(this.addresses.offers, (o: AddressOffer, i: number) => {
          Text(o.shown)
            .fontSize(CANDIDATES.text.textSp)
            .fontColor(this.bar.look !== undefined ? css(this.bar.look.plain.color) : colorOf(this.colors, 'keyText'))
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .ellipsisMode(EllipsisMode.CENTER)
            .height('100%')
            .padding({ left: 12, right: 12 })
            .onTouch(pressFeel)
            .onClick(() => Typing.inTurn('other', () => Typing.takeAddress(o)))
            .id(`address-${i}`)
        }, (o: AddressOffer, i: number) => `${i}:${o.shown}:${o.text}`)
      }
      .height('100%')
    }
    .scrollable(ScrollDirection.Horizontal)
    .scrollBar(BarState.Off)
    .align(Alignment.Start)
    .layoutWeight(1)
    .height('100%')
  }

  build() {
    Row() {
      ForEach(this.row(), (b: BarButton) => {
        if (b.key.length === 0) {
          Blank()
        } else if (b.key === PET_START || b.key === PET_END) {
          Row().width(Number(b.icon)).height('100%')
        } else if (b.key === SUM) {
          this.sumRow(b.icon)
        } else if (b.key === CLIP) {
          this.clipHint(b.icon)
        } else if (b.key === ADDRESS) {
          this.addressRow()
        } else {
          Stack() {
            ToolGround({ on: barLit(b.key, isOn(b.key, this.shown)), down: this.down === b.key, wide: this.cell })
            BarIcon({ icon: this.icons.get(b.icon), color: lit(b.key, this.shown, this.colors, this.bar.look), side: this.side(b.icon, this.cell) })
          }
          .opacity(faint(b.key, this.shown))
          .width(this.spotOf(b.key).to - this.spotOf(b.key).from)
          .padding({ left: this.spotOf(b.key).at - this.spotOf(b.key).from, right: this.spotOf(b.key).to - this.spotOf(b.key).at - this.cell })
          .height('100%')
          .accessibilityGroup(true)
          .accessibilityText(b.key === 'menu' ? (b.icon === menuIcon(true) ? '隐藏工具栏' : '展开工具栏') :
            b.key === BACK ? (this.state.moreOnly ? '返回工具栏' : '展开工具栏') : b.key === MORE ? '更多' : said(b.key, this.shown) ?? '')
          .onClick(() => this.tap(b))
          .onTouch((e: TouchEvent) => this.held(b.key, e))
          .gesture(GestureGroup(GestureMode.Exclusive,
            // ⌄'s alone; the others' fingers go on to the bar's own swipe
            PanGesture({ direction: b.key === 'hide' ? PanDirection.Down : PanDirection.None, distance: this.high() })
              .onActionEnd((e: GestureEvent) => {
                if (hidesKeyboard(e.offsetX, e.offsetY, this.high())) {
                  act('hide', this.openPanel);
                }
              }),
            LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
              if (b.key !== 'menu' && b.key !== BACK) {
                KeyFeedback.buzz(true);
                this.pressed(b.key);
              }
            })))
          .onDisAppear(() => this.arrowGone(b.key))
          .id(`bar-${b.key === BACK ? 'menu' : b.key}`)
        }
      }, (b: BarButton) => `${b.key}:${b.icon}:${this.wide}:${this.cell}:${JSON.stringify(this.spotOf(b.key))}:${b.key === ADDRESS ? JSON.stringify(this.addresses.offers) : ''}`)
    }
    .width('100%')
    .height('100%')
    // across the empty bar or the open toolbar: the menu key's tap, past a tap's wobble before it takes the touch from a
    // button's click; the address row scrolls itself
    .gesture(PanGesture({ direction: PanDirection.Horizontal, distance: SWIPE_START_VP }).onActionEnd((e: GestureEvent) => this.swiped(e.offsetX, e.offsetY)))
    .onAreaChange((_old: Area, now: Area) => {
      this.wide = now.width as number;
    })
  }
}

// a cell's name in ⋯
const NAME_FONT = 12;

/** ⋯'s panel: the buttons the bar has no room for or does not show, and the app's settings. */
@ComponentV2
export struct MorePanel {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Param openPanel: (board: string) => void = () => {};
  @Local shown: Shown = Typing.shown;
  @Local state: ToolbarState = TOOLBAR;
  @Local saved: boolean = true;
  @Local high: number = 0;
  @Local noticeHigh: number = 0;

  aboutToAppear(): void {
    this.saved = Typing.learningSaved();
  }

  private cells(_turns: number): BarButton[] {
    const s = slotsNow();
    // floating, one-handed is of no use (PanelActions.oneHandedOffered); [works] is from before where words are on the bar
    const here = s.panel.filter((b: BarButton) => !(b.key === 'one_handed' && STYLE.floating))
      .map((b: BarButton): BarButton => ({ key: b.key, icon: iconOf(b, this.shown) }));
    // the app's settings before the engine's toggles, as Android's (not one the toolbar has no slot for, first here); no
    // button of the bar's, so always here
    const first = here.findIndex((b: BarButton) => !s.overflow.some((o: BarButton) => o.key === b.key));
    const toggles = here.findIndex((b: BarButton, i: number) => i >= first && BAR_TOGGLES.includes(b.key));
    here.splice(toggles < 0 ? here.length : toggles, 0, { key: 'settings', icon: 'app-settings' });
    return here;
  }

  @Builder
  line(text: string, id: string, tap: () => void, strong: boolean = false, on: boolean = true) {
    Text(text)
      .fontSize(16)
      .fontWeight(strong ? FontWeight.Medium : FontWeight.Normal)
      .fontColor(colorOf(this.colors, strong ? 'accentKey' : 'keyText'))
      .padding({ left: 16, right: 16, top: 12, bottom: 12 })
      .opacity(on ? 1 : UNAVAILABLE)
      .enabled(on)
      .onClick(tap)
      .id(id)
  }

  build() {
    Stack() {
      if (this.state.pressing.length > 0) {
        this.pressMenu(this.state.pressing)
      } else if (this.state.clearing.length > 0) {
        this.clearing()
      } else {
        this.cellsShown()
      }
    }
    .width('100%')
    .height('100%')
    .onSizeChange((_old: SizeOptions, now: SizeOptions) => {
      this.high = now.height as number;
    })
    .onDisAppear(() => {
      this.state.clearing = '';
      this.state.pressing = '';
    })
  }

  // Android's popup on a held button: where it goes. Scrolled: its lines are taller than a short keyboard
  @Builder
  pressMenu(key: string) {
    Scroll() {
      Column() {
        Text(barName(key)).fontSize(18).fontWeight(FontWeight.Bold).fontColor(colorOf(this.colors, 'keyText')).padding(16)
        ForEach(placesOf(key), (p: BarPlace) => this.line(barChoice(p.place, p.fits, p.twoFree), `toolbar-${p.place}`, () => choose(key, p.place), false, p.fits),
          (p: BarPlace) => `${p.place}:${p.fits}`)
        this.line('工具栏设置…', 'toolbar-settings', () => openToolbarPage())
        this.line('取消', 'toolbar-menu-cancel', () => {
          this.state.pressing = '';
          this.state.more = this.state.pressingInPanel;
        })
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
    }
    .align(Alignment.TopStart)
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'background'))
    .id('toolbar-menu')
  }

  private cancelClearing(): void {
    this.state.clearing = '';
    if (this.state.clearingFromBar) {
      this.state.more = false;
    }
  }

  // Android's popup of spans, then its dialog
  @Builder
  clearing() {
    Column() {
      if (this.state.clearing === 'spans') {
        ForEach(SPANS, (s: string[]) => this.line(s[1], `clear-${s[0]}`, () => this.state.clearing = s[0]), (s: string[]) => s[0])
        this.line('取消', 'clear-cancel', () => this.cancelClearing())
      } else {
        Text(`清掉${SPANS.find((s: string[]) => s[0] === this.state.clearing)?.[1] ?? ''}学到的？`)
          .fontSize(18).fontWeight(FontWeight.Bold).fontColor(colorOf(this.colors, 'keyText')).padding(16)
        Text(CLEAR_MESSAGE).fontSize(14).fontColor(colorOf(this.colors, 'keyText')).padding({ left: 16, right: 16 })
        Row() {
          this.line('取消', 'clear-cancel', () => this.cancelClearing())
          this.line('清掉', 'clear-confirm', () => {
            const span = this.state.clearing;
            this.state.clearing = '';
            TOOLBAR.more = false;
            Typing.clearRecent(span);
          }, true)
        }.justifyContent(FlexAlign.End).width('100%')
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'background'))
    .id('clear-recent-ask')
  }

  // a name's one line, with room for what hangs under it
  private nameLine(): number {
    const ui = this.getUIContext();
    return ui.px2vp(ui.fp2px(NAME_FONT * 1.4));
  }

  @Computed
  get row(): number {
    return moreRow(this.high - (this.saved ? 0 : this.noticeHigh), this.cells(this.state.turns).length, this.nameLine());
  }

  @Builder
  cellsShown() {
    Scroll() {
      Column() {
        if (!this.saved) {
          Text(NOT_SAVED).fontSize(12).fontColor(colorOf(this.colors, 'keyText')).width('100%')
            .padding({ left: 16, right: 16, top: 8, bottom: 8 })
            .onSizeChange((_old: SizeOptions, now: SizeOptions) => {
              this.noticeHigh = now.height as number;
            })
            .id('more-not-saved')
        }
        this.grid()
      }
    }
    .align(Alignment.Top)
    .scrollBar(BarState.Off)
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'background'))
    .id('more-panel')
  }

  @Builder
  grid() {
    Flex({ wrap: FlexWrap.Wrap }) {
      ForEach(this.cells(this.state.turns), (b: BarButton) => {
        Column({ space: MORE_GAP }) {
          Stack() {
            if (isOn(b.key, this.shown)) {
              Circle().width('100%').height('100%').fill(colorOf(this.colors, 'genericActiveBackground'))
            }
            BarIcon({
              icon: this.icons.get(b.icon), side: BAR_ICON,
              color: isOn(b.key, this.shown) ? colorOf(this.colors, 'genericActiveForeground') : lit(b.key, this.shown, this.colors)
            })
          }
          .width(moreLit(this.row, this.nameLine()))
          .height(moreLit(this.row, this.nameLine()))
          Text(named(b.key, this.shown))
            .fontSize(NAME_FONT)
            // a low row has room for one line: a long name smaller
            .maxLines(this.row < MORE_ROW ? 1 : Infinity)
            .minFontSize(this.row < MORE_ROW ? 8 : NAME_FONT)
            .maxFontSize(NAME_FONT)
            .fontColor(colorOf(this.colors, 'keyText'))
        }
        .justifyContent(FlexAlign.Center)
        .width('25%')
        .height(this.row)
        .accessibilityGroup(true)
        .accessibilityText(said(b.key, this.shown) ?? named(b.key, this.shown))
        .opacity(faint(b.key, this.shown))
        .accessibilityDescription(b.key === 'settings' ? '长按打开工具栏设置' : '长按改按钮位置')
        .onTouch(pressFeel)
        .onClick(() => act(b.key, this.openPanel))
        .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
          KeyFeedback.buzz(true);
          if (b.key === 'settings') {
            openToolbarPage();
          } else {
            this.state.pressingInPanel = true;
            this.state.pressing = b.key;
          }
        }))
        .id(`more-${b.key}`)
      }, (b: BarButton) => `${b.key}:${b.icon}:${said(b.key, this.shown)}`)
    }
    .width('100%')
  }
}
